import { describe, expect, it } from "vitest";
import { afterRelease, dictationLang, isVoiceKey, spliceDictation } from "./voice";

const key = (over: Partial<Parameters<typeof isVoiceKey>[0]>) => ({ key: " ", code: "Space", altKey: true, metaKey: false, ctrlKey: false, shiftKey: false, ...over });

describe("voice", () => {
  it("auto follows the app language", () => {
    expect(dictationLang("auto", "ko")).toBe("ko");
    expect(dictationLang("en", "ko")).toBe("en");
  });

  it("a tap keeps listening, a hold stops on release", () => {
    expect(afterRelease(120)).toBe("keep");
    expect(afterRelease(900)).toBe("stop");
  });

  it("only ⌥Space starts dictation", () => {
    expect(isVoiceKey(key({}))).toBe(true);
    expect(isVoiceKey(key({ altKey: false }))).toBe(false);
    expect(isVoiceKey(key({ metaKey: true }))).toBe(false);
    expect(isVoiceKey(key({ key: "a", code: "KeyA" }))).toBe(false);
  });

  it("puts dictated words at the caret with single spaces", () => {
    expect(spliceDictation("Fix the", "expired message", "")).toEqual({ text: "Fix the expired message", caret: 23 });
    expect(spliceDictation("", " 만료 날짜 표시 ", "")).toEqual({ text: "만료 날짜 표시", caret: 8 });
    expect(spliceDictation("a ", "b", "c")).toEqual({ text: "a b c", caret: 3 });
    expect(spliceDictation("x", "  ", "y")).toEqual({ text: "xy", caret: 1 });
  });
});
