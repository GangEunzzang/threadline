import { expect, it } from "vitest";
import { usePromptInsert } from "./savedPrompts";

it("hands a prompt picked in ⌘K only to the chat it was meant for", () => {
  const s = usePromptInsert.getState();
  s.insert("FEAT-2", "Write the changelog line");
  expect(s.take("FEAT-1")).toBeNull();
  expect(s.take("FEAT-2")).toEqual({ feature: "FEAT-2", text: "Write the changelog line" });
  expect(s.take("FEAT-2")).toBeNull();
  s.send("FEAT-2", "Build it");
  expect(s.take("FEAT-2")).toMatchObject({ text: "Build it", send: true });
});
