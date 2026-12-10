import { execFile } from "node:child_process";
import { existsSync, lstatSync } from "node:fs";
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

export default {
  "Install the command-line tool": async (t) => {
    const link = join(t.work, "cli-bin", "threadline");
    await t.step("Settings → Command line", async () => {
      await t.open(t.fixture());
      await t.nav("Settings");
      const h = t.page.getByRole("heading", { name: "Command line", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      await t.see(t.page.getByText(/Not installed\. Install puts it at .*cli-bin\/threadline/).first());
    });
    await t.step("Install it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install command-line tool" }));
      await t.see(t.page.getByText(/Installed at .*cli-bin\/threadline/).first());
      await t.see(t.page.getByText(/isn’t on your PATH/).first());
      if (!existsSync(link) || !lstatSync(link).isSymbolicLink()) throw new Error(`no link at ${link}`);
    });
    await t.step("Command line in dark", async () => {
      await t.theme("dark");
      const h = t.page.getByRole("heading", { name: "Command line", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(t.page.getByText(/Installed at/).first());
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Command line", exact: true }) }).getByRole("button", { name: "Remove" }));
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

  "The command starts the background service when none runs": async (t) => {
    const dir = join(t.work, "cli-own");
    const env = { ...process.env, THREADLINE_DATA_DIR: dir, HOME: join(t.work, "home"), THREADLINE_PATH_READY: "1", THREADLINE_KEYCHAIN: "dev.threadline.e2e" };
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
};
