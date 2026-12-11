import { readdirSync } from "node:fs";
import { join } from "node:path";

const SECTIONS = ["Appearance", "Keyboard shortcuts", "Notifications", "Agents", "Before map runs", "Plugins", "Privacy", "Git hosts", "Bots"];

async function openSettings(t) {
  await t.open(t.fixture());
  await t.nav("Settings");
  await t.see(t.page.getByRole("heading", { name: "Appearance" }));
}

const section = (t, name) => t.page.getByRole("heading", { name, exact: true }).first();

export default {
  "Walk every section": async (t) => {
    await t.step("Open Settings from the sidebar", () => openSettings(t));
    for (const name of SECTIONS) {
      await t.step(`See ${name}`, async () => {
        const h = section(t, name);
        await h.scrollIntoViewIfNeeded();
        await t.see(h);
      });
    }
    await t.step("No section failed to load", async () => {
      const alerts = await t.page.getByRole("alert").allInnerTexts();
      const bad = alerts.filter((a) => /couldn|failed|error/i.test(a));
      if (bad.length) throw new Error(`errors on Settings: ${bad.join(" | ")}`);
    });
    await t.step("Settings in dark", async () => {
      await t.theme("dark");
      await t.see(section(t, "Appearance"));
    });
  },

  "Switch language and theme": async (t) => {
    await t.step("Open Settings", () => openSettings(t));
    await t.step("Pick 한국어", async () => {
      await t.tap(t.page.getByRole("radiogroup", { name: "Language", exact: true }).getByRole("radio", { name: "한국어" }));
      await t.see(t.page.getByRole("heading", { name: "모양" }));
      await t.see(t.page.getByRole("button", { name: "설정", exact: true }).first());
    });
    await t.step("Section titles are all Korean", async () => {
      const titles = await t.page.locator("main h2").allInnerTexts();
      const english = titles.filter((s) => /^[A-Za-z][A-Za-z ·&-]+$/.test(s.trim()) && !/^(Git|Slack|GitHub|Linear|Jira)/.test(s.trim()));
      if (english.length) throw new Error(`English section titles in Korean: ${english.join(", ")}`);
    });
    await t.step("Pick the dark theme", async () => {
      await t.tap(t.page.getByRole("radio", { name: /다크|Dark/ }).first());
      const dark = await t.page.evaluate(() => document.documentElement.dataset.theme ?? document.documentElement.className);
      if (!/dark/.test(dark)) throw new Error(`theme is "${dark}"`);
    });
    await t.step("Back to English and light", async () => {
      await t.tap(t.page.getByRole("radiogroup", { name: "언어", exact: true }).getByRole("radio", { name: "English" }));
      await t.see(t.page.getByRole("heading", { name: "Appearance" }));
      await t.tap(t.page.getByRole("radio", { name: "Light", exact: true }));
      const stored = await t.page.evaluate(() => [localStorage.getItem("threadline.lang"), localStorage.getItem("threadline.theme")]);
      if (stored[0] !== "en" || stored[1] !== "light") throw new Error(`stored ${stored.join(", ")}`);
    });
  },

  "Korean reaches the text the service writes": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with an approved spec", async () => {
      f = await t.feature("Show the cart count in the header", { build: false });
      await t.goFeature(f.id);
      await t.see("Waiting for design");
    });
    await t.step("Switch to 한국어 in Settings and go back", async () => {
      await t.nav("Settings");
      await t.tap(t.page.getByRole("radiogroup", { name: "Language", exact: true }).getByRole("radio", { name: "한국어" }));
      await t.tap(t.page.getByRole("button", { name: /^기능/ }).first());
      await t.tap(t.page.getByText("Show the cart count in the header").first());
      await t.see("디자인을 기다리고 있어요");
    });
    await t.step("After the app starts again it's still Korean", async () => {
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: /^기능/ }).first());
      await t.page.waitForTimeout(1500);
      const main = await t.page.locator("main").innerText();
      const english = ["Waiting for design", "Approved", "Waiting"].filter((w) => main.includes(w));
      if (english.length) throw new Error(`English from the service in Korean: ${english.join(", ")}`);
    });
  },

  "Notifications and command defaults": async (t) => {
    await t.step("Open Settings", () => openSettings(t));
    await t.step("Turn notifications off", async () => {
      const sw = t.page.getByRole("switch", { name: "Notifications" });
      const before = await sw.getAttribute("aria-checked");
      await t.tap(sw);
      await t.until(async () => (await sw.getAttribute("aria-checked")) !== before, { what: "the notifications switch" });
    });
    await t.step("New chats can't run commands", async () => {
      const sw = t.page.getByRole("switch", { name: "Allow commands by default" });
      await sw.scrollIntoViewIfNeeded();
      await t.tap(sw);
      await t.until(async () => (await t.page.evaluate(() => Object.entries(localStorage).some(([k, v]) => /allow/i.test(k) && v === "false"))), { what: "the saved default" });
    });
    await t.step("Shortcuts → Change opens the shortcuts screen", async () => {
      await t.tap(t.page.getByRole("button", { name: "Change", exact: true }).first());
      await t.see(t.page.getByRole("heading", { name: /Shortcuts|Keyboard shortcuts/ }).first());
    });
  },

  "Add a plain variable": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Repository setup → Secrets and environment", async () => {
      await t.nav("Repository setup");
      const h = t.page.getByText("Secrets and environment").first();
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
    });
    await t.step("Add SHOP_REGION as a plain value", async () => {
      await t.page.getByLabel("Name", { exact: true }).fill("shop_region");
      await t.page.getByLabel("Where the value comes from").selectOption("plain");
      await t.page.getByLabel("Value", { exact: true }).fill("eu-west");
      await t.tap(t.page.getByRole("listitem").filter({ hasText: "Secrets and" }).getByRole("button", { name: "Add", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Remove SHOP_REGION" }));
    });
    await t.step("It's kept in the app's data, not the repository", async () => {
      const saved = await t.rpc("env.get", { repo: t.repo });
      const row = saved.rows?.find((r) => r.name === "SHOP_REGION");
      if (!row) throw new Error(`env.get: ${JSON.stringify(saved).slice(0, 300)}`);
      const tracked = readdirSync(join(t.repo, "threadline"));
      if (tracked.some((f) => /env/i.test(f))) throw new Error(`env file in the repository: ${tracked.join(", ")}`);
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Remove SHOP_REGION" }));
      await t.until(async () => !(await t.rpc("env.get", { repo: t.repo })).rows?.some((r) => r.name === "SHOP_REGION"), { what: "the variable to go" });
    });
  },

  "Git hosts for a repository without a remote": async (t) => {
    await t.step("Open Settings → Git hosts", async () => {
      await openSettings(t);
      const h = section(t, "Git hosts");
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
    });
    await t.step("Hosts are listed, none connected", async () => {
      await t.until(async () => !(await t.page.getByText("Checking hosts…").isVisible()), { what: "hosts to load" });
      await t.see("GitLab");
      if (await t.page.getByText("Couldn’t check the hosts.").isVisible()) throw new Error("hosts failed to load");
    });
  },
};

