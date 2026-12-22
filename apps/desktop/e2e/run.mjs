#!/usr/bin/env node
// Threadline's own journeys, run against a real daemon with the UI in headless Chromium.
//   node apps/desktop/e2e/run.mjs <screen id>… | all  [--journey "<name>"] [--shard 1/3] [--mac-only] [--list] [--check] [--keep]
//   E2E_BROWSER=webkit runs them in WebKit, the engine of the macOS app's window, instead of Chromium.
//   E2E_VIEWPORT=1280x800 sets the window size (1440x900 by default).
//   Journeys a screen file lists in `export const macOnly` run only on macOS; --mac-only runs just those.
// Threadline's Map runs it with THREADLINE_RUN_DIR / THREADLINE_SCREEN / THREADLINE_JOURNEYS set (docs/guide.md → Map).
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { startDaemon, stopDaemon, daemonBinary } from "./lib/daemon.mjs";
import { Evidence } from "./lib/evidence.mjs";
import { Journey } from "./lib/journey.mjs";
import { E2E, FAKES, JOURNEYS, MAP } from "./lib/paths.mjs";
import { startUi } from "./lib/server.mjs";
import { screencast } from "./lib/stream.mjs";

const argv = process.argv.slice(2);
const flag = (name) => argv.includes(name);
const option = (name) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const positional = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && ["--journey", "--shard", "--port"].includes(argv[i - 1])));

const map = JSON.parse(readFileSync(process.env.E2E_MAP ?? MAP, "utf8"));
const screens = map.areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name })));

async function freePort(from) {
  const { createServer } = await import("node:net");
  for (let p = from; p < from + 100; p++) {
    const free = await new Promise((resolve) => {
      const s = createServer().once("error", () => resolve(false)).listen(p, "127.0.0.1", () => s.close(() => resolve(true)));
    });
    if (free) return p;
  }
  throw new Error(`no free port from ${from}`);
}

/** A journey file may also `export const env = { … }` or `(ctx) => ({ … })` with `{ work, home, dataDir, fakeDir, journey }`: extra daemon environment. */
const journeyEnv = new Map();

const macOnly = new Map();
async function journeysOf(id) {
  const file = join(JOURNEYS, `${id}.mjs`);
  try {
    const mod = await import(pathToFileURL(file).href);
    journeyEnv.set(id, mod.env);
    macOnly.set(id, new Set(mod.macOnly ?? []));
    return mod.default;
  } catch (e) {
    if (e.code === "ERR_MODULE_NOT_FOUND") return null;
    throw e;
  }
}

/** Every map journey has code and every journey file belongs to a map screen. */
async function check() {
  const problems = [];
  for (const s of screens) {
    const code = await journeysOf(s.id);
    if (!code) {
      problems.push(`${s.id}: no journeys/${s.id}.mjs`);
      continue;
    }
    for (const j of s.journeys) {
      if (!code[j.name]) problems.push(`${s.id}: "${j.name}" is on the map but not in journeys/${s.id}.mjs`);
      if (!j.command?.includes(`run.mjs ${s.id}`)) problems.push(`${s.id}: "${j.name}" has no harness command`);
      if (!j.steps?.length || !j.pass_when) problems.push(`${s.id}: "${j.name}" needs steps and pass_when`);
      if (j.name.includes(",")) problems.push(`${s.id}: "${j.name}" has a comma; THREADLINE_JOURNEYS is comma-separated`);
    }
    for (const name of Object.keys(code)) if (!s.journeys.some((j) => j.name === name)) problems.push(`${s.id}: "${name}" is in code but not on the map`);
  }
  const ids = new Set(screens.map((s) => s.id));
  for (const f of readdirSync(JOURNEYS)) if (f.endsWith(".mjs") && !ids.has(f.slice(0, -4))) problems.push(`journeys/${f} has no screen on the map`);
  for (const p of problems) console.error(p);
  console.log(problems.length ? `${problems.length} problems` : `map and journeys agree: ${screens.length} screens, ${screens.reduce((n, s) => n + s.journeys.length, 0)} journeys`);
  return problems.length === 0;
}

if (flag("--check")) process.exit((await check()) ? 0 : 1);
if (flag("--list")) {
  for (const s of screens) console.log(`${s.id.padEnd(16)} ${s.area} · ${s.name} (${s.journeys.length})`);
  process.exit(0);
}

