import { execFile, spawn } from "node:child_process";
import { join } from "node:path";
import { ROOT } from "./paths.mjs";

export const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");

/** The `threadline` command as an agent inside feature `id` runs it. Resolves with what it printed and its exit code; rejects on a non-zero exit unless `fails` is set. */
export function tl(t, id, args, { fails = false } = {}) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo, THREADLINE_FEATURE: id };
    execFile(BIN, args, { cwd: t.repo, env, timeout: 120_000 }, (err, stdout, stderr) => {
      if (err && !fails) reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 800)));
      else resolve({ out: stdout, err: stderr, code: err?.code ?? 0 });
    });
  });
}

/** `threadline mcp` as an MCP client talks to it, already initialized. */
export async function mcp(t) {
  const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
  delete env.THREADLINE_FEATURE;
  delete env.THREADLINE_REPO;
  const child = spawn(BIN, ["mcp"], { env, cwd: t.repo, stdio: ["pipe", "pipe", "pipe"] });
  const waiting = new Map();
  let buf = "";
  let err = "";
  let next = 1;
  child.stderr.on("data", (d) => (err += d));
  child.stdout.on("data", (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf("\n")) >= 0) {
      const msg = JSON.parse(buf.slice(0, i));
      buf = buf.slice(i + 1);
      waiting.get(msg.id)?.(msg);
      waiting.delete(msg.id);
    }
  });
  const request = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      const timer = setTimeout(() => reject(new Error(`no answer to ${method}: ${err.slice(0, 300)}`)), 60_000);
      waiting.set(id, (m) => (clearTimeout(timer), m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e", version: "1" } });
  child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  return {
    request,
    /** A tool's reply; a tool error throws unless `fails` is set. */
    async tool(name, args, { fails = false } = {}) {
      const r = await request("tools/call", { name, arguments: args });
      if (r.isError && !fails) throw new Error(`${name}: ${r.content?.[0]?.text}`);
      return r;
    },
    close: () => child.stdin.end(),
  };
}
