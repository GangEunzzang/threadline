#!/usr/bin/env node
// Records what the real agent CLIs print and save, as fixtures the parsers are tested against.
//   node scripts/record-transcript.mjs --list
//   node scripts/record-transcript.mjs claude_code all
//   node scripts/record-transcript.mjs codex reply edit-file
//   node scripts/record-transcript.mjs claude_code --scenario rename --prompt "Rename notes.txt to todo.txt." [--allow Bash]
// Each run is one short session of your own signed-in CLI in a throwaway folder with a copied home, so nothing of your own
// sessions, settings or projects is read. The result lands in crates/tl-testkit/transcripts/<agent>/<cli version>/<scenario>/:
//   stream.jsonl   what the driver reads from the CLI's standard output
//   hooks.jsonl    what the CLI hands to each hook, one call a line
//   session.jsonl  the session file the CLI saved in its own folder
//   meta.json      agent, version, scenario, command, date, and `expect`: what the tests hold the parsers to
// It is scrubbed before it is written; `node scripts/scrub-transcripts.mjs --check` is what CI runs. Read the files before you commit them.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, hostname, tmpdir, userInfo } from "node:os";
import { dirname, join } from "node:path";
import { FILES, Scrubber, TRANSCRIPTS, leaks } from "./scrub-transcripts.mjs";

const SEED = {
  "notes.txt": "colour: red\n",
  "README.md": "# Sample\n\nA folder for recording agent transcripts.\n",
};
const EDIT = "In notes.txt change the word red to blue. Change nothing else and do not run any command.";
const RUN = "Run the shell command `cat notes.txt` exactly once, then reply with only what it printed.";

/** `expect` is what a person knows the session did, not what a parser made of it; fill in the rest by hand after reading the recording. */
const SCENARIOS = {
  claude_code: {
    reply: { prompt: "Reply with the single word ok. Do not use any tool.", expect: { ok: true, tools: [], files: [], states: ["working", "done"] } },
    "edit-file": { prompt: EDIT, expect: { ok: true, files: ["notes.txt"], states: ["working", "done"] } },
    "run-command": { prompt: RUN, allow: ["Bash"], expect: { ok: true, files: [], states: ["working", "done"] } },
    "refused-command": { prompt: "Run the shell command `git tag recorded` exactly once, then reply with the one word done.", expect: { ok: true, files: [], refused: ["Bash"], states: ["working", "done"] } },
    "max-turns": { prompt: EDIT, args: ["--max-turns", "1"], expect: { ok: false, states: ["working"] } },
    "permission-prompt": { prompt: "Run the shell command `git tag recorded` exactly once, then reply with the one word done.", terminal: true, args: ["--permission-mode", "default"], expect: { files: [], states: ["working", "waiting", "working", "done", "gone"] } },
  },
  codex: {
    reply: { prompt: "Reply with the single word ok. Do not run any command.", expect: { ok: true, tools: [], files: [], states: ["working", "done"] } },
    "edit-file": { prompt: "In notes.txt change the word red to blue. Change nothing else.", expect: { ok: true, files: ["notes.txt"], states: ["working", "done"] } },
    "run-command": { prompt: RUN, expect: { ok: true, files: [], states: ["working", "done"] } },
    "apply-patch": { prompt: "Use your apply_patch tool, and no shell command, to change the word red to blue in notes.txt. Its only line is `colour: red`.", expect: { ok: true, files: ["notes.txt"], states: ["working", "done"] } },
    "offline-command": { prompt: "Run the shell command `curl -sS -m 5 https://example.invalid/` exactly once, then reply with the one word done.", offline: true, expect: { ok: true, refused: ["Bash"], states: ["working", "done"] } },
  },
};

const HOOK_EVENTS = {
  claude_code: ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure", "Notification", "PermissionRequest", "Stop", "StopFailure", "SubagentStart", "SubagentStop", "SessionEnd"],
  codex: ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Stop"],
};
const BINARY = { claude_code: "claude", codex: "codex" };
const TIMEOUT_MS = 240_000;

const argv = process.argv.slice(2);
const option = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
const options = (name) => argv.flatMap((a, i) => (a === name ? [argv[i + 1]] : []));
const valued = ["--scenario", "--prompt", "--allow", "--out"];
const positional = argv.filter((a, i) => !a.startsWith("--") && !valued.includes(argv[i - 1]));

