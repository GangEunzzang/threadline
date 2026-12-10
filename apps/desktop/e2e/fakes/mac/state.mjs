// A pretend Mac for blocker journeys: Docker, Homebrew, `open`, the simulator and idb's companion, all in `$TL_FAKE_DIR/mac.json`.
// Nothing here starts a real app, installs anything or touches a real simulator. Every call goes to `mac-calls.jsonl`.
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.env.TL_FAKE_DIR;
const file = () => join(dir, "mac.json");

export function read() {
  return dir && existsSync(file()) ? JSON.parse(readFileSync(file(), "utf8")) : {};
}

export function write(patch) {
  if (!dir) return;
  writeFileSync(file(), JSON.stringify({ ...read(), ...patch }, null, 2));
}

export function record(tool, args) {
  if (dir) appendFileSync(join(dir, "mac-calls.jsonl"), JSON.stringify({ tool, args, at: Date.now() }) + "\n");
}

/** Docker after `open -a Docker`: starting for `docker_start_ms`, then running. */
export function docker() {
  const s = read();
  if (s.docker === "starting" && Date.now() - (s.docker_at ?? 0) >= (s.docker_start_ms ?? 2500)) {
    write({ docker: "running" });
    return "running";
  }
  return s.docker ?? "stopped";
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
