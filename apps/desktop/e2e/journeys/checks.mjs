import { macCalls, pretendMac } from "../lib/mac.mjs";
import { showcase, snap } from "../lib/showcase.mjs";

const MISSING_TOOL = "A missing tool in the checks";
const SCREENS = "A feature shows its screens before and after";

export const env = ({ fakeDir, journey }) => (journey === MISSING_TOOL ? pretendMac({ fakeDir, tools: ["brew"] }) : {});

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count\n- An empty cart shows 0";

const criteria = (items) => "Checked both.\n\n```criteria\n" + JSON.stringify(items) + "\n```";

async function built(t, edits) {
  t.scenario([{ mode: "edit", once: true, edits, text: "Built it." }]);
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.see("Built it.");
  return f;
}

async function checksTab(t) {
  await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
  await t.see(t.page.getByRole("button", { name: /Run checks|Run again/ }).first());
}

export default {
  [SCREENS]: async (t) => {
    let made;
    await t.step("A feature that changes the cart and checkout, run before and after", async () => {
      made = await showcase(t);
    });
    const open = async () => {
      await t.goFeature(made.ship.id);
      await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
      const panel = t.page.getByRole("region", { name: "Screens it changes" }).or(t.page.getByText("Screen checks", { exact: true })).first();
      await t.see(panel, 15_000);
      await panel.scrollIntoViewIfNeeded();
    };
    if (process.env.MAP_SHOTS) await t.step("Screenshots", () => snap(t, "feature-screens", open));
    await t.step("Each screen it changes shows before and after", async () => {
      await open();
      const panel = t.page.getByRole("region", { name: "Screens it changes" });
      const cart = panel.getByRole("listitem", { name: "Cart" });
      await t.see(cart.getByRole("img", { name: "Before" }));
      await t.see(cart.getByRole("img", { name: "After" }));
      await t.see(panel.getByRole("listitem", { name: "Checkout" }));
    });
    await t.step("The journeys it adds or changes, with their latest result", async () => {
      const panel = t.page.getByRole("region", { name: "Screens it changes" });
      const cart = panel.getByRole("listitem", { name: "Cart" });
      await t.see(cart.getByText("Free shipping", { exact: true }));
      await t.see(cart.getByText("Added", { exact: true }));
      await t.see(cart.getByText("2/2", { exact: true }).first());
      const checkout = panel.getByRole("listitem", { name: "Checkout" });
      await t.see(checkout.getByText("Updated", { exact: true }));
      await t.see(checkout.getByText("4/4", { exact: true }).first());
    });
    await t.step("Show on map opens that screen on the Map", async () => {
      await t.tap(t.page.getByRole("region", { name: "Screens it changes" }).getByRole("listitem", { name: "Checkout" }).getByRole("button", { name: "Show on map" }));
      const panel = t.page.getByRole("region", { name: "Checkout" });
      await t.see(panel.getByText("Features that changed it"), 15_000);
      await t.see(panel.getByRole("button", { name: /FEAT-1/ }));
    });
    await t.step("A feature not run yet says so", async () => {
      await t.goFeature(made.heart.id);
      await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
      const products = t.page.getByRole("region", { name: "Screens it changes" }).getByRole("listitem", { name: "Products" });
      await t.see(products.getByText("Not run in this feature yet"), 15_000);
      await t.see(products.getByText("No journey added or changed"));
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.goFeature(made.ship.id);
      await t.tap(t.page.getByRole("tab", { name: /점검/ }));
      await t.see(t.page.getByRole("region", { name: "바꾸는 화면" }), 15_000);
      await t.see(t.page.getByText("추가", { exact: true }).first());
    });
  },

  "Run the repository checks": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature the agent built", async () => {
      f = await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    await t.step("Open the Checks step", async () => {
      await checksTab(t);
      const cmd = t.page.getByLabel("Command");
      if ((await cmd.inputValue()) !== "npm test") throw new Error(`command is "${await cmd.inputValue()}", not the repository's npm test`);
    });
    await t.step("Run the checks", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 20_000);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!after.checks?.ok || !after.checks.output.includes("cart: 2 checks passed")) throw new Error(`checks: ${JSON.stringify(after.checks)?.slice(0, 300)}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await checksTab(t);
      await t.see(t.page.getByText("Passed", { exact: true }).first());
    });
  },

  "Failing checks go back to the agent": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature that breaks the cart total", async () => {
      f = await built(t, { "src/cart.js": "export function total() {\n  return 0;\n}\n\nexport function count(items) {\n  return items.length;\n}\n" });
    });
    await t.step("The checks fail", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Failed", { exact: true }).first(), 20_000);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (after.checks?.ok !== false) throw new Error(`checks ok = ${after.checks?.ok}`);
      if (after.stages.find((s) => s.stage === "checks")?.state === "done") throw new Error("a failing check marked the step done");
    });
    t.scenario([{ mode: "edit", match: "npm test", edits: { "src/cart.js": "export function total(items) {\n  return items.reduce((s, i) => s + i.price * i.qty, 0);\n}\n\nexport function count(items) {\n  return items.reduce((n, i) => n + i.qty, 0);\n}\n" }, text: "Fixed the total." }]);
    await t.step("Ask the agent to fix it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Ask the agent to fix it" }));
      await t.see("Fixed the total.", 20_000);
      const last = t.calls("claude").at(-1);
      if (!last.prompt.includes("npm test")) throw new Error("the fix prompt didn't carry the command");
    });
  },

  "Agent checks each done-when item": async (t) => {
    await t.open(t.fixture());
    await t.step("A feature the agent built", async () => {
      await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    const report = criteria([
      { criterion: "The header shows the count", status: "done", note: "header.js renders it" },
      { criterion: "An empty cart shows 0", status: "partial", note: "no test for 0 yet" },
    ]);
    t.scenario([{ match: "Done when", edits: {}, text: report, result: report }]);
    await t.step("Check against the spec", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Check against the spec" }));
      await t.see(t.page.getByText("no test for 0 yet").first(), 20_000);
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await checksTab(t).catch(() => undefined);
      await t.see(t.page.getByText("다시 점검").first());
    });
    await t.step("The check could not change files", async () => {
      const call = t.calls("claude").at(-1);
      if (call.mode !== "plan") throw new Error(`the spec check ran with --permission-mode ${call.args[call.args.indexOf("--permission-mode") + 1]}, so the agent may change files`);
    });
  },

  [MISSING_TOOL]: async (t) => {
    const config = { agent: "claude_code", checks: "glab --version", preview: { command: "npm start", url: "http://localhost:4173" } };
    await t.open(t.fixture("shop", { files: { "threadline/config.json": config } }));
    await t.step("A feature the agent built", async () => {
      await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    await t.step("The checks need glab, which isn't installed", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Failed", { exact: true }).first(), 20_000);
      await t.see(t.page.getByRole("heading", { name: "glab isn’t installed" }), 10_000);
      await t.see(t.page.getByText("brew install glab", { exact: true }));
      if (macCalls(t.fakeDir, "brew").length) throw new Error("brew ran without a click");
    });
    await t.step("Install shows progress", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install", exact: true }));
      await t.see(t.page.getByText(/Installing… \d+ s/), 5_000);
    });
    await t.step("Installed, the checks run again and pass", async () => {
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 30_000);
      const brew = macCalls(t.fakeDir, "brew");
      if (brew.length !== 1 || brew[0].args.join(" ") !== "install glab") throw new Error(`brew got ${JSON.stringify(brew)}`);
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await checksTab(t).catch(() => undefined);
      await t.see(t.page.getByText("통과", { exact: true }).first());
    });
  },
};
