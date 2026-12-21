import { describe, expect, it } from "vitest";
import { clockOf, dayOf, minuteOf, mondayOf, reportBlocks } from "./report";

const MARKDOWN = `# Work report · Dec 7 – Dec 11

**orders-api** · **2 pull requests merged · 1 open · 5 commits**

## Done

### app/orders

- **ENG-41 Bulk export of orders** — Orders can be exported as CSV. 3 commits, 5 files in app/orders and docs.
  - [#11](https://github.com/acme/orders-api/pull/11) Bulk export of orders (merged)
  - \`aaaa1111\` export orders as csv
  - … 3 more commits

## Next

- **ENG-41 Retry failed exports**: #14 is open and its checks fail (unit).
`;

describe("the report on screen", () => {
  it("reads the report's own Markdown into blocks", () => {
    expect(reportBlocks(MARKDOWN)).toEqual([
      { kind: "title", text: "Work report · Dec 7 – Dec 11" },
      { kind: "facts", parts: ["orders-api", "2 pull requests merged", "1 open", "5 commits"] },
      { kind: "section", text: "Done" },
      { kind: "group", text: "app/orders" },
      { kind: "entry", name: "ENG-41 Bulk export of orders", text: "Orders can be exported as CSV. 3 commits, 5 files in app/orders and docs." },
      { kind: "pr", number: "11", url: "https://github.com/acme/orders-api/pull/11", title: "Bulk export of orders", state: "merged" },
      { kind: "commit", sha: "aaaa1111", text: "export orders as csv" },
      { kind: "note", text: "… 3 more commits" },
      { kind: "section", text: "Next" },
      { kind: "entry", name: "ENG-41 Retry failed exports", text: "#14 is open and its checks fail (unit)." },
    ]);
  });

  it("keeps a pull request without a link and an entry without a summary", () => {
    expect(reportBlocks("## Done\n\n- **main Straight on main**\n  - #13 fix: round order totals (ENG-52) (merged)\n")).toEqual([
      { kind: "section", text: "Done" },
      { kind: "entry", name: "main Straight on main", text: "" },
      { kind: "pr", number: "13", url: "", title: "fix: round order totals (ENG-52)", state: "merged" },
    ]);
  });

  it("works out days and schedule times", () => {
    const wed = new Date(2026, 11, 9, 15, 30).getTime();
    expect(dayOf(wed)).toBe("2026-12-09");
    expect(dayOf(mondayOf(wed))).toBe("2026-12-07");
    expect(dayOf(mondayOf(new Date(2026, 11, 13, 23, 0).getTime()))).toBe("2026-12-07");
    expect(clockOf(9 * 60)).toBe("09:00");
    expect(minuteOf("13:45")).toBe(13 * 60 + 45);
    expect(minuteOf("25:00")).toBeNull();
    expect(minuteOf("soon")).toBeNull();
  });
});
