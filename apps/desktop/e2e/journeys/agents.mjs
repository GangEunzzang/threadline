const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

const limitsSection = (t) => t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Plan limits" }) });

export default {
  "See the installed agents": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Agents", async () => {
      await t.nav("Agents");
      await t.see("No agents working right now");
    });
    await t.step("Both stand-in agents are installed", async () => {
      await t.see("Version 2.1.0");
      await t.see("Version 0.180.0");
      await t.see("No runs yet.");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see("Version 2.1.0");
    });
  },
  "Limits from the last run": async (t) => {
    await t.open(t.fixture());
    t.scenario([{ mode: "edit", limits: { five_hour: 0.42, seven_day: 0.9 }, text: "Built with limits." }]);
    await t.step("Build a feature", async () => {
      await t.feature(SPEC);
    });
    await t.step("Agents shows the run's limits", async () => {
      await t.nav("Agents");
      const section = limitsSection(t);
      await t.see(section.getByText("42%").first());
      await t.see(section.getByText("90%").first());
      await t.see(section.getByText(/From the last run/).first());
    });
    await t.step("The run is in Recent runs", async () => {
      await t.see(t.page.locator("main").getByText("Done", { exact: true }).first());
      await t.see(t.page.getByText(/Build/).first());
    });
  },
  "A plan limit pauses the run": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
    });
    t.scenario([{ mode: "edit", limits: { five_hour: 1, hit: true }, error: true, edits: null, result: "Claude AI usage limit reached|1796900000", text: "You've hit your limit." }]);
    await t.step("The agent hits its limit", async () => {
      await t.say("Build the header count");
      await t.see(t.page.getByText(/Hit the rate limit/).first(), 20_000);
    });
    await t.step("The feature is paused, not failed", async () => {
      const view = await t.idle(f.id);
      if (!view.paused) throw new Error(`not paused; last run ok=${view.last_run.ok}, status: ${view.status_line}`);
    });
    await t.step("Agents shows the limit reached", async () => {
      await t.nav("Agents");
      await t.see(limitsSection(t).getByText("100%").first());
    });
  },
  "Accounts per agent": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Settings → Accounts", async () => {
      await t.nav("Settings");
      const link = t.page.getByRole("button", { name: "Accounts", exact: true }).or(t.page.getByRole("link", { name: "Accounts", exact: true }));
      if (await link.count()) await t.tap(link.first());
      await t.see(t.page.getByRole("heading", { name: "Accounts" }));
    });
    await t.step("Each agent can add an account", async () => {
      await t.see(t.page.getByRole("button", { name: "Add a Claude Code account" }));
      await t.see(t.page.getByRole("button", { name: "Add a Codex account" }));
      await t.see("When an account hits its limit");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.nav("설정");
      await t.see(t.page.getByRole("heading", { name: "계정" }).first());
    });
  },

  "Sign in from the Agents page": async (t) => {
    await t.open(t.fixture());
    await t.step("Claude Code reads as signed out under Plan limits", async () => {
      await t.nav("Agents");
      const section = limitsSection(t);
      await t.see(section.getByText("Not signed in.").first(), 15_000);
      if (await section.getByText(/in a terminal/).count()) throw new Error("it still says to use a terminal");
    });
    await t.step("Sign in opens the agent's own sign-in in the app", async () => {
      await t.tap(limitsSection(t).getByRole("button", { name: "Sign in" }).first());
      await t.see(t.page.getByRole("dialog").getByRole("heading", { name: /^Sign in to (Claude Code|Codex)$/ }));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Cancel" }));
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.nav("에이전트");
      await t.see(t.page.getByRole("button", { name: "로그인" }).first(), 15_000);
    });
  },

  "A signed-out run offers to sign in": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
    });
    t.scenario([{ mode: "edit", error: true, edits: null, result: "Not logged in · Please run /login", text: "Not logged in · Please run /login" }]);
    await t.step("The build fails because the agent isn't signed in", async () => {
      await t.say("Build the header count");
      await t.idle(f.id);
      await t.see(t.page.getByText("Not logged in · Please run /login").first());
    });
    await t.step("Sign in sits right under the failure", async () => {
      await t.tap(t.page.locator("main").getByRole("button", { name: "Sign in", exact: true }).first());
      await t.see(t.page.getByRole("dialog").getByRole("heading", { name: "Sign in to Claude Code" }));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Cancel" }));
    });
  },
};
