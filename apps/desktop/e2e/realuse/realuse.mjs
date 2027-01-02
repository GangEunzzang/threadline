#!/usr/bin/env node
// The real-use harness: the whole product path on a copy of any local repository, with the numbers on screen
// cross-checked against ground truth this script works out by itself (truth.mjs). See docs/testing.md.
//
//   node apps/desktop/e2e/realuse/realuse.mjs --repo <path> [--agent fake|claude] [--task <file>] [--out <dir>]
//        [--checks "<command>"] [--path <dirs>] [--sample 25] [--timeout-min 30] [--strict] [--keep]
//
// A real daemon, the real UI in headless Chromium, and either the stand-in agent (CI) or the real Claude Code CLI
// signed in through a copied HOME. The repository is copied first and its push address is disabled; the owner's app
// data, agent settings and windows are never touched. Writes result.json and a screenshot per step into --out.
import { execFileSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { daemonBinary, startDaemon, stopDaemon } from "../lib/daemon.mjs";
import { E2E, FAKES } from "../lib/paths.mjs";
import { startUi } from "../lib/server.mjs";
import { scenario, TASK } from "./fake.mjs";
import * as truth from "./truth.mjs";

const argv = process.argv.slice(2);
const option = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : fallback;
};
const flag = (name) => argv.includes(name);
if (!option("--repo") || flag("--help")) {
  console.log(readFileSync(new URL(import.meta.url), "utf8").split("\n").slice(1, 11).map((l) => l.replace(/^\/\/ ?/, "")).join("\n"));
  process.exit(option("--repo") ? 0 : 2);
}
const source = resolve(option("--repo"));
const agent = option("--agent", "fake");
const real = agent === "claude";
const sample = Number(option("--sample", "25"));
const deadline = Number(option("--timeout-min", real ? "30" : "3")) * 60_000;
const out = resolve(option("--out", join(tmpdir(), "threadline-realuse", String(Date.now()))));
const shots = join(out, "shots");
mkdirSync(shots, { recursive: true });

const started = Date.now();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const git = truth.git;
const money = (n) => Math.round(n * 100) / 100;
const digits = (s) => Number(String(s).replaceAll(",", ""));

const findings = [];
const steps = [];
const numbers = {};
/** Records a finding unless `ok`. Severity: blocker, painful, minor or cosmetic, as a person using it would call it. */
function check(id, severity, ok, title, detail = {}) {
  if (ok) return true;
  findings.push({ id, severity, title, ...detail, step: steps.at(-1)?.name ?? null });
  console.log(`    ✗ [${severity}] ${title}${detail.expected !== undefined ? ` (expected ${JSON.stringify(detail.expected)}, got ${JSON.stringify(detail.actual)})` : ""}`);
  return false;
}
const equal = (id, severity, title, values) => {
  const seen = Object.entries(values).filter(([, v]) => v !== undefined && v !== null);
  const distinct = new Set(seen.map(([, v]) => JSON.stringify(v)));
  return check(id, severity, distinct.size <= 1, title, { values: Object.fromEntries(seen) });
};

// ---- a private world: copied repository, copied HOME, own data folder ------------------------------------------------

const work = mkdtempSync(join(tmpdir(), "tl-realuse-"));
const home = join(work, "home");
const dataDir = join(work, "data");
const fakeDir = join(work, "agent");
const bin = join(work, "bin");
for (const d of [home, dataDir, fakeDir, bin]) mkdirSync(d, { recursive: true });

