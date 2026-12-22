#!/usr/bin/env node
// The release gate: a short list of golden journeys run against a built app, before anyone can download it.
//   node scripts/release-gate.mjs --app <Threadline.app> [--version 0.2.0] [--arch aarch64|x86_64]
//       [--require-signed] [--require-notarized] [--layout-only] [--skip-ui]
//   node scripts/release-gate.mjs --daemon <threadline-daemon> --cli <threadline> [--version …] [--skip-ui]
//       The same journeys for a daemon and command pair that isn't in a bundle (a debug build on a pull request).
//   node scripts/release-gate.mjs --check
//       Only checks that every journey in threadline/golden-journeys.json is on the map.
// Nothing here opens a window: the bundle's background service and command are run on a private HOME and data folder,
// and the UI journeys drive this checkout's UI in headless Chromium against the bundle's service.
import { execFile, execFileSync, spawnSync } from "node:child_process";
import { accessSync, constants, existsSync, readFileSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { args, assert, Checks, E2E, idle, logTrouble, ROOT, sandbox, until } from "./release/lib.mjs";

const run = promisify(execFile);
const opt = args();
const GOLDEN = join(ROOT, "threadline", "golden-journeys.json");

function golden() {
  const list = JSON.parse(readFileSync(GOLDEN, "utf8")).journeys;
  const map = JSON.parse(readFileSync(join(ROOT, "threadline", "map.json"), "utf8"));
  const known = new Map(map.areas.flatMap((a) => a.screens.map((s) => [s.id, new Set(s.journeys.map((j) => j.name))])));
  const problems = [];
  const names = new Set();
  for (const g of list) {
    if (!known.get(g.screen)?.has(g.journey)) problems.push(`${g.screen} · "${g.journey}" is not on threadline/map.json`);
    if (!g.why) problems.push(`${g.screen} · "${g.journey}" has no reason to be on the list`);
    if (names.has(g.journey)) problems.push(`"${g.journey}" is listed twice`);
    names.add(g.journey);
  }
  if (list.length < 5 || list.length > 12) problems.push(`the list has ${list.length} journeys; it stays between 5 and 12 so the gate is short`);
  return { list, problems };
}

if (opt.check) {
  const { list, problems } = golden();
  for (const p of problems) console.error(p);
  console.log(problems.length ? `${problems.length} problems` : `golden journeys: ${list.length}, all on the map`);
  process.exit(problems.length ? 1 : 0);
}

const app = opt.app && resolve(opt.app);
const daemonBin = app ? join(app, "Contents", "MacOS", "threadline-daemon") : opt.daemon && resolve(opt.daemon);
const cliBin = app ? join(app, "Contents", "MacOS", "threadline") : opt.cli && resolve(opt.cli);
assert(daemonBin && cliBin, "name the app with --app, or a pair with --daemon and --cli");
const hostArch = process.arch === "arm64" ? "aarch64" : "x86_64";
const arch = opt.arch ?? hostArch;
const executable = (p) => {
  assert(existsSync(p), `${p} is missing`);
  assert(statSync(p).isFile(), `${p} is not a file`);
  accessSync(p, constants.X_OK);
};
const sh = (cmd, a) => {
  const r = spawnSync(cmd, a, { encoding: "utf8" });
  return { ok: r.status === 0, out: `${r.stdout ?? ""}${r.stderr ?? ""}`.trim() };
};

/** Machine and linking of an ELF file, read from its headers. */
function elf(file) {
  const b = readFileSync(file);
  assert(b.readUInt32BE(0) === 0x7f454c46 && b[4] === 2, `${file} is not a 64-bit ELF file`);
  const machine = { 62: "x86_64", 183: "aarch64" }[b.readUInt16LE(18)] ?? `machine ${b.readUInt16LE(18)}`;
  const phoff = Number(b.readBigUInt64LE(32));
  const [phentsize, phnum] = [b.readUInt16LE(54), b.readUInt16LE(56)];
  let dynamic = false;
  for (let i = 0; i < phnum; i++) if (b.readUInt32LE(phoff + i * phentsize) === 3) dynamic = true;
  return { machine, dynamic };
}

let failed = false;

if (app) {
  const c = new Checks(`Bundle: ${app}`);
  const macos = join(app, "Contents", "MacOS");
  const plist = (key) => sh("plutil", ["-extract", key, "raw", "-o", "-", join(app, "Contents", "Info.plist")]).out;
  await c.check("Info.plist names the app and the version", () => {
    assert(plist("CFBundleIdentifier") === "dev.threadline.app", `the identifier is ${plist("CFBundleIdentifier")}`);
    const v = plist("CFBundleShortVersionString");
    if (opt.version) assert(v === opt.version, `the bundle says ${v}, the release is ${opt.version}`);
    return v;
  });
  await c.check("The app, the background service, the command and the voice helper are inside and built for this chip", () => {
    const main = plist("CFBundleExecutable");
    for (const name of [main, "threadline-daemon", "threadline", "threadline-voice"]) {
      executable(join(macos, name));
      const archs = sh("lipo", ["-archs", join(macos, name)]).out;
      assert(archs.split(/\s+/).includes(arch === "aarch64" ? "arm64" : "x86_64"), `${name} is built for ${archs}, not ${arch}`);
    }
    return arch;
  });
  await c.check("The Linux service and command for SSH hosts are inside, static, for x86_64 and aarch64", () => {
    for (const linux of ["x86_64", "aarch64"]) {
      for (const name of [`threadline-daemon-linux-${linux}`, `threadline-linux-${linux}`]) {
        const file = join(app, "Contents", "Resources", "linux", name);
        executable(file);
        const e = elf(file);
        assert(e.machine === linux, `${name} is built for ${e.machine}`);
        assert(!e.dynamic, `${name} needs a dynamic loader; hosts get a static build`);
      }
    }
  });
  await c.check("The phone companion's pages are inside", () => {
    assert(existsSync(join(app, "Contents", "Resources", "mobile", "index.html")), "Resources/mobile/index.html is missing");
  });
  const described = sh("codesign", ["-dv", "--verbose=2", app]).out;
  const signed = /Authority=Developer ID Application/.test(described);
  if (signed) {
    await c.check("The Developer ID signature holds for the app and each helper", () => {
      const whole = sh("codesign", ["--verify", "--deep", "--strict", "--verbose=2", app]);
      assert(whole.ok, whole.out);
      const team = described.match(/TeamIdentifier=(\S+)/)?.[1];
      for (const name of ["threadline-daemon", "threadline", "threadline-voice"]) {
        const v = sh("codesign", ["--verify", "--strict", join(macos, name)]);
        assert(v.ok, `${name}: ${v.out}`);
        const d = sh("codesign", ["-dv", "--verbose=2", join(macos, name)]).out;
        assert(/flags=0x[0-9a-f]*\(.*runtime.*\)/.test(d), `${name} is signed without the hardened runtime, which notarization needs`);
        assert(d.includes(`TeamIdentifier=${team}`), `${name} is signed by another team than the app (${team})`);
      }
      return `team ${team}`;
    });
  } else if (opt["require-signed"]) {
    await c.check("The app is signed with a Developer ID", () => assert(false, `it is not:\n${described}`));
  } else c.skip("Developer ID signature", "the app is unsigned or signed ad hoc (no Apple certificate in this build)");
  const stapled = sh("xcrun", ["stapler", "validate", app]);
  if (stapled.ok) await c.check("The notarization ticket is stapled", () => undefined);
  else if (opt["require-notarized"]) await c.check("The notarization ticket is stapled", () => assert(false, stapled.out));
  else c.skip("Notarization ticket", "none is stapled");
  failed = !c.done() || failed;
}

const runnable = arch === hostArch || (arch === "x86_64" && sh("arch", ["-x86_64", "/usr/bin/true"]).ok);
if (opt["layout-only"] || !runnable) {
  console.log(`Service and UI journeys not run: ${opt["layout-only"] ? "--layout-only" : `this machine can't run ${arch} programs`}.`);
  process.exit(failed ? 1 : 0);
}

const { startDaemon, stopDaemon } = await import(pathToFileURL(join(E2E, "lib", "daemon.mjs")).href);
const { makeRepo } = await import(pathToFileURL(join(E2E, "lib", "repo.mjs")).href);
process.env.THREADLINE_DAEMON_BIN = daemonBin;

{
  const c = new Checks(`Service and command: ${daemonBin}`);
  const box = sandbox(opt.work);
  const log = join(box.work, "daemon.log");
  const prior = { HOME: process.env.HOME, GIT_CONFIG_GLOBAL: process.env.GIT_CONFIG_GLOBAL };
  Object.assign(process.env, { HOME: box.home, GIT_CONFIG_GLOBAL: box.env.GIT_CONFIG_GLOBAL });
  const repo = makeRepo(join(box.work, "repos", "shop"), "shop");
  const sparse = makeRepo(join(box.work, "repos", "pocket"), "pocket");
  Object.assign(process.env, prior);
  const tl = (cwd, a, feature) => run(cliBin, a, { cwd, env: { ...box.env, THREADLINE_SOCKET: join(box.dataDir, "daemon.sock"), THREADLINE_REPO: cwd, ...(feature ? { THREADLINE_FEATURE: feature } : {}) }, timeout: 120_000 }).then((r) => r.stdout);
  let daemon;
  let built;
  const up = async () => (daemon = await startDaemon({ dataDir: box.dataDir, env: box.env, log }));
  try {
    await c.check("The service starts on an empty data folder and says which build it is", async () => {
      await up();
      const info = await daemon.client.call("daemon.info");
      assert(info.exe.endsWith("threadline-daemon") && info.running === 0, `unexpected answer: ${JSON.stringify(info)}`);
      if (opt.version) assert(info.version === opt.version, `the service says ${info.version}, the release is ${opt.version}`);
      return info.version;
    });
    if (!daemon) throw new Error("the service didn't start");
    const call = (m, p) => daemon.client.call(m, p);
    await c.check("Open a repository, a sparse one too, and find the installed agents", async () => {
      for (const path of [repo, sparse]) await call("repo.open", { path });
      const recent = await call("repo.recent");
      assert(recent.length === 2, `recent repositories: ${JSON.stringify(recent)}`);
      const agents = (await call("agents.detect")).filter((a) => a.installed);
      assert(agents.length >= 2, `found ${agents.length} agents; the stand-in Claude Code and Codex are on the PATH`);
      return agents.map((a) => a.label).join(", ");
    });
    await c.check("A feature goes from one line to a spec to a finished build with changed files", async () => {
      const f = await call("feature.create", { repo, description: "Add a wishlist button" });
      await call("spec.approve", { repo, id: f.id });
      await call("message.send", { repo, id: f.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
      built = await idle(daemon.client, repo, f.id);
      assert(built.files.length > 0, "the build changed no files");
      const thread = await call("feature.thread", { repo, id: f.id });
      const events = thread.events ?? thread;
      assert(events.length >= 4, `the thread has ${events.length} events`);
      return `${built.id}, ${built.files.length} file(s), ${events.length} events`;
    });
    await c.check("The map and the docs read back, on the sparse repository too", async () => {
      const map = await call("map.get", { repo });
      assert(map.exists && map.map.areas.flatMap((a) => a.screens).length > 0, "the shop's map has no screens");
      const docs = await call("docs.get", { repo });
      assert(docs.docs.some((d) => d.path === "README.md"), "README.md is not among the docs");
      const text = await call("docs.read", { repo, path: "README.md" });
      assert(JSON.stringify(text).includes("Shop"), "README.md didn't read back");
      await call("map.get", { repo: sparse });
      await call("docs.get", { repo: sparse });
      await call("features.list", { repo: sparse });
    });
    await c.check("The bundled command drives the same service: status, a new feature, its spec and a run", async () => {
      assert(built, "no feature was built");
      const status = await tl(repo, ["status"]);
      assert(status.includes(built.id), `status doesn't list ${built.id}:\n${status.slice(0, 300)}`);
      const made = await tl(repo, ["feature", "new", "Show delivery estimates in the cart"]);
      const id = made.match(/FEAT-\d+/)?.[0];
      assert(id, `feature new printed no id:\n${made.slice(0, 300)}`);
      await tl(repo, ["spec", "approve", id]);
      await tl(repo, ["run", id, "Build it"]);
      const done = await idle(daemon.client, repo, id);
      const shown = await tl(repo, ["feature", "show", id]);
      assert(shown.includes("delivery estimates"), `feature show:\n${shown.slice(0, 300)}`);
      const diff = await tl(repo, ["diff", id]);
      assert(done.files.length === 0 || diff.includes("+++"), "the diff is empty though files changed");
      return id;
    });
    await c.check("Everything is still there after the service restarts", async () => {
      const before = await call("features.list", { repo });
      await stopDaemon(daemon);
      await up();
      const after = await daemon.client.call("features.list", { repo });
      assert(after.length === before.length && before.every((f) => after.some((g) => g.id === f.id && g.title === f.title)), `had ${before.map((f) => f.id)}, now ${after.map((f) => f.id)}`);
      return `${after.length} features`;
    });
    await c.check("Asked to stop, the service exits by itself and logged no crash", async () => {
      await daemon.client.send("daemon.shutdown");
      await until(() => daemon.child.exitCode !== null, "the service to exit after daemon.shutdown", 15_000);
      assert(daemon.child.exitCode === 0, `it exited with ${daemon.child.exitCode}`);
      const trouble = logTrouble(log);
      assert(!trouble.length, trouble.slice(0, 3).join(" | "));
    });
  } catch (e) {
    console.log(`  FAIL ${e.message}`);
    failed = true;
  } finally {
    await stopDaemon(daemon).catch(() => undefined);
  }
  failed = !c.done() || failed;
  if (!opt.keep) rmSync(box.work, { recursive: true, force: true });
  else console.log(`kept ${box.work}`);
}

if (opt["skip-ui"]) {
  console.log("UI journeys not run: --skip-ui.");
  process.exit(failed ? 1 : 0);
}

{
  const { list, problems } = golden();
  if (problems.length) {
    for (const p of problems) console.error(p);
    process.exit(1);
  }
  console.log(`UI journeys against this service: ${list.length} from threadline/golden-journeys.json`);
  const screens = [...new Set(list.map((g) => g.screen))];
  const env = { ...process.env, THREADLINE_DAEMON_BIN: daemonBin, THREADLINE_CLI_BIN: cliBin, THREADLINE_JOURNEYS: list.map((g) => g.journey).join(",") };
  for (const k of ["THREADLINE_RUN_DIR", "THREADLINE_SCREEN"]) delete env[k];
  try {
    execFileSync(process.execPath, [join(E2E, "run.mjs"), ...screens], { env, stdio: "inherit", cwd: ROOT });
  } catch {
    failed = true;
  }
}

console.log(failed ? "\nThe release gate FAILED. Do not publish this build." : "\nThe release gate passed.");
process.exit(failed ? 1 : 0);
