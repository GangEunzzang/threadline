import { execFile, spawn } from "node:child_process";
import { mkdirSync, renameSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { lookAtChecks, lookAway, notifications, watchedPrs } from "../lib/checks.mjs";
import { agentHomes, collectWithHooks, outsideHistory, savedSession } from "../lib/outside.mjs";
import { REVIEW_PACKS } from "../lib/reviewPacks.mjs";
import { costlyFeature } from "../lib/costs.mjs";

/** Two repositories with work in each: the shop has a spec waiting on you, the pocket app has a feature the agent built. */
async function twoRepos(t) {
  const shop = t.fixture("shop");
  const pocket = t.fixture("pocket");
  const [, pocketInfo] = await t.openAll([shop, pocket]);
  const waiting = await t.rpc("feature.create", { repo: t.repo, description: "Show the cart count in the header\nCustomers see how many items are in the cart." });
  const built = await t.rpc("feature.create", { repo: pocketInfo.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
  await t.rpc("spec.approve", { repo: pocketInfo.path, id: built.id });
  await t.rpc("message.send", { repo: pocketInfo.path, id: built.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
  await t.until(async () => {
    const f = await t.rpc("feature.get", { repo: pocketInfo.path, id: built.id });
    return f.last_run && !f.last_run.running ? f : null;
  }, { timeout: 30_000, what: "the pocket build to finish" });
  return { pocket: pocketInfo, waiting, built };
}

const main = (t) => t.page.locator("main");

/** With WORK_SHOTS=<folder>: the page on screen in Korean, at 1440×900 in Solarized dark and 1728×1084 in light, then back as it was. */
async function shots(t, name, view) {
  const dir = process.env.WORK_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  const size = t.page.viewportSize();
  const look = async (lang, theme) => {
    await t.page.evaluate(([repo, lang, theme, view]) => {
      localStorage.setItem("threadline.lang", lang);
      localStorage.setItem("threadline.theme", theme);
      if (view) localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(view));
    }, [t.repo, lang, theme, view]);
    await t.page.reload();
    await t.page.locator("aside nav button").first().waitFor();
    await main(t).locator("h1, h2").first().waitFor();
    await t.page.waitForLoadState("networkidle");
    await t.until(async () => (await main(t).locator('[class*="skeleton" i], [aria-busy=true]').count()) === 0, { what: "the page to finish loading" });
  };
  for (const [width, height, theme] of [[1440, 900, "solarized-dark"], [1728, 1084, "light"]]) {
    await t.page.setViewportSize({ width, height });
    await look("ko", theme);
    await t.page.screenshot({ path: join(dir, `${name}-${width}-${theme}.png`), animations: "disabled" });
  }
  await t.page.setViewportSize(size);
  await look("en", "light");
}

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const cliEnv = (t) => {
  const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
  for (const k of ["THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_PANE"]) delete env[k];
  return env;
};
const tl = (t, ...args) => new Promise((resolve, reject) => execFile(BIN, args, { cwd: t.repo, env: cliEnv(t), timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 600))) : resolve(stdout))));

/** One tool call of `threadline mcp`, the way an MCP client makes it. */
function mcpTool(t, name, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(BIN, ["mcp"], { env: cliEnv(t), cwd: t.repo, stdio: ["pipe", "pipe", "ignore"] });
    const timer = setTimeout(() => (child.kill(), reject(new Error(`no answer to ${name}`))), 30_000);
    let buf = "";
    child.stdout.on("data", (d) => {
      buf += d;
      for (let i = buf.indexOf("\n"); i >= 0; i = buf.indexOf("\n")) {
        const msg = JSON.parse(buf.slice(0, i));
        buf = buf.slice(i + 1);
        if (msg.id === 1) {
          child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
          child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/call", params: { name, arguments: args } }) + "\n");
        } else if (msg.id === 2) {
          clearTimeout(timer);
          child.stdin.end();
          resolve(msg.result);
        }
      }
    });
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e", version: "1" } } }) + "\n");
  });
}

const day = (ms) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
/** The last three days as a custom range, so a run just after midnight on a Monday reads the same. */
const lately = () => ({ from: day(Date.now() - 2 * 86_400_000), to: day(Date.now()) });
const doc = (t) => main(t).getByRole("article", { name: "Report" });

async function openReport(t) {
  await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
  await t.tap(t.page.getByRole("button", { name: "Write a report" }));
  await t.tap(main(t).getByRole("tab", { name: "Custom" }));
  const { from, to } = lately();
  await main(t).getByLabel("From").fill(from);
  await main(t).getByLabel("to", { exact: true }).fill(to);
}

