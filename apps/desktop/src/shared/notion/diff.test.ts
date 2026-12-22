import { describe, expect, it } from "vitest";
import { body, sideBySide } from "./diff";

describe("sideBySide", () => {
  it("marks what only one side has", () => {
    const d = sideBySide("# Guide\n\nRun it.\n\nUse it.\n", "# Guide\n\nRun it twice.\n\nUse it.\nThen rest.\n");
    expect(d.mine.map((l) => `${l.kind}:${l.text}`)).toEqual(["same:# Guide", "same:", "gone:Run it.", "same:", "same:Use it."]);
    expect(d.theirs.map((l) => `${l.kind}:${l.text}`)).toEqual(["same:# Guide", "same:", "new:Run it twice.", "same:", "same:Use it.", "new:Then rest."]);
  });

  it("leaves equal texts unmarked and drops front matter", () => {
    expect(sideBySide("a\nb\n", "a\nb").mine.every((l) => l.kind === "same")).toBe(true);
    expect(body("---\ntitle: T\nsource: notion\n---\n\n# T\n")).toBe("# T\n");
    expect(body("# T\n")).toBe("# T\n");
  });
});