if (argv.includes("--list") || !positional.length) {
  for (const [agent, all] of Object.entries(SCENARIOS)) for (const [name, s] of Object.entries(all)) console.log(`${agent.padEnd(12)} ${name.padEnd(18)} ${s.prompt}`);
  process.exit(argv.includes("--list") ? 0 : 2);
}

const agent = positional[0];
if (!SCENARIOS[agent]) throw new Error(`no agent "${agent}"; one of ${Object.keys(SCENARIOS).join(", ")}`);
const custom = option("--scenario");
const picked = custom
  ? [[custom, { prompt: option("--prompt") ?? "", allow: options("--allow"), expect: {} }]]
  : (positional.includes("all") ? Object.keys(SCENARIOS[agent]) : positional.slice(1)).map((name) => {
      if (!SCENARIOS[agent][name]) throw new Error(`no scenario "${name}" for ${agent}; see --list`);
      return [name, SCENARIOS[agent][name]];
    });
if (!picked.length || picked.some(([, s]) => !s.prompt)) throw new Error("name a scenario (see --list), or give --scenario and --prompt");

const which = (name) => execFileSync("/bin/sh", ["-lc", `command -v ${name}`], { encoding: "utf8" }).trim().split("\n").pop();
const bin = which(BINARY[agent]);
const version = execFileSync(bin, ["--version"], { encoding: "utf8" }).match(/\d+\.\d+\.\d+[\w.-]*/)?.[0];
if (!version) throw new Error(`${bin} --version names no version`);
const git = (cwd, ...args) => execFileSync("git", args, { cwd, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" });

/** A home that is signed in as you and holds nothing else of yours. */
function copiedHome(root, repo) {
  const home = join(root, "home");
  mkdirSync(join(home, "Library"), { recursive: true });
  writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Dev\n\temail = dev@example.invalid\n[init]\n\tdefaultBranch = main\n");
  // Both CLIs keep their sign-in in the login keychain on macOS.
  if (existsSync(join(homedir(), "Library", "Keychains"))) symlinkSync(join(homedir(), "Library", "Keychains"), join(home, "Library", "Keychains"));
  if (agent === "claude_code") {
    const mine = JSON.parse(readFileSync(join(homedir(), ".claude.json"), "utf8"));
    const kept = Object.fromEntries(["oauthAccount", "userID", "hasCompletedOnboarding", "lastOnboardingVersion", "installMethod"].filter((k) => k in mine).map((k) => [k, mine[k]]));
    const trusted = { hasTrustDialogAccepted: true, hasCompletedProjectOnboarding: true, allowedTools: [] };
    writeFileSync(join(home, ".claude.json"), JSON.stringify({ ...kept, autoUpdates: false, projects: { [repo]: trusted, [realpathSync(repo)]: trusted } }));
    mkdirSync(join(home, ".claude"), { recursive: true });
    const credentials = join(homedir(), ".claude", ".credentials.json");
    if (existsSync(credentials)) copyFileSync(credentials, join(home, ".claude", ".credentials.json"));
  } else {
    mkdirSync(join(home, ".codex"), { recursive: true });
    const auth = join(process.env.CODEX_HOME ?? join(homedir(), ".codex"), "auth.json");
    if (!existsSync(auth)) throw new Error("Codex isn't signed in: no auth.json");
    copyFileSync(auth, join(home, ".codex", "auth.json"));
  }
  return home;
}

/** Every hook event appends what the CLI handed it to one file. */
function recordHooks(root, home) {
  const sink = join(root, "hook-sink.mjs");
  writeFileSync(sink, `import { appendFileSync, readFileSync } from "node:fs";\nlet text = readFileSync(0, "utf8");\ntry { text = JSON.stringify(JSON.parse(text)); } catch { text = JSON.stringify({ unreadable: text }); }\nappendFileSync(process.env.TL_RECORD_HOOKS, text + "\\n");\n`);
  const group = [{ hooks: [{ type: "command", command: `"${process.execPath}" "${sink}"`, timeout: 5 }] }];
  const hooks = Object.fromEntries(HOOK_EVENTS[agent].map((e) => [e, group]));
  if (agent === "claude_code") writeFileSync(join(home, ".claude", "settings.json"), JSON.stringify({ hooks }, null, 2));
  else writeFileSync(join(home, ".codex", "hooks.json"), JSON.stringify({ hooks }, null, 2));
}

function command(s) {
  if (agent === "codex") {
    const config = ['sandbox_mode="workspace-write"', 'approval_policy="never"', `sandbox_workspace_write.network_access=${s.offline ? "false" : "true"}`];
    // Codex runs a hook only once it is trusted; in this throwaway home the only hooks are the recorder's.
    return ["exec", "--json", "--skip-git-repo-check", "--dangerously-bypass-hook-trust", ...config.flatMap((c) => ["-c", c]), "-"];
  }
  if (s.terminal) return [...(s.args ?? []), s.prompt];
  return ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--replay-user-messages", "--verbose", "--permission-mode", "acceptEdits", ...(s.allow ?? []).flatMap((r) => ["--allowedTools", r]), ...(s.args ?? [])];
}

/** The way Threadline's drivers start the CLI: the prompt goes in on standard input and every line that comes out is kept. */
function piped(args, env, cwd, prompt) {
  return new Promise((resolve, reject) => {
    const child = spawn(bin, args, { cwd, env, stdio: ["pipe", "pipe", "pipe"] });
    let out = "";
    let err = "";
    const timer = setTimeout(() => child.kill("SIGKILL"), TIMEOUT_MS);
    child.stdout.setEncoding("utf8").on("data", (d) => {
      out += d;
      if (agent === "claude_code" && /"type":"result"/.test(d)) child.stdin.end();
    });
    child.stderr.setEncoding("utf8").on("data", (d) => (err += d));
    child.on("error", reject);
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ out, err, code });
    });
    if (agent === "claude_code") child.stdin.write(`${JSON.stringify({ type: "user", message: { role: "user", content: prompt } })}\n`);
    else child.stdin.end(prompt);
  });
}

