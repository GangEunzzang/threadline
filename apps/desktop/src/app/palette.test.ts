import { describe, expect, it } from "vitest";
import { filterCommands, score, type Command } from "./palette";

const cmd = (label: string): Command => ({ id: label, label, group: "Actions", run: () => undefined });

describe("palette", () => {
  it("ranks prefix, then substring, then in-order letters", () => {
    expect(score("New feature", "new")).toBe(0);
    expect(score("Open design system", "design")).toBeGreaterThan(1);
    expect(score("Design system", "dsys")).toBe(3);
    expect(score("Inbox", "zz")).toBeNull();
    expect(filterCommands([cmd("Theme: Dark"), cmd("Design system"), cmd("Designs")], "des").map((c) => c.label)).toEqual(["Designs", "Design system"]);
  });
});
