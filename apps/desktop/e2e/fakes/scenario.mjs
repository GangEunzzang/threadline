// The scripted answers the stand-in agent CLIs give. A journey writes `$TL_FAKE_DIR/scenario.json`:
// { "rules": [{ "match": "text in the prompt", "mode": "plan" | "edit", "once": true,
//   "text": "…", "ask": "a question?", "plan": ["step", …], "edits": { "path": "content" },
//   "refuse": [{ "tool": "Bash", "command": "npm i x" }], "limits": { "five_hour": 0.4, "seven_day": 0.9, "hit": false },
//   "usage": { "input": 1200, "output": 300, "cache_ttl": "5m" | "1h" }, "result": "summary", "error": true, "sleep_ms": 500, "env": ["NAME"],
//   "tools": [{ "name": "Read", "target": "a.ts" }], "step_ms": 300, "plan_done": ["completed", "in_progress"],
//   "chunks": { "path": ["first piece", "next piece"] }, "chunk_ms": 120, "cost": 0.4,
//   "background": { "ms": 1500, "name": "npm test", "text": "what it says once the helper ends", "cost": 0.5 } }] }
// `background` leaves a helper running when the first result is reported and reports a second result, with the run's cost so far, once it ends.
// `chunks` files are written a piece at a time, one file after another, the way a file grows while an agent writes it.
// With "stream": true the pieces arrive as the input of a Write tool call that is still streaming, and the file is written whole at the end,
// the way Claude Code does it when it is started with --include-partial-messages.
// The first rule that matches answers; `once` rules are used up. Every call is appended to `calls.jsonl`.
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { execFileSync } from "node:child_process";

const dir = process.env.TL_FAKE_DIR;

export async function readStdin() {
  if (process.stdin.isTTY) return "";
  return await new Promise((resolve) => {
    let text = "";
    process.stdin.setEncoding("utf8");
    process.stdin.on("data", (d) => {
      text += d;
      if (process.env.TL_FAKE_FIRST_LINE && text.includes("\n")) {
        process.stdin.pause();
        resolve(text);
      }
    });
    process.stdin.on("end", () => resolve(text));
  });
}

function used() {
  const f = dir && join(dir, "used.json");
  return f && existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : [];
}

export function pick(agent, prompt, mode) {
  const file = dir && join(dir, "scenario.json");
  const rules = file && existsSync(file) ? (JSON.parse(readFileSync(file, "utf8")).rules ?? []) : [];
  const gone = used();
  const i = rules.findIndex(
    (r, idx) => !(r.once && gone.includes(idx)) && (!r.agent || r.agent === agent) && (!r.mode || r.mode === mode) && (!r.match || prompt.toLowerCase().includes(String(r.match).toLowerCase())),
  );
  if (i >= 0 && rules[i].once && dir) writeFileSync(join(dir, "used.json"), JSON.stringify([...gone, i]));
  return i >= 0 ? rules[i] : null;
}

export function record(agent, entry) {
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  appendFileSync(join(dir, "calls.jsonl"), JSON.stringify({ agent, cwd: process.cwd(), at: Date.now(), ...entry }) + "\n");
}

export function branch() {
  try {
    return execFileSync("git", ["rev-parse", "--abbrev-ref", "HEAD"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim().replaceAll("/", "-");
  } catch {
    return "work";
  }
}

/** Writes the rule's files, or one file named after the branch when the rule names none. */
export function applyEdits(rule) {
  const edits = rule?.edits ?? { [`${branch()}.txt`]: `work for ${branch()}\nline two\n` };
  for (const [path, content] of Object.entries(edits)) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, content);
  }
  return Object.keys(edits);
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Writes the rule's `chunks` files piece by piece. `onFile` hears each file once it is whole. */
export async function applyChunks(rule, onFile) {
  for (const [path, pieces] of Object.entries(rule?.chunks ?? {})) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, "");
    for (const piece of pieces) {
      appendFileSync(path, piece);
      await sleep(rule.chunk_ms ?? 100);
    }
    await onFile?.(path);
  }
}

export function envSeen(rule) {
  return Object.fromEntries((rule?.env ?? []).map((k) => [k, process.env[k] ?? null]));
}
