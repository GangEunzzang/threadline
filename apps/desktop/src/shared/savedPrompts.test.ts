import { describe, expect, it } from "vitest";
import { promptName, useSavedPrompts } from "./savedPrompts";

describe("saved prompts", () => {
  it("are kept per repository, once each", () => {
    const s = useSavedPrompts.getState();
    const a = s.save("/r1", "  Review the diff for missing tests\nand list them  ");
    expect(a?.name).toBe("Review the diff for missing tests");
    expect(s.save("/r1", "Review the diff for missing tests\nand list them")?.id).toBe(a?.id);
    expect(s.save("/r1", "   ")).toBeNull();
    s.save("/r2", "Other repo");
    expect(useSavedPrompts.getState().byRepo["/r1"]).toHaveLength(1);
    s.remove("/r1", a?.id ?? "");
    expect(useSavedPrompts.getState().byRepo["/r1"]).toHaveLength(0);
  });

  it("hand a prompt picked in ⌘K only to the chat it was meant for", () => {
    const s = useSavedPrompts.getState();
    s.insert("FEAT-2", "Write the changelog line");
    expect(s.take("FEAT-1")).toBeNull();
    expect(s.take("FEAT-2")).toBe("Write the changelog line");
    expect(s.take("FEAT-2")).toBeNull();
  });

  it("name long prompts by their first words", () => {
    expect(promptName("x".repeat(60))).toBe(`${"x".repeat(48)}…`);
  });
});
