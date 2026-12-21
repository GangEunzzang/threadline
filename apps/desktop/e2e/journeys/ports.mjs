import { execFile } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { connect, createServer } from "node:net";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { snap } from "../lib/showcase.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";
const MISSING = "Ports can't be listed without lsof";

/** Playwright's headless Chromium, so the Browser pane never starts the Chrome on this machine. */
function headlessChromium() {
  const roots = [process.env.PLAYWRIGHT_BROWSERS_PATH, join(homedir(), "Library", "Caches", "ms-playwright"), join(homedir(), ".cache", "ms-playwright")].filter(Boolean);
  for (const root of roots) {
    if (!existsSync(root)) continue;
    for (const d of readdirSync(root).filter((d) => d.startsWith("chromium_headless_shell-")).sort().reverse()) {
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

export const env = ({ journey }) => ({ THREADLINE_CHROME: headlessChromium(), ...(journey === MISSING ? { THREADLINE_LSOF: "/nonexistent/lsof" } : {}) });

function freePort() {
  return new Promise((resolve) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

const answers = (port) =>
  new Promise((resolve) => {
    const s = connect(port, "127.0.0.1");
    s.once("connect", () => (s.destroy(), resolve(true)));
    s.once("error", () => resolve(false));
  });

function tl(t, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo };
    execFile(BIN, args, { cwd: t.repo, env, timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 800))) : resolve(stdout)));
  });
}

const row = (t, port) => t.page.locator(`[data-port="${port}"]`);
const portsOf = async (t, id) => (await t.rpc("ports.get", { repo: t.repo, id })).items;

async function openPorts(t, id) {
  await t.goFeature(id);
  await t.tap(t.page.getByRole("button", { name: /^Ports/ }).first());
}