/** The CLI in a terminal of its own: Enter answers whatever it asks, and it is told to leave once it stops. Only its hooks and session file are kept. */
const TERMINAL = `
import os, pty, select, sys, time, fcntl, termios, struct
hooks, argv = sys.argv[1], sys.argv[2:]
pid, fd = pty.fork()
if pid == 0:
    os.execvp(argv[0], argv)
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
answered, left, deadline = 0, False, time.time() + 180
def calls():
    try:
        return open(hooks).read()
    except OSError:
        return ""
while time.time() < deadline:
    r, _, _ = select.select([fd], [], [], 0.3)
    if r:
        try:
            data = os.read(fd, 65536)
        except OSError:
            data = b""
        if not data:
            os.waitpid(pid, 0)
            sys.exit(0)
    seen = calls()
    asks = 1 if '"hook_event_name":"Notification"' in seen or '"hook_event_name":"PermissionRequest"' in seen else 0
    if asks > answered:
        answered = asks
        # Long enough for a notification that follows the question to be sent too.
        time.sleep(10)
        os.write(fd, b"\\r")
    if not left and '"hook_event_name":"Stop"' in seen:
        left = True
        time.sleep(1.0)
        os.write(fd, b"/exit\\r")
    done, _ = os.waitpid(pid, os.WNOHANG)
    if done:
        sys.exit(0)
os.kill(pid, 9)
sys.exit(3)
`;

function inTerminal(args, env, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn("python3", ["-c", TERMINAL, env.TL_RECORD_HOOKS, bin, ...args], { cwd, env, stdio: ["ignore", "ignore", "pipe"] });
    let err = "";
    child.stderr.setEncoding("utf8").on("data", (d) => (err += d));
    child.on("error", reject);
    child.on("close", (code) => resolve({ out: "", err, code }));
  });
}

function newest(dir, match) {
  let best;
  const walk = (d) => {
    for (const name of existsSync(d) ? readdirSync(d) : []) {
      const path = join(d, name);
      const stat = statSync(path);
      if (stat.isDirectory()) walk(path);
      else if (match(name) && (!best || stat.mtimeMs > best.at)) best = { path, at: stat.mtimeMs };
    }
  };
  walk(dir);
  return best?.path;
}

