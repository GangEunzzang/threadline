import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DESKTOP } from "./paths.mjs";

async function body(req) {
  let text = "";
  for await (const chunk of req) text += chunk;
  return text ? JSON.parse(text) : {};
}

/** Serves the desktop UI with vite and bridges `/__tl/rpc` and `/__tl/events` to the daemon. */
export async function startUi({ client, port, dataDir }) {
  const { createServer } = await import("vite");
  const bridge = {
    name: "threadline-e2e-bridge",
    configureServer(server) {
      server.middlewares.use("/__tl/rpc", async (req, res) => {
        // A reload aborts the page's calls in flight; that request is gone, not the harness.
        const asked = await body(req).catch(() => null);
        if (!asked) return res.destroy();
        const reply = await client.send(asked.method, asked.params);
        if (!reply.ok && process.env.E2E_RPC_LOG) appendFileSync(process.env.E2E_RPC_LOG, `${JSON.stringify({ method: asked.method, params: asked.params, error: reply.result })}\n`);
        res.setHeader("content-type", "application/json");
        res.end(JSON.stringify({ ok: reply.ok, result: reply.result ?? null }));
      });
      server.middlewares.use("/__tl/events", (req, res) => {
        res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-cache", connection: "keep-alive" });
        res.write(": ok\n\n");
        const off = client.onEvent((event) => res.write(`data: ${JSON.stringify(event)}\n\n`));
        req.on("close", off);
      });
      server.middlewares.use("/__tl/crash", async (req, res) => {
        const crash = await body(req).catch(() => null);
        if (!crash) return res.destroy();
        const dir = join(dataDir, "logs", "crashes");
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, `${Date.now()}-app.json`), JSON.stringify({ source: "app", at_ms: Date.now(), version: "0.0.0-e2e", os: process.platform, ...crash }, null, 2));
        res.end("null");
      });
    },
  };
  const server = await createServer({
    root: DESKTOP,
    configFile: join(DESKTOP, "vite.config.ts"),
    logLevel: "warn",
    clearScreen: false,
    plugins: [bridge],
    server: { port, strictPort: true, host: "127.0.0.1", hmr: false, watch: null },
  });
  await server.listen();
  return { server, url: `http://127.0.0.1:${port}/` };
}
