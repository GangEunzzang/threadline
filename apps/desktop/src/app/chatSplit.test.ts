import { describe, expect, it } from "vitest";
import { CHAT_MAX, CHAT_MIN, chatBounds, chatWidth, clampChat, defaultChat, migrateWidth, readWidth, STAGE_MIN } from "./chatSplit";

const body = (window: number) => window - 232 - 16;

describe("chat split", () => {
  it("opens with the chat as the narrow side at every window size", () => {
    for (const window of [1024, 1280, 1440, 1728, 1920]) {
      const chat = defaultChat(body(window));
      expect(chat, `${window}`).toBeLessThanOrEqual(440);
      expect(body(window) - chat, `${window}`).toBeGreaterThan(chat);
    }
    expect(defaultChat(body(1280))).toBe(400);
    expect(defaultChat(body(1440))).toBe(400);
    expect(defaultChat(body(1728))).toBe(440);
  });

  it("keeps the chat between its minimum and maximum and the stage above its minimum", () => {
    expect(clampChat(100, 1200)).toBe(CHAT_MIN);
    expect(clampChat(5000, 1200)).toBe(CHAT_MAX);
    expect(clampChat(5000, 1100)).toBe(1100 - STAGE_MIN);
    expect(clampChat(500, 1200)).toBe(500);
    expect(chatBounds(1480)).toEqual({ min: CHAT_MIN, max: CHAT_MAX });
  });

  it("gives the stage the larger share of a body too small for both minimums", () => {
    const { min, max } = chatBounds(body(1024));
    expect(min).toBe(max);
    expect(min).toBe(310);
    expect(body(1024) - min).toBeGreaterThan(440);
    expect(clampChat(900, 600)).toBe(300);
    expect(clampChat(600, 0)).toBe(600);
  });

  it("uses the default until the user drags, then the dragged width refitted to the window", () => {
    expect(chatWidth(1200, null)).toBe(400);
    expect(chatWidth(1200, 520)).toBe(520);
    expect(chatWidth(1000, 620)).toBe(1000 - STAGE_MIN);
    expect(chatWidth(1600, 1014)).toBe(CHAT_MAX);
  });

  it("drops a width saved before the chat had a maximum", () => {
    expect(migrateWidth(null, "1014")).toBeNull();
    expect(migrateWidth(null, "200")).toBeNull();
    expect(migrateWidth(null, "480")).toBe(480);
    expect(migrateWidth("520", "1014")).toBe(520);
    expect(migrateWidth("5000", null)).toBe(CHAT_MAX);
    expect(migrateWidth(null, null)).toBeNull();
  });

  it("reads only a positive stored number", () => {
    expect(readWidth(null)).toBeNull();
    expect(readWidth("")).toBeNull();
    expect(readWidth("abc")).toBeNull();
    expect(readWidth("-4")).toBeNull();
    expect(readWidth("512.4")).toBe(512);
  });
});