/** A shell in the feature folder that runs the fixture's server on `port`. */
async function serveFromTerminal(t, id, port) {
  const pane = await t.rpc("term.new", { repo: t.repo, id });
  await t.rpc("term.attach", { repo: t.repo, id, pane, cols: 120, rows: 32 });
  await t.until(async () => /[%$#>] *$/m.test((await t.rpc("term.read", { repo: t.repo, pane })).text.trimEnd() + " "), { what: "the shell prompt" });
  await t.rpc("term.write", { repo: t.repo, pane, data: `PORT=${port} node server.mjs\r` });
  await t.until(() => answers(port), { what: `the server on ${port}`, timeout: 20_000 });
}

export default {
  "See a feature's ports and stop one": async (t) => {
    const [previewPort, shellPort] = [await freePort(), await freePort()];
    await t.open(t.fixture("shop", { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test", preview: { command: `PORT=${previewPort} node server.mjs`, url: `http://localhost:${previewPort}` } } } }));
    let one;
    let two;
    await t.step("A feature runs a server from its terminal and its preview", async () => {
      one = await t.feature(SPEC);
      await serveFromTerminal(t, one.id, shellPort);
      await t.rpc("preview.start", { repo: t.repo, id: one.id });
      await t.until(() => answers(previewPort), { what: "the preview", timeout: 20_000 });
    });
    await t.step("Ports in the feature's header lists both with who started them", async () => {
      await openPorts(t, one.id);
      await t.see(row(t, shellPort), 15_000);
      await t.see(row(t, previewPort));
      const shell = await row(t, shellPort).innerText();
      const preview = await row(t, previewPort).innerText();
      if (!/Terminal/.test(shell) || !/node/.test(shell) || !/server\.mjs/.test(shell)) throw new Error(`the terminal's row says: ${shell}`);
      if (!/Preview/.test(preview)) throw new Error(`the preview's row says: ${preview}`);
      await t.see(t.page.getByRole("button", { name: /^Ports\s*2$/ }));
      const items = await portsOf(t, one.id);
      const mine = items.find((i) => i.port === shellPort);
      if (items.length !== 2 || mine?.started_by !== "terminal" || mine.owner !== null || !(mine.uptime_s >= 0)) throw new Error(`ports.get says ${JSON.stringify(items)}`);
      await snap(t, "ports-panel", async () => {
        await openPorts(t, one.id);
        await t.see(row(t, shellPort), 15_000);
        await row(t, shellPort).hover();
      });
    });
    await t.step("Copy the address", async () => {
      await row(t, shellPort).hover();
      await t.tap(row(t, shellPort).getByRole("button", { name: `Copy http://localhost:${shellPort}` }));
      await t.until(() => t.page.evaluate(() => window.__tl.copied), { what: "the copy" });
      const copied = await t.page.evaluate(() => window.__tl.copied);
      if (copied !== `http://localhost:${shellPort}`) throw new Error(`copied ${copied}`);
    });
    await t.step("Open in your browser asks the system, once, on the click", async () => {
      const before = await t.page.evaluate(() => window.__tl.opened.length);
      if (before !== 0) throw new Error("something was opened without a click");
      await t.tap(row(t, shellPort).getByRole("button", { name: `Open http://localhost:${shellPort} in your browser` }));
      const opened = await t.until(() => t.page.evaluate(() => (window.__tl.opened.length ? JSON.stringify(window.__tl.opened) : null)), { what: "the open" });
      if (!opened.includes(`http://localhost:${shellPort}`) || JSON.parse(opened).length !== 1) throw new Error(`opened ${opened}`);
    });
    await t.step("Another feature's preview wants the same port", async () => {
      two = await t.feature("Dark mode for the shop", { build: false });
      await t.rpc("preview.start", { repo: t.repo, id: two.id });
      await t.until(async () => (await t.rpc("ports.get", { repo: t.repo, id: two.id })).conflicts.length === 1, { what: "the conflict", timeout: 20_000 });
      const notice = `${two.id} couldn’t start on port ${previewPort}: ${one.id} is listening on it.`;
      await t.see(notice, 15_000);
      await snap(t, "ports-conflict", async () => {
        await openPorts(t, one.id);
        await t.see(notice, 15_000);
      });
    });
    await t.step("threadline ports prints them for scripts and agents", async () => {
      const out = JSON.parse(await tl(t, "ports", "--json"));
      const ports = out.result.items.map((i) => i.port).sort();
      if (!out.ok || JSON.stringify(ports) !== JSON.stringify([previewPort, shellPort].sort()) || out.result.conflicts[0]?.port !== previewPort) throw new Error(`threadline ports --json: ${JSON.stringify(out)}`);
      const text = await tl(t, "ports", one.id);
      if (!text.includes("2 ports open") || !text.includes(`http://localhost:${shellPort}`) || !text.includes("terminal") || !text.includes(`Conflict on ${previewPort}`)) throw new Error(`threadline ports printed:\n${text}`);
    });
    await t.step("All work says 2 ports open; the list covers every repository", async () => {
      await t.tap(t.page.getByRole("button", { name: /^All work/ }).first());
      await t.tap(t.page.getByRole("button", { name: "2 ports open" }));
      await t.see(t.page.getByRole("heading", { name: "2 ports open" }));
      await t.see(t.page.getByRole("button", { name: new RegExp(`^Open ${one.id}`) }));
      await t.see(row(t, shellPort));
      await snap(t, "ports-all", async () => {
        await t.page.keyboard.press("ControlOrMeta+Alt+KeyP");
        await t.see(row(t, shellPort), 15_000);
        await row(t, previewPort).hover();
      });
    });
    await t.step("Open in the Browser pane shows the page there", async () => {
      await openPorts(t, one.id);
      await row(t, shellPort).hover();
      await t.tap(row(t, shellPort).getByRole("button", { name: `Open http://localhost:${shellPort} in the Browser pane` }));
      await t.page.getByRole("img", { name: /The page in the browser/ }).waitFor({ timeout: 30_000 });
      const state = await t.rpc("agent_browser.get", { repo: t.repo, id: one.id });
      if (!JSON.stringify(state).includes(`localhost:${shellPort}`)) throw new Error(`the Browser pane is at ${JSON.stringify(state).slice(0, 300)}`);
      if ((await t.page.evaluate(() => window.__tl.opened.length)) !== 0) throw new Error("the system browser was opened too");
    });
    await t.step("Stop asks first, then ends the server", async () => {
      await openPorts(t, one.id);
      await row(t, shellPort).hover();
      await t.tap(row(t, shellPort).getByRole("button", { name: `Stop node on port ${shellPort}` }));
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog.getByText(`Stop node on port ${shellPort}?`));
      await t.see(dialog.getByText(new RegExp(`Started for ${one.id}`)));
      if (!(await answers(shellPort))) throw new Error("it stopped before the answer");
      await snap(t, "ports-stop", async () => {
        await openPorts(t, one.id);
        await row(t, shellPort).hover();
        await t.tap(row(t, shellPort).getByRole("button", { name: `Stop node on port ${shellPort}` }));
        await t.see(t.page.getByRole("dialog").getByText(`Stop node on port ${shellPort}?`));
      });
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: `Stop node on port ${shellPort}` }));
      await t.until(async () => !(await answers(shellPort)), { what: "the server to stop" });
      await row(t, shellPort).waitFor({ state: "detached", timeout: 15_000 });
    });
    await t.step("Stopping the preview's port stops the preview itself", async () => {
      await row(t, previewPort).hover();
      await t.tap(row(t, previewPort).getByRole("button", { name: `Stop node on port ${previewPort}` }));
      await t.see(t.page.getByRole("dialog").getByText(/It is the feature’s preview/));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: `Stop node on port ${previewPort}` }));
      await t.until(async () => !(await answers(previewPort)), { what: "the preview to stop" });
      await t.see("Nothing is listening", 15_000);
      const preview = await t.rpc("preview.get", { repo: t.repo, id: one.id });
      if (preview.process?.running) throw new Error("the preview still counts as running");
    });
  },

  "Nothing listening on a sparse repository": async (t) => {
    await t.open(t.fixture("pocket"));
    let f;
    await t.step("Ports on a feature with nothing running", async () => {
      f = await t.feature(SPEC, { build: false });
      await openPorts(t, f.id);
      await t.see("Nothing is listening", 15_000);
      await t.see("A server started from this feature’s terminal, preview, commands or agent shows here with its port.");
      const box = await t.page.getByRole("region", { name: "Nothing is listening" }).boundingBox();
      if (!box || box.y > 260) throw new Error(`the empty state sits at y=${box?.y}, not near the top`);
      await snap(t, "ports-empty", async () => {
        await openPorts(t, f.id);
        await t.see("Nothing is listening", 15_000);
      });
    });
    await t.step("All work shows no ports link; ⌘K still reaches Ports", async () => {
      await t.tap(t.page.getByRole("button", { name: /^All work/ }).first());
      await t.see(t.page.getByRole("heading", { name: /need|Nothing needs you|working/ }).first());
      if (await t.page.getByRole("button", { name: /ports? open/ }).count()) throw new Error("a ports link with nothing listening");
      await t.page.keyboard.press("ControlOrMeta+KeyK");
      await t.page.getByRole("combobox").or(t.page.getByRole("searchbox")).or(t.page.locator("input[type=text]")).first().fill("Ports");
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("heading", { name: "Ports", exact: true }));
      await t.see("Nothing is listening");
      await snap(t, "ports-all-empty", async () => {
        await t.page.keyboard.press("ControlOrMeta+Alt+KeyP");
        await t.see("Nothing is listening", 15_000);
      });
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.page.keyboard.press("ControlOrMeta+Alt+KeyP");
      await t.see("수신 중인 서버 없음", 15_000);
    });
  },

  [MISSING]: async (t) => {
    await t.open(t.fixture("pocket"));
    await t.step("Ports explains what is missing and offers to check again", async () => {
      const f = await t.feature(SPEC, { build: false });
      await openPorts(t, f.id);
      await t.see("Ports can’t be listed on this Mac", 15_000);
      await t.see(/Threadline reads listening ports with lsof/);
      await t.tap(t.page.getByRole("button", { name: "Check again" }));
      await t.see("Ports can’t be listed on this Mac");
      await snap(t, "ports-missing", async () => {
        await openPorts(t, f.id);
        await t.see("Ports can’t be listed on this Mac", 15_000);
      });
    });
  },
};
