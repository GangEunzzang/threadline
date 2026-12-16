import { execFile, spawn } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { createServer } from "node:http";
import { createServer as netServer } from "node:net";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

/** Playwright's headless Chromium, so the journey never starts the Chrome on this Mac. */
function headlessChromium() {
  const roots = [process.env.PLAYWRIGHT_BROWSERS_PATH, join(homedir(), "Library", "Caches", "ms-playwright"), join(homedir(), ".cache", "ms-playwright")].filter(Boolean);
  for (const root of roots) {
    if (!existsSync(root)) continue;
    const shells = readdirSync(root).filter((d) => d.startsWith("chromium_headless_shell-")).sort().reverse();
    for (const d of shells) {
      for (const sub of readdirSync(join(root, d))) {
        for (const name of ["chrome-headless-shell", "headless_shell"]) {
          const p = join(root, d, sub, name);
          if (existsSync(p)) return p;
        }
      }
    }
  }
  return "";
}

export const env = ({ journey }) => ({ THREADLINE_CHROME: journey === "No browser to drive" ? "/nonexistent/chrome" : headlessChromium() });

/** The `threadline` command as an agent inside the feature runs it. */
function tl(t, id, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo, THREADLINE_FEATURE: id };
    execFile(BIN, args.filter((a) => a !== "--allow-fail"), { cwd: t.repo, env, timeout: 120_000 }, (err, stdout, stderr) => {
      if (err && !args.includes("--allow-fail")) reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 800)));
      else resolve({ out: stdout, err: stderr, code: err?.code ?? 0 });
    });
  });
}

async function says(t, id, args, expected) {
  const r = await tl(t, id, ...args);
  for (const e of [expected].flat()) if (!r.out.includes(e)) throw new Error(`threadline ${args.join(" ")} printed:\n${r.out}`);
  return r.out;
}

