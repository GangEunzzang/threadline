import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const E2E = join(ROOT, "apps", "desktop", "e2e");
export const FAKES = join(E2E, "fakes");

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export function args(argv = process.argv.slice(2)) {
  const out = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith("--")) out._.push(a);
    else if (argv[i + 1] === undefined || argv[i + 1].startsWith("--")) out[a.slice(2)] = true;
    else out[a.slice(2)] = argv[++i];
  }
  return out;
}

/** A private HOME, data folder and stand-in agent folder under `root` (a fresh temp folder when not given). Nothing of the person's own is read or written. */
export function sandbox(root) {
  const work = realpathSync(root ? (mkdirSync(root, { recursive: true }), root) : mkdtempSync(join(tmpdir(), "tl-release-")));
  const home = join(work, "home");
  const dataDir = join(work, "data");
  const fakeDir = join(work, "fake");
  for (const d of [home, fakeDir]) mkdirSync(d, { recursive: true });
  writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Threadline Release Gate\n\temail = gate@threadline.invalid\n[init]\n\tdefaultBranch = main\n");
  const env = {
    ...process.env,
    HOME: home,
    PATH: `${FAKES}:${process.env.PATH}`,
    THREADLINE_PATH_READY: "1",
    THREADLINE_KEYCHAIN: "dev.threadline.e2e",
    THREADLINE_NO_MAC_NOTIFY: "1",
    CLAUDE_CONFIG_DIR: join(home, ".claude"),
    CODEX_HOME: join(home, ".codex"),
    GH_TOKEN: "",
    GITHUB_TOKEN: "",
    GIT_TERMINAL_PROMPT: "0",
    GIT_CONFIG_GLOBAL: join(home, ".gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
    THREADLINE_DEVICE_TOOL_DIRS: join(work, "no-device-tools"),
    THREADLINE_DATA_DIR: dataDir,
    TL_FAKE_DIR: fakeDir,
  };
  for (const k of ["THREADLINE_RUN_DIR", "THREADLINE_SCREEN", "THREADLINE_JOURNEYS", "THREADLINE_SOCKET", "THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_DAEMON_BIN", "THREADLINE_CLI_BIN"]) delete env[k];
  return { work, home, dataDir, fakeDir, env };
}

export function git(cwd, env, ...a) {
  return execFileSync("git", a, { cwd, env, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" }).trim();
}

/** Waits for `fn` to return something truthy; the deadline is part of the failure. */
export async function until(fn, what, timeout = 60_000) {
  const end = Date.now() + timeout;
  let last;
  for (;;) {
    try {
      last = await fn();
      if (last) return last;
    } catch (e) {
      last = e;
    }
    if (Date.now() > end) throw new Error(`timed out after ${timeout / 1000}s waiting for ${what}${last instanceof Error ? `: ${last.message}` : ""}`);
    await sleep(150);
  }
}

export function idle(client, repo, id, timeout = 60_000) {
  return until(async () => {
    const f = await client.call("feature.get", { repo, id });
    return f.last_run && !f.last_run.running ? f : null;
  }, `${id} to finish its run`, timeout);
}

/** Lines of a daemon log that mean it broke. */
export function logTrouble(log) {
  let text = "";
  try {
    text = readFileSync(log, "utf8");
  } catch {
    return [];
  }
  return text.split("\n").filter((l) => /panicked at|thread '.*' panicked|database disk image is malformed|no such (table|column)/i.test(l));
}

/** A collector of named checks: each prints as it finishes and the first failure doesn't hide the rest. */
export class Checks {
  constructor(title) {
    this.title = title;
    this.failed = [];
    this.count = 0;
    console.log(title);
  }

  async check(name, fn) {
    this.count++;
    const started = Date.now();
    try {
      const note = await fn();
      console.log(`  ok   ${name}${typeof note === "string" ? ` (${note})` : ""} · ${Date.now() - started} ms`);
      return true;
    } catch (e) {
      this.failed.push(name);
      console.log(`  FAIL ${name}\n       ${String(e?.message ?? e).split("\n").slice(0, 6).join("\n       ")}`);
      return false;
    }
  }

  skip(name, why) {
    console.log(`  skip ${name}: ${why}`);
  }

  done() {
    console.log(`${this.count - this.failed.length}/${this.count} passed${this.failed.length ? `: failed ${this.failed.map((f) => `"${f}"`).join(", ")}` : ""}`);
    return this.failed.length === 0;
  }
}

export function assert(cond, message) {
  if (!cond) throw new Error(message);
}
