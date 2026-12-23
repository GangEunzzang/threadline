import { describe, expect, it } from "vitest";
import { bezelRadius, bootTarget, driver, gesture, keyInput, recent, toScreen, verb } from "./model";

const rect = { left: 100, top: 50, width: 300, height: 650 };

describe("positions on the device's picture", () => {
  it("maps a pointer to 0..1 from the top left of the picture", () => {
    expect(toScreen(100, 50, rect)).toEqual({ x: 0, y: 0 });
    expect(toScreen(250, 375, rect)).toEqual({ x: 0.5, y: 0.5 });
    expect(toScreen(400, 700, rect)).toEqual({ x: 1, y: 1 });
    expect(toScreen(175, 212.5, rect)).toEqual({ x: 0.25, y: 0.25 });
  });

  it("ignores pointers outside the picture and a picture with no size", () => {
    expect(toScreen(99, 60, rect)).toBeNull();
    expect(toScreen(200, 701, rect)).toBeNull();
    expect(toScreen(10, 10, { left: 0, top: 0, width: 0, height: 0 })).toBeNull();
  });

  it("stays the same share of the screen whatever size the picture is drawn at", () => {
    const small = toScreen(100 + 30, 50 + 65, { ...rect, width: 150, height: 325 });
    const big = toScreen(100 + 120, 50 + 260, { ...rect, width: 600, height: 1300 });
    expect(small).toEqual({ x: 0.2, y: 0.2 });
    expect(big).toEqual(small);
  });
});

describe("gestures", () => {
  it("tells a tap, a long press and a swipe apart", () => {
    expect(gesture({ x: 0.5, y: 0.5 }, { x: 0.505, y: 0.5 }, 90)).toEqual({ kind: "tap", x: 0.5, y: 0.5 });
    expect(gesture({ x: 0.5, y: 0.5 }, { x: 0.5, y: 0.51 }, 700)).toEqual({ kind: "long_press", x: 0.5, y: 0.5 });
    expect(gesture({ x: 0.5, y: 0.8 }, { x: 0.5, y: 0.2 }, 240)).toEqual({ kind: "swipe", x1: 0.5, y1: 0.8, x2: 0.5, y2: 0.2, ms: 240 });
    expect(gesture({ x: 0.1, y: 0.1 }, { x: 0.9, y: 0.1 }, 9000)).toMatchObject({ kind: "swipe", ms: 2000 });
    expect(gesture({ x: 0.1, y: 0.1 }, { x: 0.9, y: 0.1 }, 5)).toMatchObject({ kind: "swipe", ms: 80 });
  });

  it("sends typing and leaves shortcuts to Threadline", () => {
    const plain = { metaKey: false, ctrlKey: false, altKey: false };
    expect(keyInput({ key: "a", ...plain })).toEqual({ kind: "text", text: "a" });
    expect(keyInput({ key: " ", ...plain })).toEqual({ kind: "text", text: " " });
    expect(keyInput({ key: "Enter", ...plain })).toEqual({ kind: "key", key: "enter" });
    expect(keyInput({ key: "Backspace", ...plain })).toEqual({ kind: "key", key: "backspace" });
    expect(keyInput({ key: "k", ...plain, metaKey: true })).toBeNull();
    expect(keyInput({ key: "Shift", ...plain })).toBeNull();
  });
});

describe("the pane's small rules", () => {
  it("says who drives", () => {
    expect(driver({ you_control: true, agent_active: true })).toBe("you");
    expect(driver({ you_control: false, agent_active: true })).toBe("agent");
    expect(driver({ you_control: false, agent_active: false })).toBe("idle");
  });

  it("rounds a phone more than a tablet", () => {
    expect(bezelRadius(1179, 2556, true)).toBe(0.14);
    expect(bezelRadius(2556, 1179, true)).toBe(0.14);
    expect(bezelRadius(1080, 2400, false)).toBe(0.09);
    expect(bezelRadius(1640, 2360, true)).toBe(0.05);
  });

  it("names log entries and shows the newest first", () => {
    const e = (kind: string, at_ms: number) => ({ kind, at_ms, by: "agent" as const, target: null, ok: true, detail: null });
    expect(verb(e("long_press", 1))).toBe("long_press");
    expect(verb(e("something_new", 1))).toBe("other");
    expect(recent([e("tap", 1), e("type", 2), e("swipe", 3)], 2).map((x) => x.kind)).toEqual(["swipe", "type"]);
  });
});

describe("what a boot fix starts", () => {
  const devices = [{ id: "AAAA-1111", name: "iPhone 16", os: "iOS 18.2", platform: "ios" as const }];
  it("names a listed simulator instead of its id", () => {
    expect(bootTarget("xcrun simctl boot AAAA-1111", devices)).toEqual({ name: "iPhone 16", os: "iOS 18.2", emulator: false });
  });
  it("reads an Android virtual device's name from the emulator command", () => {
    expect(bootTarget("nohup '/sdk/emulator/emulator' -avd Pixel_8_API_35 -no-window >/dev/null 2>&1 &", devices)).toEqual({ name: "Pixel 8 API 35", os: "Android", emulator: true });
  });
  it("leaves other fixes alone", () => {
    expect(bootTarget("brew install idb-companion", devices)).toBeNull();
  });
});