const HEAVY = new Set(["node_modules", ".venv", "venv", "target", "dist", "build", ".next", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", "Pods"]);
const repo = join(work, "repo", basename(source));
cpSync(source, repo, { recursive: true, verbatimSymlinks: true, filter: (p) => !HEAVY.has(basename(p)) });
let expect = {};
const side = join(repo, ".realuse");
if (!existsSync(join(repo, ".git"))) {
  const history = existsSync(join(side, "history.json")) ? JSON.parse(readFileSync(join(side, "history.json"), "utf8")) : [];
  if (existsSync(join(side, "expect.json"))) expect = JSON.parse(readFileSync(join(side, "expect.json"), "utf8"));
  rmSync(side, { recursive: true, force: true });
  const id = ["-c", "user.name=Real Use", "-c", "user.email=realuse@threadline.invalid"];
  git(repo, "init", "-q", "-b", "main");
  git(repo, "add", "-A");
  git(repo, ...id, "commit", "-q", "-m", "Start the service");
  for (const c of history) {
    for (const [p, text] of Object.entries(c.files)) {
      mkdirSync(dirname(join(repo, p)), { recursive: true });
      writeFileSync(join(repo, p), text);
    }
    git(repo, "add", "-A");
    git(repo, ...id, "commit", "-q", "-m", c.message);
  }
}
for (const remote of git(repo, "remote").split("\n").filter(Boolean)) git(repo, "remote", "set-url", "--push", remote, "disabled://the-real-use-harness-never-pushes");
const startHead = git(repo, "rev-parse", "HEAD");
const startBranch = git(repo, "rev-parse", "--abbrev-ref", "HEAD");

const gitName = (() => {
  try {
    return [git(source, "config", "user.name"), git(source, "config", "user.email")];
  } catch {
    return ["Real Use", "realuse@threadline.invalid"];
  }
})();
writeFileSync(join(home, ".gitconfig"), `[user]\n\tname = ${gitName[0]}\n\temail = ${gitName[1]}\n[init]\n\tdefaultBranch = main\n`);

const calls = join(fakeDir, "calls.jsonl");
let path = `${FAKES}:${process.env.PATH}`;
if (real) {
  // Only what signs Claude Code in is copied: no settings, hooks, sessions or instructions of the owner's.
  const mine = join(homedir(), ".claude.json");
  if (existsSync(mine)) {
    const all = JSON.parse(readFileSync(mine, "utf8"));
    const keep = ["oauthAccount", "userID", "hasCompletedOnboarding", "lastOnboardingVersion", "installMethod", "autoUpdates", "migrationVersion", "firstStartTime", "machineID"];
    writeFileSync(join(home, ".claude.json"), JSON.stringify(Object.fromEntries(keep.filter((k) => k in all).map((k) => [k, all[k]])), null, 2), { mode: 0o600 });
  }
  mkdirSync(join(home, ".claude"), { recursive: true });
  const token = join(homedir(), ".claude", ".credentials.json");
  if (existsSync(token)) cpSync(token, join(home, ".claude", ".credentials.json"));
  if (process.platform === "darwin") {
    mkdirSync(join(home, "Library"), { recursive: true });
    symlinkSync(join(homedir(), "Library", "Keychains"), join(home, "Library", "Keychains"));
  }
  const claude = execFileSync("/bin/sh", ["-c", "command -v claude"], { encoding: "utf8" }).trim();
  // Every non-interactive start of the agent is written down, so a run Threadline doesn't list can't hide.
  writeFileSync(join(bin, "claude"), `#!/bin/sh\ncase " $* " in *" -p "*) printf '{"agent":"claude","at":%s000,"cwd":"%s","args":"%s"}\\n' "$(date +%s)" "$PWD" "$(echo "$*" | tr -d '"\\\\' | cut -c1-200)" >> "${calls}";; esac\nexec "${claude}" "$@"\n`);
  chmodSync(join(bin, "claude"), 0o755);
  path = [bin, dirname(process.execPath), ...(option("--path", "").split(":").filter(Boolean)), "/usr/bin", "/bin", "/usr/sbin", "/sbin"].join(":");
}
const env = {
  HOME: home,
  USER: process.env.USER ?? "realuse",
  LOGNAME: process.env.LOGNAME ?? "realuse",
  SHELL: "/bin/sh",
  LANG: "en_US.UTF-8",
  TERM: "xterm-256color",
  TMPDIR: process.env.TMPDIR ?? tmpdir(),
  PATH: path,
  THREADLINE_PATH_READY: "1",
  THREADLINE_KEYCHAIN: "dev.threadline.realuse",
  THREADLINE_NO_MAC_NOTIFY: "1",
  THREADLINE_DATA_DIR: dataDir,
  THREADLINE_DEVICE_TOOL_DIRS: join(work, "no-device-tools"),
  TL_FAKE_DIR: fakeDir,
  DISABLE_AUTOUPDATER: "1",
  GIT_TERMINAL_PROMPT: "0",
  GH_TOKEN: "",
  GITHUB_TOKEN: "",
  ...(real ? {} : { CLAUDE_CONFIG_DIR: join(home, ".claude"), CODEX_HOME: join(home, ".codex") }),
};
process.env.TL_FAKE_DIR = fakeDir;
const taskText = option("--task") ? readFileSync(resolve(option("--task")), "utf8").trim() : TASK;
if (!real) {
  writeFileSync(join(fakeDir, "scenario.json"), JSON.stringify({ rules: scenario(expect) }, null, 2));
  writeFileSync(join(fakeDir, "used.json"), "[]");
}

async function freePort(from) {
  const { createServer } = await import("node:net");
  for (let p = from; p < from + 100; p++) {
    const free = await new Promise((done) => {
      const s = createServer().once("error", () => done(false)).listen(p, "127.0.0.1", () => s.close(() => done(true)));
    });
    if (free) return p;
  }
  throw new Error(`no free port from ${from}`);
}

daemonBinary();
const cli = process.env.THREADLINE_CLI_BIN ?? join(dirname(daemonBinary()), "threadline");
const { chromium } = await import("playwright");
let daemon = await startDaemon({ dataDir, env, log: join(out, "daemon.log") });
const bridge = { client: daemon.client };
const ui = await startUi({ client: { send: (m, p) => bridge.client.send(m, p), onEvent: (fn) => bridge.client.onEvent(fn) }, port: await freePort(1520), dataDir: work });
const browser = await chromium.launch({ headless: true, args: ["--hide-scrollbars"] });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "light", locale: "en-US", permissions: ["clipboard-read", "clipboard-write"] });
await context.addInitScript({ path: join(E2E, "lib", "shim.js") });
const page = await context.newPage();
page.setDefaultTimeout(10_000);
const pageErrors = [];
page.on("pageerror", (e) => pageErrors.push(e.message.slice(0, 300)));
const consoleErrors = new Set();
page.on("console", (m) => {
  if (m.type() === "error" && !/Failed to load resource|net::ERR/.test(m.text())) consoleErrors.add(m.text().replace(/\s+/g, " ").slice(0, 160));
});

const rpc = async (method, params) => {
  const r = await bridge.client.send(method, params);
  if (!r.ok) throw new Error(`${method}: ${typeof r.result === "string" ? r.result : JSON.stringify(r.result)}`.slice(0, 500));
  return r.result;
};
const body = () => page.locator("body").innerText();
const button = (name, exact = true) => page.getByRole("button", { name, exact }).first();
const visible = (locator, timeout = 1500) => locator.waitFor({ state: "visible", timeout }).then(() => true, () => false);
const GEAR_MENU = new Set(["Settings", "Agents", "Repository setup"]);
const nav = async (name) => {
  if (GEAR_MENU.has(name)) {
    await page.locator("aside").getByRole("button", { name: "Help and settings" }).click();
    await page.locator("aside [role=menu] button", { hasText: name }).first().click();
  } else await button(name).click();
  await sleep(800);
};
async function until(fn, { timeout = 30_000, every = 300, what = "a condition" } = {}) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    try {
      last = await fn();
      if (last) return last;
    } catch (e) {
      last = e;
    }
    await sleep(every);
  }
  throw new Error(`timed out waiting for ${what}${last instanceof Error ? `: ${last.message}` : ""}`);
}
/** One step of the path: timed, screenshotted, and a failure becomes a finding instead of ending the run. */
async function step(name, fn) {
  const entry = { name, ok: true, ms: 0, shot: `${String(steps.length + 1).padStart(2, "0")}-${name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.png` };
  steps.push(entry);
  console.log(`  ${name}`);
  const started = Date.now();
  try {
    await fn();
  } catch (e) {
    entry.ok = false;
    entry.error = String(e?.message ?? e).split("\n").slice(0, 4).join(" ").slice(0, 600);
    check(`step:${name}`, "painful", false, `"${name}" could not be done`, { actual: entry.error });
  }
  entry.ms = Date.now() - started;
  await page.screenshot({ path: join(shots, entry.shot), animations: "disabled" }).catch(() => undefined);
  if (state.private) check("repo-untouched", "painful", truth.dirty(repo).length === 0, "The repository's own files changed while its record is kept on this Mac", { actual: truth.dirty(repo).slice(0, 8) });
}
/** Tries the screen first; when the control isn't there, does it over RPC and says so. */
async function onScreen(what, viaScreen, viaRpc) {
  try {
    await viaScreen();
    return true;
  } catch (e) {
    check(`screen:${what}`, "minor", false, `${what}: the screen's control wasn't found, so the harness used the API`, { actual: String(e?.message ?? e).split("\n")[0].slice(0, 200) });
    await viaRpc();
    return false;
  }
}