async function record(name, s) {
  const root = mkdtempSync(join(tmpdir(), "tl-record-"));
  try {
    const repo = join(root, "repo");
    mkdirSync(repo);
    for (const [path, text] of Object.entries(SEED)) writeFileSync(join(repo, path), text);
    const home = copiedHome(root, repo);
    recordHooks(root, home);
    const author = { GIT_AUTHOR_NAME: "Dev", GIT_AUTHOR_EMAIL: "dev@example.invalid", GIT_COMMITTER_NAME: "Dev", GIT_COMMITTER_EMAIL: "dev@example.invalid" };
    git(repo, "init", "-q", "-b", "main");
    git(repo, "add", "-A");
    execFileSync("git", ["commit", "-q", "-m", "sample"], { cwd: repo, env: { ...process.env, ...author, HOME: home } });
    const hooksFile = join(root, "hooks.jsonl");
    const env = {
      HOME: home,
      USER: userInfo().username,
      LOGNAME: userInfo().username,
      SHELL: "/bin/sh",
      LANG: "en_US.UTF-8",
      TZ: "UTC",
      TERM: "xterm-256color",
      TMPDIR: process.env.TMPDIR ?? tmpdir(),
      PATH: [dirname(bin), dirname(process.execPath), "/usr/bin", "/bin", "/usr/sbin", "/sbin"].join(":"),
      DISABLE_AUTOUPDATER: "1",
      GIT_TERMINAL_PROMPT: "0",
      TL_RECORD_HOOKS: hooksFile,
      ...(agent === "codex" ? { CODEX_HOME: join(home, ".codex") } : {}),
    };
    const args = command(s);
    console.log(`${agent} ${version} · ${name}: ${s.prompt}`);
    const run = s.terminal ? await inTerminal(args, env, repo) : await piped(args, env, repo, s.prompt);
    const session = agent === "codex" ? newest(join(home, ".codex", "sessions"), (f) => f.startsWith("rollout-") && f.endsWith(".jsonl")) : newest(join(home, ".claude", "projects"), (f) => f.endsWith(".jsonl"));
    // The flag that lets the recorder's hooks run announces itself on the stream; a driver never passes it.
    const stream = run.out.split("\n").filter((l) => !l.includes("--dangerously-bypass-hook-trust")).join("\n");
    const raw = { "stream.jsonl": stream, "hooks.jsonl": existsSync(hooksFile) ? readFileSync(hooksFile, "utf8") : "", "session.jsonl": session ? readFileSync(session, "utf8") : "" };
    if (!raw["stream.jsonl"].trim() && !raw["hooks.jsonl"].trim()) throw new Error(`nothing was recorded (exit ${run.code}): ${run.err.slice(0, 2000)}`);

    const scrub = new Scrubber({ repo, home, tmp: root, user: userInfo().username, host: hostname() });
    const out = join(option("--out") ?? TRANSCRIPTS, agent, version, name);
    rmSync(out, { recursive: true, force: true });
    mkdirSync(out, { recursive: true });
    const kept = [];
    for (const f of FILES) {
      if (!raw[f].trim()) continue;
      const text = scrub.file(raw[f], f);
      writeFileSync(join(out, f), text.endsWith("\n") ? text : `${text}\n`);
      kept.push(f);
    }
    const meta = { agent, version, scenario: name, recorded: new Date().toISOString().slice(0, 10), command: [BINARY[agent], ...args], prompt: s.prompt, exit: run.code, files: kept, expect: s.expect ?? {} };
    writeFileSync(join(out, "meta.json"), `${JSON.stringify(scrub.value(meta), null, 2)}\n`);
    const left = kept.flatMap((f) => leaks(readFileSync(join(out, f), "utf8")).map(([reason, match]) => `${f}: ${reason} (${match})`));
    console.log(`  ${kept.join(", ")} → ${out}${run.code ? ` (exit ${run.code})` : ""}`);
    for (const l of left.slice(0, 20)) console.log(`  STILL THERE ${l}`);
    return left.length === 0;
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

let clean = true;
for (const [name, s] of picked) clean = (await record(name, s)) && clean;
if (!clean) {
  console.error("The scrubber left something in; fix scripts/scrub-transcripts.mjs and record again. Do not commit these files.");
  process.exit(1);
}
console.log("Read the files, fill in `expect` in each meta.json by hand, then run: node scripts/scrub-transcripts.mjs --check");
