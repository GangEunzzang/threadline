// What the stand-in agent answers during a real-use run, so the harness runs with no account (CI).
// The answers carry the shapes that broke on a real repository: nested done-when bullets, a spec with no screens,
// evidence keyed by item, and costs that differ per run so a wrong total shows.

export const TASK = `Round pick list weights to the nearest 10 grams

The DOCK-9X scanners report weights to the gram, which makes pick lists noisy. Keep the stored weight exact and round only what the pick list shows.`;

const ITEMS = [
  "Pick lists show weights rounded to the nearest 10 grams",
  "The stored weight stays exact",
  "The checks pass",
];

const SPEC = `Round pick list weights to the nearest 10 grams

## Problem
The DOCK-9X scanners report weights to the gram, which makes pick lists noisy.

## Who it's for
People packing at the desk.

## Done when
- ${ITEMS[0]}
  - 14 grams shows as 10
  - 15 grams shows as 20
- ${ITEMS[1]}
  - \`shipments.weight_grams\` is not rewritten
- ${ITEMS[2]}

## Out of scope
- Changing what the scanners send

## Screens
- None: this service has no UI

## Risks
- Rounding twice
`;

const QUESTIONS = [{ id: "q1", question: "Round half up or half to even?", options: ["Half up", "Half to even"] }];

const criteria = (items) => "Built it.\n\n```criteria\n" + JSON.stringify(items.map((criterion, i) => ({ criterion, status: "done", note: ["weights.py rounds for display", "the model is untouched", "scripts/check.py passes"][i] }))) + "\n```";

/** Rules for fakes/scenario.mjs. `expect` is the fixture's ground truth, when the repository has one. */
export function scenario(expect = {}) {
  const file = expect.endpoints ? "app/pick_lists/display.py" : "realuse_note.py";
  return [
    { mode: "plan", match: "Draft the spec", text: "Drafted it.", result: `Drafted it.\n\`\`\`spec\n${SPEC}\`\`\`\n\`\`\`questions\n${JSON.stringify(QUESTIONS)}\n\`\`\``, cost: 0.37, sleep_ms: 300 },
    { mode: "edit", match: "as the spec says", edits: { [file]: "def shown_weight(grams: int) -> int:\n    return int(grams / 10 + 0.5) * 10\n" }, text: criteria(ITEMS), result: criteria(ITEMS), cost: 1.21, sleep_ms: 300 },
    { edits: null, text: "Nothing to change.", result: "Nothing to change.", cost: 0.05 },
  ];
}
