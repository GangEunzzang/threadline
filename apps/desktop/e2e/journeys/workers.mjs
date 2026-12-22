import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");

/** `threadline …` as the agent of feature `id` runs it. */
function tl(t, id, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo, THREADLINE_FEATURE: id };
    execFile(BIN, args, { cwd: t.repo, env, timeout: 120_000 }, (err, stdout, stderr) => {
      if (err && err.code !== 3) reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 800)));
      else resolve({ out: stdout.trim(), code: err?.code ?? 0 });
    });
  });
}

const CART_CHECK = [
  'import { readFileSync, writeFileSync } from "node:fs";',
  'const ok = !readFileSync("src/cart.js", "utf8").includes("coupon");',
  'const step = { journey: "Add to cart", name: "Check the total", status: ok ? "pass" : "fail", detail: ok ? "" : "Expected a total of $42, got $37" };',
  'writeFileSync(process.env.THREADLINE_RUN_DIR + "/manifest.json", JSON.stringify({ target: "Shop", steps: [step] }));',
  "process.exitCode = ok ? 0 : 1;",
].join("\n");

const SHOP_MAP = {
  areas: [{ name: "Shop", screens: [{
    id: "home", name: "Home", route: "/", files: ["index.html", "src/cart.js"],
    journeys: [{ name: "Add to cart", steps: ["Check the total"], pass_when: "The total is $42", watch_out: "", command: "node journeys/cart-check.mjs" }],
  }] }],
};

const BROKEN_CART = "export function total(items, coupon = 0) {\n  return items.length - coupon;\n}\n\nexport function count(items) {\n  return items.length;\n}\n";

const row = (t, title) => t.page.getByRole("listitem", { name: title, exact: true });
const button = (t, name) => t.page.getByRole("button", { name, exact: true });

async function liveText(t, title) {
  return (await row(t, title).locator("code").first().textContent({ timeout: 10_000 }))?.trim() ?? "";
}

