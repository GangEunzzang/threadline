import { snap } from "../lib/showcase.mjs";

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
  "A run with a background helper ends once and costs one number": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
    });
    t.scenario([{ mode: "edit", text: "Started the tests in the background.", cost: 0.4, background: { ms: 5000, name: "npm test", text: "All 12 tests pass.", cost: 0.65 } }]);
    await t.step("Build; the agent reports in while its helper still runs", async () => {
      await t.say("Build the header count and run the tests");
      await t.see(t.page.getByText("Started the tests in the background.").first(), 20_000);
      await t.page.waitForTimeout(1200);
      const view = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!view.last_run?.running) throw new Error("the run reads as finished while npm test is still running");
      const runs = await t.rpc("runs.list", { repo: t.repo, feature: f.id });
      if (runs.length !== 1 || runs[0].ok !== null) throw new Error(`runs while waiting: ${JSON.stringify(runs.map((r) => [r.ok, r.cost_usd]))}`);
    });
    await t.step("It ends once, when the helper has", async () => {
      await t.idle(f.id);
      await t.see(t.page.getByText("All 12 tests pass.").first());
      const runs = await t.rpc("runs.list", { repo: t.repo, feature: f.id });
      if (runs.length !== 1 || runs[0].cost_usd !== 0.65) throw new Error(`runs: ${JSON.stringify(runs.map((r) => [r.ok, r.cost_usd]))}`);
    });
    await t.step("Ship and the usage line say the same run count and cost", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(t.page.getByLabel("Usage").getByText("$0.65"));
      await t.see(t.page.getByLabel("Usage").getByText("1 run", { exact: true }));
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await t.see("Agent worked on it in 1 run · $0.65");
    });
    await snap(t, "ship-one-cost", () => t.see("Agent worked on it in 1 run · $0.65"));
    await t.step("Done lists the build once", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Done/ }).first());
      await t.see(t.page.getByText("Build done").first());
      const n = await t.page.getByText("Build done", { exact: true }).count();
      if (n !== 1) throw new Error(`${n} Build done entries for one build`);
    });
    await t.step("Agents lists the feature's run once, at $0.65", async () => {
      await t.nav("Agents");
      const recent = t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Recent runs" }) });
      await t.see(recent.getByText("$0.65"));
      const rows = await recent.getByText(/^FEAT-1 · /).count();
      if (rows !== 1) throw new Error(`${rows} rows for one run`);
      const all = await t.rpc("runs.list", { repo: t.repo });
      const spent = all.reduce((sum, r) => sum + (r.cost_usd ?? 0), 0);
      const spend = t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: /^Spend in/ }) });
      const figures = (await spend.locator("dl").first().innerText()).replace(/\s+/g, " ");
      if (!figures.includes(`Today $${spent.toFixed(2)}`) || !figures.endsWith(`Runs ${all.length}`)) throw new Error(`spend: ${figures}, ledger: ${all.length} runs · $${spent.toFixed(2)}`);
    });
    await snap(t, "agents-one-run", () => t.see(t.page.locator("main").getByText("$0.65").first()));
  },
  "A run Threadline starts by itself shows on Agents with its cost": async (t) => {
    const reply = "Nothing to move.\n```tidy\n[]\n```";
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply, cost: 0.12, sleep_ms: 6000 }]);
    await t.open(t.fixture("pocket", { files: { "threadline/config.json": { agent: "claude_code", app: "mobile", ignore: ["web/**"], tidy_auto: true } } }));
    await t.step("Open Docs; Threadline starts looking for clean-ups", async () => {
      await t.nav("Docs");
      await t.until(() => t.calls("claude").some((c) => c.rule === "Tidy this project"), { timeout: 30_000, what: "the clean-up run to start" });
    });
    await t.step("Agents shows it working and who started it", async () => {
      await t.nav("Agents");
      await t.see("1 agent is working");
      await t.see(t.page.getByText("Clean-ups for the map and docs").first());
      await t.see(t.page.getByText(/Claude Code · Whole repository · Started by Threadline/).first());
    });
    await snap(t, "agents-side-run-working", () => t.see(t.page.getByText("Clean-ups for the map and docs").first()));
    await t.step("When it ends it stays in Recent runs with its cost", async () => {
      await t.see("No agents working right now", 30_000);
      const recent = t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: "Recent runs" }) });
      await t.see(recent.getByText("Clean-ups for the map and docs"));
      await t.see(recent.getByText("$0.12"));
      const runs = await t.rpc("runs.list", { repo: t.repo });
      const tidy = runs.filter((r) => r.side === "tidy");
      if (tidy.length !== 1 || !tidy[0].auto || tidy[0].ok !== true || tidy[0].cost_usd !== 0.12) throw new Error(`ledger: ${JSON.stringify(tidy)}`);
    });
    await snap(t, "agents-side-run-done", () => t.see(t.page.getByText("$0.12").first()));
  },
  "Trying an agent entry is on the run ledger": async (t) => {
    await t.open(t.fixture("pocket"));
    await t.step("Try an entry that isn't saved yet", async () => {
      const spec = { id: "plain", label: "Plain", command: "codex", args: ["exec", "{prompt}"], prompt: "argument", output: "text", version_args: ["--version"], install: {}, images: false };
      const trial = await t.rpc("agents.try", { spec, repo: t.repo });
      if (!trial.ok) throw new Error(`the trial failed: ${JSON.stringify(trial)}`);
      const runs = (await t.rpc("runs.list", { repo: t.repo })).filter((r) => r.side === "agent_trial");
      if (runs.length !== 1 || runs[0].agent !== "plain" || runs[0].ok !== true || runs[0].auto || runs[0].feature) throw new Error(`ledger: ${JSON.stringify(runs)}`);
    });
    await t.step("Agents lists it among the recent runs", async () => {
      await t.nav("Agents");
      await t.see(t.page.getByText("Trying an agent entry").first());
    });
  },
};
