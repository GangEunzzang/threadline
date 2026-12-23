#!/usr/bin/env node
// Counts of known footguns that may only go down. CI fails when one rises.
//   node scripts/ratchets.mjs            compare with scripts/ratchets.json
//   node scripts/ratchets.mjs --update   lower the baseline to today's counts (never raises one)
//   node scripts/ratchets.mjs --list     print every hit, to pick one to fix
//   node scripts/ratchets.mjs --self-test
// A line that carries `why:` in a comment on it or on the line above is explained and not counted by the journey rules.
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const BASELINE = join(ROOT, "scripts", "ratchets.json");
const SKIP_DIRS = new Set(["node_modules", "dist", "target", "generated", "gen", ".git", "fixtures", "transcripts"]);

function walk(dir, exts, out = []) {
  let names;
  try {
    names = readdirSync(dir);
  } catch {
    return out;
  }
  for (const name of names) {
    if (SKIP_DIRS.has(name)) continue;
    const path = join(dir, name);
    if (statSync(path).isDirectory()) walk(path, exts, out);
    else if (exts.some((e) => name.endsWith(e))) out.push(path);
  }
  return out;
}

const files = (dirs, exts, keep = () => true) => dirs.flatMap((d) => walk(join(ROOT, d), exts)).filter((f) => keep(relative(ROOT, f)));
const isTest = (f) => /\.test\.[tj]sx?$/.test(f);

