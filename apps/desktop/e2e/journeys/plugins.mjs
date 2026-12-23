import { writeFileSync } from "node:fs";
import { join } from "node:path";

async function section(t, name) {
  await t.open(t.fixture());
  await t.nav("Settings", name === "Plugins" ? "What agents can use" : name);
  const h = t.page.getByRole("heading", { name, exact: true }).first();
  await h.scrollIntoViewIfNeeded();
  await t.see(h);
}

const VSCODE_THEME = {
  name: "Night Shop",
  type: "dark",
  colors: {
    "editor.background": "#101820",
    "editor.foreground": "#e6e6e6",
    "sideBar.background": "#0b1218",
    "button.background": "#ff8a3d",
    "button.foreground": "#101820",
    "descriptionForeground": "#9aa4ad",
  },
};

export default {
  "Add and run the example plugin": async (t) => {
    await t.step("Settings → Plugins", () => section(t, "Plugins"));
    await t.step("Add the example", async () => {
      await t.see("No plugins yet.");
      await t.tap(t.page.getByRole("button", { name: "Add the example" }));
      await t.see(t.page.getByRole("switch", { name: "Turn Feature pulse on" }));
    });
    await t.step("Turn it on", async () => {
      const sw = t.page.getByRole("switch", { name: "Turn Feature pulse on" });
      if ((await sw.getAttribute("aria-checked")) !== "true") await t.tap(sw);
      await t.see("Running", 20_000);
    });
    await t.step("Open its panel", async () => {
      await t.tap(t.page.getByRole("button", { name: "Open panel" }));
      await t.see(t.page.getByText(/No features yet\.|Nothing is waiting on you\./).first(), 20_000);
    });
    await t.step("Its command is in ⌘K", async () => {
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.page.keyboard.type("feature pulse");
      await t.see("Refresh feature pulse");
      await t.page.keyboard.press("Escape");
    });
    await t.step("Panel in dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText(/No features yet\.|Nothing is waiting on you\./).first(), 20_000);
    });
  },

  "Import a VS Code theme": async (t) => {
    await t.step("Settings → Appearance", () => section(t, "Appearance"));
    await t.step("Import theme… and preview it", async () => {
      const file = join(t.work, "night-shop.json");
      writeFileSync(file, JSON.stringify(VSCODE_THEME));
      await t.page.locator('input[type="file"][accept*="json"]').first().setInputFiles(file);
      await t.see(t.page.getByRole("region", { name: "Previewing Night Shop" }));
    });
    await t.step("Use this theme", async () => {
      await t.tap(t.page.getByRole("button", { name: "Use this theme" }));
      await t.see(t.page.getByRole("radio", { name: "Night Shop" }));
      if ((await t.page.getByRole("radio", { name: "Night Shop" }).getAttribute("aria-checked")) !== "true") throw new Error("the imported theme isn't picked");
      const bg = await t.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--tl-panel").trim().toLowerCase());
      if (bg !== "#101820") throw new Error(`--tl-panel is ${bg}`);
    });
    await t.step("It survives a reload", async () => {
      await t.page.reload();
      await t.see(t.page.getByRole("radio", { name: "Night Shop" }));
      const bg = await t.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--tl-panel").trim().toLowerCase());
      if (bg !== "#101820") throw new Error(`after reload --tl-panel is ${bg}`);
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Remove Night Shop" }));
      await t.until(async () => !(await t.page.getByRole("radio", { name: "Night Shop" }).isVisible()), { what: "the theme to go" });
    });
  },

  "Plugins in Korean": async (t) => {
    await t.step("Settings → Plugins", () => section(t, "Plugins"));
    await t.step("Plugins in Korean", async () => {
      await t.lang("ko");
      const h = t.page.getByRole("heading", { name: "플러그인", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see("추가한 플러그인이 없어요.");
      await t.see(t.page.getByRole("button", { name: "예제 추가" }));
    });
  },
};
