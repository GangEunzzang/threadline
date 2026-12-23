#!/usr/bin/env node
// Decides which CI jobs a change needs, from the files it touches. Anything it can't place runs everything.
//   node scripts/ci-route.mjs --base <sha> --head <sha>     a pull request (writes to $GITHUB_OUTPUT when set)
//   node scripts/ci-route.mjs --main --base <sha> --head <sha>   a push to main: the same, plus the Linux static builds for Rust and the WebKit journeys for UI
//   node scripts/ci-route.mjs --all                          nightly, or by hand
//   node scripts/ci-route.mjs --files a.md,b.rs              what a list of paths would run
//   node scripts/ci-route.mjs --self-test
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SHARD_SECONDS = 330;
const MAX_SHARDS = 6;
const UNKNOWN_SCREEN_SECONDS = 45;
/** Screens every routed e2e run includes: opening a repository, the feature screen, and a walk over every screen. */
const ALWAYS = ["first-run", "workspace", "crawl"];
/** Screens with a CI job of their own (ci.yml → layout), so the shards leave them out. */
const OWN_JOB = new Set(["layout"]);

const DOCS = [/^docs\//, /^[^/]+\.md$/, /^LICENSE$/, /^\.github\/ISSUE_TEMPLATE\//, /^\.github\/pull_request_template\.md$/i, /^apps\/docs\//];
/** Markdown that is compiled into the service. */
const DOCS_IN_CODE = [/^docs\/agents\.md$/];
const RUST = [/^crates\//, /^Cargo\.(toml|lock)$/, /^\.cargo\//, /^rust-toolchain/, /^apps\/desktop\/src-tauri\//, /^examples\//, /^docs\/agents\.md$/];
const WEB = [/^apps\/(desktop|mobile)\/(?!src-tauri\/)/, /^packages\//, /^pnpm-lock\.yaml$/, /^pnpm-workspace\.yaml$/, /^package\.json$/, /^\.npmrc$/];
/** Checked by the guards job alone. */
const GUARDS_ONLY = [/^scripts\/(ratchets\.(mjs|json)|scrub-transcripts\.mjs|record-transcript\.mjs)$/, /^\.github\/dependabot\.yml$/, /^\.gitignore$/];
/** Touches the Mac build or code that behaves differently on macOS. */
const MAC = [/^apps\/desktop\/src-tauri\//, /^Cargo\.(toml|lock)$/, /^\.cargo\//, /^crates\/tl-keychain\//];
const RELEASE = [/^scripts\/(release-gate|upgrade-check)\.mjs$/, /^scripts\/release\//, /^threadline\/golden-journeys\.json$/];

const any = (list, f) => list.some((re) => re.test(f));

function loadMap() {
  const map = JSON.parse(readFileSync(join(ROOT, "threadline", "map.json"), "utf8"));
  return map.areas.flatMap((a) => a.screens.filter((s) => !OWN_JOB.has(s.id)).map((s) => ({ id: s.id, files: s.files ?? [] })));
}

function loadTimings() {
  try {
    return JSON.parse(readFileSync(join(ROOT, "apps", "desktop", "e2e", "timings.json"), "utf8"));
  } catch {
    return {};
  }
}

/** The screens a UI-only change can reach, or null when the whole suite has to run. */
export function screensFor(changed, screens) {
  const ids = new Set(screens.map((s) => s.id));
  const picked = new Set();
  for (const f of changed) {
    const journey = f.match(/^apps\/desktop\/e2e\/journeys\/([^/]+)\.mjs$/);
    if (journey) {
      if (!ids.has(journey[1])) return null;
      picked.add(journey[1]);
      continue;
    }
    if (any(DOCS, f) && !any(DOCS_IN_CODE, f)) continue;
    if (/\.test\.[tj]sx?$/.test(f) && f.startsWith("apps/desktop/src/")) continue;
    // Only a file inside one feature or entity folder is narrow enough to route; shared code, the shell, the harness and the service reach everywhere.
    if (!/^apps\/desktop\/src\/(features|entities)\/[^/]+\//.test(f)) return null;
    const owners = screens.filter((s) => s.id !== "crawl" && s.files.some((p) => f === p || f.startsWith(p.endsWith("/") ? p : `${p}/`)));
    if (!owners.length) return null;
    for (const s of owners) picked.add(s.id);
  }
  if (!picked.size) return [];
  for (const id of ALWAYS) if (ids.has(id)) picked.add(id);
  return screens.map((s) => s.id).filter((id) => picked.has(id));
}

/** Spreads screens over shards of about the same length, longest first. */
export function shards(ids, timings) {
  const cost = (id) => timings[id] ?? UNKNOWN_SCREEN_SECONDS;
  const total = ids.reduce((n, id) => n + cost(id), 0);
  const count = Math.max(1, Math.min(MAX_SHARDS, Math.ceil(total / SHARD_SECONDS)));
  const bins = Array.from({ length: count }, () => ({ screens: [], seconds: 0 }));
  for (const id of [...ids].sort((a, b) => cost(b) - cost(a) || a.localeCompare(b))) {
    const bin = bins.reduce((least, b) => (b.seconds < least.seconds ? b : least));
    bin.screens.push(id);
    bin.seconds += cost(id);
  }
  return bins.filter((b) => b.screens.length).map((b, i) => ({ shard: i + 1, screens: b.screens.join(" "), seconds: b.seconds }));
}

export function route(changed, { screens, timings, macCode = () => false, all = false } = {}) {
  const every = screens.map((s) => s.id);
  if (all) return { reason: "everything: not a pull request", rust: true, mac: true, web: true, docs: true, release: true, e2e: shards(every, timings), webkit: "full", musl: true };
  const unknown = changed.filter((f) => !any(DOCS, f) && !any(RUST, f) && !any(WEB, f) && !any(GUARDS_ONLY, f) && !any(RELEASE, f) && !f.startsWith("threadline/"));
  if (unknown.length) {
    return { reason: `everything: no route for ${unknown.slice(0, 5).join(", ")}`, rust: true, mac: true, web: true, docs: true, release: true, e2e: shards(every, timings), webkit: "smoke", musl: false };
  }
  const rust = changed.some((f) => any(RUST, f));
  const web = changed.some((f) => any(WEB, f));
  const docs = changed.some((f) => any(DOCS, f));
  const release = changed.some((f) => any(RELEASE, f)) || rust;
  const mac = changed.some((f) => any(MAC, f) || (f.endsWith(".rs") && macCode(f)));
  const map = changed.some((f) => f.startsWith("threadline/"));
  let e2e = [];
  let narrowed = false;
  if (rust || web || map) {
    const subset = rust || map ? null : screensFor(changed, screens);
    narrowed = subset !== null && subset.length < every.length;
    e2e = shards(subset ?? every, timings);
    if (subset && !subset.length) e2e = [];
  }
  const ui = changed.some((f) => /^(apps\/desktop\/(src|e2e|index\.html|vite\.config\.ts)|packages\/ui\/)/.test(f) && !/\.test\.[tj]sx?$/.test(f));
  const parts = [rust && "rust", mac && "macOS", web && "web", docs && "docs", e2e.length && (narrowed ? `e2e for ${e2e.map((s) => s.screens).join(" ")}` : "all e2e"), ui && "WebKit smoke"].filter(Boolean);
  return { reason: parts.length ? parts.join(", ") : "guards only", rust, mac, web, docs, release, e2e, webkit: ui && e2e.length ? "smoke" : "none", musl: false };
}

/** main also checks what pull requests leave out: the Linux static builds when Rust changed and the WebKit journeys when the UI did. The Mac build runs as on pull requests, and every night. */
export function onMain(r) {
  return { ...r, musl: r.rust, webkit: r.webkit === "smoke" ? "full" : r.webkit, reason: `${r.reason} (on main)` };
}

function selfTest() {
  const screens = loadMap();
  const timings = loadTimings();
  const run = (files, macCode) => route(files, { screens, timings, macCode });
  const ids = (r) => r.e2e.flatMap((s) => s.screens.split(" ")).sort();
  const every = screens.map((s) => s.id).sort();
  const cases = [
    ["docs only", run(["docs/guide.md", "README.md", "CHANGELOG.md"]), (r) => !r.rust && !r.web && r.docs && !r.e2e.length && r.webkit === "none" && !r.mac],
    ["docs compiled into the service", run(["docs/agents.md"]), (r) => r.rust && ids(r).join() === every.join()],
    ["rust only", run(["crates/tl-core/src/lib.rs"]), (r) => r.rust && !r.web && !r.mac && ids(r).join() === every.join() && r.webkit === "none"],
    ["rust with mac code", run(["crates/tl-daemon/src/machine.rs"], () => true), (r) => r.rust && r.mac],
    ["the Mac shell", run(["apps/desktop/src-tauri/src/lib.rs"]), (r) => r.rust && r.mac],
    ["a dependency bump", run(["Cargo.lock"]), (r) => r.rust && r.mac],
    ["web shared code", run(["apps/desktop/src/shared/agentName.ts"]), (r) => !r.rust && r.web && ids(r).join() === every.join() && r.webkit === "smoke"],
    ["one feature folder", run(["apps/desktop/src/features/spec/SpecEditor.tsx"]), (r) => !r.rust && r.web && ids(r).includes("spec") && ids(r).includes("crawl") && ids(r).length < every.length],
    ["one journey", run(["apps/desktop/e2e/journeys/docs.mjs"]), (r) => !r.rust && r.web && ids(r).join() === ["crawl", "docs", "first-run", "workspace"].join()],
    ["the harness", run(["apps/desktop/e2e/lib/journey.mjs"]), (r) => ids(r).join() === every.join()],
    ["the map", run(["threadline/map.json"]), (r) => ids(r).join() === every.join()],
    ["a unit test", run(["apps/desktop/src/features/spec/model.test.ts"]), (r) => r.web && !r.e2e.length],
    ["a file nobody placed", run(["something/new.txt"]), (r) => r.rust && r.mac && r.web && ids(r).join() === every.join()],
    ["a workflow", run([".github/workflows/ci.yml"]), (r) => r.rust && r.mac && r.web && ids(r).join() === every.join()],
    ["ratchet baseline", run(["scripts/ratchets.json"]), (r) => !r.rust && !r.web && !r.e2e.length],
    ["release scripts", run(["scripts/upgrade-check.mjs"]), (r) => r.release && !r.rust && !r.e2e.length],
    ["rust on main", onMain(run(["crates/tl-core/src/lib.rs"])), (r) => !r.mac && r.musl],
    ["the Mac shell on main", onMain(run(["apps/desktop/src-tauri/src/lib.rs"])), (r) => r.mac && r.musl],
    ["docs on main", onMain(run(["docs/guide.md"])), (r) => !r.mac && !r.musl && !r.rust && !r.e2e.length],
    ["everything", route([], { screens, timings, all: true }), (r) => r.rust && r.mac && r.web && r.musl && r.webkit === "full" && ids(r).join() === every.join()],
  ];
  let failed = 0;
  for (const [name, r, ok] of cases) {
    if (ok(r)) continue;
    failed++;
    console.error(`self-test failed: ${name}: ${JSON.stringify(r)}`);
  }
  const full = shards(every, timings);
  const longest = Math.max(...full.map((s) => s.seconds));
  const shortest = Math.min(...full.map((s) => s.seconds));
  if (new Set(full.flatMap((s) => s.screens.split(" "))).size !== every.length) {
    failed++;
    console.error("self-test failed: the shards don't cover every screen once");
  }
  const missing = every.filter((id) => timings[id] === undefined);
  if (missing.length) console.log(`no timing yet for: ${missing.join(", ")} (counted as ${UNKNOWN_SCREEN_SECONDS} s; node apps/desktop/e2e/timings.mjs refreshes them)`);
  console.log(`full suite: ${full.length} shards, ${shortest}–${longest} s each`);
  if (failed) process.exit(1);
  console.log("ci-route self-test passed");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  if (args.includes("--self-test")) {
    selfTest();
    process.exit(0);
  }
  const screens = loadMap();
  const timings = loadTimings();
  let result;
  if (args.includes("--all")) result = route([], { screens, timings, all: true });
  else {
    let changed = null;
    try {
      if (option("--files") !== undefined) changed = option("--files").split(",").filter(Boolean);
      else changed = execFileSync("git", ["diff", "--name-only", "--no-renames", `${option("--base")}...${option("--head")}`], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
    } catch (e) {
      console.error(`could not read the change (${String(e.message).split("\n")[0]}); running everything`);
    }
    if (!changed) result = { ...route([], { screens, timings, all: true }), reason: "everything: the change could not be read", webkit: "smoke", musl: false };
    else {
      const macCode = (f) => existsSync(join(ROOT, f)) && /target_os|target_vendor|cfg\(unix\)/.test(readFileSync(join(ROOT, f), "utf8"));
      result = route(changed, { screens, timings, macCode });
      if (args.includes("--main")) result = onMain(result);
      console.log(`${changed.length} files changed`);
    }
  }
  console.log(`runs: ${result.reason}`);
  for (const s of result.e2e) console.log(`  e2e ${s.shard}: ${s.screens} (~${s.seconds} s)`);
  const out = {
    rust: result.rust,
    mac: result.mac,
    web: result.web,
    docs: result.docs,
    release: result.release,
    musl: result.musl,
    webkit: result.webkit,
    e2e: result.e2e.length > 0,
    e2e_matrix: JSON.stringify({ include: result.e2e.map(({ shard, screens: s }) => ({ shard, screens: s })) }),
    reason: result.reason,
  };
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, Object.entries(out).map(([k, v]) => `${k}=${v}\n`).join(""));
  else console.log(out);
}