export default {
  "Watch workers work live and open a failure": async (t) => {
    await t.open(t.fixture("shop", { files: { "threadline/map.json": SHOP_MAP, "journeys/cart-check.mjs": CART_CHECK } }));
    let lead;
    const tools = (...names) => names.map(([name, target]) => ({ name, target, first: true }));
    await t.step("A lead with three workers on it", async () => {
      lead = await t.feature("Gift cards\nShoppers can pay with a gift card at checkout.", { build: false });
      t.scenario([
        { match: "redeem endpoint", once: true, mode: "edit", step_ms: 4000, edits: { "src/redeem.js": "export const redeem = (code) => code.length > 0;\n" },
          tools: tools(["Read", "src/cart.js"], ["Grep", "export function total"], ["Read", "server.mjs"], ["Glob", "src/**/*.js"], ["Bash", "node --test src/redeem.test.js"], ["Read", "docs/checkout.md"], ["Bash", "npm test"], ["Read", "README.md"]), text: "Added the redeem endpoint." },
        { match: "cart total", once: true, mode: "edit", step_ms: 2500, edits: { "src/cart.js": BROKEN_CART },
          tools: tools(["Read", "src/cart.js"], ["Grep", "coupon"], ["Read", "tests/cart.check.mjs"]), text: "Applied the gift card to the total." },
        { match: "Review the feature", mode: "plan", once: true, step_ms: 2500, tools: tools(["Read", "src/cart.js"], ["Grep", "total("], ["Read", "src/redeem.js"]), text: "The cart total and the redeem endpoint agree.", result: "The cart total and the redeem endpoint agree." },
      ]);
      for (const [title, task, extra] of [["API", "Add the redeem endpoint", {}], ["Cart", "Apply the gift card to the cart total", {}], ["Review", "Review the cart changes", { read_only: true }]]) {
        await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title, task, ...extra });
      }
    });
    await t.step("Workers button opens the live view while they run", async () => {
      await t.goFeature(lead.id);
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
      for (const title of ["API", "Cart", "Review"]) await row(t, title).waitFor();
      await row(t, "API").getByText("Working", { exact: true }).waitFor();
      await row(t, "API").getByText(/^\d{2}:\d{2}$/).waitFor();
      const first = await liveText(t, "API");
      assert.ok(first, "the API worker shows what it is doing");
      await t.until(async () => (await liveText(t, "API")) !== first, { timeout: 12_000, what: "the API worker's activity to move on" });
      await t.see("Recent activity");
    });
    await t.step("All work shows the lead with its workers running", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      const entry = t.page.getByRole("button", { name: new RegExp(`Open ${lead.id} .*Gift cards`) });
      await entry.getByText(/of 3 workers running/).waitFor({ timeout: 10_000 });
      await t.tap(entry);
      await row(t, "API").waitFor();
    });
    await t.step("Dark mode while they run", async () => {
      await t.page.evaluate(([repo, id]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "workers", id })), [t.repo, lead.id]);
      await t.theme("dark");
      await row(t, "API").getByText("Working", { exact: true }).waitFor();
      await row(t, "API").locator("code").first().waitFor();
    });
    await t.step("A failed check raises View failure", async () => {
      await t.theme("light");
      const cart = (await t.rpc("workers.get", { repo: t.repo, id: lead.id })).workers.find((w) => w.title === "Cart");
      await t.idle(cart.id, 40_000);
      const failed = async () => (await t.rpc("feature.get", { repo: t.repo, id: cart.id })).screen_checks.some((c) => !c.passed && !c.stale);
      await t.until(failed, { timeout: 8_000, what: "the automatic screen check" }).catch(async () => {
        await t.rpc("qa.run_screens", { repo: t.repo, id: cart.id });
        await t.until(failed, { timeout: 30_000, what: "the Cart screen check to fail" });
      });
      await t.see("Home failed on Cart", 15_000);
      await t.tap(button(t, "View failure"));
      const details = t.page.getByRole("region", { name: "Cart", exact: true });
      await details.getByText("Expected a total of $42, got $37").waitFor();
      await details.getByText("src/cart.js", { exact: true }).first().waitFor();
      await details.getByText("Activity", { exact: true }).waitFor();
    });
    await t.step("Send the failure back to the worker", async () => {
      t.scenario([{ mode: "edit", step_ms: 1500, edits: { "src/cart.js": "export function total(items) {\n  return items.reduce((s, i) => s + i.price * i.qty, 0);\n}\n\nexport function count(items) {\n  return items.reduce((n, i) => n + i.qty, 0);\n}\n" }, tools: tools(["Read", "src/cart.js"]), text: "Fixed the total." }]);
      await t.tap(button(t, "Send back to Cart"));
      await t.see("Sent back to Cart");
      await row(t, "Cart").getByText("Working", { exact: true }).waitFor({ timeout: 10_000 });
    });
  },

  "Test a worker's saved result and send the failure back": async (t) => {
    const repo = t.fixture("shop", { files: {
      "threadline/config.json": { agent: "claude_code", auto_runs: false },
      "threadline/map.json": { areas: [{ name: "Shop", screens: [{
        id: "checkout", name: "Checkout", route: "/checkout", files: ["src/coupon.js"],
        journeys: [{ name: "Remove coupon", steps: ["Check the total"], pass_when: "The cart total is $42", watch_out: "", command: "node journeys/worker-check.mjs" }],
      }] }] },
      "journeys/worker-check.mjs": [
        'import { readFileSync, writeFileSync } from "node:fs";',
        'const ok = readFileSync("src/coupon.js", "utf8").includes("verified");',
        'const step = { journey: "Remove coupon", name: "Check the total", status: ok ? "pass" : "fail", detail: ok ? "" : "Expected $42, received $37" };',
        'writeFileSync(process.env.THREADLINE_RUN_DIR + "/manifest.json", JSON.stringify({ target: "Shop", steps: [step] }));',
        "process.exitCode = ok ? 0 : 1;",
      ].join("\n"),
    } });
    const original = "export const coupon = 42;\n";
    const revised = "export const coupon = 42; // verified\n";
    const feature = (id) => t.rpc("feature.get", { repo: t.repo, id });
    let lead;
    let implementation;
    let tester;
    await t.step("An implementation worker saves its result", async () => {
      await t.open(repo);
      lead = await t.feature("Shop coupons\nShoppers can remove a coupon.", { build: false });
      t.scenario([{ match: "Implement the coupon", once: true, mode: "edit", edits: { "src/coupon.js": original }, text: "Implemented the coupon." }]);
      const worker = await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title: "Coupon implementation", task: "Implement the coupon" });
      implementation = await t.idle(worker.id);
      assert.ok(implementation.worker_output?.commit, "a finished build saves the worker's folder");
      writeFileSync(join(implementation.last_run.worktree, "src/coupon.js"), "export const coupon = 99;\n");
    });
    await t.step("Add a testing worker that starts from it", async () => {
      t.scenario([{ match: "Test the coupon", once: true, mode: "edit", step_ms: 2000, edits: { "src/coupon.test.js": "export const tested = true;\n" },
        tools: [{ name: "Read", target: "src/coupon.js", first: true }, { name: "Bash", target: "node --test src/coupon.test.js" }], text: "Checked the coupon." }]);
      await t.goFeature(lead.id);
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
      await t.tap(t.page.getByRole("button", { name: "Add worker", exact: true }));
      const dialog = t.page.getByRole("dialog", { name: "Add a worker" });
      await dialog.getByLabel("Role").selectOption("test");
      await dialog.getByLabel("Start after").selectOption(implementation.id);
      const inherit = dialog.getByRole("checkbox", { name: "Start from this worker’s saved changes" });
      assert.ok(await inherit.isChecked(), "testing starts from the saved result by default");
      await dialog.getByLabel("What should the worker do?", { exact: true }).fill("Test the coupon");
      await t.tap(dialog.getByRole("button", { name: "Start worker", exact: true }));
      await row(t, "Testing").getByText("From Coupon implementation").waitFor();
      await row(t, "Testing").getByText("Working", { exact: true }).waitFor();
    });
    await t.step("The tester has the saved commit and only its own changes", async () => {
      tester = await t.idle((await t.rpc("workers.get", { repo: t.repo, id: lead.id })).workers.find((w) => w.title === "Testing").id);
      assert.deepEqual(tester.worker_input, implementation.worker_output);
      assert.equal(tester.last_run.base, implementation.worker_output.commit);
      assert.equal(readFileSync(join(tester.last_run.worktree, "src/coupon.js"), "utf8"), original, "later edits to the source folder don't leak in");
      assert.equal(existsSync(join(implementation.last_run.worktree, "src/coupon.test.js")), false);
      assert.deepEqual(tester.files.map((file) => file.path), ["src/coupon.test.js"]);
    });
    await t.step("Its check fails and goes back to the implementation worker", async () => {
      await t.tap(button(t, "Testing details"));
      await t.tap(button(t, "Run screen checks"));
      await t.until(async () => (await feature(tester.id)).screen_checks.some((check) => !check.passed), { timeout: 30_000, what: "the failed checkout check" });
      await t.tap(button(t, "Close details"));
      await t.tap(button(t, "View failure"));
      await t.see("Expected $42, received $37");
      t.scenario([{ mode: "edit", edits: { "src/coupon.js": revised }, text: "Corrected the coupon." }]);
      await t.tap(button(t, "Send back to Coupon implementation"));
      await t.see("Sent back to Coupon implementation");
    });
    await t.step("Test the updated result and pass", async () => {
      const updated = await t.until(async () => {
        const w = await feature(implementation.id);
        return w.worker_output?.commit && w.worker_output.commit !== implementation.worker_output.commit && !w.last_run?.running && w;
      }, { timeout: 30_000, what: "the revised implementation result" });
      t.scenario([{ mode: "edit", edits: null, text: "Verified the revised coupon." }]);
      await t.tap(button(t, "Test the updated result"));
      const retest = await t.until(async () => {
        const w = (await t.rpc("workers.get", { repo: t.repo, id: lead.id })).workers.find((x) => x.title === "Testing" && x.id !== tester.id);
        return w && w.state === "done" && w;
      }, { timeout: 30_000, what: "the second test run" });
      const again = await feature(retest.id);
      assert.deepEqual(again.worker_input, updated.worker_output);
      assert.equal(readFileSync(join(again.last_run.worktree, "src/coupon.js"), "utf8"), revised);
      await t.tap(button(t, "Run screen checks"));
      await t.until(async () => (await feature(retest.id)).screen_checks.some((check) => check.passed), { timeout: 30_000, what: "the passing checkout check" });
      await t.see("Checkout · 1 of 1 steps passed");
    });
  },

  "Watch workers on a sparse repository": async (t) => {
    await t.open(t.fixture("pocket"));
    let lead;
    await t.step("A lead with two workers in the sparse Expo app", async () => {
      lead = await t.feature("Budget alerts\nWarn when a category goes over its budget.", { build: false });
      t.scenario([
        { match: "alert banner", once: true, mode: "edit", step_ms: 2000, edits: { "mobile/src/shared/alert.ts": "export const over = (spent: number, limit: number) => spent > limit;\n" },
          tools: [{ name: "Read", target: "mobile/src/app/index.tsx", first: true }, { name: "Glob", target: "mobile/src/**/*.tsx", first: true }, { name: "Read", target: "mobile/app.json", first: true }], text: "Added the alert." },
        { match: "budget limit", once: true, mode: "edit", edits: { "mobile/src/shared/limit.ts": "export const limit = 100;\n" }, text: "Added the limit." },
      ]);
      await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title: "Banner", task: "Show an alert banner on the home screen" });
      await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title: "Limit", task: "Store the budget limit" });
      await t.goFeature(lead.id);
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
    });
    await t.step("Live activity while one works and the other is done", async () => {
      await row(t, "Banner").getByText("Working", { exact: true }).waitFor();
      await row(t, "Banner").locator("code").first().waitFor();
      await row(t, "Limit").getByText("Done", { exact: true }).waitFor({ timeout: 20_000 });
    });
    await t.step("Details of a finished worker", async () => {
      await t.tap(button(t, "Limit details"));
      const details = t.page.getByRole("region", { name: "Limit", exact: true });
      await details.getByRole("listitem").filter({ hasText: "+1 −0" }).getByText("mobile/src/shared/limit.ts", { exact: true }).waitFor();
      assert.equal(await details.getByRole("button", { name: "Run screen checks" }).count(), 0, "pocket's screens have nothing runnable for this change");
    });
    await t.step("Dark mode", async () => {
      await t.page.evaluate(([repo, id]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "workers", id })), [t.repo, lead.id]);
      await t.theme("dark");
      await row(t, "Banner").waitFor();
      await row(t, "Limit").getByText("Done", { exact: true }).waitFor({ timeout: 20_000 });
    });
  },

  "Agents message each other and wait on your decision": async (t) => {
    await t.open(t.fixture("pocket"));
    let lead;
    let banner;
    let limit;
    const mail = (who) => t.page.getByRole("region", { name: "Messages", exact: true }).getByRole("listitem").filter({ hasText: who });
    await t.step("A lead with a Claude Code and a Codex worker", async () => {
      lead = await t.feature("Budget alerts\nWarn when a category goes over its budget.", { build: false });
      t.scenario([
        { match: "alert banner", mode: "edit", sleep_ms: 90_000, tools: [{ name: "Read", target: "mobile/src/app/index.tsx", first: true }], text: "Working on the banner." },
        { match: "budget limit", mode: "edit", sleep_ms: 90_000, tools: [{ name: "Read", target: "mobile/app.json", first: true }], text: "Working on the limit." },
        { mode: "plan", text: "Noted.", result: "Noted." },
      ]);
      banner = await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title: "Banner", task: "Show an alert banner on the home screen" });
      limit = await t.rpc("worker.start", { repo: t.repo, parent: lead.id, title: "Limit", task: "Store the budget limit", agent: "codex" });
      await t.goFeature(lead.id);
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
      await row(t, "Banner").getByText("Working", { exact: true }).waitFor();
      await t.see("Messages");
    });
    await t.step("A worker reports and asks the lead from the command line", async () => {
      const report = await tl(t, banner.id, "orchestration", "report", "Banner component drafted");
      assert.match(report.out, new RegExp(`report to ${lead.id}`));
      const asking = tl(t, limit.id, "orchestration", "ask", "Monthly or weekly limits?", "--timeout", "60");
      await mail("Monthly or weekly limits?").waitFor({ timeout: 15_000 });
      await mail("Banner component drafted").getByText("reported", { exact: true }).waitFor();
      const inbox = await tl(t, lead.id, "orchestration", "inbox");
      assert.match(inbox.out, /Monthly or weekly limits\?/);
      const reply = await tl(t, lead.id, "orchestration", "reply", limit.id, "Monthly, reset on the 1st");
      assert.match(reply.out, /answered its wait/);
      const answered = await asking;
      assert.equal(answered.code, 0);
      assert.equal(answered.out, "Monthly, reset on the 1st");
      await mail("Monthly, reset on the 1st").getByText("Answered", { exact: true }).waitFor();
    });
    await t.step("You message a worker from the Workers view", async () => {
      const box = t.page.getByRole("region", { name: "Messages", exact: true });
      await box.getByLabel("Send to").selectOption(banner.id);
      await box.getByLabel("Message", { exact: true }).fill("Use the warning colour, not red");
      await box.getByLabel("Message", { exact: true }).press("Enter");
      await mail("Use the warning colour, not red").getByText("You", { exact: true }).waitFor();
      const inbox = JSON.parse((await tl(t, banner.id, "orchestration", "inbox", "--json")).out);
      assert.ok(inbox.result.mail.some((m) => m.text === "Use the warning colour, not red" && m.from === null), "the worker's inbox has it");
    });
    let gate;
    await t.step("A worker stops for your decision", async () => {
      gate = tl(t, banner.id, "orchestration", "gate", "Show the banner on every screen or only on Home?", "--options", "Every screen|Only Home", "--timeout", "120");
      const card = t.page.getByRole("region", { name: /Needs your decision: Show the banner/ });
      await card.waitFor({ timeout: 15_000 });
      await row(t, "Banner").getByText("Needs you", { exact: true }).waitFor();
      await t.see(t.page.getByRole("button", { name: "Decide for Banner", exact: true }));
    });
    await t.step("The decision waits on Brief and All work too", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Brief/ }));
      await t.page.getByRole("region", { name: /Needs your decision: Show the banner/ }).waitFor();
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.page.getByRole("region", { name: /Needs your decision: Show the banner/ }).waitFor();
    });
    await t.step("Dark mode", async () => {
      await t.page.evaluate(([repo, id]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "workers", id })), [t.repo, lead.id]);
      await t.theme("dark");
      await t.page.getByRole("region", { name: /Needs your decision: Show the banner/ }).waitFor();
      await mail("Monthly, reset on the 1st").waitFor();
    });
    await t.step("Pick an option with its number and the agent goes on", async () => {
      await t.theme("light");
      const card = t.page.getByRole("region", { name: /Needs your decision: Show the banner/ });
      await card.getByRole("button", { name: /Every screen/ }).focus();
      await t.page.keyboard.press("2");
      const decided = await gate;
      assert.equal(decided.code, 0);
      assert.match(decided.out, /Only Home/);
      await card.waitFor({ state: "detached", timeout: 10_000 });
      await row(t, "Banner").getByText("Working", { exact: true }).waitFor();
      await t.see(/You decided for Banner: Only Home/);
      await t.rpc("workers.stop", { repo: t.repo, id: lead.id });
    });
  },
};
