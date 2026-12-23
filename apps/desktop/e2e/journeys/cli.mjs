import { execFile, spawn } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { connect } from "node:net";
import { fileURLToPath } from "node:url";
import { batchDone, fleet } from "../lib/fleet.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");

export const env = ({ work }) => ({ THREADLINE_CLI_LINK_DIR: join(work, "cli-bin") });

/** Runs the `threadline` command against this journey's daemon, from the repository. */
function tl(t, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo ?? "" };
    delete env.THREADLINE_FEATURE;
    execFile(BIN, args.filter((a) => a !== "--allow-fail"), { cwd: t.repo, env, timeout: 90_000 }, (err, stdout, stderr) => {
      if (err && !args.includes("--allow-fail")) reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 600)));
      else resolve({ stdout, stderr, code: err?.code ?? 0 });
    });
  });
}

async function json(t, ...args) {
  const out = await tl(t, ...args, "--json");
  const v = JSON.parse(out.stdout);
  if (!v.ok) throw new Error(`threadline ${args.join(" ")}: ${JSON.stringify(v)}`);
  return v.result;
}

/** `threadline mcp` as an MCP client sees it: newline-delimited JSON-RPC over stdio. */
function mcp(command, args, env, cwd) {
  const full = { ...process.env, ...env };
  for (const k of ["THREADLINE_SOCKET", "THREADLINE_FEATURE", "THREADLINE_REPO"]) if (!env[k]) delete full[k];
  const child = spawn(command, args, { env: full, cwd, stdio: ["pipe", "pipe", "pipe"] });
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
  return {
    request,
    notify: (method) => child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method }) + "\n"),
    async tool(name, args, { allowError = false } = {}) {
      const r = await request("tools/call", { name, arguments: args });
      if (r.isError && !allowError) throw new Error(`${name}: ${r.content?.[0]?.text}`);
      return r;
    },
    close: () => child.stdin.end(),
  };
}

async function handshake(c) {
  const init = await c.request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e", version: "1" } });
  if (init.serverInfo?.name !== "threadline" || !init.instructions) throw new Error(`initialize: ${JSON.stringify(init).slice(0, 300)}`);
  c.notify("notifications/initialized");
  const { tools } = await c.request("tools/list");
  return tools;
}

