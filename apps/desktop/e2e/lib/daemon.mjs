import { spawn, spawnSync } from "node:child_process";
import { existsSync, openSync } from "node:fs";
import { connect } from "node:net";
import { join } from "node:path";
import { ROOT } from "./paths.mjs";

/** The daemon binary: `THREADLINE_DAEMON_BIN`, else a debug build, built when missing. */
export function daemonBinary() {
  if (process.env.THREADLINE_DAEMON_BIN) return process.env.THREADLINE_DAEMON_BIN;
  const target = process.env.CARGO_TARGET_DIR ?? join(ROOT, "target");
  const bin = join(target, "debug", "threadline-daemon");
  if (!existsSync(bin) || process.env.E2E_BUILD === "1") {
    console.log("e2e: building the daemon (cargo build -p tl-daemon)");
    const r = spawnSync("cargo", ["build", "-q", "-p", "tl-daemon", "-p", "tl-cli"], { cwd: ROOT, stdio: "inherit" });
    if (r.status !== 0) throw new Error("cargo build failed");
  }
  return bin;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A line-JSON client for the daemon socket that also hears every event. */
export class DaemonClient {
  constructor(sock) {
    this.sock = sock;
    this.pending = new Map();
    this.listeners = new Set();
    this.next = 1;
  }

  async open() {
    this.conn = await new Promise((resolve, reject) => {
      const c = connect(this.sock, () => resolve(c));
      c.once("error", reject);
    });
    let buf = "";
    this.conn.setEncoding("utf8");
    this.conn.on("data", (d) => {
      buf += d;
      let i;
      while ((i = buf.indexOf("\n")) >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(i + 1);
        let msg;
        try {
          msg = JSON.parse(line);
        } catch {
          continue;
        }
        if (msg.event !== undefined) for (const l of this.listeners) l(msg.event);
        else if (this.pending.has(msg.id)) {
          this.pending.get(msg.id)(msg);
          this.pending.delete(msg.id);
        }
      }
    });
    this.conn.on("close", () => {
      for (const [, done] of this.pending) done({ ok: false, result: "Lost the connection to the background service." });
      this.pending.clear();
    });
    return this;
  }

  /** The raw reply, `{ ok, result }`, as the Tauri bridge sees it. */
  send(method, params) {
    const id = this.next++;
    return new Promise((resolve) => {
      this.pending.set(id, resolve);
      this.conn.write(JSON.stringify(params == null ? { id, method } : { id, method, params }) + "\n");
    });
  }

  async call(method, params) {
    const r = await this.send(method, params);
    if (!r.ok) throw new Error(`${method}: ${typeof r.result === "string" ? r.result : JSON.stringify(r.result)}`);
    return r.result;
  }

  onEvent(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  close() {
    this.conn?.destroy();
  }
}

/** Starts a daemon on its own data folder and waits for its socket. */
export async function startDaemon({ dataDir, env, log }) {
  const bin = daemonBinary();
  const out = openSync(log, "a");
  const child = spawn(bin, [], { env, stdio: ["ignore", out, out], detached: false });
  const sock = join(dataDir, "daemon.sock");
  const deadline = Date.now() + 30_000;
  for (;;) {
    if (child.exitCode !== null) throw new Error(`the daemon exited with ${child.exitCode}; see ${log}`);
    try {
      const client = await new DaemonClient(sock).open();
      return { child, client, sock };
    } catch {
      if (Date.now() > deadline) throw new Error(`the daemon never listened at ${sock}`);
      await sleep(100);
    }
  }
}

export async function stopDaemon(d) {
  if (!d) return;
  d.client.close();
  if (d.child.exitCode !== null) return;
  d.child.kill("SIGTERM");
  for (let i = 0; i < 50 && d.child.exitCode === null; i++) await sleep(100);
  if (d.child.exitCode === null) d.child.kill("SIGKILL");
}
