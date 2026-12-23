import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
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


/** A page with one of everything the toolkit drives: checkboxes, drag and drop, files, dialogs, the clipboard, storage. */
const TOOLKIT = `<!doctype html><html><head><title>Pocket tools</title><meta name="viewport" content="width=device-width, initial-scale=1">
<style>body{font:14px system-ui;margin:24px} #bin{border:2px dashed #999;padding:16px;margin:8px 0} @media (prefers-color-scheme: dark){body{background:#111;color:#eee}}</style></head><body>
<h1>Pocket tools</h1>
<label><input type="checkbox" id="terms"> I agree</label>
<div id="dbl" tabindex="0">Double me</div>
<ul><li id="apples" draggable="true">Apples</li></ul>
<div id="bin">Drop here</div>
<label>Receipts <input type="file" id="file" multiple></label><p id="files"></p>
<a id="dl" href="/download">Export CSV</a>
<button id="hi" onclick="alert('Saved!')">Alert</button>
<button id="ask" onclick="document.getElementById('who').textContent = prompt('Your name?', 'Ada')">Ask</button><span id="who"></span>
<button id="copy" onclick="navigator.clipboard.writeText('ABC-123')">Copy code</button>
<input id="search" placeholder="Search budgets" data-testid="search" value="rent">
<p id="env"></p>
<script>
document.getElementById("dbl").ondblclick = (e) => (e.target.textContent = "Doubled");
document.getElementById("apples").ondragstart = (e) => e.dataTransfer.setData("text/plain", "Apples");
const bin = document.getElementById("bin");
bin.ondragover = (e) => e.preventDefault();
bin.ondrop = (e) => { e.preventDefault(); bin.textContent = "Dropped " + e.dataTransfer.getData("text/plain"); };
document.getElementById("file").onchange = (e) => (document.getElementById("files").textContent = [...e.target.files].map((f) => f.name).join(", "));
const env = () => (document.getElementById("env").textContent = innerWidth + "px " + (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light") + " " + (navigator.onLine ? "online" : "offline"));
addEventListener("resize", env); addEventListener("online", env); addEventListener("offline", env); matchMedia("(prefers-color-scheme: dark)").onchange = env; env();
</script></body></html>`;

async function serveToolkit() {
  const server = createServer((req, res) => {
    if (req.url === "/") res.writeHead(200, { "content-type": "text/html" }).end(TOOLKIT);
    else if (req.url === "/download") res.writeHead(200, { "content-type": "text/csv", "content-disposition": 'attachment; filename="budget.csv"' }).end("month,spent\nJan,140\n");
    else if (req.url === "/headers") res.writeHead(200, { "content-type": "text/html" }).end(`<!doctype html><title>Headers</title><p>team=${req.headers["x-team"] ?? "none"}</p>`);
    else if (req.url === "/private") {
      const auth = req.headers.authorization ?? "";
      const [user, pass] = Buffer.from(auth.replace("Basic ", ""), "base64").toString().split(":");
      if (user === "ada" && pass === "s3cret") res.writeHead(200, { "content-type": "text/html" }).end(`<!doctype html><title>Private</title><p>Welcome ${user}</p>`);
      else res.writeHead(401, { "www-authenticate": 'Basic realm="pocket"' }).end("no");
    } else res.writeHead(404).end("not found");
  });
  const port = await new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server.address().port)));
  return { url: `http://127.0.0.1:${port}/`, close: () => server.close() };
}

async function openPane(t, id) {
  await t.goFeature(id);
  await t.tap(t.page.getByRole("button", { name: "Browser", exact: true }));
}

const picture = (t) => t.page.getByRole("img", { name: /The page in the browser/ });

/** The shop's page with what a build tool would leave on it: which file and component drew the cart count. */
const SHOP_PAGE = `<!doctype html>
<html lang="en">
  <head><meta charset="UTF-8" /><title>Shop</title><style>body{font:15px system-ui;margin:32px}button{font:inherit;padding:8px 14px}</style></head>
  <body>
    <h1>Shop</h1>
    <p id="cart" data-component="CartCount" data-source-file="src/cart.js" data-source-line="1">Cart: 0 items</p>
    <button id="add">Add to cart</button>
    <ul><li>Milk</li><li>Eggs</li><li>Bread</li></ul>
    <script type="module">
      let n = 0;
      document.getElementById("add").onclick = () => (document.getElementById("cart").textContent = \`Cart: \${++n} items\`);
    </script>
  </body>
</html>
`;