export default {
  "Install the command-line tool": async (t) => {
    const link = join(t.work, "cli-bin", "threadline");
    await t.step("Settings → Command line", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "This Mac");
      const h = t.page.getByRole("heading", { name: "Command line", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      await t.see(t.page.getByText("Not installed. Installing puts it here:").first());
      await t.see(t.page.locator('[title$="cli-bin/threadline"]').first());
    });
    await t.step("Install it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install command-line tool" }));
      await t.see(t.page.getByText("Installed", { exact: true }).first());
      await t.see(t.page.locator('[title$="cli-bin/threadline"]').first());
      await t.see(t.page.getByText(/isn’t on your PATH/).first());
      if (!existsSync(link) || !lstatSync(link).isSymbolicLink()) throw new Error(`no link at ${link}`);
    });
    await t.step("Command line in dark", async () => {
      await t.theme("dark");
      const h = t.page.getByRole("heading", { name: "Command line", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(t.page.getByText("Installed", { exact: true }).first());
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Command line", exact: true }) }).last().getByRole("button", { name: "Remove" }));
      await t.until(() => !existsSync(link), { what: "the link to go" });
      await t.see(t.page.getByText(/Not installed\./).first());
    });
  },

  "Drive a feature from the terminal": async (t) => {
    await t.open(t.fixture());
    t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Added the header count." }]);
    await t.step("threadline feature new", async () => {
      const r = await json(t, "feature", "new", "Show the cart count in the header\nCustomers see how many items are in the cart.");
      const id = r.id ?? r.feature?.id;
      if (id !== "FEAT-1") throw new Error(`feature new returned ${JSON.stringify(r).slice(0, 300)}`);
      await t.page.reload();
      await t.see("Show the cart count in the header", 15_000);
    });
    await t.step("threadline spec approve and run", async () => {
      await tl(t, "spec", "approve", "FEAT-1");
      await tl(t, "run", "FEAT-1", "Build the header count");
      await tl(t, "wait", "FEAT-1", "--timeout", "30");
      const f = await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" });
      if (!f.files.some((c) => c.path === "src/header.js")) throw new Error(`files: ${f.files.map((c) => c.path).join(", ")}`);
    });
    await t.step("threadline diff shows the change", async () => {
      const { stdout } = await tl(t, "diff", "FEAT-1");
      if (!stdout.includes("src/header.js") || !stdout.includes("+export const header")) throw new Error(`diff: ${stdout.slice(0, 300)}`);
    });
    await t.step("threadline features list", async () => {
      const list = await json(t, "features", "list");
      const rows = Array.isArray(list) ? list : (list.features ?? []);
      if (!rows.some((f) => f.id === "FEAT-1")) throw new Error(`features list: ${JSON.stringify(list).slice(0, 300)}`);
    });
    await t.step("The app shows the run the terminal started", async () => {
      await t.goFeature("FEAT-1");
      await t.see("Build the header count", 15_000);
      await t.see("Added the header count.");
    });
  },

  "Run every screen from the terminal": async (t) => {
    const screens = [
      { id: "home", name: "Home", ms: 200 },
      { id: "cart", name: "Cart", result: "fail", ms: 200 },
      { id: "budget", name: "Budget", ms: 200 },
    ];
    await t.open(fleet(t, screens), { name: "map" });
    await t.step("threadline map run --all --wait", async () => {
      const out = await tl(t, "map", "run", "--all", "--wait", "--timeout", "60", "--allow-fail");
      if (out.code !== 1) throw new Error(`exit ${out.code}: ${out.stdout}`);
      for (const line of ["✓ home passed", "✗ cart failed", "✓ budget passed", "2 passed · 1 failed"]) if (!out.stdout.includes(line)) throw new Error(`no "${line}" in: ${out.stdout}`);
    });
    await t.step("The Map shows the same summary", async () => {
      await t.see("Ran 3 screens · 2 passed · 1 failed", 10_000);
    });
    await t.step("--failing runs only the failing screen", async () => {
      const b = await json(t, "map", "run", "--all", "--failing");
      if (b.items.map((i) => i.screen).join() !== "cart") throw new Error(JSON.stringify(b));
      await batchDone(t);
    });
  },

  "Read a backend's domains from the terminal and over MCP": async (t) => {
    await t.open(t.fixture("ledger"));
    await t.step("threadline domains lists the domain map", async () => {
      const v = await t.until(async () => {
        const got = await json(t, "domains");
        return got.exists ? got : null;
      }, { what: "the code to be read", timeout: 30_000 });
      if (v.endpoints !== 24 || v.tables !== 6 || v.kind !== "backend") throw new Error(JSON.stringify({ endpoints: v.endpoints, tables: v.tables, kind: v.kind }));
      const out = await tl(t, "domains");
      for (const line of ["24 endpoints · 6 tables · 3 jobs", "invoices", "9 endpoints · 2 tables · 2 docs"]) if (!out.stdout.includes(line)) throw new Error(`no "${line}" in: ${out.stdout}`);
    });
    await t.step("threadline domains show pages and filters endpoints", async () => {
      const out = await tl(t, "domains", "show", "invoices", "--method", "post");
      for (const line of ["Invoices (invoices)", "Endpoints 3 of 3", "POST    /api/v1/staff/invoices/{invoice_id}/send  api/invoices/staff.py:35  send_invoice", "invoice_lines (InvoiceLineEntity)", "worker.tasks.invoices_overdue.mark_overdue (cron"]) if (!out.stdout.includes(line)) throw new Error(`no "${line}" in: ${out.stdout}`);
    });
    await t.step("A domain is found by its folder name, and a near miss names the close ones", async () => {
      const byFolder = await tl(t, "domains", "show", "payment_methods");
      if (!byFolder.stdout.includes("(payment-methods)")) throw new Error(byFolder.stdout.slice(0, 300));
      const missed = await tl(t, "domains", "show", "paymnt", "--allow-fail");
      const said = missed.stdout + missed.stderr;
      if (missed.code === 0 || !said.includes("There is no domain paymnt. Close ones: payments.")) throw new Error(`${missed.code}: ${said}`);
      const part = await tl(t, "domains", "show", "methods", "--allow-fail");
      if (part.code === 0 || !(part.stdout + part.stderr).includes("Close ones: payment-methods.")) throw new Error(`${part.code}: ${part.stdout}${part.stderr}`);
    });
    await t.step("threadline endpoint finds one by its path", async () => {
      const one = await json(t, "endpoint", "POST", "/api/v1/staff/payments/{id}/refund");
      if (one.endpoint.handler !== "refund_payment" || one.domain !== "payments" || one.models[0]?.file !== "app/payments/scheme.py") throw new Error(JSON.stringify(one).slice(0, 500));
      const several = await tl(t, "endpoint", "/api/v1/staff/invoices");
      if (!several.stdout.includes("GET     /api/v1/staff/invoices") || !several.stdout.includes("POST    /api/v1/staff/invoices")) throw new Error(several.stdout);
    });
    const c = mcp(BIN, ["mcp"], { THREADLINE_SOCKET: t.client.sock }, t.repo);
    try {
      await t.step("list_domains, get_domain and find_endpoint over MCP", async () => {
        const tools = await handshake(c);
        for (const name of ["list_domains", "get_domain", "find_endpoint"]) if (!tools.some((x) => x.name === name)) throw new Error(`no ${name} tool`);
        const all = await c.tool("list_domains", {});
        if (all.structuredContent.areas.flatMap((a) => a.domains).length !== 8) throw new Error(JSON.stringify(all.structuredContent).slice(0, 300));
        const found = await c.tool("list_domains", { find: "payment_methods" });
        if (!found.content[0].text.includes("table   payment_methods")) throw new Error(found.content[0].text);
        const domain = await c.tool("get_domain", { domain: "payments", find: "webhook" });
        if (domain.structuredContent.endpoints.matching !== 1 || domain.structuredContent.endpoints.items[0].auth[0] !== "verify_webhook_signature") throw new Error(JSON.stringify(domain.structuredContent.endpoints));
        const hit = await c.tool("find_endpoint", { path: "/webhooks/card-gateway" });
        if (hit.structuredContent.endpoint.file !== "api/payments/webhook.py" || !hit.content[0].text.includes("Guarded by: verify_webhook_signature")) throw new Error(hit.content[0].text);
      });
    } finally {
      c.close();
    }
  },

  "Tidy the map and docs from the terminal and over MCP": async (t) => {
    const items = [
      { op: "nest_screen", screen: "invest-empty", parent: "invest", reason: "The empty state of Invest" },
      { op: "rename_area", area: "Other", name: "More", reason: "Other says nothing" },
      { op: "retype_doc", path: "no/such.md", kind: "guide", reason: "Not a doc here" },
    ];
    const reply = "Two.\n```tidy\n" + JSON.stringify(items) + "\n```";
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
    await t.open(t.fixture("pocket", { files: { "threadline/config.json": { agent: "claude_code", app: "mobile", ignore: ["web/**"], docs_drafts: false } } }));
    await t.step("threadline tidy run --wait lists what the agent proposed", async () => {
      const out = await tl(t, "tidy", "run", "--wait", "--timeout", "60");
      for (const line of ["map · nest screen Invest — no records yet: Top level → Under Invest", "The empty state of Invest", "map · rename area Other: Other → More"]) if (!out.stdout.includes(line)) throw new Error(`no "${line}" in: ${out.stdout}`);
      if (out.stdout.includes("no/such.md")) throw new Error("a proposal for a doc that isn't there is listed");
    });
    const c = mcp(BIN, ["mcp"], { THREADLINE_SOCKET: t.client.sock }, t.repo);
    try {
      await t.step("tidy_suggestions over MCP, and accepting needs confirm", async () => {
        await handshake(c);
        const r = await c.tool("tidy_suggestions", {});
        if (r.structuredContent.proposals.length !== 2) throw new Error(JSON.stringify(r.structuredContent).slice(0, 400));
        const no = await c.tool("tidy", { accept: ["all"] }, { allowError: true });
        if (!no.isError || no.structuredContent.error.code !== "needs_confirm") throw new Error(JSON.stringify(no));
        const rename = r.structuredContent.proposals.find((p) => p.change.op === "rename_area").id;
        await c.tool("tidy", { reject: [rename], confirm: true });
      });
    } finally {
      c.close();
    }
    await t.step("threadline tidy accept --all applies and commits", async () => {
      const done = await json(t, "tidy", "accept", "--all");
      if (done.applied !== 1 || done.view.proposals.length !== 0) throw new Error(JSON.stringify(done).slice(0, 400));
      const map = await t.rpc("map.get", { repo: t.repo });
      const s = map.map.areas.flatMap((a) => a.screens).find((x) => x.id === "invest-empty");
      if (s.parent !== "invest") throw new Error(JSON.stringify(s));
      const out = await tl(t, "tidy");
      if (!out.stdout.includes("Nothing to tidy.")) throw new Error(out.stdout);
    });
  },

  "The command starts the background service when none runs": async (t) => {
    const dir = join(t.work, "cli-own");
    const env = { ...process.env, THREADLINE_DATA_DIR: dir, HOME: t.home, THREADLINE_PATH_READY: "1", THREADLINE_KEYCHAIN: "dev.threadline.e2e" };
    delete env.THREADLINE_SOCKET;
    const run = (...args) => new Promise((resolve) => execFile(BIN, args, { env, timeout: 30_000 }, (err, stdout, stderr) => resolve({ err, stdout, stderr })));
    await t.step("threadline daemon status with nothing running", async () => {
      const out = await run("daemon", "status", "--json");
      const text = out.stdout + out.stderr;
      if (/panicked|RUST_BACKTRACE/.test(text)) throw new Error(`it crashed: ${text.slice(0, 300)}`);
      if (!existsSync(join(dir, "daemon.sock"))) throw new Error(`no daemon started in ${dir}: ${text.slice(0, 300)}`);
    });
    await t.step("threadline daemon stop", async () => {
      await run("daemon", "stop");
      const answers = () => new Promise((resolve) => {
        const c = connect(join(dir, "daemon.sock"), () => (c.destroy(), resolve(true)));
        c.on("error", () => resolve(false));
      });
      await t.until(async () => !(await answers()), { timeout: 10_000, what: "the daemon to stop" });
    });
  },

  "Connect AI agents in Settings": async (t) => {
    const claudeDir = join(t.home, ".claude");
    const claudeJson = join(claudeDir, ".claude.json");
    const codexToml = join(t.home, ".codex", "config.toml");
    const cursorJson = join(t.home, ".cursor", "mcp.json");
    for (const d of [claudeDir, join(t.home, ".codex"), join(t.home, ".cursor")]) mkdirSync(d, { recursive: true });
    writeFileSync(claudeJson, JSON.stringify({ numStartups: 3, projects: { "/a": { allowedTools: [] } }, mcpServers: { github: { command: "gh-mcp" } } }, null, 2) + "\n");
    writeFileSync(codexToml, '# my settings\nmodel = "o3"\n\n[mcp_servers.docs]\ncommand = "docs-mcp" # keep\n');
    rmSync(cursorJson, { force: true });
    const section = () => t.page.getByRole("region", { name: /^(AI agents|AI 에이전트)$/ });
    const row = (name) => section().locator("div").filter({ has: t.page.getByText(name, { exact: true }) }).last();
    await t.step("Settings → AI agents", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "Agents outside Threadline");
      const h = t.page.getByRole("heading", { name: "AI agents", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      for (const name of ["Claude Code", "Codex", "Cursor"]) await t.see(row(name).getByRole("button", { name: "Connect" }));
      await t.see(row("Windsurf").getByText("Not on this Mac"));
      await t.see(section().locator('code[title$="threadline mcp"]'));
    });
    await t.step("Connect Claude Code", async () => {
      await t.tap(row("Claude Code").getByRole("button", { name: "Connect" }));
      await t.see(row("Claude Code").getByText("Connected"));
      await t.see(row("Claude Code").getByText("Guide installed as a skill"));
      const cfg = JSON.parse(readFileSync(claudeJson, "utf8"));
      if (cfg.numStartups !== 3 || cfg.mcpServers.github?.command !== "gh-mcp" || !cfg.projects["/a"]) throw new Error(`other entries changed: ${JSON.stringify(cfg)}`);
      if (cfg.mcpServers.threadline?.args?.[0] !== "mcp") throw new Error(`no threadline entry: ${JSON.stringify(cfg.mcpServers)}`);
      const skill = readFileSync(join(claudeDir, "skills", "threadline", "SKILL.md"), "utf8");
      if (!skill.startsWith("---\nname: threadline") || !skill.includes("## The workflow")) throw new Error(`skill: ${skill.slice(0, 200)}`);
    });
    await t.step("Connect Codex and Cursor", async () => {
      await t.tap(row("Codex").getByRole("button", { name: "Connect" }));
      await t.see(row("Codex").getByText("Connected"));
      await t.tap(row("Cursor").getByRole("button", { name: "Connect" }));
      await t.see(row("Cursor").getByText("Connected"));
      const toml = readFileSync(codexToml, "utf8");
      if (!toml.startsWith('# my settings\nmodel = "o3"') || !toml.includes('command = "docs-mcp" # keep') || !toml.includes("[mcp_servers.threadline]")) throw new Error(`config.toml: ${toml}`);
      if (!existsSync(join(t.home, ".codex", "skills", "threadline", "SKILL.md"))) throw new Error("no Codex skill");
      if (JSON.parse(readFileSync(cursorJson, "utf8")).mcpServers.threadline?.args?.[0] !== "mcp") throw new Error("no Cursor entry");
    });
    await t.step("The connected agent reaches Threadline", async () => {
      const entry = JSON.parse(readFileSync(claudeJson, "utf8")).mcpServers.threadline;
      const c = mcp(entry.command, entry.args, { ...(entry.env ?? {}) }, t.repo);
      try {
        const tools = await handshake(c);
        if (tools.length < 20) throw new Error(`${tools.length} tools`);
        const repos = await c.tool("list_repos", {});
        if (!repos.structuredContent.repos?.length) throw new Error(`list_repos: ${JSON.stringify(repos.structuredContent).slice(0, 300)}`);
      } finally {
        c.close();
      }
    });
    await t.step("AI agents in dark", async () => {
      await t.theme("dark");
      await section().scrollIntoViewIfNeeded();
      await t.see(row("Claude Code").getByText("Connected"));
    });
    await t.step("Disconnect Claude Code", async () => {
      await t.tap(row("Claude Code").getByRole("button", { name: "Disconnect" }));
      await t.see(row("Claude Code").getByRole("button", { name: "Connect", exact: true }));
      const cfg = JSON.parse(readFileSync(claudeJson, "utf8"));
      if (cfg.mcpServers.threadline || cfg.mcpServers.github?.command !== "gh-mcp") throw new Error(`after disconnect: ${JSON.stringify(cfg.mcpServers)}`);
      if (existsSync(join(claudeDir, "skills", "threadline", "SKILL.md"))) throw new Error("the skill is still there");
    });
    await t.step("AI agents in Korean", async () => {
      await t.lang("ko");
      const h = t.page.getByRole("heading", { name: "AI 에이전트", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(t.page.getByText("연결됨").first());
      await t.see(t.page.getByText("이 Mac에 없음").first());
    });
  },

  "Drive a feature over MCP": async (t) => {
    await t.open(t.fixture());
    t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Added the header count." }]);
    const c = mcp(BIN, ["mcp"], { THREADLINE_SOCKET: t.client.sock }, t.repo);
    try {
      await t.step("initialize and list tools", async () => {
        const tools = await handshake(c);
        for (const name of ["all_work", "create_feature", "approve_spec", "send_message", "wait_for", "get_diff", "run_checks", "run_map", "ship"]) {
          const tool = tools.find((x) => x.name === name);
          if (!tool?.description || tool.inputSchema?.type !== "object") throw new Error(`${name}: ${JSON.stringify(tool)}`);
        }
        if (!tools.find((x) => x.name === "ship").annotations?.destructiveHint) throw new Error("ship isn't marked destructive");
      });
      await t.step("create_feature, then approve_spec", async () => {
        const r = await c.tool("create_feature", { description: "Show the cart count in the header" });
        if (r.structuredContent.id !== "FEAT-1") throw new Error(JSON.stringify(r.structuredContent).slice(0, 300));
        const f = await c.tool("get_feature", { id: "FEAT-1" });
        if (f.structuredContent.spec_approved !== false || !f.structuredContent.next) throw new Error(JSON.stringify(f.structuredContent).slice(0, 300));
        await c.tool("approve_spec", { id: "FEAT-1" });
      });
      await t.step("send_message and wait_for", async () => {
        await c.tool("send_message", { id: "FEAT-1", message: "Build the header count" });
        const w = await c.tool("wait_for", { ids: ["FEAT-1"], timeout_seconds: 60 });
        if (!w.structuredContent.met) throw new Error(JSON.stringify(w.structuredContent));
        const changes = await c.tool("get_changes", { id: "FEAT-1" });
        if (!changes.structuredContent.files.some((f) => f.path === "src/header.js")) throw new Error(JSON.stringify(changes.structuredContent));
        const diff = await c.tool("get_diff", { id: "FEAT-1" });
        if (!diff.content[0].text.includes("+export const header")) throw new Error(diff.content[0].text.slice(0, 300));
        const thread = await c.tool("read_thread", { id: "FEAT-1" });
        if (!thread.content[0].text.includes("Agent: Added the header count.")) throw new Error(thread.content[0].text.slice(0, 500));
      });
      await t.step("ship needs confirm", async () => {
        const r = await c.tool("ship", { id: "FEAT-1" }, { allowError: true });
        if (!r.isError || r.structuredContent.error.code !== "needs_confirm") throw new Error(JSON.stringify(r));
      });
      await t.step("all_work lists it and the app shows it", async () => {
        const all = await c.tool("all_work", {});
        if (!all.structuredContent.features.some((f) => f.id === "FEAT-1" && f.state === "done")) throw new Error(JSON.stringify(all.structuredContent).slice(0, 400));
        await t.goFeature("FEAT-1");
        await t.see("Build the header count", 15_000);
        await t.see("Added the header count.");
      });
    } finally {
      c.close();
    }
  },

  "Best of N and handoff from the terminal and over MCP": async (t) => {
    await t.open(t.fixture());
    t.scenario([
      { agent: "claude", mode: "edit", match: "attempt 1 of 2", edits: { "src/coupon.js": "export const coupon = (sum, pct) => sum * (1 - pct / 100);\n" }, text: "Added coupon()." },
      { agent: "codex", mode: "edit", match: "attempt 2 of 2", edits: { "src/coupon.js": "export function coupon(sum, pct) {\n  return Math.round(sum * (100 - pct)) / 100;\n}\n" }, text: "Added coupon() with rounding." },
      { agent: "codex", mode: "edit", match: "# Handoff", edits: { "src/coupon.test.js": "// tests\n" }, text: "Added the tests from the note." },
    ]);
    let lead;
    await t.step("threadline attempts start runs Claude Code and Codex side by side", async () => {
      lead = (await json(t, "feature", "new", "Add a coupon to the cart total", "--approve")).id;
      const v = await json(t, "attempts", "start", lead, "--agents", "claude,codex", "--prompt", "Add coupon(sum, pct) in src/coupon.js");
      const ids = v.groups[0].attempts.map((a) => `${a.id} ${a.agent}`);
      if (ids.join() !== "FEAT-2 claude_code,FEAT-3 codex") throw new Error(ids.join());
      await tl(t, "wait", "FEAT-2", "FEAT-3", "--timeout", "120");
      await t.until(async () => (await json(t, "attempts", lead)).groups[0].attempts.every((a) => a.checks && !a.checks.running), { timeout: 60_000, what: "each attempt's checks" });
      const out = await tl(t, "attempts", lead);
      for (const line of ["Attempts 1 · ready to pick", "FEAT-2 Claude Code · done · 1 files", "FEAT-3 Codex · done · 1 files", "checks passed"]) if (!out.stdout.includes(line)) throw new Error(`no "${line}" in: ${out.stdout}`);
      const diff = await tl(t, "attempts", "diff", "FEAT-3");
      if (!diff.stdout.includes("+  return Math.round(sum * (100 - pct)) / 100;")) throw new Error(diff.stdout.slice(0, 400));
    });
    const c = mcp(BIN, ["mcp"], { THREADLINE_SOCKET: t.client.sock }, t.repo);
    try {
      await t.step("get_attempts and pick_attempt over MCP, which needs confirm", async () => {
        await handshake(c);
        const g = await c.tool("get_attempts", { id: lead });
        if (g.structuredContent.groups[0].attempts.length !== 2) throw new Error(JSON.stringify(g.structuredContent).slice(0, 400));
        const no = await c.tool("pick_attempt", { id: lead, winner: "FEAT-3" }, { allowError: true });
        if (!no.isError || no.structuredContent.error.code !== "needs_confirm") throw new Error(JSON.stringify(no));
        const picked = await c.tool("pick_attempt", { id: lead, winner: "FEAT-3", confirm: true });
        if (picked.structuredContent.groups[0].winner !== "FEAT-3") throw new Error(JSON.stringify(picked.structuredContent).slice(0, 400));
        const changes = await c.tool("get_changes", { id: lead });
        if (!changes.structuredContent.files.some((f) => f.path === "src/coupon.js")) throw new Error(JSON.stringify(changes.structuredContent));
      });
      await t.step("hand_off drafts a note, then hands off with it", async () => {
        const draft = await c.tool("hand_off", { id: lead, agent: "codex" });
        if (!draft.content[0].text.includes("# Handoff: FEAT-1") || draft.structuredContent.to !== "codex") throw new Error(draft.content[0].text.slice(0, 400));
        const sent = await c.tool("hand_off", { id: lead, agent: "codex", note: `${draft.structuredContent.note}\n\nAdd tests for coupon().` });
        if (!sent.content[0].text.startsWith("Handed FEAT-1 off")) throw new Error(sent.content[0].text.slice(0, 300));
        await tl(t, "wait", lead, "--timeout", "60");
        if (!t.calls("codex").at(-1).prompt.includes("Add tests for coupon().")) throw new Error("Codex got the note");
      });
    } finally {
      c.close();
    }
    await t.step("threadline handoff --draft prints the note", async () => {
      const out = await tl(t, "handoff", lead, "--to", "claude", "--draft");
      for (const part of ["# Handoff: FEAT-1", "You (Claude Code) take over from Codex", "src/coupon.js"]) if (!out.stdout.includes(part)) throw new Error(`no "${part}" in: ${out.stdout}`);
    });
  },

  "Read the command reference as JSON": async (t) => {
    await t.open(t.fixture());
    await t.step("threadline help --json", async () => {
      const all = await json(t, "help");
      for (const name of ["feature new", "ship", "mcp", "guide", "wait"]) if (!all.commands.some((c) => c.name === name)) throw new Error(`no ${name}`);
      if (!all.errors.some((e) => e.code === "usage")) throw new Error("no error codes");
      const ship = await json(t, "ship", "--help");
      if (!ship.options.some((o) => o.name === "--merge")) throw new Error(JSON.stringify(ship));
    });
    await t.step("Errors carry a code and a fix", async () => {
      const bad = await tl(t, "fly", "--json", "--allow-fail");
      const v = JSON.parse(bad.stdout);
      if (bad.code !== 2 || v.ok || v.error.code !== "usage" || !v.error.fix) throw new Error(`fly: ${bad.code} ${bad.stdout}`);
      const missing = await tl(t, "feature", "show", "FEAT-99", "--json", "--allow-fail");
      const m = JSON.parse(missing.stdout);
      if (missing.code !== 1 || m.error.code !== "no_feature") throw new Error(`FEAT-99: ${missing.stdout}`);
    });
    await t.step("threadline guide is the manual", async () => {
      const { stdout } = await tl(t, "guide");
      if (!stdout.includes("# Driving Threadline from an agent") || !stdout.includes("needs_confirm")) throw new Error(stdout.slice(0, 200));
    });
  },
};