const state = { private: false, feature: null, domains: [], endpoints: [] };
let failed = null;

try {
  await page.goto(ui.url, { timeout: 60_000 });

  // ---- 1. add the repository, keep its record on this Mac -------------------------------------------------------------
  await step("Add the repository", async () => {
    await page.getByText("Welcome to Threadline").first().waitFor({ timeout: 30_000 });
    await page.evaluate((p) => window.__tl.dialogs.push(p), repo);
    await page.getByRole("button", { name: /Open a local repository/ }).click();
    // A repository that isn't set up yet opens on its setup page, which covers the sidebar as soon as the app knows; either one means it was added.
    await button("Features").or(button("Keep on this Mac")).first().waitFor({ timeout: 30_000 });
    state.repo = (await rpc("repo.open", { path: repo })).path ?? repo;
  });
  const at = () => state.repo ?? repo;

  await step("Keep the record on this Mac", async () => {
    await onScreen(
      "Keep on this Mac",
      async () => {
        if (!(await visible(button("Keep on this Mac"), 8000))) {
          await nav("Repository setup");
          await button("Keep on this Mac").waitFor({ timeout: 8000 });
        }
        await button("Keep on this Mac").click();
        await until(async () => (await rpc("record.get", { repo: at() })).mode === "private", { what: "the record to move to this Mac" });
      },
      () => rpc("record.set", { repo: at(), mode: "private" }),
    );
    const record = await rpc("record.get", { repo: at() });
    state.record = record.private_dir;
    state.private = record.mode === "private";
    check("record-private", "painful", state.private, "Keep on this Mac did not move the record out of the repository", { actual: record.mode });
  });

  // ---- 2. setup: an edit must survive closing and reopening ----------------------------------------------------------
  await step("Edit setup, close, reopen", async () => {
    const setup = await rpc("repo.setup", { repo: at() });
    const command = option("--checks") ?? setup.config.checks ?? "true";
    const marked = `${command} # realuse`;
    let typed = false;
    try {
      if (!(await visible(page.getByLabel("Checks command").first(), 3000))) await nav("Repository setup");
      const field = page.getByLabel("Checks command").first();
      await field.waitFor({ timeout: 8000 });
      await field.fill(marked);
      await field.blur();
      typed = true;
      const close = page.getByRole("button", { name: /^(Save and close|Done|Close)$/ }).first();
      await close.click();
      await sleep(1500);
    } catch (e) {
      check("screen:setup", "minor", false, "Setup: the checks field or its close control wasn't found", { actual: String(e?.message ?? e).split("\n")[0].slice(0, 200) });
    }
    if (typed) {
      const after = await rpc("repo.setup", { repo: at() });
      const kept = after.config.checks === marked;
      check("setup-edit-kept", "painful", kept, "An edit in Repository setup was gone after closing it", { expected: marked, actual: after.config.checks ?? null });
      check("setup-configured", "painful", after.configured, "Closing Repository setup left the repository not set up, so generated docs stay off", { actual: after.configured });
      if (kept) {
        await nav("Repository setup");
        const again = await page.getByLabel("Checks command").first().inputValue().catch(() => null);
        check("setup-edit-shown", "painful", again === marked, "Repository setup shows a different checks command after reopening", { expected: marked, actual: again });
        await page.getByRole("button", { name: /^(Save and close|Done|Close)$/ }).first().click().catch(() => undefined);
      }
    }
    const now = await rpc("repo.setup", { repo: at() });
    await rpc("config.save", { repo: at(), config: { ...now.config, checks: command, agent: now.config.agent ?? "claude_code" } });
    state.checks = command;
    numbers.setup = { checks: command };
  });

  // ---- 3. collect work done outside Threadline ---------------------------------------------------------------------
  await step("Collect outside work", async () => {
    const before = await rpc("capture.get", { repo: at() });
    await onScreen(
      "Collect work done outside Threadline",
      async () => {
        await nav("Settings");
        await page.getByRole("navigation", { name: "Settings pages" }).getByRole("button", { name: "Work in this repository", exact: true }).click();
        const row = page.getByText("Collect work done outside Threadline").first();
        await row.scrollIntoViewIfNeeded({ timeout: 8000 });
        await row.locator("xpath=ancestor::section[1]").getByRole("switch").first().click();
        const agree = page.getByRole("button", { name: /^Add hooks?$/ }).first();
        state.asked_before_hooks = await visible(agree, 4000);
        if (state.asked_before_hooks) {
          await page.screenshot({ path: join(shots, "04a-hooks-consent.png"), animations: "disabled" }).catch(() => undefined);
          await agree.click();
        }
        await until(async () => (await rpc("capture.get", { repo: at() })).settings.on, { timeout: 10_000, what: "collecting to turn on" });
      },
      async () => {
        const plan = await rpc("agent_hooks.plan", {}).catch(() => null);
        await rpc("capture.set", { repo: at(), settings: { ...before.settings, on: true }, consent: plan?.token });
      },
    );
    const hooks = join(home, ".claude", "settings.json");
    if (existsSync(hooks) && /threadline/i.test(readFileSync(hooks, "utf8"))) check("hooks-asked-first", "painful", state.asked_before_hooks !== false, "Collecting wrote hooks into the agent's settings without asking first", {});
    const got = await until(async () => {
      const c = await rpc("capture.get", { repo: at() });
      return !c.collecting && c.collected_ms ? c : null;
    }, { timeout: 120_000, what: "the history to be read" });
    const days = got.settings.backfill_days || 30;
    const counted = [Number(git(repo, "rev-list", "--count", `--since=${days}.days`, "HEAD")), Number(git(repo, "rev-list", "--count", `--since=${days}.days`, "--all")), Number(git(repo, "rev-list", "--count", "--no-merges", `--since=${days}.days`, "HEAD"))];
    numbers.collect = { commits: got.commits, prs: got.prs, git_commits: counted[0] };
    check("collect-commits", "minor", counted.includes(got.commits), `Collected commits differ from git's count for the last ${days} days`, { expected: counted[0], actual: got.commits });
    const threads = await rpc("threads.list", { repo: at() });
    const list = Array.isArray(threads) ? threads : (threads.threads ?? threads.items ?? []);
    numbers.collect.threads = list.length;
    const subjects = git(repo, "log", `--since=${days}.days`, "--format=%s", "HEAD");
    for (const t of list) {
      const key = /^issue:(.+)$/.exec(t.id ?? "")?.[1] ?? null;
      if (!key) continue;
      const uses = [...subjects.matchAll(new RegExp(`${key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(.?)`, "g"))].map((m) => m[1]);
      const partOfAWord = uses.length > 0 && uses.every((next) => /[A-Za-z0-9]/.test(next));
      check(`issue-key:${key}`, "minor", !partOfAWord && !(expect.not_issue_keys ?? []).includes(key), `"${key}" was taken for an issue key, but every commit writes it as part of a longer name`, { actual: t.title ?? key });
    }
    await nav("All work");
    await sleep(1200);
    const text = await body();
    const tab = (name) => {
      const m = new RegExp(`\\b${name}\\s+([\\d,]+)`).exec(text);
      return m ? digits(m[1]) : undefined;
    };
    numbers.collect.tabs = { all: tab("All"), done: tab("Shipped") };
    if (tab("All") !== undefined && tab("Shipped") !== undefined) check("work-tabs", "minor", tab("All") >= tab("Shipped"), "All work: the All tab counts fewer threads than Shipped", { values: numbers.collect.tabs });
  });

  // ---- 4. rules -----------------------------------------------------------------------------------------------------
  await step("Rules", async () => {
    await nav("Rules");
    const rules = await until(() => rpc("rules.get", { repo: at() }), { what: "the rules" });
    const found = truth.ruleFiles(repo);
    const listed = rules.files.map((f) => f.path);
    numbers.rules = { files: listed.length, found: found.length };
    for (const f of found) check(`rule-file:${f}`, "painful", listed.some((p) => p === f || p.endsWith(`/${f}`)), `Rules doesn't list ${f}, which is in the repository`, { actual: listed.slice(0, 12) });
    await sleep(800);
  });

  // ---- 5. map: endpoints against an independent route grep --------------------------------------------------------
  const files = truth.sources(repo);
  const grep = truth.routeGrep(files);
  await step("Map", async () => {
    await nav("Map");
    const view = await until(async () => {
      const v = await rpc("domains.get", { repo: at() });
      return v.exists && !v.scanning ? v : null;
    }, { timeout: 120_000, what: "the map to be read" });
    state.domains = view.areas.flatMap((a) => a.domains);
    for (const d of state.domains) {
      for (let offset = 0; ; ) {
        const p = await rpc("domains.domain", { repo: at(), id: d.id, offset });
        state.endpoints.push(...p.endpoints.items);
        offset += p.endpoints.items.length;
        if (!p.endpoints.items.length || offset >= p.endpoints.matching) break;
      }
    }
    const text = await body();
    const onScreenCount = (word) => {
      const m = new RegExp(`([\\d,]+)\\s+${word}`).exec(text);
      return m ? digits(m[1]) : undefined;
    };
    numbers.map = { domains: state.domains.length, endpoints: view.endpoints, tables: view.tables, cards: state.domains.reduce((n, d) => n + d.endpoints, 0), listed: state.endpoints.length, grep: grep.length, screen_endpoints: onScreenCount("endpoints?"), screen_tables: onScreenCount("tables?") };
    equal("map-endpoints-everywhere", "painful", "The Map's endpoint total differs between its header, its domain cards and its lists", { header: view.endpoints, cards: numbers.map.cards, lists: numbers.map.listed, screen: numbers.map.screen_endpoints });
    equal("map-tables-everywhere", "painful", "The Map's table total differs between its header, its cards and the screen", { header: view.tables, cards: state.domains.reduce((n, d) => n + d.tables, 0), screen: numbers.map.screen_tables });
    if (grep.length) {
      const off = Math.abs(view.endpoints - grep.length);
      check("map-endpoints-vs-source", "painful", off <= Math.max(expect.endpoints ? 0 : 2, Math.round(grep.length * (expect.endpoints ? 0 : 0.01))), "The Map's endpoint count differs from a plain search for route declarations", { expected: grep.length, actual: view.endpoints });
    }
    if (expect.endpoints) check("map-endpoints-expected", "painful", view.endpoints === expect.endpoints, "The Map's endpoint count is not the fixture's", { expected: expect.endpoints, actual: view.endpoints });
    if (expect.tables) check("map-tables-expected", "painful", view.tables === expect.tables, "The Map's table count is not the fixture's", { expected: expect.tables, actual: view.tables });
    if (expect.endpoint_paths) {
      const have = new Set(state.endpoints.map((e) => `${e.method} ${e.path}`));
      const missing = expect.endpoint_paths.filter((p) => !have.has(p));
      check("map-paths-expected", "painful", missing.length === 0, "The Map lists other full paths than the fixture declares", { expected: missing, actual: [...have].filter((p) => !expect.endpoint_paths.includes(p)) });
    }
    const resolver = truth.fastapiPrefixes(files);
    const by = new Map(grep.map((g) => [`${g.file}:${g.line}:${g.method}`, g]));
    const pool = state.endpoints.filter((e) => by.has(`${e.file}:${e.line}:${e.method}`));
    const picked = pool.length <= 200 ? pool : Array.from({ length: sample }, (_, i) => pool[Math.floor(((i * 2654435761) % 4294967296) / 4294967296 * pool.length)]);
    const wrong = [];
    let strong = 0;
    for (const e of picked) {
      const verdict = truth.checkPath(e.path, by.get(`${e.file}:${e.line}:${e.method}`), resolver);
      if (verdict.how === "resolved through include_router") strong++;
      if (!verdict.ok) wrong.push({ shown: `${e.method} ${e.path}`, at: `${e.file}:${e.line}`, expected: verdict.want ?? verdict.how });
    }
    numbers.map.sampled = picked.length;
    numbers.map.sampled_fully_resolved = strong;
    numbers.map.sampled_wrong = wrong.length;
    numbers.map.matched_to_source = pool.length;
    check("map-paths-vs-source", "painful", wrong.length === 0, `${wrong.length} of ${picked.length} sampled endpoints have a full path the source doesn't give`, { actual: wrong.slice(0, 5) });
    if (grep.length) check("map-endpoints-located", "minor", pool.length >= Math.min(state.endpoints.length, grep.length) * 0.95, "Many of the Map's endpoints don't sit on the line where the source declares a route", { expected: Math.min(state.endpoints.length, grep.length), actual: pool.length });
  });

  // ---- 6. docs: health, the check, the generated reference ----------------------------------------------------------
  await step("Docs", async () => {
    await rpc("docs.regenerate", { repo: at() }).catch(() => undefined);
    await nav("Docs");
    let docs = await until(async () => {
      const d = await rpc("docs.get", { repo: at() });
      return !d.reading_code && (!state.endpoints.length || d.generated.some((g) => g.page === "api")) ? d : null;
    }, { timeout: 180_000, what: "the reference pages" });
    const page_ = (name) => docs.generated.find((g) => g.page === name);
    numbers.docs = { docs: docs.docs.length, score: docs.score.score, broken: docs.score.broken.length, reference_endpoints: page_("api")?.items, reference_tables: page_("database")?.items, stale: docs.health.stale };
    if (state.endpoints.length) {
      check("reference-there", "painful", !!page_("api"), "No API reference was generated for a repository with endpoints", {});
      equal("reference-endpoints-equal-map", "painful", "The API reference and the Map list different numbers of endpoints", { map: numbers.map.endpoints, reference: page_("api")?.items });
      equal("reference-tables-equal-map", "painful", "The database reference and the Map list different numbers of tables", { map: numbers.map.tables, reference: page_("database")?.items ?? (numbers.map.tables ? 0 : undefined) });
    }
    const read = (rel) => {
      for (const root of [repo, state.record].filter(Boolean)) if (existsSync(join(root, rel))) return readFileSync(join(root, rel), "utf8");
      return null;
    };
    if (page_("api")) {
      const md = (await rpc("docs.read", { repo: at(), path: page_("api").path }).catch(() => null)) ?? read(page_("api").path) ?? "";
      const ops = truth.parseApiReference(md);
      const keys = new Set(state.endpoints.map((e) => `${e.method} ${e.path}`));
      const unlisted = [...keys].filter((k) => !ops.has(k));
      const extra = [...ops.keys()].filter((k) => !keys.has(k));
      numbers.docs.reference_headings = [...ops.values()].reduce((n, l) => n + l.length, 0);
      check("reference-same-endpoints", "painful", unlisted.length === 0 && extra.length === 0, "The API reference and the Map list different endpoints", { expected: unlisted.slice(0, 5), actual: extra.slice(0, 5) });
      check("reference-prefixes", "painful", ![...ops.keys()].some((k) => /^[A-Z]+ \/\{[^/]+\}$/.test(k) && !keys.has(k)), "The API reference lists endpoints without their router prefix", {});
      const aliases = truth.dependencyAliases(files);
      const models = truth.requestModels(files);
      const py = state.endpoints.filter((e) => e.file.endsWith(".py"));
      const pick = py.length <= 400 ? py : Array.from({ length: Math.max(sample * 4, 100) }, (_, i) => py[Math.floor(((i * 2246822519) % 4294967296) / 4294967296 * py.length)]);
      const bad = [];
      let checked = 0;
      let injected = 0;
      for (const e of pick) {
        const text = files.find((f) => f.rel === e.file)?.text;
        const truthOf = text && /fastapi|APIRouter/.test(text) ? truth.handlerParams(text, e.line, aliases, models) : null;
        const entry = ops.get(`${e.method} ${e.path}`)?.[0];
        if (!truthOf || !entry) continue;
        checked++;
        injected += truthOf.injected.length;
        const problems = truth.paramProblems(entry, `${e.method} ${e.path}`, truthOf);
        if (problems.length) bad.push({ endpoint: `${e.method} ${e.path}`, problems });
      }
      numbers.docs.reference_checked = checked;
      numbers.docs.reference_injected_seen = injected;
      numbers.docs.reference_wrong = bad.length;
      check("reference-parameters", "painful", bad.length === 0, `${bad.length} of ${checked} endpoints checked have wrong parameters in the API reference`, { actual: bad.slice(0, 5) });
      for (const name of expect.never_parameters ?? []) check(`reference-never:${name}`, "painful", ![...ops.values()].flat().some((o) => o.params.some((p) => p.name === name) || new RegExp(`[?&]${name}=`).test(o.curl)), `The API reference documents the injected parameter ${name}`, {});
      for (const [key, want] of Object.entries(expect.parameters ?? {})) {
        const got = (ops.get(key)?.[0]?.params ?? []).map((p) => `${p.name}:${p.place}`);
        check(`reference-params:${key}`, "painful", JSON.stringify(got) === JSON.stringify(want), `The API reference has other parameters for ${key} than the handler takes`, { expected: want, actual: got });
      }
      if (await visible(button("API reference"), 5000)) {
        await button("API reference").click();
        await sleep(1500);
        const m = /·\s*([\d,]+)\s+endpoints?/.exec(await body());
        numbers.docs.screen_reference_endpoints = m ? digits(m[1]) : undefined;
        equal("reference-screen-count", "painful", "The Docs screen shows another endpoint count for the API reference than the Map", { map: numbers.map.endpoints, docs_screen: numbers.docs.screen_reference_endpoints });
        await page.screenshot({ path: join(shots, "06b-api-reference.png"), animations: "disabled" }).catch(() => undefined);
      }
    }

    const report = await rpc("docs.check", { repo: at() });
    const linkErrors = report.findings.filter((f) => f.rule === "broken_link" || f.rule === "broken_anchor");
    numbers.docs.check_errors = report.errors;
    numbers.docs.check_link_errors = linkErrors.length;
    equal("docs-broken-links-equal", "painful", "The docs check and the health score count different broken links", { check: linkErrors.length, health: docs.score.broken.length, links_part: docs.score.parts.find((p) => p.part === "links")?.bad });
    const falsePositives = [];
    for (const b of docs.score.broken) {
      const verdict = truth.verifyBrokenLink(b, [repo, state.record].filter(Boolean), read);
      if (!verdict.broken) falsePositives.push({ doc: b.doc, line: b.line, target: b.target, why: verdict.why });
    }
    numbers.docs.false_positives = falsePositives.length;
    check("docs-check-false-positives", "painful", falsePositives.length === 0, `${falsePositives.length} of ${docs.score.broken.length} broken links the docs check reports resolve fine`, { actual: falsePositives.slice(0, 8) });
    if (expect.docs_check_errors) {
      const got = docs.score.broken.map((b) => `${b.doc}: ${b.target}`).sort();
      check("docs-check-expected", "painful", JSON.stringify(got) === JSON.stringify([...expect.docs_check_errors].sort()), "The docs check reports other broken links than the fixture has", { expected: expect.docs_check_errors, actual: got });
    }

    await page.reload();
    await button("Features").waitFor({ timeout: 30_000 });
    await nav("Docs");
    await sleep(1500);
    docs = await rpc("docs.get", { repo: at() });
    check("docs-areas-are-domains", "painful", !state.domains.length || docs.score.source !== "folders", "Docs health is scored per code folder though the Map has domains", { actual: docs.score.source });
    const names = docs.score.areas.map((a) => a.name);
    check("docs-areas-unique", "painful", new Set(names).size === names.length, "Docs health lists the same area twice", { actual: names.filter((n, i) => names.indexOf(n) !== i) });
    const health = page.getByText(/^Health \d+/).first();
    // why: the strip shows its score once the docs are indexed, which a loaded machine does slower than five seconds
    if (await visible(health, 30_000)) {
      const strip = await body();
      const total = /\b([\d,]+) docs?\b/.exec(strip);
      numbers.docs.screen_total = total ? digits(total[1]) : undefined;
      await health.click();
      await page.getByRole("heading", { name: "Docs health" }).waitFor({ timeout: 10_000 });
      const text = await body();
      const scored = /([\d,]+) of ([\d,]+) docs are scored/.exec(text);
      const fresh = /([\d,]+) of ([\d,]+) scored docs may be out of date/.exec(text);
      const shownScore = /Docs health\s+(\d+)\s*\/\s*100/.exec(text);
      numbers.docs.screen_score = shownScore ? Number(shownScore[1]) : undefined;
      equal("docs-score-equal", "painful", "The health score differs between the Docs strip, the Health page and the API", { api: docs.score.score, health_page: numbers.docs.screen_score, strip: Number(/Health (\d+)/.exec(strip)?.[1] ?? docs.score.score) });
      equal("docs-total-equal", "minor", "The number of docs differs between the Docs strip and the API", { api: docs.docs.length, strip: numbers.docs.screen_total });
      const freshness = docs.score.parts.find((p) => p.part === "freshness");
      if (fresh) equal("docs-freshness-equal", "minor", "Health shows another out-of-date count than its own score", { api: [freshness.bad, freshness.of], screen: [digits(fresh[1]), digits(fresh[2])] });
      if (freshness.of !== docs.docs.length) check("docs-scored-explained", "minor", !!scored && digits(scored[1]) === freshness.of && digits(scored[2]) === docs.docs.length, "Health scores fewer docs than the Docs screen lists without saying which are left out", { expected: [freshness.of, docs.docs.length], actual: scored ? [digits(scored[1]), digits(scored[2])] : null });
    } else check("screen:health", "minor", false, "Docs: the Health control wasn't found", {});
  });

  // ---- 7. the context briefing ----------------------------------------------------------------------------------------
  await step("Context briefing", async () => {
    const domain = [...state.domains].sort((a, b) => b.endpoints - a.endpoints)[0];
    const query = domain ? (domain.dirs[0]?.split("/").pop() ?? domain.id) : basename(repo);
    const run = (args) => {
      try {
        return { out: execFileSync(cli, args, { cwd: repo, env: { ...env, THREADLINE_SOCKET: daemon.client.sock, THREADLINE_REPO: at() }, encoding: "utf8", timeout: 60_000, stdio: ["ignore", "pipe", "pipe"] }), code: 0 };
      } catch (e) {
        return { out: `${e.stdout ?? ""}${e.stderr ?? ""}`, code: e.status ?? 1 };
      }
    };
    const briefing = run(["context", query]);
    numbers.context = { query, lines: briefing.out.trim().split("\n").length, code: briefing.code };
    check("context-runs", "painful", briefing.code === 0 && briefing.out.trim().length > 0, `threadline context ${query} printed nothing or failed`, { actual: briefing.out.slice(0, 200) });
    if (domain) {
      const shown = run(["domains", "show", query]);
      check("domain-by-folder-name", "minor", shown.code === 0, `threadline domains show ${query} fails, though ${query} is the domain's folder`, { actual: shown.out.trim().slice(0, 160) });
    }
  });

  // ---- 8. a feature: spec, build, checks, commit ------------------------------------------------------------------------
  const feature = () => rpc("feature.get", { repo: at(), id: state.feature });
  const idle = (timeout = deadline) => until(async () => {
    const f = await feature();
    return f.last_run && !f.last_run.running ? f : null;
  }, { timeout, every: 1000, what: "the agent to finish" });

  await step("Spec", async () => {
    await nav("New feature");
    await page.locator("textarea").first().fill(taskText);
    await button("Start spec").click();
    state.feature = (await until(async () => (await rpc("features.list", { repo: at() }))[0], { what: "the feature" })).id;
    let f = await until(async () => {
      const x = await feature();
      return x.last_run && !x.last_run.running && (x.criteria.length || x.questions.length) ? x : null;
    }, { timeout: deadline, every: 1000, what: "the spec draft" });
    await sleep(800);
    await page.screenshot({ path: join(shots, "08a-spec-drafted.png"), animations: "disabled" }).catch(() => undefined);
    for (const q of f.questions.filter((q) => q.answer == null)) {
      const suggested = page.locator("button", { hasText: "Suggested" }).first();
      if (await visible(suggested, 1500)) await suggested.click();
      else if (await visible(button(q.options[0]), 800)) await button(q.options[0]).click();
      else await rpc("spec.answer", { repo: at(), id: state.feature, question: q.id, answer: q.options[0] ?? "Yes" });
      await sleep(500);
    }
    await until(async () => (await feature()).questions.every((q) => q.answer != null), { what: "the answers to be kept" });
    await onScreen(
      "Approve spec",
      async () => {
        await button("Approve spec").click({ timeout: 8000 });
        await until(async () => (await feature()).spec_approved, { timeout: 15_000, what: "the approval" });
      },
      () => rpc("spec.approve", { repo: at(), id: state.feature }),
    );
    f = await feature();
    const items = truth.doneWhenItems(f.spec);
    const counted = f.done_when ? f.done_when.total : f.criteria.length;
    numbers.spec = { done_when_top_level: items.length, counted, questions: f.questions.length };
    check("done-when-items", "painful", counted === items.length, "Threadline counts other done-when items than the spec's top-level bullets", { expected: items.length, actual: counted });
  });

  await step("Build", async () => {
    if (await visible(button("Skip design"), 4000)) {
      await button("Skip design").click();
      await sleep(1200);
    }
    await onScreen(
      "Start building",
      async () => {
        await button("Start building").click({ timeout: 8000 });
        await until(async () => (await feature()).build_started, { timeout: 20_000, what: "the build to start" });
      },
      () => rpc("message.send", { repo: at(), id: state.feature, text: "Build it as the spec says.", agent: null, allow_commands: null, attachments: [] }),
    );
    await sleep(1500);
    const f = await idle();
    await sleep(1500);
    numbers.build = { files: f.files.length, ok: f.last_run?.ok ?? null };
    check("build-changed-files", "painful", f.files.length > 0, "The build finished without changing a file", { actual: f.status_line });
  });

  await step("Checks", async () => {
    await onScreen(
      "Run checks",
      async () => {
        const tab = page.getByRole("tab", { name: /Checks/ }).first();
        if (await visible(tab, 3000)) await tab.click();
        await page.getByRole("button", { name: /^(Run checks|Run again)$/ }).first().click({ timeout: 8000 });
      },
      () => rpc("checks.run", { repo: at(), id: state.feature, command: state.checks }),
    );
    const f = await until(async () => {
      const x = await feature();
      return x.checks && !x.checks.running && x.checks.ok !== null ? x : null;
    }, { timeout: deadline, every: 1000, what: "the checks" });
    numbers.checks = { ok: f.checks.ok, ms: f.checks.duration_ms, command: f.checks.command };
    check("checks-pass", "painful", f.checks.ok === true, "The repository's checks fail on what the agent built", { actual: f.checks.output.slice(-300) });
  });

  // Done-when and cost must read the same wherever they are shown.
  const seen = { met: {}, cost: {} };
  const read = async (where) => {
    const text = await body();
    const met = [...text.matchAll(/(\d+) of (\d+) (?:met|done-when)/g), ...text.matchAll(/Every done-when item met\s+(\d+) of (\d+)/g), ...text.matchAll(/Done when\s+(\d+) of (\d+)/g)].map((m) => `${m[1]}/${m[2]}`);
    if (met.length) seen.met[where] = [...new Set(met)];
    const cost = [...text.matchAll(/(\d+) runs?\s*·\s*\$([\d,]+\.\d\d)/g)].map((m) => `${m[1]} runs $${m[2]}`);
    const spend = /Claude Code\s+Version[^\n]*\s+Today\s+\$([\d,]+\.\d\d)\s+7 days\s+\$([\d,]+\.\d\d)\s+Runs\s+(\d+)/.exec(text);
    if (spend) seen.agents = { runs: Number(spend[3]), cost: Number(spend[2].replaceAll(",", "")) };
    const chat = [...text.matchAll(/Finished in [^\n$]*\$([\d,]+\.\d\d)/g)].map((m) => Number(m[1].replaceAll(",", "")));
    if (chat.length && where === "feature") seen.chat = { runs: chat.length, cost: money(chat.reduce((a, b) => a + b, 0)) };
    if (cost.length) seen.cost[where] = [...new Set(cost)];
  };

  await step("Numbers on the feature's screens", async () => {
    const f = await feature();
    await read("feature");
    const build = page.getByText("Build", { exact: true }).first();
    if (await visible(build, 1500)) {
      await build.click();
      await sleep(800);
      await read("build");
    }
    for (const name of [/Changes/, /Commit/, /Checks/, /Progress/]) {
      const tab = page.getByRole("tab", { name }).first();
      if (await visible(tab, 800)) {
        await tab.click();
        await sleep(600);
        await read(`feature · ${name.source}`);
      }
    }
    const ship = page.getByText(/^(Ready to ship|Ship)$/).first();
    if (await visible(ship, 1500)) {
      await ship.click();
      await sleep(1500);
      await read("ship");
      await page.screenshot({ path: join(shots, "10b-ship.png"), animations: "disabled" }).catch(() => undefined);
    }
    const runs = await rpc("runs.list", { repo: at(), feature: state.feature });
    const total = money(runs.reduce((n, r) => n + (r.cost_usd ?? 0), 0));
    const wanted = truth.doneWhenItems(f.spec);
    const rows = f.done_when ? f.done_when.items.map((r) => ({ text: r.text, status: r.status })) : (f.progress?.items ?? []).map((r, i) => ({ text: f.criteria[i] ?? "", said: r.criterion, status: r.status }));
    numbers.feature = { runs: runs.length, cost_usd: total, done: rows.filter((r) => r.status === "done").length, of: f.done_when ? f.done_when.total : f.criteria.length, evidence: rows.filter((r) => r.status).length };
    check("done-when-evidence", "painful", rows.length === wanted.length, "The done-when rows and the spec's items don't line up", { expected: wanted.length, actual: rows.length });
    const strayed = rows.filter((r, i) => r.text.trim() !== (wanted[i] ?? "").trim() || (r.said && r.said.trim() !== r.text.trim()));
    check("done-when-evidence-rows", "painful", strayed.length === 0, "Done-when evidence is attached to another item than the one it was written for", { actual: strayed.slice(0, 3).map((r) => r.said ?? r.text) });
    if (f.done_when) seen.met.api = [`${f.done_when.met}/${f.done_when.total}`];
    const pairs = new Set(Object.values(seen.met).flat());
    numbers.feature.met_on_screens = seen.met;
    check("done-when-equal", "painful", pairs.size <= 1, "Done-when totals differ between screens", { values: seen.met });
    for (const pair of pairs) check("done-when-total", "painful", Number(pair.split("/")[1]) === wanted.length, "A screen counts other done-when items than the spec has", { expected: wanted.length, actual: pair });
    await nav("Agents");
    await sleep(1500);
    await read("agents");
    numbers.feature.cost_on_screens = seen.cost;
    const costs = new Set(Object.values(seen.cost).flat().map((c) => c.split("$")[1].replaceAll(",", "")));
    check("cost-equal", "painful", costs.size <= 1, "The feature's cost differs between screens", { values: seen.cost });
    for (const c of costs) check("cost-total", "painful", Math.abs(Number(c) - total) < 0.011, "A screen shows another cost than the sum of the feature's runs", { expected: total, actual: Number(c) });
    if (seen.chat) check("cost-chat", "painful", Math.abs(seen.chat.cost - total) < 0.011, "The costs under the chat's runs don't add up to the feature's total", { expected: total, actual: seen.chat.cost });
    const counts = new Set([...Object.values(seen.cost).flat().map((c) => c.split(" ")[0]), String(runs.length)]);
    check("runs-equal", "minor", counts.size <= 1, "The feature's number of runs differs between screens", { values: { ...seen.cost, api: runs.length } });
  });

  await step("Every agent run is listed", async () => {
    const all = await rpc("runs.list", { repo: at() });
    const claude = all.filter((r) => /claude/i.test(r.agent));
    if (seen.agents) equal("agents-spend-equal", "painful", "Agents shows other runs or spend for Claude Code than the runs it lists", { screen: [seen.agents.runs, seen.agents.cost], runs: [claude.length, money(claude.reduce((n, r) => n + (r.cost_usd ?? 0), 0))] });
    const started = existsSync(calls) ? readFileSync(calls, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((c) => c.agent !== "gh" && !c.interactive && (c.mode || c.args)) : [];
    numbers.agents = { started: started.length, listed: all.length, cost_usd: money(all.reduce((n, r) => n + (r.cost_usd ?? 0), 0)) };
    check("agent-runs-listed", "painful", all.length >= started.length, `The agent was started ${started.length} times but only ${all.length} runs are listed in Agents`, { expected: started.length, actual: all.length, unlisted: started.slice(all.length).map((c) => String(c.prompt ?? c.args ?? "").slice(0, 80)) });
    const text = await body();
    if (started.length && /No agents? (working|runs)/i.test(text) && !/\$\d/.test(text)) check("agents-screen-empty", "painful", false, "Agents shows nothing though the agent ran", {});
  });

  await step("Commit", async () => {
    await page.evaluate(([r, id]) => localStorage.setItem(`threadline.view.${r}`, JSON.stringify({ name: "feature", id })), [at(), state.feature]);
    await page.reload();
    await sleep(2000);
    const message = "Add the real-use change\n\nCommitted by the real-use harness on a copy of the repository.";
    await onScreen(
      "Commit",
      async () => {
        const commitTab = page.getByRole("tab", { name: /^Commit/ }).first();
        if (!(await visible(commitTab, 1500))) await page.getByText("Build", { exact: true }).first().click({ timeout: 8000 });
        await commitTab.click({ timeout: 8000 });
        const box = page.locator("textarea").last();
        await box.fill(message);
        const stage = button("Stage all");
        if (await visible(stage, 1500)) await stage.click();
        await page.getByRole("button", { name: /^Commit( \d+ files?)?$/ }).first().click({ timeout: 8000 });
        await until(async () => (await rpc("commit.status", { repo: at(), id: state.feature })).head, { timeout: 20_000, what: "the commit" });
      },
      async () => {
        const status = await rpc("commit.status", { repo: at(), id: state.feature });
        await rpc("commit.stage", { repo: at(), id: state.feature, paths: status.files.map((f) => f.path) });
        await rpc("commit.create", { repo: at(), id: state.feature, message, amend: false });
      },
    );
    const status = await rpc("commit.status", { repo: at(), id: state.feature });
    numbers.commit = { branch: status.branch, head: status.head?.sha ?? status.head?.id ?? null, left: status.files.length };
    check("commit-made", "painful", !!status.head, "Nothing was committed on the feature's branch", {});
    check("main-untouched", "painful", git(repo, "rev-parse", startBranch) === startHead, `${startBranch} moved though nothing was shipped`, { expected: startHead, actual: git(repo, "rev-parse", startBranch) });
    const pushed = git(repo, "for-each-ref", "--format=%(refname)", "refs/remotes").split("\n").filter((r) => r.includes("thread/"));
    check("nothing-pushed", "blocker", pushed.length === 0, "A feature branch reached a remote", { actual: pushed });
  });

  // ---- 9. quit and reopen: what was set is still there --------------------------------------------------------------
  await step("Quit and reopen", async () => {
    await stopDaemon(daemon);
    daemon = await startDaemon({ dataDir, env, log: join(out, "daemon.log") });
    bridge.client = daemon.client;
    await page.reload();
    await button("Features").waitFor({ timeout: 30_000 });
    const setup = await rpc("repo.setup", { repo: at() });
    check("reopen-setup", "painful", setup.configured && setup.config.checks === state.checks, "Setup was different after quitting and reopening", { expected: state.checks, actual: setup.config.checks ?? null });
    check("reopen-record", "painful", (await rpc("record.get", { repo: at() })).mode === "private", "The record was no longer kept on this Mac after reopening", {});
    check("reopen-feature", "painful", (await rpc("features.list", { repo: at() })).some((f) => f.id === state.feature), "The feature was gone after reopening", {});
    check("reopen-capture", "minor", (await rpc("capture.get", { repo: at() })).settings.on, "Collecting outside work was off again after reopening", {});
    const view = await rpc("domains.get", { repo: at() });
    equal("reopen-map", "painful", "The Map's endpoint count changed after reopening", { before: numbers.map?.endpoints, after: view.endpoints });
  });

  check("page-errors", "minor", pageErrors.length === 0, `${pageErrors.length} errors were thrown in the UI`, { actual: pageErrors.slice(0, 5) });
  check("console-errors", "minor", consoleErrors.size === 0, `The UI logged ${consoleErrors.size} different errors to its console`, { actual: [...consoleErrors].slice(0, 5) });
  if (real) {
    const settings = join(homedir(), ".claude", "settings.json");
    numbers.owner_settings_untouched = !existsSync(settings) || statSync(settings).mtimeMs < started;
    check("owner-settings", "blocker", numbers.owner_settings_untouched, "The owner's real Claude Code settings were written during the run", {});
  }
} catch (e) {
  failed = e;
  console.error(e);
} finally {
  await browser.close().catch(() => undefined);
  await ui.server.close().catch(() => undefined);
  await stopDaemon(daemon).catch(() => undefined);
}

const rank = { blocker: 0, painful: 1, minor: 2, cosmetic: 3 };
findings.sort((a, b) => rank[a.severity] - rank[b.severity]);
const serious = findings.filter((f) => rank[f.severity] <= 1);
const result = {
  repo: basename(source),
  agent,
  threadline: (() => {
    try {
      return git(resolve(E2E, "..", "..", ".."), "rev-parse", "--short", "HEAD");
    } catch {
      return null;
    }
  })(),
  ms: steps.reduce((n, s) => n + s.ms, 0),
  ok: !failed && (flag("--strict") ? findings.length === 0 : serious.length === 0),
  steps,
  numbers,
  findings,
  error: failed ? String(failed.message ?? failed) : null,
};
writeFileSync(join(out, "result.json"), JSON.stringify(result, null, 2));
console.log(`\n${steps.filter((s) => s.ok).length}/${steps.length} steps · ${findings.length} findings (${serious.length} serious) · ${join(out, "result.json")}`);
for (const f of findings) console.log(`  [${f.severity}] ${f.id}: ${f.title}`);
if (!flag("--keep")) rmSync(work, { recursive: true, force: true });
else console.log(`kept ${work}`);
process.exit(result.ok ? 0 : 1);
