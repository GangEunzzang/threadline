const DRAFT = "Let customers remove an item\nA remove button on each cart line.";

async function draft(t) {
  const f = await t.rpc("feature.create", { repo: t.repo, description: DRAFT });
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Write it myself" }));
  await t.see(t.page.locator("#spec-body"));
  return f;
}

const DRAFTED = `Low-stock alerts on product pages

## Problem
People find out an item sold out only at checkout.

## Who it's for
Shoppers looking at items with fewer than 5 left.

## Done when
- A product with fewer than 5 left says how many are left
- Sold-out sizes are greyed out

## Out of scope
- Back-in-stock emails

## Screens
- Home
- New: Stock alerts

## Journeys
- See low stock: open a product with 3 left; it says Only 3 left

## Risks
- Stock counts lag the warehouse
`;
const DRAFT_REPLY = `Drafted it.\n\`\`\`spec\n${DRAFTED}\`\`\`\n\`\`\`questions\n[{"id":"q1","question":"Count per size or in total?","options":["Per size","In total"]}]\n\`\`\``;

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

  "Draft the spec from one line": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature that is only a request", async () => {
      f = await t.rpc("feature.create", { repo: t.repo, description: "Low-stock alerts on product pages" });
      await t.goFeature(f.id);
      await t.see("Let the agent write the spec");
    });
    t.scenario([{ mode: "plan", match: "Draft the spec", text: "Drafted it.", result: DRAFT_REPLY, sleep_ms: 800 }]);
    await t.step("Draft the spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft the spec" }));
      await t.see("Drafting the spec…");
      await t.see("1 question from the agent", 20_000);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (after.criteria.length !== 2 || !after.spec.includes("## Risks")) throw new Error(`spec: ${after.spec}`);
    });
    await t.step("It reads as a document with its screens", async () => {
      await t.see(t.page.getByRole("heading", { name: "Problem" }));
      await t.see(t.page.getByRole("button", { name: "Home", exact: true }).first());
      await t.see(t.page.getByText("Stock alerts", { exact: true }).first());
      await t.see(t.page.getByRole("complementary", { name: "About this spec" }).getByText("Done when"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Low-stock alerts on product pages" }));
    });
  },

  "Read the approved spec and its history": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("An approved spec that was edited", async () => {
      f = await t.rpc("feature.create", { repo: t.repo, description: "Low-stock alerts on product pages" });
      await t.rpc("spec.edit", { repo: t.repo, id: f.id, body: DRAFTED });
      await t.rpc("spec.approve", { repo: t.repo, id: f.id });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Spec/ }));
      await t.see(t.page.getByRole("heading", { name: "Who it's for" }));
    });
    await t.step("The rail shows done-when, decisions and versions", async () => {
      const rail = t.page.getByRole("complementary", { name: "About this spec" });
      await t.see(rail.getByText("A product with fewer than 5 left says how many are left"));
      await t.see(rail.getByText("History"));
      await t.see(rail.getByText("Approved").first());
    });
    await t.step("Compare the request with the approved spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Version 1" }));
      await t.see("v1 → current");
      await t.see(t.page.getByText("## Problem").first());
      await t.tap(t.page.getByRole("button", { name: "Back to the spec" }));
      await t.see(t.page.getByRole("heading", { name: "Problem" }));
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(t.page.getByText("이력").first());
    });
  },

  "A failed draft says it failed": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature that is only a request", async () => {
      f = await t.rpc("feature.create", { repo: t.repo, description: "Low-stock alerts on product pages" });
      await t.goFeature(f.id);
      await t.see("Only the request is written");
    });
    t.scenario([{ mode: "plan", match: "Draft the spec", error: true, text: "Not signed in.", result: "Not signed in." }]);
    await t.step("The agent's run fails", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft the spec" }));
      await t.idle(f.id);
      await t.see(t.page.getByText("Not signed in.").first(), 10_000);
    });
    await t.step("No false all-clear and the draft can be tried again", async () => {
      if (await t.page.getByText("The agent found no gaps in the spec.").count()) throw new Error("a failed draft reported no gaps");
      await t.see(t.page.getByRole("button", { name: "Draft the spec" }));
    });
  },

  "Approve with ⌘⇧Enter while a panel is open": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A written spec waiting for approval", async () => {
      f = await t.feature("Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count", { approve: false, build: false });
      await t.goFeature(f.id);
      await t.see(t.page.getByRole("button", { name: "Approve spec" }).first());
    });
    await t.step("Open the Files panel, which hides the Next step card", async () => {
      await t.tap(t.page.getByRole("button", { name: "Files", exact: true }));
      await t.page.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : undefined));
    });
    await t.step("⌘⇧Enter approves the spec", async () => {
      await t.page.keyboard.press("ControlOrMeta+Shift+Enter");
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).spec_approved, { what: "the spec to be approved" });
      await t.see(t.page.getByRole("tab", { name: /Design/, selected: true }), 10_000);
      if (await t.page.getByRole("button", { name: "Files", exact: true, pressed: true }).count()) throw new Error("the Files panel stayed over the next step");
    });
    await t.step("⌘K names it too, in Korean and dark", async () => {
      const second = await t.feature("Free shipping banner\nA banner over 50 dollars.\n\n## Done when\n- The banner shows", { approve: false, build: false });
      await t.lang("ko");
      await t.theme("dark");
      await t.goFeature(second.id);
      await t.see(t.page.getByRole("button", { name: "스펙 승인" }).first());
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.see(t.page.getByText("다음 할 일: 스펙 승인").first());
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: second.id })).spec_approved, { what: "the second spec to be approved" });
    });
  },
};