const APP_CODE = () => files(["apps/desktop/src", "apps/mobile/src", "packages/ui/src", "packages/api-client/src"], [".ts", ".tsx"], (f) => !isTest(f));
const APP_TESTS = () => files(["apps/desktop/src", "apps/mobile/src", "packages"], [".ts", ".tsx"], isTest);
const JOURNEYS = () => files(["apps/desktop/e2e/journeys", "apps/desktop/e2e/realuse"], [".mjs"]);
const REQUEST_PATHS = () => files(["crates/tl-daemon/src", "crates/tl-app/src"], [".rs"], (f) => !/(^|\/)tests?(\/|\.rs$)/.test(f));
const RUST = () => files(["crates", "apps/desktop/src-tauri/src"], [".rs"]);
const RUST_SOURCES = () => files(["crates"], [".rs"], (f) => !/(^|\/)tests?(\/|\.rs$)/.test(f) && !f.startsWith("crates/tl-testkit/"));
/** A slice whose bound is a length capped by `min`, or an offset plus a window, and that nothing on the line makes character-safe. */
function byteCapped(line) {
  if (/^\s*\/\//.test(line) || /char_boundary|as_bytes\(\)|\bclip\(/.test(line)) return false;
  return /\[[^\]\[]*\.\.[^\]\[]*(len\(\)\.min\(|\.min\([a-z_.]*len\(\)\))[^\]]*\]|\[[^\]\[]*(len\(\)\.min\(|\.min\([a-z_.]*len\(\)\))[^\]\[]*\.\.[^\]]*\]|\[[^\]\[]*\.\.[a-z_.*()]+ ?\+ ?\d{2,}\]/.test(line);
}
const RUST_TESTS = () => files(["crates"], [".rs"], (f) => /\/tests\//.test(f) || f.startsWith("crates/tl-testkit/"));
const SCREENS = () => files(["apps/desktop/src"], [".tsx"], (f) => !isTest(f));
const STYLES = () => files(["apps/desktop/src", "packages/ui/src"], [".css"]);
const ALL_CODE = () => [...files(["crates", "apps", "packages", "scripts"], [".rs", ".ts", ".tsx", ".mjs", ".js", ".css"], (f) => f !== "scripts/ratchets.mjs")];

/** Rust source up to its unit tests: request paths are what runs in the service, not `#[cfg(test)] mod tests`. */
const beforeTests = (text) => {
  const at = text.search(/^#\[cfg\(test\)\]\s*\n\s*mod /m);
  return at < 0 ? text : text.slice(0, at);
};

const explained = (lines, i) => /why:/.test(lines[i]) || (i > 0 && /^\s*\/\/.*why:/.test(lines[i - 1]));

/** Each rule returns its hits as `file:line`. */
function byLine(paths, test, { prepare = (t) => t, unlessExplained = false } = {}) {
  const hits = [];
  for (const path of paths) {
    const lines = prepare(readFileSync(path, "utf8")).split("\n");
    lines.forEach((line, i) => {
      if (!test(line, lines, i)) return;
      if (unlessExplained && explained(lines, i)) return;
      hits.push(`${relative(ROOT, path)}:${i + 1}`);
    });
  }
  return hits;
}

const raisedTimeout = (line) => {
  if (/setTimeout\(/.test(line)) return false;
  for (const m of line.matchAll(/timeout: ?([0-9_]+)/g)) if (Number(m[1].replaceAll("_", "")) > 30_000) return true;
  return false;
};

const fixedParticle = (l) => /[가-힣]/.test(l) && /\{[\w.:?#]*\}[”`)\]]?(으로|은|는|이|가|을|를|과|와|로)(?=[ ,.:"]|\\n)/.test(l);

const PRIMARY = /kind=(?:"primary"|\{[^}\n]*"primary")/g;

/** Every primary button in a file after its first: a screen has one next step (docs/DESIGN.md → Shared UI). */
function extraPrimaries(paths) {
  const hits = [];
  for (const path of paths) {
    let seen = 0;
    readFileSync(path, "utf8").split("\n").forEach((line, i) => {
      for (const _ of line.matchAll(PRIMARY)) if (++seen > 1) hits.push(`${relative(ROOT, path)}:${i + 1}`);
    });
  }
  return hits;
}

/** CSS rules that cut one line of text with no ellipsis: `white-space: nowrap` and `overflow: hidden` without `text-overflow` or the truncate mixin. */
function clippedRules(css) {
  const hits = [];
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const body = m[2];
    if (!/white-space:\s*nowrap/.test(body) || !/overflow(-x)?:\s*hidden/.test(body)) continue;
    if (/text-overflow:|composes:\s*truncate|clip-path:|width:\s*1px/.test(body)) continue;
    hits.push(css.slice(0, m.index + m[1].length).split("\n").length);
  }
  return hits;
}

export const RULES = {
  "inline-style": {
    what: "inline `style={{` in app code (docs/DESIGN.md: tokens and CSS modules only)",
    hits: () => byLine(APP_CODE(), (l) => l.includes("style={{")),
  },
  "journey-fixed-sleep": {
    what: "journeys that wait a fixed time instead of for a condition (use t.until or a locator wait, or say why: on the line)",
    hits: () => byLine(JOURNEYS(), (l) => /waitForTimeout\(|new Promise\(\(?\w+\)? => setTimeout\(\w+, ?[0-9_]+\)\)|\bsleep\(/.test(l) && !/^\s*"/.test(l), { unlessExplained: true }),
  },
  "journey-raised-timeout": {
    what: "journey waits longer than 30 s with no why: comment",
    hits: () => byLine(JOURNEYS(), raisedTimeout, { unlessExplained: true }),
  },
  "journey-hand-rolled-poll": {
    what: "journeys that poll against the wall clock themselves (use t.until, which names what it waited for)",
    hits: () => byLine(JOURNEYS(), (l) => /(while|for) \([^)]*Date\.now\(\) ?</.test(l), { unlessExplained: true }),
  },
  "journey-unbounded-loop": {
    what: "journeys with a loop that has no end condition",
    hits: () => byLine(JOURNEYS(), (l) => /for \(;;\)|while \(true\)/.test(l)),
  },
  "journey-skip-without-reason": {
    what: "journeys skipped (macOnly, .skip, .only) with no why: comment",
    hits: () => byLine(JOURNEYS(), (l) => /^export const macOnly\b|\b(test|it|describe)\.(skip|only)\(/.test(l), { unlessExplained: true }),
  },
  "unit-test-skip": {
    what: "skipped or focused unit tests (.skip, .only, .todo)",
    hits: () => byLine(APP_TESTS(), (l) => /\b(test|it|describe)\.(skip|only|todo)\(/.test(l)),
  },
  "rust-ignored-test": {
    what: "#[ignore] on a Rust test",
    hits: () => byLine(RUST(), (l) => /^\s*#\[ignore/.test(l)),
  },
  "rust-test-sleep": {
    what: "Rust integration tests that sleep a fixed time (wait for the state instead)",
    hits: () => byLine(RUST_TESTS(), (l) => /thread::sleep\(/.test(l), { unlessExplained: true }),
  },
  "request-path-unwrap": {
    what: "unwrap()/expect() in the service's request paths (crates/tl-daemon, crates/tl-app, outside tests)",
    hits: () => byLine(REQUEST_PATHS(), (l) => /\.unwrap\(\)|\.expect\(/.test(l) && !/^\s*\/\//.test(l), { prepare: beforeTests }),
  },
  "byte-capped-slice": {
    what: "a Rust slice cut at a computed length (`&s[..s.len().min(n)]`, `&s[at..at + 200]`): on a string that panics inside a Korean letter or an emoji; use floor_char_boundary, a clip helper or chars(), or slice bytes",
    hits: () => byLine(RUST_SOURCES(), (l) => byteCapped(l), { prepare: beforeTests, unlessExplained: true }),
  },
  "lint-suppression": {
    what: "@ts-ignore, @ts-expect-error, eslint-disable and #[allow(clippy::…)] outside tests",
    hits: () => [...byLine(APP_CODE(), (l) => /@ts-ignore|@ts-expect-error|eslint-disable/.test(l)), ...byLine(RUST(), (l) => /#!?\[allow\(clippy::/.test(l), { prepare: beforeTests })],
  },
  "todo-without-issue": {
    what: "TODO/FIXME/HACK/XXX with no issue number (write TODO(#123))",
    hits: () => byLine(ALL_CODE(), (l) => /(\/\/|\/\*|#|\*)\s*(TODO|FIXME|HACK|XXX)\b(?!\(#\d+\))/.test(l)),
  },
  "extra-primary-button": {
    what: "primary buttons in one screen file beyond its first (one primary per screen; row and card actions are secondary or ghost)",
    hits: () => extraPrimaries(SCREENS()),
  },
  "clipped-without-ellipsis": {
    what: "CSS that cuts a line with overflow: hidden and no ellipsis (use Truncate, or `composes: truncate from` shared/ui/ui.module.css)",
    hits: () => STYLES().flatMap((path) => clippedRules(readFileSync(path, "utf8")).map((line) => `${relative(ROOT, path)}:${line}`)),
  },
  "fixed-korean-particle": {
    what: "Korean text with a fixed particle after a placeholder (write the marker: {name}이(가), 을(를), 은(는), 와(과), (으)로; format() and t! pick the form)",
    hits: () => byLine([...APP_CODE(), ...RUST_SOURCES()], fixedParticle, { prepare: beforeTests }),
  },
  "date-format-bypass": {
    what: "dates formatted outside shared/time.ts (use timeAgo, ago, absoluteDate, monthLabel or clock)",
    hits: () => byLine(APP_CODE().filter((f) => !f.endsWith("apps/desktop/src/shared/time.ts")), (l) => /toLocaleDateString\(|toLocaleTimeString\(|Intl\.(DateTimeFormat|RelativeTimeFormat)/.test(l)),
  },
  "layout-baseline": {
    what: "layout violations the crawler tolerates (apps/desktop/e2e/layout-baseline.json): fix one and remove its line; never add one",
    hits: () => {
      try {
        const all = JSON.parse(readFileSync(join(ROOT, "apps", "desktop", "e2e", "layout-baseline.json"), "utf8"));
        return Object.entries(all).flatMap(([fixture, entry]) => (Array.isArray(entry) ? entry : Object.values(entry).flat()).map((k) => `${fixture}: ${k}`));
      } catch {
        return [];
      }
    },
  },
  "duplicate-figure": {
    what: "one figure on screen computed in more than one place (marked `ratchet:duplicate-figure` where found)",
    hits: () => byLine(ALL_CODE(), (l) => l.includes("ratchet:duplicate-figure")),
  },
};

function selfTest() {
  const lines = (s) => s.split("\n");
  const check = (name, ok) => {
    if (!ok) {
      console.error(`self-test failed: ${name}`);
      process.exit(1);
    }
  };
  check("raised timeout", raisedTimeout("await x.waitFor({ timeout: 60_000 });") && !raisedTimeout("await x.waitFor({ timeout: 30_000 });") && !raisedTimeout("setTimeout(() => reject(), 60_000), { timeout: 60_000 }"));
  check("why on the line", explained(lines("a\nawait t.page.waitForTimeout(400); // why: the debounce is 300 ms"), 1));
  check("why above", explained(lines("// why: the first build compiles\nawait x({ timeout: 120_000 });"), 1));
  check("no why", !explained(lines("// waits\nawait x({ timeout: 120_000 });"), 1));
  check("before tests", beforeTests("fn a() { x.unwrap() }\n#[cfg(test)]\nmod tests { fn b() { y.unwrap() } }").includes("x.unwrap") && !beforeTests("fn a() {}\n#[cfg(test)]\nmod tests { y.unwrap() }").includes("y.unwrap"));
  check("clipped rule", clippedRules(".a { overflow: hidden; white-space: nowrap; }\n.b { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }\n.c { overflow: hidden; }").join() === "1");
  check("primary pattern", "<Button kind=\"primary\"> <Button kind={a ? \"primary\" : \"ghost\"}> <Button kind=\"ghost\">".match(PRIMARY).length === 2);
  check("fixed particle", fixedParticle('ko: "{path}는 폴더가 아니에요."') && fixedParticle('"“{q}”와 맞는 문서가 없어요."') && !fixedParticle('ko: "{path}은(는) 폴더가 아니에요."') && !fixedParticle('ko: "파일 {n}개가 바뀌었어요"') && !fixedParticle('en: "{path} is not a folder."'));
  console.log("ratchets self-test passed");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) {
    selfTest();
    process.exit(0);
  }
  const found = Object.fromEntries(Object.entries(RULES).map(([name, rule]) => [name, rule.hits()]));
  if (args.includes("--list")) {
    const only = args.find((a) => !a.startsWith("--"));
    for (const [name, hits] of Object.entries(found)) {
      if (only && only !== name) continue;
      console.log(`${name} (${hits.length}): ${RULES[name].what}`);
      for (const h of hits) console.log(`  ${h}`);
    }
    process.exit(0);
  }
  let baseline = {};
  try {
    baseline = JSON.parse(readFileSync(BASELINE, "utf8"));
  } catch {
    if (!args.includes("--update")) {
      console.error("scripts/ratchets.json is missing; run node scripts/ratchets.mjs --update");
      process.exit(1);
    }
  }
  if (args.includes("--update")) {
    const next = {};
    for (const [name, hits] of Object.entries(found)) next[name] = name in baseline ? Math.min(baseline[name], hits.length) : hits.length;
    writeFileSync(BASELINE, `${JSON.stringify(next, null, 2)}\n`);
    for (const name of Object.keys(next)) if (baseline[name] !== next[name]) console.log(`${name}: ${baseline[name] ?? "new"} → ${next[name]}`);
    const over = Object.entries(found).filter(([name, hits]) => hits.length > next[name]);
    for (const [name, hits] of over) console.error(`${name} is ${hits.length}, over its baseline of ${next[name]}; --update never raises a baseline`);
    process.exit(over.length ? 1 : 0);
  }
  let failed = false;
  let slack = false;
  for (const [name, hits] of Object.entries(found)) {
    const allowed = baseline[name];
    if (allowed === undefined) {
      console.error(`${name}: no baseline; run node scripts/ratchets.mjs --update`);
      failed = true;
    } else if (hits.length > allowed) {
      console.error(`✗ ${name}: ${hits.length}, baseline ${allowed}. ${RULES[name].what}`);
      console.error(`  node scripts/ratchets.mjs --list ${name}   shows every place`);
      failed = true;
    } else if (hits.length < allowed) {
      console.log(`↓ ${name}: ${hits.length}, baseline ${allowed}. Lock it in: node scripts/ratchets.mjs --update`);
      slack = true;
    } else console.log(`  ${name}: ${hits.length}`);
  }
  if (failed) console.error("\nA ratchet went up. Fix the new case, or explain a journey wait with a `why:` comment on its line.");
  else if (slack) console.log("\nSome counts fell. Commit the lower baseline so they can't creep back.");
  process.exit(failed ? 1 : 0);
}
