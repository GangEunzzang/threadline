const row = (t, name) => t.page.getByRole("switch", { name: `Turn on ${name}` }).locator("..");

async function openBots(t) {
  await t.nav("Settings");
  const section = t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Bots", exact: true }) });
  await t.tap(section.getByRole("button", { name: "Open", exact: true }));
  await t.see(t.page.getByRole("switch", { name: "Bots on" }));
}

export default {
  "Bots need setup before they turn on": async (t) => {
    await t.open(t.fixture());
    await t.step("Settings → Bots", async () => {
      await openBots(t);
    });
    await t.step("Slack, GitHub and Linear need setup", async () => {
      for (const name of ["Slack", "GitHub", "Linear"]) {
        await t.see(row(t, name).getByText("Needs setup"));
        if (await t.page.getByRole("switch", { name: `Turn on ${name}` }).isEnabled()) throw new Error(`${name} can be turned on before it's set up`);
      }
    });
    await t.step("GitHub asks for gh sign-in", async () => {
      await t.tap(row(t, "GitHub").getByRole("button", { name: "Set up" }));
      await t.see(t.page.getByRole("button", { name: "Sign in with GitHub" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(row(t, "Slack").getByText("Needs setup"));
    });
  },
  "Copy the Slack app manifest": async (t) => {
    await t.context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await t.open(t.fixture());
    await t.step("Settings → Bots → Slack", async () => {
      await openBots(t);
      await t.tap(row(t, "Slack").getByRole("button", { name: "Set up" }));
      await t.see(t.page.getByText(/Create a Slack app from this manifest/));
      await t.see(t.page.getByRole("textbox", { name: "Bot token" }));
      await t.see(t.page.getByRole("textbox", { name: "App-level token" }).or(t.page.getByPlaceholder("xapp-…")));
    });
    await t.step("Copy manifest", async () => {
      await t.tap(t.page.getByRole("button", { name: "Copy manifest" }));
      await t.see(t.page.getByRole("button", { name: "Copied" }));
      const manifest = await t.page.evaluate(() => navigator.clipboard.readText());
      if (!/socket_mode_enabled/.test(manifest) || !/app_mentions:read|app_mention/.test(manifest)) throw new Error(`manifest looks wrong:\n${manifest.slice(0, 300)}`);
    });
    await t.step("Save stays off until both tokens are in", async () => {
      const save = t.page.getByRole("button", { name: "Save", exact: true }).first();
      if (await save.isEnabled()) throw new Error("Save is enabled with no tokens");
      await t.page.getByPlaceholder("xoxb-…").fill("xoxb-e2e");
      if (await save.isEnabled()) throw new Error("Save is enabled with only the bot token");
    });
  },
  "Bot settings in Korean": async (t) => {
    await t.open(t.fixture());
    await t.step("Settings → Bots", async () => {
      await openBots(t);
    });
    await t.step("Turn bots on and off", async () => {
      const on = t.page.getByRole("switch", { name: "Bots on" });
      const before = await on.getAttribute("aria-checked");
      await t.tap(on);
      await t.until(async () => (await on.getAttribute("aria-checked")) !== before, { what: "the switch to flip" });
      const saved = await t.rpc("bots.get");
      if (String(saved.settings.on) === before) throw new Error("bots.get didn't keep the switch");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("switch", { name: "봇 켜기" }).or(t.page.getByText("설정 필요")).first());
    });
  },
};