async function freePort() {
  return await new Promise((resolve) => {
    const s = netServer().listen(0, () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

/** A small budgeting page the sparse fixture's agent tests, served by the journey. */
const BUDGET = `<!doctype html><html><head><title>Pocket budget</title></head><body>
<h1>Pocket</h1>
<form id="f"><label>Amount <input id="amount" inputmode="decimal"></label>
<label>Category <select id="cat"><option>Food</option><option>Rent</option><option>Travel</option></select></label>
<button>Save</button></form>
<p id="out"></p><a href="/about">About</a>
<script>
document.getElementById("f").onsubmit = (e) => {
  e.preventDefault();
  const n = Number(document.getElementById("amount").value);
  document.getElementById("out").textContent = "Saved " + n + " to " + document.getElementById("cat").value;
  if (n > 100) console.error("Over budget by " + (n - 100));
  fetch("/api/sync").catch(() => {});
};
</script></body></html>`;

async function serveBudget() {
  const server = createServer((req, res) => {
    if (req.url === "/") res.writeHead(200, { "content-type": "text/html" }).end(BUDGET);
    else if (req.url === "/about") res.writeHead(200, { "content-type": "text/html" }).end("<!doctype html><title>About Pocket</title><h1>About Pocket</h1><a href='/'>Back</a>");
    else res.writeHead(404).end("not found");
  });
  const port = await new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server.address().port)));
  return { url: `http://127.0.0.1:${port}/`, close: () => server.close() };
}

async function openPane(t, id) {
  await t.goFeature(id);
  await t.tap(t.page.getByRole("button", { name: "Browser", exact: true }));
}

const picture = (t) => t.page.getByRole("img", { name: /The page in the browser/ });

export default {
  "An agent drives the app from the command line": async (t) => {
    const port = await freePort();
    await t.open(t.fixture("shop", { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test", preview: { command: `PORT=${port} node server.mjs`, url: `http://localhost:${port}` } } } }));
    let f;
    await t.step("Open the feature's Browser", async () => {
      f = await t.feature(SPEC, { build: false });
      await openPane(t, f.id);
      await t.see("Your app isn’t running");
      await t.see(t.page.getByRole("button", { name: "Start preview and open" }));
    });
    await t.step("threadline browser open starts the preview", async () => {
      await says(t, f.id, ["browser", "open"], ["Opened http://localhost:", "Page: Shop"]);
      await picture(t).waitFor({ timeout: 20_000 });
      await t.see("Agent is driving");
    });
    await t.step("threadline browser snapshot", async () => {
      await says(t, f.id, ["browser", "snapshot"], ['heading "Shop" [level=1]', 'button "Add to cart" [ref=e1]', "text \"Cart: 0 items\""]);
    });
    await t.step("Click by ref and wait for the text", async () => {
      await says(t, f.id, ["browser", "click", "e1"], 'Clicked button "Add to cart"');
      await says(t, f.id, ["browser", "click", "#add"], "Clicked #add");
      await says(t, f.id, ["browser", "wait", "--text", "Cart: 2 items", "--timeout", "5"], 'Saw text "Cart: 2 items"');
      const json = JSON.parse((await tl(t, f.id, "browser", "eval", "document.getElementById('cart').textContent", "--json")).out);
      if (json.result?.data?.value !== "Cart: 2 items") throw new Error(JSON.stringify(json));
    });
    await t.step("Screenshot to a file", async () => {
      const out = join(t.work, "agent-shot.png");
      await says(t, f.id, ["browser", "screenshot", out], `to ${out}`);
      if (!existsSync(out)) throw new Error("no screenshot file");
    });
    await t.step("The pane logs what the agent did", async () => {
      const log = t.page.getByRole("region", { name: "Activity" });
      await t.see(log.getByText("#add"));
      await t.see(log.getByText('button "Add to cart"'));
      await t.see(log.getByText(/Ran JavaScript/));
    });
    await t.step("Take over", async () => {
      const box = JSON.parse((await tl(t, f.id, "browser", "eval", "JSON.stringify(document.getElementById('add').getBoundingClientRect())")).out);
      await t.tap(t.page.getByRole("button", { name: "Take over", exact: true }));
      await t.see("You’re driving");
      const r = await tl(t, f.id, "browser", "click", "e1", "--allow-fail");
      if (r.code === 0 || !r.err.includes("took over")) throw new Error(`the agent still clicked: ${r.out}${r.err}`);
      await says(t, f.id, ["browser", "snapshot", "--interactive"], "Add to cart");
      const img = await picture(t).boundingBox();
      await picture(t).click({ position: { x: ((box.x + box.width / 2) / 1280) * img.width, y: ((box.y + box.height / 2) / 800) * img.height } });
      await t.until(async () => (await tl(t, f.id, "browser", "snapshot")).out.includes("Cart: 3 items"), { what: "the person's click to reach the page" });
    });
    await t.step("Hand back", async () => {
      await t.tap(t.page.getByRole("button", { name: "Hand back", exact: true }));
      await says(t, f.id, ["browser", "click", "e1"], "Clicked");
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Handed back to agents"));
    });
    await t.step("Over MCP", async () => {
      const child = spawn(BIN, ["mcp"], { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo }, stdio: ["pipe", "pipe", "pipe"] });
      let buf = "";
      const answers = new Map();
      child.stdout.on("data", (d) => {
        buf += d;
        let i;
        while ((i = buf.indexOf("\n")) >= 0) {
          const m = JSON.parse(buf.slice(0, i));
          buf = buf.slice(i + 1);
          answers.get(m.id)?.(m);
        }
      });
      const ask = (id, method, params) =>
        new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error(`no answer to ${method}`)), 60_000);
          answers.set(id, (m) => (clearTimeout(timer), resolve(m)));
          child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
        });
      try {
        await ask(1, "initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e", version: "1" } });
        child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
        const list = await ask(2, "tools/list", {});
        const names = list.result.tools.map((x) => x.name);
        for (const n of ["browser_open", "browser_snapshot", "browser_click", "browser_fill", "browser_console", "browser_wait", "browser_tabs", "browser_eval"]) if (!names.includes(n)) throw new Error(`${n} missing`);
        const snap = await ask(3, "tools/call", { name: "browser_snapshot", arguments: { id: f.id, interactive: true } });
        if (!snap.result.content[0].text.includes('button "Add to cart" [ref=e1]')) throw new Error(JSON.stringify(snap.result).slice(0, 400));
        const tabs = await ask(4, "tools/call", { name: "browser_tabs", arguments: { id: f.id, action: "new", url: `localhost:${port}` } });
        if (!tabs.result.content[0].text.includes("Opened tab 2")) throw new Error(JSON.stringify(tabs.result).slice(0, 400));
      } finally {
        child.stdin.end();
      }
      await t.see(t.page.getByRole("tab", { name: /Shop/ }).nth(1));
    });
    await t.step("Browser in dark", async () => {
      await t.theme("dark");
      await openPane(t, f.id);
      await picture(t).waitFor({ timeout: 20_000 });
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText(/Opened a tab/));
    });
  },

  "Drive a sparse app with no preview": async (t) => {
    const site = await serveBudget();
    try {
      await t.open(t.fixture("pocket"));
      let f;
      await t.step("Browser shows how to start", async () => {
        f = await t.feature("Add a budget limit\nWarn when a month's spending goes over the limit.", { build: false });
        await openPane(t, f.id);
        await t.see("No preview set up");
        await t.see(t.page.getByRole("button", { name: "Open Repository setup" }));
      });
      await t.step("The agent opens the app and fills the form", async () => {
        await says(t, f.id, ["browser", "open", site.url], "Page: Pocket budget");
        await says(t, f.id, ["browser", "snapshot", "--interactive"], ['textbox "Amount" [ref=e1]', 'combobox "Category"', 'options: "Food", "Rent", "Travel"', 'button "Save" [ref=e3]']);
        await says(t, f.id, ["browser", "fill", "e1", "140"], 'Filled textbox "Amount": "140"');
        await says(t, f.id, ["browser", "select", "e2", "Travel"], 'Selected "Travel"');
        await says(t, f.id, ["browser", "press", "Enter", "e1"], ["Pressed Enter", "1 new console error: Over budget by 40"]);
        await says(t, f.id, ["browser", "wait", "--text", "Saved 140 to Travel"], "Saw text");
      });
      await t.step("Console and network errors", async () => {
        await says(t, f.id, ["browser", "console", "--errors"], "[error] Over budget by 40");
        await says(t, f.id, ["browser", "network"], "GET 404 http://127.0.0.1:");
      });
      await t.step("Navigate, go back, and the pane follows", async () => {
        await says(t, f.id, ["browser", "click", "a[href='/about']"], "Page: About Pocket");
        await says(t, f.id, ["browser", "back"], "Page: Pocket budget");
        await picture(t).waitFor({ timeout: 20_000 });
        await t.see(t.page.getByRole("button", { name: "Forward" }));
        const address = t.page.getByRole("textbox", { name: "Address" });
        await t.until(async () => (await address.inputValue()) === site.url, { what: "the address bar to follow" });
      });
      await t.step("eval refuses other sites", async () => {
        await tl(t, f.id, "browser", "goto", "about:blank");
        const r = await tl(t, f.id, "browser", "eval", "1+1", "--allow-fail");
        if (r.code === 0 || !r.err.includes("only on the app you're building")) throw new Error(`eval ran: ${r.out}${r.err}`);
        await says(t, f.id, ["browser", "back"], "Pocket budget");
      });
      await t.step("Sparse app in dark", async () => {
        await t.theme("dark");
        await openPane(t, f.id);
        await picture(t).waitFor({ timeout: 20_000 });
        await t.see(t.page.getByRole("region", { name: "Activity" }).getByText(/Selected in/));
      });
    } finally {
      site.close();
    }
  },

  "No browser to drive": async (t) => {
    await t.open(t.fixture("pocket"));
    let f;
    await t.step("Ask-and-fix card", async () => {
      f = await t.feature("Add a budget limit", { build: false });
      await openPane(t, f.id);
      await t.see("No browser for agents to drive");
      await t.see(t.page.getByRole("button", { name: "Install headless Chromium" }));
    });
    await t.step("The agent is told what to do", async () => {
      const r = await tl(t, f.id, "browser", "open", "localhost:3000", "--allow-fail");
      if (r.code === 0 || !r.err.includes("npx -y playwright@latest install --only-shell chromium")) throw new Error(`open: ${r.out}${r.err}`);
    });
    await t.step("Card in dark", async () => {
      await t.theme("dark");
      await openPane(t, f.id);
      await t.see("No browser for agents to drive");
    });
  },
};