export default {
  "Write a report from the collected record": async (t) => {
    let feature;
    await t.step("A backend with collected work, a failing pull request and a Threadline feature", async () => {
      const repo = t.fixture("api");
      outsideHistory(t, repo);
      watchedPrs(t, [{ number: 14, title: "Retry failed exports", branch: "mina/eng-41-retry", state: "failed" }]);
      agentHomes(t);
      await t.open(repo);
      savedSession(t, t.repo);
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
      await t.until(async () => {
        const v = await t.rpc("capture.get", { repo: t.repo });
        return !v.collecting && v.collected_ms ? v : null;
      }, { timeout: 30_000, what: "history, pull requests and saved sessions to be read" });
      await lookAtChecks(t);
      t.scenario([{ mode: "edit", edits: { "app/health.py": "def health():\n    return {\"ok\": True}\n" }, text: "Added it.", result: "A health endpoint answers ok for the load balancer." }]);
      feature = await t.feature("Add a health endpoint\nThe load balancer needs something to ask.\n\n## Done when\n- GET /health answers ok");
    });
    await t.step("Write a report from All work: done, in progress and next, by issue", async () => {
      await openReport(t);
      await t.see(doc(t).getByRole("heading", { level: 1, name: /^Work report · / }), 15_000);
      // The report fills in as the features, the collected threads and the pull requests arrive: read it once all of it is there.
      const parts = ["3 pull requests merged", "1 open", "Done", "ENG-41 Bulk export of orders", "Orders can be exported as CSV from a new route. The column order is fixed.", "#11", "#12", "ENG-52 fix: round order totals", "#13", "Straight on main", "In progress", `${feature.id} Add a health endpoint`, "A health endpoint answers ok for the load balancer.", "ENG-41 Retry failed exports", "#14", "Next", "#14 is open and its checks fail (unit)."];
      let text = "";
      await t.until(async () => {
        text = await doc(t).innerText();
        return parts.every((part) => text.includes(part));
      }, { what: "the report to hold every part" }).catch(() => {
        throw new Error(`the report lacks ${parts.filter((part) => !text.includes(part)).map((part) => `"${part}"`).join(", ")}:\n${text}`);
      });
      if (text.includes("## ") || text.includes("**")) throw new Error("Markdown marks show in the preview");
      if ((text.match(/Bulk export of orders/g) ?? []).length !== 2) throw new Error("ENG-41 is listed once, with its pull request under it");
    });
    await t.step("Copy it as Markdown, then as plain text", async () => {
      await t.tap(t.page.getByRole("button", { name: "Copy", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Copied" }));
      const md = await t.page.evaluate(() => window.__tl.copied);
      if (!md.startsWith("# Work report · ") || !md.includes("\n## Done\n\n") || !md.includes("- **ENG-41 Bulk export of orders** — Orders can be exported") || !md.includes("  - [#11](https://github.com/acme/orders-api/pull/11) Bulk export of orders (merged)")) throw new Error(md);
      await t.tap(main(t).getByRole("tab", { name: "Plain text" }));
      await t.see(main(t).getByLabel("The report as plain text"));
      await t.tap(t.page.getByRole("button", { name: "Copy", exact: true }));
      const plain = await t.until(async () => {
        const c = await t.page.evaluate(() => window.__tl.copied);
        return c !== md ? c : null;
      }, { what: "the plain text copy" });
      if (plain.includes("**") || plain.includes("](") || !plain.includes("\nDone\n----\n") || !plain.includes("- ENG-41 Bulk export of orders — ") || !plain.includes("  - #11 Bulk export of orders (merged)")) throw new Error(plain);
      if (!(await t.rpc("report.settings", { repo: t.repo })).last_ms) throw new Error("copying didn't remember where the report ended");
      await t.tap(main(t).getByRole("tab", { name: "Markdown" }));
    });
    await t.step("The template: a heading of your own, grouped by area, with commits; remembered", async () => {
      await t.tap(t.page.getByRole("button", { name: "Template" }));
      const panel = main(t).getByRole("region", { name: "Template" });
      await panel.getByLabel("Done").fill("Shipped");
      await panel.getByLabel("Done").press("Enter");
      await t.see(doc(t).getByRole("heading", { level: 2, name: "Shipped" }));
      await t.tap(panel.getByRole("radio", { name: "Area" }));
      await t.see(doc(t).getByRole("heading", { level: 3, name: "app/orders" }).first());
      await t.tap(panel.getByRole("switch", { name: "List commits" }));
      await t.see(doc(t).getByText("export orders as csv"));
      await t.page.reload();
      await openReport(t);
      await t.see(doc(t).getByRole("heading", { level: 2, name: "Shipped" }), 15_000);
      await t.see(doc(t).getByText("export orders as csv"));
      const saved = (await t.rpc("report.settings", { repo: t.repo })).template;
      if (saved.done !== "Shipped" || saved.group_by !== "area" || !saved.commits) throw new Error(JSON.stringify(saved));
      await t.tap(t.page.getByRole("button", { name: "Template" }));
    });
    await t.step("Polish wording: the agent's sentences are used only when nothing else changed", async () => {
      const { from, to } = lately();
      const before = (await t.rpc("report.get", { repo: t.repo, from, to })).markdown;
      const invented = before.replace("## Next", "- **ENG-99 Invented** — never happened\n\n## Next");
      t.scenario([{ match: "Rewrite the wording", once: true, edits: null, text: invented }, { match: "Rewrite the wording", edits: null, text: before.replace("Orders can be exported as CSV from a new route.", "You can now export orders as CSV.") }]);
      await t.tap(t.page.getByRole("button", { name: "Polish wording" }));
      await t.see(main(t).getByText(/The agent changed more than the wording, so its version wasn.t used\./), 30_000);
      if ((await doc(t).innerText()).includes("ENG-99")) throw new Error("an invented entry reached the report");
      await t.tap(t.page.getByRole("button", { name: "Polish wording" }));
      await t.see(doc(t).getByText(/You can now export orders as CSV\./), 30_000);
      await t.see(main(t).getByText("Wording polished by the agent. Facts and structure are unchanged."));
      await t.tap(main(t).getByRole("button", { name: "Undo" }));
      await t.see(doc(t).getByText(/Orders can be exported as CSV from a new route\./));
    });
    await t.step("The adopted thread shows once, as its feature", async () => {
      const adopted = await t.rpc("threads.adopt", { repo: t.repo, id: "issue:ENG-41" });
      const { from, to } = lately();
      const report = await t.rpc("report.get", { repo: t.repo, from, to });
      const all = [...report.done, ...report.doing];
      if (all.some((i) => i.key === "ENG-41") || !all.some((i) => i.key === adopted.id && i.prs.some((p) => p.number === 14))) throw new Error(JSON.stringify(all.map((i) => [i.key, i.prs.map((p) => p.number)])));
      const numbers = all.flatMap((i) => i.prs.map((p) => p.number));
      if (new Set(numbers).size !== numbers.length) throw new Error(`a pull request is listed twice: ${numbers}`);
    });
    await t.step("The report in dark", async () => {
      await t.theme("dark");
      await openReport(t);
      await t.see(doc(t).getByRole("heading", { level: 2, name: "Shipped" }), 15_000);
    });
    await t.step("threadline report and the work_report tool write the same report", async () => {
      const { from, to } = lately();
      const md = await tl(t, "report", "--from", from, "--to", to);
      if (!md.startsWith("# Work report · ") || !md.includes("## Next") || !md.includes("#14") || !md.includes("3 pull requests merged")) throw new Error(md);
      const plain = await tl(t, "report", "--from", from, "--to", to, "--plain");
      if (plain.includes("**") || !plain.includes("Next\n----")) throw new Error(plain);
      const tool = await mcpTool(t, "work_report", { from, to });
      const said = tool.content?.[0]?.text ?? "";
      if (tool.isError || !said.includes("## Shipped") || !said.includes("#13")) throw new Error(JSON.stringify(tool).slice(0, 600));
      if (!/^# Work report · /.test(await tl(t, "report", "last-week", "--all"))) throw new Error("last week across repositories");
    });
    await t.step("On schedule: last week's report is prepared and told about, and sent nowhere", async () => {
      await lookAway(t);
      const now = new Date();
      const settings = await t.rpc("report.settings", { repo: t.repo });
      await t.rpc("report.set", { repo: t.repo, settings: { ...settings, schedule: { on: true, weekday: (now.getDay() + 6) % 7, minute: Math.max(0, now.getHours() * 60 + now.getMinutes() - 1) } } });
      const prepared = await t.until(async () => (await t.rpc("report.settings", { repo: t.repo })).prepared, { timeout: 40_000, every: 1000, what: "the scheduled report" });
      if (!prepared.markdown.startsWith("# Work report · ")) throw new Error(prepared.markdown);
      const told = await t.until(async () => (await notifications(t)).find((n) => /^Work report · /.test(n.title)), { what: "the notification" });
      if (!/is ready to read and copy\. It wasn’t sent anywhere\./.test(told.body)) throw new Error(JSON.stringify(told));
      await t.see(main(t).getByText(/was prepared on schedule .* It wasn’t sent anywhere\./), 15_000);
      await t.tap(main(t).getByRole("button", { name: "Show it" }));
      await t.see(main(t).getByText(/^Showing the report prepared /));
      await t.rpc("report.set", { repo: t.repo, settings: { ...(await t.rpc("report.settings", { repo: t.repo })), schedule: { on: false, weekday: 0, minute: 540 } } });
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.tap(t.page.getByRole("button", { name: "보고서 쓰기" }));
      await t.see(main(t).getByRole("article", { name: "보고서" }).getByRole("heading", { level: 1, name: /^작업 보고 · / }), 15_000);
    });
  },
  "A report on a sparse repository": async (t) => {
    await t.step("A sparse app with nothing collected and no features", async () => {
      await t.open(t.fixture("pocket"));
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Brief/ }));
      await t.tap(t.page.getByRole("button", { name: "Write a report" }));
      await t.see(main(t).getByText("Nothing to report for this period"), 15_000);
      await t.see(main(t).getByText("No feature or collected work landed, moved or is open in it."));
      if (await t.page.getByRole("button", { name: "Copy", exact: true }).isEnabled()) throw new Error("an empty report can be copied");
    });
    await t.step("The empty state offers last week and collecting", async () => {
      await t.tap(main(t).getByRole("button", { name: "Show last week" }));
      await t.until(async () => (await main(t).getByRole("tab", { name: "Last week" }).getAttribute("aria-selected")) === "true", { what: "last week to be picked" });
      await t.see(main(t).getByText("Nothing to report for this period"));
      await t.see(main(t).getByRole("button", { name: "Collect work outside Threadline" }));
    });
    await t.step("Empty in dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Brief/ }));
      await t.tap(t.page.getByRole("button", { name: "Write a report" }));
      await t.see(main(t).getByText("Nothing to report for this period"), 15_000);
    });
    await t.step("A feature alone makes a report, with a line about what isn't collected", async () => {
      await t.theme("light");
      const f = await t.feature("Savings goal on Home\nShow how close this month is to the goal.");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.tap(t.page.getByRole("button", { name: "Write a report" }));
      await t.see(doc(t).getByText(`${f.id} Savings goal on Home`), 15_000);
      await t.see(main(t).getByText(/Work outside Threadline isn’t collected for .*, so only its features are in here\./));
      const out = await tl(t, "report");
      if (!out.includes("## In progress") || !out.includes(`**${f.id} Savings goal on Home**`)) throw new Error(out);
    });
  },
  "Show what each feature cost": async (t) => {
    let shop;
    await t.step("Two repositories: the pocket app has three runs, the shop has a feature with none", async () => {
      const [, pocket] = await t.openAll([t.fixture("shop"), t.fixture("pocket")]);
      shop = t.repo;
      await t.rpc("feature.create", { repo: shop, description: "Show the cart count in the header" });
      await costlyFeature(t, pocket.path);
    });
    await t.step("All work → Cost", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(main(t).getByText("Savings goal on Home"));
      if ((await main(t).getByText("$0.84").count()) > 0) throw new Error("the cost column shows before it is turned on");
      await t.tap(main(t).getByRole("button", { name: "Cost" }));
      const row = main(t).getByRole("button", { name: /Savings goal on Home/ });
      await t.see(row.getByText("$0.84"));
      const title = await row.getByText("$0.84").getAttribute("title");
      if (!title?.includes("3 runs")) throw new Error(`the cost says ${title}`);
      await t.see(main(t).getByRole("button", { name: /Show the cart count/ }).getByText("—"));
    });
    await t.step("It stays on after a reload, in dark", async () => {
      await t.theme("dark");
      await t.see(main(t).getByRole("button", { name: /Savings goal on Home/ }).getByText("$0.84"));
    });
  },
  "See all work across repositories": async (t) => {
    let ctx;
    await t.step("Two repositories with work in each", async () => {
      ctx = await twoRepos(t);
    });
    await t.step("All work from the top of the sidebar", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(main(t).getByRole("heading", { name: /shop-/ }));
      await t.see(main(t).getByRole("heading", { name: /pocket-/ }));
      await t.see(main(t).getByText("Show the cart count in the header"));
      await t.see(main(t).getByText("Savings goal on Home"));
      await t.see(main(t).getByText("Waiting on you").first());
    });
    await t.step("The sidebar counts what needs you in every repository", async () => {
      await t.see(t.page.locator("aside").getByLabel("2 waiting on you, every repository"));
    });
    await t.step("Needs me lists both; Running has nothing", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Needs me/ }));
      await t.see(main(t).getByText("Show the cart count in the header"));
      await t.see(main(t).getByText("Savings goal on Home"));
      await t.tap(t.page.getByRole("tab", { name: /Running/ }));
      await t.see("No agent is running.");
      await t.until(async () => (await main(t).getByText("Savings goal on Home").count()) === 0, { what: "the list to filter" });
    });
    await t.step("Keyboard: move down and open the pocket feature in its repository", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^All/ }));
      await main(t).locator("[data-nav]").first().focus();
      await t.page.keyboard.press("ArrowDown");
      const focused = await t.page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
      if (!focused.includes(ctx.built.id) && !focused.includes(ctx.waiting.id)) throw new Error(`focus is on ${focused}`);
      await main(t).getByRole("button", { name: new RegExp(`Open ${ctx.built.id} in pocket-`) }).focus();
      await t.page.keyboard.press("Enter");
      await t.see(t.page.locator("header").getByText("Savings goal on Home"));
      const current = await t.page.evaluate(() => JSON.parse(localStorage.getItem("threadline.repo") ?? "{}").path);
      if (current !== ctx.pocket.path) throw new Error(`current repository is ${current}`);
    });
    await t.step("⌘K reaches All work", async () => {
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.page.keyboard.type("All work");
      await t.page.keyboard.press("Enter");
      await t.see(main(t).getByRole("heading", { name: /pocket-/ }));
    });
    await t.step("Korean, dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.see(t.page.getByRole("tab", { name: /내 차례/ }));
      await t.see(main(t).getByText("Savings goal on Home"));
    });
    await t.step("A 1280×800 window with the guide open keeps titles readable", async () => {
      await t.page.setViewportSize({ width: 1280, height: 800 });
      await t.page.evaluate(() => localStorage.setItem("threadline.guide", "open"));
      await t.page.reload();
      await t.see(main(t).getByText("Savings goal on Home"));
      const row = await main(t).getByText("Savings goal on Home").first().boundingBox();
      if (!row || row.width < 100) throw new Error(`the row title is ${row?.width ?? 0}px wide`);
      await t.tap(main(t).getByText("Savings goal on Home").first());
      const crumb = t.page.locator("header nav").getByText("Savings goal on Home");
      await t.see(crumb);
      const box = await crumb.boundingBox();
      if (!box || box.width < 100) throw new Error(`the feature title in the header is ${box?.width ?? 0}px wide`);
      const clipped = await t.page.locator("[role=tablist] [role=tab]").evaluateAll((tabs) => tabs.filter((b) => b.scrollWidth > b.clientWidth + 1).map((b) => b.textContent));
      if (clipped.length) throw new Error(`stage tabs spill over: ${clipped.join(", ")}`);
    });
  },

  "Review finished work in the Done inbox": async (t) => {
    let ctx;
    await t.step("Two repositories; the pocket app's build finished", async () => {
      ctx = await twoRepos(t);
    });
    await t.step("Done lists the build as new", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      await t.see(main(t).getByText("Build done").first());
      await t.see(main(t).getByRole("img", { name: "New" }).first());
      await t.see(t.page.locator("aside").getByLabel(/finished, not reviewed/));
    });
    await t.step("Select it and mark it reviewed", async () => {
      await t.tap(main(t).getByRole("checkbox", { name: new RegExp(`${ctx.built.id}`) }).first());
      await t.see(main(t).getByText("1 selected"));
      await t.tap(main(t).getByRole("toolbar").getByRole("button", { name: "Mark reviewed" }));
      await t.see("All caught up");
    });
    await t.step("All shows it again, read; archive and undo", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^All/ }));
      await t.see(main(t).getByText("Build done").first());
      await t.tap(main(t).getByRole("checkbox", { name: "Select all" }));
      await t.tap(main(t).getByRole("toolbar").getByRole("button", { name: "Archive" }));
      await t.see(t.page.getByRole("status").filter({ hasText: /Archived/ }));
      await t.until(async () => (await main(t).getByText("Build done").count()) === 0, { what: "archived items to hide" });
      await t.tap(t.page.getByRole("status").getByRole("button", { name: "Undo" }));
      await t.see(main(t).getByText("Build done").first());
    });
    await t.step("Mark unread, then Mark all reviewed", async () => {
      await main(t).getByText("Build done").first().hover();
      await t.tap(main(t).getByRole("button", { name: "Mark unread" }).first());
      await t.see("finished since you last looked");
      await t.tap(t.page.getByRole("button", { name: "Mark all reviewed" }));
      await t.see("All caught up");
    });
    await t.step("Open goes to the feature in its repository", async () => {
      await t.tap(main(t).getByRole("button", { name: new RegExp(`Build done: ${ctx.built.id}`) }).first());
      await t.see(t.page.locator("header").getByText("Savings goal on Home"));
    });
    await t.step("Korean, dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      if (await t.page.locator("aside").getByRole("button", { name: /^끝난 작업/ }).count()) throw new Error("Done stays in the sidebar with nothing left to review");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.tap(main(t).getByRole("button", { name: "끝난 작업" }));
      await t.see("모두 확인했어요");
      await t.tap(t.page.getByRole("tab", { name: /^전체/ }));
      await t.see(main(t).getByText("빌드 완료").first());
    });
  },

  "Empty and error states": async (t) => {
    const repo = t.fixture();
    await t.step("A repository with nothing started, and one that is gone", async () => {
      await t.openAll([repo], { name: "work" }, [{ path: "/nowhere/ghost", name: "ghost", branch: "main" }]);
    });
    await t.step("All work says the gone one's folder is missing and offers to find it", async () => {
      await t.see(main(t).getByRole("heading", { name: "ghost", exact: true }));
      await t.see(main(t).getByRole("heading", { name: "The folder for ghost is gone" }));
      await t.see(main(t).getByRole("button", { name: "Locate folder…" }));
      if (await main(t).getByText(/Couldn’t load ghost/).count()) throw new Error("the raw load error still shows");
    });
    await t.step("Without the missing repository it is the empty state", async () => {
      await t.page.evaluate(() => {
        const repos = JSON.parse(localStorage.getItem("threadline.repos") ?? "[]").filter((r) => r.name !== "ghost");
        localStorage.setItem("threadline.repos", JSON.stringify(repos));
      });
      await t.page.reload();
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see("Nothing in progress");
      await t.see(main(t).getByRole("button", { name: "New feature" }));
    });
    await t.step("Done is empty too", async () => {
      await t.tap(main(t).getByRole("button", { name: "Done inbox" }));
      await t.see("Nothing finished yet");
    });
    await t.step("Empty, Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.see("진행 중인 작업이 없어요");
    });
  },

  "A repository whose folder was deleted": async (t) => {
    const shop = t.fixture("shop");
    const pocket = t.fixture("pocket");
    const moved = `${pocket}-moved`;
    let name;
    await t.step("Two repositories, then the pocket app's folder is moved away", async () => {
      const [, info] = await t.openAll([shop, pocket], { name: "work" }, [{ path: "/nowhere/ghost", name: "ghost", branch: "HEAD" }]);
      name = info.name;
      await t.rpc("feature.create", { repo: info.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
      renameSync(pocket, moved);
      await t.page.reload();
    });
    const gone = () => main(t).getByRole("heading", { name: `The folder for ${name} is gone` });
    await t.step("The sidebar marks it, and All work shows one calm card for it", async () => {
      await t.see(t.page.locator("aside").getByText("Folder not found").first(), 15_000);
      await t.see(gone());
      if ((await gone().count()) !== 1) throw new Error(`the row shows ${await gone().count()} times`);
      const tall = (await main(t).getByRole("alert").filter({ has: t.page.getByRole("heading", { name: `The folder for ${name} is gone` }) }).boundingBox())?.height ?? 0;
      if (tall < 40 || tall > 48) throw new Error(`in All work a missing repository is one row, not a ${Math.round(tall)}px card`);
      await shots(t, "all-work-missing-folder");
      if (await main(t).getByText(/Couldn’t load|isn’t inside a git repository/).count()) throw new Error("a raw error still shows");
    });
    await t.step("The Brief names it in one line and leaves the card to All work", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Brief", exact: true }));
      const line = main(t).getByText(/^The folder for .+ can’t be read, so its work isn’t counted here\.$/);
      await t.see(line);
      const said = await line.innerText();
      if (!said.includes(name) || !said.includes("ghost") || (await line.count()) !== 1) throw new Error(`one line should name both folders: ${said}`);
      if (await gone().count()) throw new Error("the missing-folder card shows on the Brief too");
      await t.tap(main(t).getByRole("button", { name: "Show in All work" }));
      await t.see(gone());
    });
    await t.step("Its pages leave the sidebar: one card, nothing else to open", async () => {
      const side = t.page.locator("aside");
      await t.tap(side.getByRole("button", { name: new RegExp(`^${name}`) }));
      await t.see(gone(), 10_000);
      await t.until(async () => (await side.getByRole("button", { name: "Features", exact: true }).count()) === 0, { what: "the repository's pages to leave the sidebar" });
      for (const page of ["Designs", "Map", "Docs", "Releases", "Sessions"]) if (await side.getByRole("button", { name: page, exact: true }).count()) throw new Error(`${page} is still in the sidebar`);
      const alerts = await main(t).getByRole("alert").count();
      const skeletons = await main(t).locator('[class*="skeleton" i]').count();
      if (alerts !== 1 || skeletons) throw new Error(`${alerts} alerts and ${skeletons} skeletons`);
      await t.see(main(t).getByText(/come back when you locate the folder/));
    });
    await t.step("Back on a repository from Settings lands on its own page", async () => {
      const side = t.page.locator("aside");
      await t.nav("Settings");
      await t.tap(side.getByRole("button", { name: /^shop-/ }));
      await t.see(side.getByRole("button", { name: "Features", exact: true }));
      await t.until(async () => (await side.getByRole("button", { name: "Features", exact: true }).getAttribute("aria-current")) === "page", { what: "Features to be the current page" });
      await t.tap(side.getByRole("button", { name: new RegExp(`^${name}`) }));
      await t.see(gone(), 10_000);
    });
    await t.step("In Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(main(t).getByRole("heading", { name: `${name} 폴더를 찾을 수 없어요` }));
      await t.see(main(t).getByRole("button", { name: "폴더 찾기…" }));
      await t.lang("en");
    });
    await t.step("Locate folder… points it at where it is now", async () => {
      await t.page.evaluate((path) => window.__tl.dialogs.push(path), moved);
      await t.tap(main(t).getByRole("button", { name: "Locate folder…" }));
      await t.see(t.page.locator("aside").getByRole("button", { name: new RegExp(`^${name}-moved`) }), 15_000);
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Features/ }));
      await t.see(main(t).getByText("Savings goal on Home"), 15_000);
      const repos = await t.page.evaluate(() => JSON.parse(localStorage.getItem("threadline.repos") ?? "[]").map((r) => r.path));
      if (repos.includes(pocket)) throw new Error(`the old path is still in the sidebar: ${repos.join(", ")}`);
    });
    await t.step("Remove from sidebar lets the other gone one go", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^ghost/ }));
      await t.tap(main(t).getByRole("button", { name: "Remove from sidebar" }));
      await t.until(async () => (await t.page.locator("aside").getByRole("button", { name: /^ghost/ }).count()) === 0, { what: "ghost to leave the sidebar" });
    });
  },

  "One order and one row shape across the lists": async (t) => {
    let expected;
    const ids = async () => [...new Set((await main(t).getByText(/^FEAT-\d+$/).allInnerTexts()).map((x) => x.trim()))];
    const same = async (where) => {
      await t.until(async () => (await ids()).join(" ") === expected.join(" "), { what: `${where} to list ${expected.join(", ")} in that order` });
    };
    await t.step("Three features that wait on you and one an agent built, changed at different times", async () => {
      await t.open(t.fixture("shop"), { name: "features" });
      for (const title of ["Gift cards", "Bulk export of orders", "Wishlist"]) await t.rpc("feature.create", { repo: t.repo, description: `${title}\nCustomers asked for it.` });
      await t.feature("Faster search\nSearch answers in under a second.");
      await t.rpc("spec.edit", { repo: t.repo, id: "FEAT-1", body: "# Gift cards\n\nCustomers asked for it twice.\n" });
      await t.page.reload();
    });
    await t.step("Features › Needs you lists the three specs newest change first", async () => {
      await t.see(main(t).getByText("FEAT-1").first());
      const list = await t.rpc("features.list", { repo: t.repo });
      const specs = list.filter((f) => ["FEAT-1", "FEAT-2", "FEAT-3"].includes(f.id)).sort((a, b) => b.updated_ms - a.updated_ms).map((f) => f.id);
      if (specs[0] !== "FEAT-1") throw new Error(`the edited spec should have changed last: ${specs.join(", ")}`);
      await t.until(async () => (await ids()).filter((id) => specs.includes(id)).join(" ") === specs.join(" "), { what: `Features to list ${specs.join(", ")} in that order` });
      expected = await ids();
      if (expected.length < 3) throw new Error(`at least three wait: ${expected.join(", ")}`);
    });
    await t.step("The Brief lists them in the same order", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Brief", exact: true }));
      await t.until(async () => (await ids()).filter((id) => expected.includes(id)).join(" ") === expected.join(" "), { what: `the Brief to list ${expected.join(", ")} in that order` });
    });
    await t.step("All work › Needs me lists them in the same order", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.tap(main(t).getByRole("tab", { name: /^Needs me/ }));
      await same("All work");
    });
    await t.step("A finished row reads id, title, what ended, repository, age, like the other lists", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      const row = main(t).getByRole("button", { name: /Faster search/ }).first();
      await t.see(row);
      const x = async (loc) => (await loc.first().boundingBox())?.x ?? -1;
      const at = [await x(row.getByText(/^FEAT-\d+$/)), await x(row.getByText("Faster search")), await x(row.getByText(/^Build /)), await x(row.getByText(/^shop-/))];
      if (at.some((v) => v < 0) || at.some((v, i) => i > 0 && v <= at[i - 1])) throw new Error(`the cells are not in the order id, title, what, repository: ${at.join(", ")}`);
    });
    await t.step("In Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.see(main(t).getByText("FEAT-1").first());
      await t.lang("en");
      await t.theme("light");
      for (const name of ["brief", "work", "features", "done"]) await shots(t, `lists-${name}`, { name });
    });
    await t.step("In a 1024px window All work gives the branch's room to the title and the next step", async () => {
      const size = t.page.viewportSize();
      await t.page.setViewportSize({ width: 1024, height: 768 });
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      const row = main(t).getByRole("button", { name: /FEAT-1/ }).first();
      await t.see(row);
      const cells = await row.evaluate((el) => {
        const wide = (part) => [...el.querySelectorAll("span")].filter((s) => new RegExp(`(^|\\s)_?${part}_`).test(String(s.className))).map((s) => Math.round(s.getBoundingClientRect().width))[0] ?? 0;
        return { branch: wide("ref"), stage: wide("stage"), title: wide("name") };
      });
      if (cells.branch !== 0) throw new Error(`the branch still takes ${cells.branch}px of a 1024px window`);
      if (cells.stage < 80 || cells.title < 160) throw new Error(`the title has ${cells.title}px and the next step ${cells.stage}px`);
      await t.page.setViewportSize(size);
    });
  },

  "Read the morning brief": async (t) => {
    let shop;
    let pocket;
    let asked;
    let failed;
    let draft;
    await t.step("Two repositories: a question, a failed build and a spec to approve", async () => {
      const [, p] = await t.openAll([t.fixture("shop"), t.fixture("pocket")]);
      shop = t.repo;
      pocket = p.path;
      await t.page.evaluate(() => localStorage.setItem("threadline.brief.seen", String(Date.now() - 60_000)));
      await t.page.reload();
      draft = await t.rpc("feature.create", { repo: pocket, description: "Savings goal on Home\nShow how close this month is to the goal." });
      await t.rpc("spec.edit", { repo: pocket, id: draft.id, body: "# Savings goal on Home\n\n## Done when\n- Home shows the month's progress toward the goal\n" });
      asked = await t.feature("Show the cart count in the header", { build: false });
      failed = await t.feature("Add a wishlist", { build: false });
      t.scenario([
        { mode: "edit", once: true, match: "cart count", ask: "Should the count include saved-for-later items?", result: "Should the count include saved-for-later items?" },
        { mode: "edit", once: true, match: "wishlist", error: true, result: "The build broke." },
      ]);
      for (const f of [asked, failed]) await t.rpc("message.send", { repo: shop, id: f.id, text: f === asked ? "Build the cart count" : "Build the wishlist", agent: null, allow_commands: null, attachments: [] });
      await t.idle(asked.id);
      await t.idle(failed.id);
    });
    await t.step("Brief at the top of the sidebar: needs you in order, what failed last, and the same count as the sidebar", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Brief", exact: true }));
      await t.see(main(t).getByRole("heading", { name: "3 need you" }));
      await t.see(main(t).getByText(/^1 blocked · /));
      await t.see(t.page.locator("aside").getByLabel("3 waiting on you, every repository"));
      const needs = main(t).getByRole("region", { name: "Needs you" });
      await t.see(needs.getByText("Show the cart count in the header"));
      await t.see(needs.getByText("Savings goal on Home"));
      const order = await needs.locator("[data-nav]").evaluateAll((els) => els.map((e) => e.getAttribute("aria-label") ?? ""));
      if (!order[0]?.includes(asked.id)) throw new Error(`the question isn't first: ${order.join(" | ")}`);
      if (!order.at(-1)?.includes(failed.id)) throw new Error(`what failed isn't last: ${order.join(" | ")}`);
      await t.see(main(t).getByRole("region", { name: "What changed" }).getByText("Build failed").first());
    });
    await t.step("Only Brief is highlighted, and the key hint ends where the cards end", async () => {
      const lit = await t.page.locator("aside").evaluate((side) => {
        const selected = getComputedStyle(document.querySelector("aside [aria-current=page]")).backgroundColor;
        return [...side.querySelectorAll("button")].filter((b) => getComputedStyle(b).backgroundColor === selected).map((b) => (b.textContent ?? "").trim());
      });
      if (lit.length !== 1 || !lit[0].startsWith("Brief")) throw new Error(`highlighted: ${lit.join(", ")}`);
      const hint = await main(t).getByText("↑↓ move · Enter open").boundingBox();
      const card = await main(t).getByRole("region", { name: "Needs you" }).boundingBox();
      if (Math.abs(hint.x + hint.width - (card.x + card.width)) > 16) throw new Error(`the hint ends at ${hint.x + hint.width}, the cards at ${card.x + card.width}`);
    });
    await t.step("Approve the spec in one click", async () => {
      const row = main(t).getByRole("region", { name: "Needs you" }).locator("div").filter({ hasText: "Savings goal on Home" }).last();
      await t.tap(row.getByRole("button", { name: "Approve spec" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: pocket, id: draft.id })).spec_approved, { what: "the spec to be approved" });
      await t.see(row.getByRole("button", { name: "Decide" }));
    });
    await t.step("Mark all seen empties what changed", async () => {
      await t.tap(t.page.getByRole("button", { name: "Mark all seen" }));
      await t.see(main(t).getByText("Nothing changed since you last looked."));
    });
    await t.step("Turn on the daily brief and send it now", async () => {
      await t.tap(main(t).getByRole("switch", { name: "Daily brief" }));
      await t.until(async () => (await t.rpc("pings.get")).prefs.brief_at === 540, { what: "the daily brief at 09:00" });
      await t.see(main(t).getByLabel("Time of the daily brief"));
      await t.tap(main(t).getByRole("button", { name: "Send now" }));
      await t.see(main(t).getByText(/Sent the brief to/));
    });
    await t.step("A threadline://brief link opens it", async () => {
      await t.nav("Settings");
      await t.page.evaluate(() => {
        window.__tl.links.push("threadline://brief");
        window.__tlEmit("threadline://link", null);
      });
      await t.see(main(t).getByRole("heading", { name: "3 need you" }));
    });
    await t.step("Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(main(t).getByRole("region", { name: "내 차례" }));
    });
  },

  "The brief on a sparse repository": async (t) => {
    await t.step("Only the sparse pocket app, nothing started", async () => {
      await t.open(t.fixture("pocket"), { name: "brief" });
      await t.page.evaluate(() => localStorage.setItem("threadline.brief.seen", String(Date.now())));
      await t.page.reload();
    });
    await t.step("All caught up, with the way to all work and the daily brief", async () => {
      await t.see(main(t).getByText("All caught up"));
      await t.see(main(t).getByRole("switch", { name: "Daily brief" }));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(main(t).getByText("All caught up"));
    });
  },
  ...REVIEW_PACKS,
};
