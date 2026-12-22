const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count\n- An empty cart shows 0";

const LIMIT = { agent: "claude", mode: "edit", once: true, limits: { five_hour: 1, hit: true }, error: true, edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, result: "Claude AI usage limit reached|1796900000", text: "Added the header; you've hit your limit." };

export default {
  "Hand off to Codex when Claude Code hits its limit": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Claude Code hits its plan limit part-way", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
      t.scenario([LIMIT, { agent: "codex", mode: "edit", edits: { "src/empty.js": "export const empty = 0;\n" }, text: "Finished the empty cart case." }]);
      await t.say("Build the header count");
      await t.see(t.page.getByText(/Hit the rate limit/).first(), 20_000);
    });
    await t.step("The next step offers the handoff", async () => {
      await t.see(t.page.getByRole("button", { name: "Hand off to Codex" }));
    });
    const dialog = () => t.page.getByRole("dialog", { name: "Hand off" });
    await t.step("The note says the goal, what's done, what's left and the last error", async () => {
      await t.tap(t.page.getByRole("button", { name: "Hand off to Codex" }));
      const note = dialog().getByRole("textbox", { name: "Handoff note" });
      await t.until(async () => (await note.inputValue()).includes("## Done so far"), { what: "the drafted note" });
      const text = await note.inputValue();
      for (const part of ["# Handoff: FEAT-1 · Show the cart count in the header", "You (Codex) take over from Claude Code", "## Goal\nCustomers see how many items are in the cart.", "threadline feature show FEAT-1", "Added the header; you've hit your limit.", "## Left to do\n- The header shows the count\n- An empty cart shows 0", "The last run stopped at its plan limit."]) {
        if (!text.includes(part)) throw new Error(`the note lacks ${JSON.stringify(part)}:\n${text}`);
      }
    });
    await t.step("Edit the note and hand off", async () => {
      const note = dialog().getByRole("textbox", { name: "Handoff note" });
      await note.fill(`${await note.inputValue()}\n\nKeep the header markup unchanged.`);
      await t.tap(dialog().getByRole("button", { name: "Hand off to Codex" }));
      await t.see(t.page.getByText("Handed off from Claude Code to Codex"), 15_000);
      const view = await t.until(
        async () => {
          const now = await t.rpc("feature.get", { repo: t.repo, id: f.id });
          return now.last_run?.agent === "codex" && !now.last_run.running ? now : null;
        },
        { timeout: 30_000, what: "Codex's run to start and end (Claude Code's own run has already ended when the handoff is said)" },
      );
      if (view.paused) throw new Error("the feature is still paused after the handoff");
      const prompt = t.calls("codex").at(-1)?.prompt ?? "";
      if (!prompt.includes("Keep the header markup unchanged.") || prompt.includes("taking over this thread")) throw new Error("Codex starts from the edited note only");
    });
    await t.step("The note stays in the chat, folded", async () => {
      await t.tap(t.page.getByText("Handoff note").first());
      await t.see(t.page.getByText("Keep the header markup unchanged."));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Handed off from Claude Code to Codex"));
      await t.tap(t.page.getByRole("button", { name: /^(More|더 보기)$/ }));
      await t.tap(t.page.getByRole("menuitem", { name: "Hand off…" }));
      await t.see(dialog().getByRole("textbox", { name: "Handoff note" }));
    });
  },

  "Hand a running session to a fresh one": async (t) => {
    await t.open(t.fixture("pocket"));
    let f;
    await t.step("Claude Code is working in the sparse Expo app", async () => {
      f = await t.feature("Show the balance on the home tab\nThe home tab shows the account balance.", { build: false });
      await t.goFeature(f.id);
      t.scenario([
        { agent: "claude", mode: "edit", once: true, sleep_ms: 20_000, text: "Still going." },
        { agent: "claude", mode: "edit", match: "# Handoff", text: "Picked it up from the note." },
      ]);
      await t.say("Build it");
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).last_run?.running, { what: "the run to start" });
    });
    const dialog = () => t.page.getByRole("dialog", { name: "Hand off" });
    await t.step("More → Hand off…, a fresh Claude Code session, stop it now", async () => {
      await t.tap(t.page.getByRole("button", { name: /^(More|더 보기)$/ }));
      await t.tap(t.page.getByRole("menuitem", { name: "Hand off…" }));
      await dialog().getByRole("combobox").selectOption("claude_code");
      await t.see(dialog().getByRole("radio", { name: "Stop it now and hand off" }));
      const note = dialog().getByRole("textbox", { name: "Handoff note" });
      await t.until(async () => (await note.inputValue()).includes("A fresh Claude Code session takes over"), { what: "the fresh-session note" });
    });
    await t.step("The old run stops and the new session starts from the note", async () => {
      await t.tap(dialog().getByRole("button", { name: /^Hand off to Claude Code/ }));
      await t.see(t.page.getByText("Handed off to a fresh Claude Code session"), 20_000);
      const view = await t.until(async () => {
        const v = await t.rpc("feature.get", { repo: t.repo, id: f.id });
        return v.last_run && !v.last_run.running && v.last_run.ok ? v : null;
      }, { timeout: 30_000, what: "the new session to finish" });
      if (view.last_run.agent !== "claude_code") throw new Error("same agent");
      const last = t.calls("claude").at(-1);
      if (!last?.prompt.includes("# Handoff") || last.args.includes("--resume")) throw new Error("a fresh session with the note");
    });
  },
};