/** The shop's server, answering pages as HTML so the preview can add its picker to them. */
const SHOP_SERVER = `import { createServer } from "node:http";
import { readFileSync } from "node:fs";

createServer((req, res) => {
  const file = req.url === "/" ? "index.html" : req.url.slice(1);
  try {
    const body = readFileSync(new URL(file, import.meta.url));
    res.writeHead(200, { "content-type": file.endsWith(".html") ? "text/html; charset=utf-8" : "text/plain" }).end(body);
  } catch {
    res.writeHead(404).end("not found");
  }
}).listen(Number(process.env.PORT ?? 4173));
`;

const surface = (t) => t.page.getByRole("button", { name: "Click an element of the page to pin a note to it" });
const notesList = (t) => t.page.getByRole("complementary", { name: "Notes" });

/** A note's row shows its actions on hover or focus. */
async function rowAction(t, note, name) {
  await notesList(t).locator(`[data-note="${note}"]`).hover();
  await t.tap(notesList(t).getByRole("button", { name }));
}

/** Where an element of the page is on the picture, from the page's own rectangle. */
async function onPicture(t, id, selector) {
  const r = JSON.parse((await tl(t, id, "browser", "eval", `JSON.stringify(document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect())`)).out);
  const img = await picture(t).boundingBox();
  return { x: ((r.x + r.width / 2) / 1280) * img.width, y: ((r.y + r.height / 2) / 800) * img.height };
}

/** Clicks an element on the picture while annotating and writes its note. */
async function pinNote(t, id, selector, label, words) {
  const at = await onPicture(t, id, selector);
  await surface(t).hover({ position: at });
  await t.see(t.page.locator("[data-note-outline]").getByText(label));
  await surface(t).click({ position: at });
  const field = t.page.getByRole("textbox", { name: `Note for ${label}` });
  await field.fill(words);
  await field.press("Enter");
  await t.see(notesList(t).getByText(words));
}

