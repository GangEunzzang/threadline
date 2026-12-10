const DRAFT = "Let customers remove an item\nA remove button on each cart line.";

async function draft(t) {
  const f = await t.rpc("feature.create", { repo: t.repo, description: DRAFT });
  await t.goFeature(f.id);
  await t.see(t.page.locator("#spec-body"));
  return f;
}

const QUESTIONS = 'Two gaps.\n```questions\n[{"id": "q1", "question": "Ask before removing the last item?", "options": ["No, remove at once", "Yes, confirm"]}, {"id": "q2", "question": "Can a removed item be undone?", "options": ["Yes, for 5 seconds", "No"]}]\n```';
const SUGGESTION = 'They count as items until removed.\n```suggestions\n[{"kind": "criterion", "text": "Removing an item updates the total at once"}]\n```';

export default {
  "Edit and approve the spec": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open a new feature's spec", async () => {
      f = await draft(t);
      await t.see("Ask the agent to review");
    });
    await t.step("Add a done-when line", async () => {
      const body = t.page.locator("#spec-body");
      await body.fill(`${DRAFT}\n\n## Done when\n- Each line has a Remove button\n- The total updates\n`);
      await t.see("Saved", 10_000);
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).criteria.length === 2, { what: "the spec to save two done-when items" });
    });
    await t.step("Approve it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Approve spec" }));
      await t.see(t.page.getByText(/^Spec approved\./), 10_000);
      await t.see("Design it, or skip to build");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!after.spec_approved) throw new Error("not approved");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Spec/ }));
      await t.see(t.page.getByText(/^Approved\./));
    });
  },

  "The agent reviews the spec and asks": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open a new feature's spec", async () => {
      f = await draft(t);
    });
    t.scenario([{ mode: "plan", match: "Review the spec", text: "Two gaps.", result: QUESTIONS, sleep_ms: 500 }]);
    await t.step("Ask the agent to review", async () => {
      await t.tap(t.page.getByRole("button", { name: "Ask the agent to review" }));
      await t.see("2 questions from the agent", 20_000);
      await t.see("Ask before removing the last item?");
    });
    await t.step("Approve waits for the answers", async () => {
      await t.see("Answer the questions below to approve.");
      if (await t.page.getByRole("button", { name: "Approve spec" }).isEnabled()) throw new Error("Approve is enabled with open questions");
    });
    await t.step("Pick the suggested answers", async () => {
      await t.tap(t.page.getByRole("button", { name: "No, remove at once" }));
      await t.tap(t.page.getByRole("button", { name: "Yes, for 5 seconds" }));
      await t.see("All questions answered");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!after.spec.includes("## Decisions") || !after.spec.includes("Ask before removing the last item? → No, remove at once")) throw new Error(`spec: ${after.spec}`);
    });
    await t.step("Approve", async () => {
      await t.tap(t.page.getByRole("button", { name: "Approve spec" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).spec_approved, { what: "approval" });
    });
  },

  "Ask about the spec and add a suggestion": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open a new feature's spec", async () => {
      f = await draft(t);
    });
    t.scenario([{ mode: "plan", match: "Answer my question", text: "They count until removed.", result: SUGGESTION }]);
    await t.step("Ask a question in the chat", async () => {
      await t.see(t.page.getByPlaceholder("Ask the agent about the spec…"));
      await t.say("Do removed items still count toward the total?");
      await t.see("Suggested for the spec", 20_000);
    });
    await t.step("Add the suggestion to the spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Add to spec" }).first());
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).criteria.includes("Removing an item updates the total at once"), { what: "the criterion in the spec" });
      await t.see(t.page.getByText("Added").first());
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.see("스펙 승인");
    });
  },
};
