import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { earlierPrompts, fileScore, ownWords, recallStep, replaceTrigger, searchFiles, tokens, triggerAt } from "./composerText";

const ev = (seq: number, kind: EventKind): Event => ({ seq, feature_id: "FEAT-1", at_ms: seq, v: 1, kind });

describe("triggers", () => {
  it("finds an @ mention being typed, but not an email address", () => {
    expect(triggerAt("look at @src/ca", 15)).toEqual({ kind: "@", query: "src/ca", start: 8, end: 15 });
    expect(triggerAt("@", 1)).toEqual({ kind: "@", query: "", start: 0, end: 1 });
    expect(triggerAt("mail me@example.com", 19)).toBeNull();
    expect(triggerAt("@src/a.rs done", 14)).toBeNull();
  });

  it("finds a / prompt only at the start of the message", () => {
    expect(triggerAt("/rev", 4)).toEqual({ kind: "/", query: "rev", start: 0, end: 4 });
    expect(triggerAt("use a/b", 7)).toBeNull();
    expect(triggerAt("/review now", 11)).toBeNull();
  });

  it("puts the pick where the trigger was", () => {
    const t = triggerAt("see @cou and", 8);
    expect(t && replaceTrigger("see @cou and", t, "@src/cart/coupon.rs")).toEqual({ text: "see @src/cart/coupon.rs and", caret: 23 });
    const end = triggerAt("see @cou", 8);
    expect(end && replaceTrigger("see @cou", end, "@src/a.rs")).toEqual({ text: "see @src/a.rs ", caret: 14 });
    const slash = triggerAt("/rev", 4);
    expect(slash && replaceTrigger("/rev", slash, "Review the diff")).toEqual({ text: "Review the diff", caret: 15 });
  });
});

describe("file search", () => {
  const files = ["src/cart/coupon.rs", "src/lib.rs", "docs/coupons.md", "src/checkout/cart_total.rs", "README.md"];

  it("ranks file names over folders over scattered letters", () => {
    expect(searchFiles(files, "coupon")).toEqual(["src/cart/coupon.rs", "docs/coupons.md"]);
    expect(searchFiles(files, "cart")[0]).toBe("src/checkout/cart_total.rs");
    expect(searchFiles(files, "sct")).toContain("src/checkout/cart_total.rs");
    expect(fileScore("README.md", "zzz")).toBeNull();
    expect(searchFiles(files, "", 2)).toHaveLength(2);
  });
});

describe("recalling earlier prompts", () => {
  it("keeps the person's words and leaves out notes for the agent", () => {
    expect(ownWords("Fix it\n\nAttached files (read them as part of this message):\n- /a.png")).toBe("Fix it");
    expect(ownWords("This button\n\nAbout this element in the running app (http://x):\n- selector: `b`")).toBe("This button");
    const events = [
      ev(1, { type: "message_sent", text: "First" }),
      ev(2, { type: "design_requested", round: 1, screen: "s", brief: "Calmer" }),
      ev(3, { type: "design_requested", round: 2, screen: "s", brief: "Imported shot.png" }),
      ev(4, { type: "message_sent", text: "Second" }),
    ];
    expect(earlierPrompts(events)).toEqual(["First", "Calmer", "Second"]);
  });

  it("walks back with ↑ and returns to the draft with ↓", () => {
    const list = ["one", "two"];
    const a = recallStep({ index: null, stash: "" }, "up", list, "my draft");
    expect(a?.text).toBe("two");
    const b = a && recallStep(a.state, "up", list, a.text);
    expect(b?.text).toBe("one");
    expect(b && recallStep(b.state, "up", list, b.text)).toBeNull();
    const c = b && recallStep(b.state, "down", list, b.text);
    const d = c && recallStep(c.state, "down", list, c.text);
    expect(d).toEqual({ state: { index: null, stash: "" }, text: "my draft" });
    expect(recallStep({ index: null, stash: "" }, "up", [], "")).toBeNull();
  });
});

it("writes token counts short", () => {
  expect(tokens(812)).toBe("812");
  expect(tokens(42_300)).toBe("42.3k");
  expect(tokens(200_000)).toBe("200k");
  expect(tokens(1_000_000)).toBe("1M");
});