async function mcpCall(t, name, args) {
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
    const out = await ask(2, "tools/call", { name, arguments: args });
    return out.result.content[0].text;
  } finally {
    child.stdin.end();
  }
}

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

  "Pin notes on the page and send them to the agent": async (t) => {
    const port = await freePort();
    const config = { agent: "claude_code", checks: "npm test", preview: { command: `PORT=${port} node server.mjs`, url: `http://localhost:${port}` } };
    t.scenario([{ match: "notes on the running app", text: "Made the button primary and turned the count into a badge." }]);
    await t.open(t.fixture("shop", { files: { "threadline/config.json": config, "index.html": SHOP_PAGE } }));
    let f;
    await t.step("An agent opens the app in the Browser", async () => {
      f = await t.feature(SPEC, { build: false });
      await openPane(t, f.id);
      await says(t, f.id, ["browser", "open"], "Page: Shop");
      await picture(t).waitFor({ timeout: 20_000 });
    });
    await t.step("Annotate: hover outlines the element under the pointer", async () => {
      await t.tap(t.page.getByRole("button", { name: "Annotate", exact: true }));
      await t.see("Click an element to pin a note to it. Whoever is driving keeps driving. Esc to stop.");
      await t.see("Click any element of the app to pin a note to it.");
      await surface(t).hover({ position: await onPicture(t, f.id, "#add") });
      await t.see(t.page.locator("[data-note-outline]").getByText("#add “Add to cart”"));
    });
    await t.step("Click the button: the note box opens beside it", async () => {
      await surface(t).click({ position: await onPicture(t, f.id, "#add") });
      await t.see(t.page.getByRole("textbox", { name: "Note for #add “Add to cart”" }));
      await t.see("↵ to add · Esc to cancel");
    });
    await t.step("Write the note and press Enter", async () => {
      const field = t.page.getByRole("textbox", { name: "Note for #add “Add to cart”" });
      await field.fill("Make this the primary button");
      await field.press("Enter");
      await t.see(notesList(t).getByText("Make this the primary button"));
      await t.see(t.page.getByRole("button", { name: "Note 1", exact: true }).first());
      const shape = await picture(t).evaluate((img) => img.naturalWidth / img.naturalHeight);
      if (Math.abs(shape - 1280 / 800) > 0.01) throw new Error(`the live picture shows a piece of the page, not the window (${shape})`);
    });
    await t.step("A second note finds its source file", async () => {
      await pinNote(t, f.id, "#cart", "#cart “Cart: 0 items”", "Show the count as a badge");
      await t.see(notesList(t).getByText("src/cart.js:1"));
      await t.see(t.page.getByRole("button", { name: "Send 2 notes to the agent" }));
    });
    await t.step("Annotating doesn't take over from the agent", async () => {
      await says(t, f.id, ["browser", "click", "#add"], "Clicked #add");
      const state = await t.rpc("agent_browser.get", { repo: t.repo, id: f.id });
      if (state.you_control) throw new Error("annotating took over the browser");
    });
    await t.step("threadline browser notes", async () => {
      const out = await says(t, f.id, ["browser", "notes"], ["1. Make this the primary button", 'element: `#add` "Add to cart"', "2. Show the count as a badge", "source: `src/cart.js:1` (component CartCount)", "picture of it: "]);
      const shot = out.match(/picture of it: (.+\.png)/)?.[1];
      if (!shot || !existsSync(shot)) throw new Error(`no picture file in:\n${out}`);
      const json = JSON.parse((await tl(t, f.id, "browser", "notes", "--json")).out);
      if (json.result?.unsent !== 2 || json.result.notes[1].anchor.selector !== "#cart") throw new Error(JSON.stringify(json).slice(0, 400));
    });
    await t.step("Send 2 notes to the agent", async () => {
      await t.tap(t.page.getByRole("button", { name: "Send 2 notes to the agent" }));
      await t.see("Sent 2 to the agent. It marks each one resolved as it finishes.");
      await t.until(() => t.calls("claude").some((c) => c.prompt.includes("2 notes on the running app") && c.prompt.includes("`#add`") && c.prompt.includes("src/cart.js:1")), { what: "the agent to get both notes in one message" });
      await t.see(notesList(t).getByText("Sent to the agent"));
      await says(t, f.id, ["browser", "notes"], "No notes waiting");
    });
    await t.step("The agent resolves them, by command and over MCP", async () => {
      await t.idle(f.id);
      await says(t, f.id, ["browser", "notes", "resolve", "1"], "No notes waiting");
      const text = await mcpCall(t, "browser_notes", { id: f.id, resolve: [2], all: true });
      if (!text.includes("1. (resolved) Make this the primary button") || !text.includes("2. (resolved) Show the count as a badge")) throw new Error(text);
      await t.tap(notesList(t).getByRole("button", { name: "Show 2 resolved" }));
      await t.see(notesList(t).getByText("Make this the primary button"));
    });
    await t.step("Notes in dark", async () => {
      await t.theme("dark");
      await openPane(t, f.id);
      await picture(t).waitFor({ timeout: 20_000 });
      await t.tap(notesList(t).getByRole("button", { name: "Show 2 resolved" }));
      await rowAction(t, 2, "Reopen note 2");
      await t.see(t.page.getByRole("button", { name: "Send 1 note to the agent" }));
      await t.see(t.page.getByRole("button", { name: "Note 2", exact: true }).first());
    });
  },

  "Annotate the preview": async (t) => {
    const port = await freePort();
    const config = { agent: "claude_code", checks: "npm test", preview: { command: `PORT=${port} node server.mjs`, url: `http://localhost:${port}` } };
    await t.open(t.fixture("shop", { files: { "threadline/config.json": config, "index.html": SHOP_PAGE, "server.mjs": SHOP_SERVER } }));
    let f;
    const app = () => t.page.frameLocator('iframe[title^="Preview of"]');
    await t.step("Start the preview", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Preview", exact: true }));
      await t.tap(t.page.getByRole("button", { name: "Start preview" }));
      await app().getByRole("button", { name: "Add to cart" }).waitFor({ timeout: 30_000 });
    });
    await t.step("⌘⇧A turns on Annotate", async () => {
      await t.page.keyboard.press("ControlOrMeta+Shift+a");
      await t.see(t.page.getByRole("button", { name: "Stop annotating" }));
      await t.see("Click an element to pin a note to it. Esc to stop.");
    });
    await t.step("Click an element of the app and write a note", async () => {
      await app().locator("#cart").click();
      const field = t.page.getByRole("textbox", { name: "Note for #cart “Cart: 0 items”" });
      await t.see(t.page.getByText("CartCount", { exact: true }));
      await field.fill("Show the count as a badge");
      await field.press("Enter");
      await t.see(notesList(t).getByText("Show the count as a badge"), 20_000);
      await t.see(notesList(t).getByText("src/cart.js:1"));
      await app().locator("div[data-threadline-picker]", { hasText: /^1$/ }).waitFor();
    });
    await t.step("Annotate stays on for the next one; Esc in the box cancels it", async () => {
      await app().getByRole("listitem").filter({ hasText: "Eggs" }).click();
      const field = t.page.getByRole("textbox", { name: "Note for li:nth-of-type(2) “Eggs”" });
      await field.press("Escape");
      await field.waitFor({ state: "detached" });
      await app().getByRole("listitem").filter({ hasText: "Bread" }).click();
      const next = t.page.getByRole("textbox", { name: "Note for li:nth-of-type(3) “Bread”" });
      await next.fill("Bread is out of stock; grey it out");
      await next.press("Enter");
      await t.see(t.page.getByRole("button", { name: "Send 2 notes to the agent" }), 20_000);
    });
    await t.step("Stop annotating: the app takes clicks again and the pins stay", async () => {
      await t.tap(t.page.getByRole("button", { name: "Stop annotating" }));
      await app().getByRole("button", { name: "Add to cart" }).click();
      await app().getByText("Cart: 1 items").waitFor();
      await app().locator("div[data-threadline-picker]", { hasText: /^2$/ }).waitFor();
      const list = await t.rpc("app_notes.get", { repo: t.repo, id: f.id });
      if (list.unsent !== 2 || list.notes[0].surface !== "preview" || !list.notes[0].anchor.url.startsWith(`http://localhost:${port}`)) throw new Error(JSON.stringify(list).slice(0, 500));
    });
    await t.step("Delete a note, and the rest are still there after a reload", async () => {
      await rowAction(t, 2, "Delete note 2");
      await t.see(t.page.getByRole("button", { name: "Send 1 note to the agent" }));
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Preview", exact: true }));
      await t.see(notesList(t).getByText("Show the count as a badge"), 20_000);
    });
    await t.step("Preview notes in dark", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Preview", exact: true }));
      await t.see(notesList(t).getByText("Show the count as a badge"), 20_000);
      await app().locator("div[data-threadline-picker]", { hasText: /^1$/ }).waitFor({ timeout: 20_000 });
    });
  },

  "Annotate a sparse app with no preview": async (t) => {
    const site = await serveBudget();
    try {
      await t.open(t.fixture("pocket"));
      let f;
      await t.step("An agent opens a page of the sparse app", async () => {
        f = await t.feature("Add a budget limit\nWarn when a month's spending goes over the limit.", { build: false });
        await openPane(t, f.id);
        await says(t, f.id, ["browser", "open", site.url], "Page: Pocket budget");
        await picture(t).waitFor({ timeout: 20_000 });
      });
      await t.step("⌘⇧A, then pin a note to the Save button", async () => {
        await t.page.keyboard.press("ControlOrMeta+Shift+a");
        await pinNote(t, f.id, "#f button", "button “Save”", "Disable Save until an amount is typed");
        await t.see(notesList(t).getByText("button “Save”"));
      });
      await t.step("A page that names no source file still gives the selector and a picture", async () => {
        const out = await says(t, f.id, ["browser", "notes"], ["1. Disable Save until an amount is typed", 'element: `#f > button` "Save"', "picture of it: "]);
        if (out.includes("source:")) throw new Error(`a source file was guessed:\n${out}`);
      });
      await t.step("The note is only pinned on its own page", async () => {
        await says(t, f.id, ["browser", "goto", `${site.url}about`], "Page: About Pocket");
        await t.until(async () => (await t.rpc("agent_browser.pins", { repo: t.repo, id: f.id })).length === 0, { what: "no pins on another page" });
        await t.see(notesList(t).getByText("On /"));
        await says(t, f.id, ["browser", "back"], "Page: Pocket budget");
        await t.see(t.page.getByRole("button", { name: "Note 1", exact: true }).first());
      });
      await t.step("Esc stops annotating; resolve and reopen from the list", async () => {
        await t.page.keyboard.press("Escape");
        await t.see(t.page.getByRole("button", { name: "Annotate", exact: true }));
        await rowAction(t, 1, "Resolve note 1");
        await t.see(notesList(t).getByRole("button", { name: "Show 1 resolved" }));
        await says(t, f.id, ["browser", "notes"], "No notes waiting");
        await says(t, f.id, ["browser", "notes", "reopen", "1"], "1. Disable Save until an amount is typed");
        await t.see(t.page.getByRole("button", { name: "Send 1 note to the agent" }));
      });
      await t.step("Sparse app notes in dark", async () => {
        await t.theme("dark");
        await openPane(t, f.id);
        await picture(t).waitFor({ timeout: 20_000 });
        await t.see(t.page.getByRole("button", { name: "Send 1 note to the agent" }));
      });
    } finally {
      site.close();
    }
  },

  "An agent uses the whole browser toolkit": async (t) => {
    const site = await serveToolkit();
    try {
      await t.open(t.fixture("pocket"));
      let f;
      await t.step("Open the toolkit page", async () => {
        f = await t.feature("Export budgets\nLet people download and upload receipts.", { build: false });
        await openPane(t, f.id);
        await says(t, f.id, ["browser", "open", site.url], "Page: Pocket tools");
        await picture(t).waitFor({ timeout: 20_000 });
      });
      await t.step("find, dblclick, get, is", async () => {
        const out = await says(t, f.id, ["browser", "find", "text", "Double me"], "1 matching text");
        const ref = out.match(/\[ref=(e\d+)\]/)[1];
        await says(t, f.id, ["browser", "dblclick", ref], "Double-clicked");
        await says(t, f.id, ["browser", "get", "text", "#dbl"], "Doubled");
        await says(t, f.id, ["browser", "find", "role", "button", "--name", "Copy"], 'button "Copy code"');
        await says(t, f.id, ["browser", "find", "placeholder", "Search"], "[ref=e");
        await says(t, f.id, ["browser", "find", "testid", "search"], "[ref=e");
        await says(t, f.id, ["browser", "get", "attr", "#dl", "href"], "/download");
        await says(t, f.id, ["browser", "is", "visible", "#hi"], "is visible");
        await says(t, f.id, ["browser", "is", "visible", "#nothing"], "is not visible");
      });
      await t.step("check, focus, clear, highlight, mouse", async () => {
        await says(t, f.id, ["browser", "check", "#terms"], "Checked");
        await says(t, f.id, ["browser", "check", "#terms"], "already checked");
        await says(t, f.id, ["browser", "is", "checked", "#terms"], "is checked");
        await says(t, f.id, ["browser", "uncheck", "#terms"], "Unchecked");
        await says(t, f.id, ["browser", "focus", "#search"], "Focused");
        await says(t, f.id, ["browser", "is", "focused", "#search"], "is focused");
        await says(t, f.id, ["browser", "clear", "#search"], "Cleared");
        await says(t, f.id, ["browser", "get", "value", "#search"], "");
        await says(t, f.id, ["browser", "highlight", "#bin"], "Highlighted");
        await says(t, f.id, ["browser", "mouse", "move", "100", "100"], "Mouse move at 100, 100");
        await says(t, f.id, ["browser", "scrollintoview", "#copy"], "Scrolled");
      });
      await t.step("Drag and drop", async () => {
        await says(t, f.id, ["browser", "drag", "#apples", "#bin"], "Dragged");
        await says(t, f.id, ["browser", "wait", "--text", "Dropped Apples", "--timeout", "5"], "Saw text");
      });
      await t.step("Upload and download", async () => {
        const dir = join(t.work, "files");
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, "receipt.txt"), "40");
        writeFileSync(join(dir, "march.txt"), "12");
        await says(t, f.id, ["browser", "upload", "#file", join(dir, "receipt.txt"), join(dir, "march.txt")], "Put 2 files");
        await says(t, f.id, ["browser", "wait", "--text", "receipt.txt, march.txt", "--timeout", "5"], "Saw text");
        const out = join(t.work, "downloads");
        await says(t, f.id, ["browser", "download", "#dl", "--to", out], "Downloaded budget.csv");
        if (!readFileSync(join(out, "budget.csv"), "utf8").includes("Jan,140")) throw new Error("no csv");
        await t.see(t.page.getByRole("region", { name: "Downloads" }).getByText("budget.csv", { exact: true }));
      });
      await t.step("A dialog waits for an answer in the pane", async () => {
        await says(t, f.id, ["browser", "click", "#hi"], ["The page opened an alert", '"Saved!"']);
        const r = await tl(t, f.id, "browser", "click", "#copy", "--allow-fail");
        if (r.code === 0 || !r.err.includes("Answer it first")) throw new Error(`clicked past the dialog: ${r.out}${r.err}`);
        await t.see(t.page.getByRole("alertdialog", { name: "The page asks" }).getByText("Saved!"));
      });
      await t.step("Answer it from the pane, then a prompt from the agent", async () => {
        await t.tap(t.page.getByRole("alertdialog").getByRole("button", { name: "OK" }));
        await t.until(async () => (await t.page.getByRole("alertdialog").count()) === 0, { what: "the dialog to close" });
        await says(t, f.id, ["browser", "click", "#ask"], "opened a prompt");
        await says(t, f.id, ["browser", "dialog", "accept", "Grace"], "Accepted the prompt");
        await says(t, f.id, ["browser", "get", "text", "#who"], "Grace");
      });
      await t.step("The page's own clipboard and storage", async () => {
        await says(t, f.id, ["browser", "click", "#copy"], "Clicked");
        await says(t, f.id, ["browser", "clipboard"], "ABC-123");
        await says(t, f.id, ["browser", "clipboard", "write", "XYZ-9"], "Put 5 characters");
        await says(t, f.id, ["browser", "eval", "navigator.clipboard.readText()"], "XYZ-9");
        await says(t, f.id, ["browser", "storage", "local", "set", "theme", "dark"], "Set theme in localStorage");
        await says(t, f.id, ["browser", "storage", "local", "get", "theme"], "dark");
        await says(t, f.id, ["browser", "storage", "session", "list"], "sessionStorage is empty");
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
          const names = (await ask(2, "tools/list", {})).result.tools.map((x) => x.name);
          for (const n of ["browser_dblclick", "browser_check", "browser_drag", "browser_upload", "browser_download", "browser_get", "browser_is", "browser_find", "browser_emulate", "browser_auth", "browser_clipboard", "browser_dialog", "browser_storage", "browser_profile", "browser_mouse", "browser_highlight"])
            if (!names.includes(n)) throw new Error(`${n} missing`);
          const found = await ask(3, "tools/call", { name: "browser_find", arguments: { id: f.id, by: "label", value: "I agree" } });
          if (!found.result.content[0].text.includes("checkbox")) throw new Error(JSON.stringify(found.result).slice(0, 400));
          const checked = await ask(4, "tools/call", { name: "browser_check", arguments: { id: f.id, target: "#terms", checked: true } });
          if (!checked.result.content[0].text.includes("Checked")) throw new Error(JSON.stringify(checked.result).slice(0, 400));
        } finally {
          child.stdin.end();
        }
      });
      await t.step("Activity names every command", async () => {
        const log = t.page.getByRole("region", { name: "Activity" });
        for (const v of [/Double-clicked/, /Dragged/, /Uploaded to/, /Downloaded/, /Answered/]) await t.see(log.getByText(v).first());
      });
      await t.step("Toolkit in dark", async () => {
        await t.theme("dark");
        await openPane(t, f.id);
        await picture(t).waitFor({ timeout: 20_000 });
        await t.see(t.page.getByRole("region", { name: "Downloads" }));
      });
    } finally {
      site.close();
    }
  },

  "Profiles and devices with keychain secrets": async (t) => {
    const site = await serveToolkit();
    try {
      await t.open(t.fixture("pocket"));
      let f;
      await t.step("Browser setup shows before a page is open", async () => {
        f = await t.feature("Sign in as an admin\nCheck the admin pages.", { build: false });
        await openPane(t, f.id);
        await t.see(t.page.getByRole("region", { name: "Browser setup" }));
        await t.see(t.page.getByRole("combobox", { name: "Profile" }));
        await t.see(t.page.getByRole("checkbox", { name: "Start with the preview’s cookies" }));
      });
      await t.step("Make an admin profile and switch to it", async () => {
        await says(t, f.id, ["browser", "open", site.url], "Pocket tools");
        await says(t, f.id, ["browser", "storage", "local", "set", "who", "default-user"], "Set who");
        await says(t, f.id, ["browser", "profile", "create", "Admin"], "Made the admin profile");
        await says(t, f.id, ["browser", "profile", "use", "admin"], ["Switched to the admin profile", "Pocket tools"]);
        await says(t, f.id, ["browser", "storage", "local", "get", "who"], "who isn't set");
        await says(t, f.id, ["browser", "profile", "list"], ["* admin", "default"]);
        await t.until(async () => (await t.page.getByRole("combobox", { name: "Profile" }).inputValue()) === "admin", { what: "the profile picker to follow" });
      });
      await t.step("Clone and delete a profile", async () => {
        await says(t, f.id, ["browser", "profile", "clone", "admin-copy"], "Copied admin into a new profile, admin-copy");
        await says(t, f.id, ["browser", "profile", "delete", "admin-copy"], "Deleted the admin-copy profile");
        const r = await tl(t, f.id, "browser", "profile", "delete", "default", "--allow-fail");
        if (r.code === 0) throw new Error("deleted the default profile");
      });
      await t.step("Headers and HTTP sign-in stay out of logs", async () => {
        const h = await says(t, f.id, ["browser", "set", "headers", '{"X-Team":"blue-team-secret"}'], "sends X-Team");
        if (h.includes("blue-team-secret")) throw new Error("the reply showed the header value");
        await says(t, f.id, ["browser", "goto", `${site.url}headers`], "Headers");
        await says(t, f.id, ["browser", "get", "text", "p"], "team=blue-team-secret");
        const c = await says(t, f.id, ["browser", "set", "credentials", "ada", "s3cret"], "HTTP sign-in");
        if (c.includes("s3cret")) throw new Error("the reply showed the password");
        await says(t, f.id, ["browser", "goto", `${site.url}private`], "Private");
        await says(t, f.id, ["browser", "get", "text", "p"], "Welcome ada");
        const panel = t.page.locator("main");
        await t.see(t.page.getByText(/In the keychain: X-Team, HTTP sign-in/));
        const text = await panel.innerText();
        if (text.includes("blue-team-secret") || text.includes("s3cret")) throw new Error("a secret shows in the pane");
        await says(t, f.id, ["browser", "set", "headers", "--clear"], "No extra headers");
        await says(t, f.id, ["browser", "set", "credentials", "--clear"], "Removed the HTTP sign-in");
        await says(t, f.id, ["browser", "goto", site.url], "Pocket tools");
      });
      await t.step("Emulate a phone, dark mode and offline", async () => {
        await says(t, f.id, ["browser", "device", "iphone-16"], "Now emulating iphone-16 (393 × 852)");
        await says(t, f.id, ["browser", "eval", "innerWidth + ' ' + navigator.maxTouchPoints"], "393 5");
        await says(t, f.id, ["browser", "media", "dark"], "colour scheme dark");
        await says(t, f.id, ["browser", "offline", "on"], "offline now");
        await says(t, f.id, ["browser", "get", "text", "#env"], "393px dark offline");
        await t.until(async () => (await t.page.getByRole("combobox", { name: "Device" }).inputValue()) === "iphone-16", { what: "the device picker to follow" });
        await t.see(t.page.getByRole("checkbox", { name: "Offline", checked: true }));
      });
      await t.step("The person changes the device in the pane", async () => {
        await says(t, f.id, ["browser", "offline", "off"], "online again");
        await t.page.getByRole("combobox", { name: "Device" }).selectOption("ipad-air");
        await t.until(async () => (await tl(t, f.id, "browser", "device")).out.includes("ipad-air"), { what: "the tablet size" });
        await t.page.getByRole("combobox", { name: "Colour scheme" }).selectOption("");
        await t.until(async () => (await tl(t, f.id, "browser", "get", "text", "#env")).out.includes("light"), { what: "the system colour scheme" });
      });
      await t.step("Phone in dark", async () => {
        await says(t, f.id, ["browser", "device", "pixel-9"], "pixel-9");
        await t.theme("dark");
        await openPane(t, f.id);
        await picture(t).waitFor({ timeout: 20_000 });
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

