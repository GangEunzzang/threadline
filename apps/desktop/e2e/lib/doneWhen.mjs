// A backend feature whose "Done when" has nested bullets, built by an agent that reports on the three items.
import { mkdirSync } from "node:fs";
import { join } from "node:path";

export const NESTED_SPEC = `Export orders as CSV
Support asks for a spreadsheet of orders every week.

## Done when
- Orders export as CSV from the orders API
  - One row per order
  - Dates are ISO 8601
- The export respects the active filters
  - Status filter
  - Date range
- A large export streams instead of loading everything

## Out of scope
- Excel files
`;

const NOTES = '[{"path": "app/orders/router.py", "line": 1, "text": "The export streams 500 rows at a time"}]';

const report = (third) =>
  JSON.stringify([
    { criterion: "Orders export as CSV from the orders API", status: "done", note: "GET /orders/export returns text/csv" },
    { criterion: "The export respects the active filters", status: "done", note: "status and date range reach the query" },
    { criterion: "A large export streams instead of loading everything", status: third, note: third === "done" ? "StreamingResponse, 500 rows a chunk" : "still loads every row" },
  ]);

export const reply = (third = "done") =>
  `The export is in and both routers share one helper.

| Run | Scope | Result |
|---|---|---|
| pytest | tests/orders | 12 passed |
| ruff | 3 files | clean |

\`\`\`notes
${NOTES}
\`\`\`
\`\`\`criteria
${report(third)}
\`\`\``;

export const buildRule = (third = "done") => ({
  mode: "edit",
  match: "Build",
  edits: {
    "app/orders/router.py": "from fastapi import APIRouter\n\nrouter = APIRouter(prefix=\"/orders\")\n\n\n@router.get(\"/export\")\ndef export_orders():\n    return \"id,total\\n\"\n",
    "app/customers/router.py": "from fastapi import APIRouter\n\nrouter = APIRouter(prefix=\"/customers\")\n\n\n@router.get(\"/export\")\ndef export_customers():\n    return \"id,name\\n\"\n",
    "app/orders/export.py": "def rows(orders):\n    for order in orders:\n        yield f\"{order.id},{order.total}\\n\"\n",
  },
  text: reply(third),
  result: reply(third),
});

/** A screenshot under DIFF_SHOTS, for before and after comparisons; nothing without it. */
export async function shot(t, name) {
  const dir = process.env.DIFF_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  await t.page.waitForTimeout(400);
  await t.page.screenshot({ path: join(dir, `${name}.png`) });
}
