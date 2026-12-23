import { readFileSync } from "node:fs";
import { join } from "node:path";

async function createNightly(t) {
  await t.tap(t.page.getByRole("button", { name: "New automation" }).first());
  await t.page.getByRole("textbox", { name: "Name, like Nightly dependency bump" }).fill("Nightly tidy");
  await t.page.getByRole("combobox", { name: "When" }).selectOption("daily");
  await t.page.getByPlaceholder("What the agent should do each time").fill("Tidy the cart code and keep the tests green");
  await t.tap(t.page.getByRole("button", { name: "Save", exact: true }));
  await t.see(t.page.getByRole("button", { name: "Run now" }));
}

export default {
  "Create a scheduled automation": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Automations", async () => {
      await t.nav("Automations");
      await t.see("No automations yet");
      const buttons = await t.page.getByRole("button", { name: "New automation" }).count();
      if (buttons !== 1) throw new Error(`the empty page shows ${buttons} New automation buttons`);
    });
    await t.step("Make a daily prompt and save it", async () => {
      await createNightly(t);
      await t.see(t.page.getByText("Nightly tidy").first());
      const config = JSON.parse(readFileSync(join(t.repo, "threadline", "config.json"), "utf8"));
      const saved = (config.automations ?? []).find((a) => a.name === "Nightly tidy");
      if (!saved) throw new Error("not saved in threadline/config.json");
      if (!saved.prompt.includes("Tidy the cart code")) throw new Error(`prompt: ${saved.prompt}`);
    });
    await t.step("It shows the next run", async () => {
      await t.see(t.page.getByText(/^Next /).first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Nightly tidy").first());
    });
  },
  "Run an automation now": async (t) => {
    await t.open(t.fixture());
    t.scenario([{ mode: "edit", match: "Tidy the cart code", edits: { "src/cart.js": "export const total = (items) => items.reduce((s, i) => s + i.price * i.qty, 0);\nexport const count = (items) => items.reduce((n, i) => n + i.qty, 0);\n" }, text: "Tidied the cart." }]);
    await t.step("Create an automation", async () => {
      await t.nav("Automations");
      await createNightly(t);
    });
    await t.step("Run now", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run now" }));
      const feature = await t.until(async () => (await t.rpc("features.list", { repo: t.repo })).find((f) => f.automation === "Nightly tidy" || /Nightly tidy/.test(f.title)), { timeout: 30_000, what: "a feature for the run" });
      await t.idle(feature.id, 30_000);
    });
    await t.step("The run is listed with its feature", async () => {
      const runs = t.page.getByRole("region", { name: "Last runs" });
      await t.see(runs.getByRole("button", { name: /^FEAT-\d+$/ }).first(), 20_000);
      if (!t.calls("claude").some((c) => c.prompt.includes("Tidy the cart code"))) throw new Error("the agent never got the prompt");
    });
    await t.step("Open the run's feature", async () => {
      await t.tap(t.page.getByRole("region", { name: "Last runs" }).getByRole("button", { name: /^FEAT-\d+$/ }).first());
      await t.see("Tidied the cart.");
    });
  },
  "Delete an automation": async (t) => {
    await t.open(t.fixture());
    await t.step("Create an automation", async () => {
      await t.nav("Automations");
      await createNightly(t);
    });
    await t.step("Delete it for everyone", async () => {
      await t.tap(t.page.getByRole("button", { name: "Delete", exact: true }));
      await t.see("Removes it for the whole team.");
      await t.tap(t.page.getByRole("button", { name: "Delete for everyone" }));
      await t.see("No automations yet");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see("아직 자동화가 없어요");
    });
  },
};
