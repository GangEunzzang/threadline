import { describe, expect, it } from "vitest";
import { CHAT_MIN, chatWidth, clampChat, defaultRatio, readWidth, STAGE_MIN } from "./chatSplit";

describe("chat split", () => {
  it("gives text-heavy steps a wider chat and visual ones a wider stage", () => {
    expect(defaultRatio("spec")).toBe(0.5);
    expect(defaultRatio("checks")).toBe(0.5);
    expect(defaultRatio("design")).toBeLessThan(defaultRatio("changes"));
    expect(defaultRatio("browser")).toBe(defaultRatio("design"));
    expect(defaultRatio("changes")).toBe(0.45);
  });

  it("keeps both minimums", () => {
    expect(clampChat(100, 1200)).toBe(CHAT_MIN);
    expect(clampChat(5000, 1200)).toBe(1200 - STAGE_MIN);
    expect(clampChat(600, 1200)).toBe(600);
  });

  it("shares a body too small for both minimums", () => {
    expect(clampChat(600, 700)).toBe(315);
    expect(clampChat(600, 0)).toBe(600);
  });

  it("uses the step default until the user drags, then the dragged width", () => {
    expect(chatWidth(1200, null, "spec")).toBe(600);
    expect(chatWidth(1200, null, "design")).toBe(456);
    expect(chatWidth(1200, 700, "design")).toBe(700);
  });

  it("refits a stored width when the window gets smaller", () => {
    expect(chatWidth(900, 700, "spec")).toBe(900 - STAGE_MIN);
    expect(chatWidth(1600, 700, "spec")).toBe(700);
  });

  it("reads only a positive stored number", () => {
    expect(readWidth(null)).toBeNull();
    expect(readWidth("")).toBeNull();
    expect(readWidth("abc")).toBeNull();
    expect(readWidth("-4")).toBeNull();
    expect(readWidth("512.4")).toBe(512);
  });
});