let picked = process.env.THREADLINE_SCREEN ? [process.env.THREADLINE_SCREEN] : positional;
if (!picked.length) {
  console.error("Name a screen (see --list) or all.");
  process.exit(2);
}
if (picked.includes("all")) picked = screens.map((s) => s.id);
const shard = option("--shard");
if (shard) {
  const [i, n] = shard.split("/").map(Number);
  picked = picked.filter((_, k) => k % n === i - 1);
}
const only = option("--journey") ? [option("--journey")] : process.env.THREADLINE_JOURNEYS ? process.env.THREADLINE_JOURNEYS.split(",").filter(Boolean) : null;
const unknown = picked.filter((id) => !screens.some((s) => s.id === id));
if (unknown.length) {
  console.error(`Not on the map: ${unknown.join(", ")}`);
  process.exit(2);
}

const runDir = process.env.THREADLINE_RUN_DIR ?? join(process.env.E2E_OUT ?? join(tmpdir(), "threadline-e2e"), shard ? `${Date.now()}-shard-${shard.replace("/", "-of-")}` : String(Date.now()));
const work = mkdtempSync(join(tmpdir(), "tl-e2e-"));
/** Every journey gets a home folder of its own: agent settings, hooks and sessions one journey leaves there must not reach the next. */
function homeFor(slug) {
  const home = join(work, "home", slug);
  mkdirSync(home, { recursive: true });
  writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Threadline E2E\n\temail = e2e@threadline.invalid\n[init]\n\tdefaultBranch = main\n");
  return home;
}
const baseEnv = {
  ...process.env,
  PATH: `${FAKES}:${process.env.PATH}`,
  THREADLINE_PATH_READY: "1",
  THREADLINE_KEYCHAIN: "dev.threadline.e2e",
  THREADLINE_NO_MAC_NOTIFY: "1",
  GH_TOKEN: "",
  GITHUB_TOKEN: "",
  GIT_TERMINAL_PROMPT: "0",
  // No journey reaches a real simulator, emulator or device: the Device pane's tools come only from the folders a journey names.
  THREADLINE_DEVICE_TOOL_DIRS: join(work, "no-device-tools"),
};
for (const k of ["THREADLINE_RUN_DIR", "THREADLINE_SCREEN", "THREADLINE_JOURNEYS", "THREADLINE_DATA_DIR", "THREADLINE_SOCKET", "THREADLINE_FEATURE", "THREADLINE_REPO"]) delete baseEnv[k];
Object.assign(process.env, { GIT_AUTHOR_NAME: "Threadline E2E", GIT_AUTHOR_EMAIL: "e2e@threadline.invalid", GIT_COMMITTER_NAME: "Threadline E2E", GIT_COMMITTER_EMAIL: "e2e@threadline.invalid" });

