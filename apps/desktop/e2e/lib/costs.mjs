/**
 * Three runs of one feature in `repo`: Claude Code builds it (reports tokens and cost), a Codex run fails before it reports
 * anything, then Codex tries again and reports tokens without naming its model, so it shows time and tokens without a cost.
 */
export async function costlyFeature(t, repo = t.repo) {
  t.scenario([
    { mode: "edit", agent: "claude", match: "Build", usage: { input: 52_000, output: 3_400 }, cost: 0.84, text: "Built the savings goal." },
    { mode: "edit", agent: "codex", once: true, match: "Polish", error: true, edits: null, result: "Network error", text: "Network error" },
    { mode: "edit", agent: "codex", match: "Polish", usage: { input: 18_000, output: 900 }, text: "Polished it." },
  ]);
  const send = async (id, text, agent) => {
    await t.rpc("message.send", { repo, id, text, agent, allow_commands: null, attachments: [] });
    await t.until(async () => {
      const f = await t.rpc("feature.get", { repo, id });
      return f.last_run && !f.last_run.running ? f : null;
    }, { timeout: 30_000, what: `${id} to finish its run` });
  };
  let f = await t.rpc("feature.create", { repo, description: "Savings goal on Home\nShow how close this month is to the goal." });
  f = await t.rpc("spec.approve", { repo, id: f.id });
  await send(f.id, "Build it", null);
  await send(f.id, "Polish the copy", "codex");
  await send(f.id, "Polish the copy again", "codex");
  return f;
}
