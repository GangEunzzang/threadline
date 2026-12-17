import assert from "node:assert/strict";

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
};