daemonBinary();
const { chromium, webkit } = await import("playwright");
const engine = process.env.E2E_BROWSER === "webkit" ? webkit : chromium;
const port = option("--port") ?? process.env.E2E_PORT ? Number(option("--port") ?? process.env.E2E_PORT) : await freePort(1460);
const [vw, vh] = (process.env.E2E_VIEWPORT ?? "1440x900").split("x").map(Number);
const viewport = { width: vw || 1440, height: vh || 900 };
const bridge = { client: null };
const proxy = {
  send: (m, p) => bridge.client.send(m, p),
  onEvent: (fn) => bridge.client.onEvent(fn),
};
let ui;
let browser;
const results = [];
const multi = picked.length > 1 && !process.env.THREADLINE_RUN_DIR;
const watched = !!process.env.THREADLINE_RUN_DIR;
try {
  ui = await startUi({ client: proxy, port, dataDir: work });
  browser = await engine.launch({ headless: true, args: engine === chromium ? ["--hide-scrollbars"] : [] });
  for (const id of picked) {
    const screen = screens.find((s) => s.id === id);
    const code = await journeysOf(id);
    const mac = macOnly.get(id) ?? new Set();
    const names = screen.journeys
      .map((j) => j.name)
      .filter((n) => !only || only.includes(n))
      .filter((n) => (flag("--mac-only") ? mac.has(n) : process.platform === "darwin" || !mac.has(n)));
    if (!names.length) continue;
    const evidence = new Evidence(multi ? join(runDir, id) : runDir, `Threadline · ${screen.name}`);
    evidence.plan(names);
    console.log(`${screen.area} · ${screen.name}`);
    for (const name of names) {
      const slug = `${id}-${names.indexOf(name)}`;
      const dataDir = join(work, "data", slug);
      const fakeDir = join(work, "fake", slug);
      mkdirSync(fakeDir, { recursive: true });
      const home = homeFor(slug);
      const extra = journeyEnv.get(id);
      const more = typeof extra === "function" ? extra({ work, home, dataDir, fakeDir, journey: name }) : (extra ?? {});
      const env = { ...baseEnv, HOME: home, CLAUDE_CONFIG_DIR: join(home, ".claude"), CODEX_HOME: join(home, ".codex"), THREADLINE_DATA_DIR: dataDir, TL_FAKE_DIR: fakeDir, ...more };
      process.env.TL_FAKE_DIR = fakeDir;
      let daemon = await startDaemon({ dataDir, env, log: join(work, `${slug}-daemon.log`) });
      bridge.client = daemon.client;
      const fn = code?.[name];
      const context = await browser.newContext({ viewport, colorScheme: "light", locale: "en-US", permissions: engine === chromium ? ["clipboard-read", "clipboard-write"] : [] });
      await context.addInitScript({ path: join(E2E, "lib", "shim.js") });
      const page = await context.newPage();
      page.setDefaultTimeout(10_000);
      const t = new Journey({ name, page, context, client: daemon.client, work, fakeDir, evidence, ui, home });
      t.restartDaemon = async () => {
        await stopDaemon(daemon);
        daemon = await startDaemon({ dataDir, env, log: join(work, `${slug}-daemon.log`) });
        bridge.client = daemon.client;
        t.client = daemon.client;
      };
      const started = Date.now();
      let ok = true;
      let live;
      let cast;
      let error = "";
      try {
        if (!fn) throw new Error(`no code for "${name}" in journeys/${id}.mjs`);
        await page.goto(ui.url, { timeout: 60_000 });
        if (watched) {
          cast = await screencast(context, page).catch(() => undefined);
          if (cast) evidence.setStream({ kind: "mjpeg", url: cast.url });
          live = setInterval(() => {
            void page.screenshot({ path: join(evidence.dir, "live.jpg"), type: "jpeg", quality: 60 }).then(() => evidence.live || evidence.setLive("live.jpg"), () => undefined);
          }, 1000);
        }
        await fn(t);
      } catch (e) {
        ok = false;
        error = e.step ? `failed at "${e.step}"` : String(e?.message ?? e).split("\n")[0];
        if (!e.step) {
          const shot = evidence.file(`${name}-error`);
          await page.screenshot({ path: join(evidence.dir, shot) }).catch(() => undefined);
          evidence.add({ journey: name, name: "Unexpected error", status: "fail", detail: String(e?.message ?? e).slice(0, 600), screenshot: shot });
          console.log(`  FAIL ${error}`);
        }
      }
      if (t.problems.length) console.log(`  page errors: ${t.problems.slice(0, 3).join(" | ")}`);
      if (!ok) {
        // What the service itself said, next to the screenshots: a failure seen only on a runner can't be asked again.
        try {
          copyFileSync(join(work, `${slug}-daemon.log`), join(evidence.dir, `${slug}-daemon.log`));
        } catch {
          // No log to keep.
        }
      }
      results.push({ screen: id, journey: name, ok, ms: Date.now() - started, error });
      clearInterval(live);
      await cast?.close();
      if (cast) evidence.setStream(undefined);
      await page.unrouteAll({ behavior: "ignoreErrors" }).catch(() => undefined);
      await context.close();
      await stopDaemon(daemon);
    }
    evidence.finish();
  }
} finally {
  await browser?.close().catch(() => undefined);
  await ui?.server.close().catch(() => undefined);
  if (!flag("--keep")) rmSync(work, { recursive: true, force: true });
  else console.log(`kept ${work}`);
}

const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length}/${results.length} journeys passed · evidence in ${runDir}`);
for (const f of failed) console.log(`  ✗ ${f.screen} · ${f.journey}: ${f.error}`);
writeFileSync(join(runDir, "results.json"), JSON.stringify(results, null, 2));
process.exit(failed.length ? 1 : 0);
