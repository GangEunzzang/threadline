import { describe, expect, it } from "vitest";
import { driver, keyInput, pageName, ratio, recent, toPage, verb } from "./model";

const key = (k: string, m: Partial<{ metaKey: boolean; ctrlKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) => ({ key: k, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...m });

describe("agent browser", () => {
  it("says who is driving", () => {
    expect(driver({ you_control: true, agent_active: true })).toBe("you");
    expect(driver({ you_control: false, agent_active: true })).toBe("agent");
    expect(driver({ you_control: false, agent_active: false })).toBe("idle");
  });

  it("maps a click on the picture to the page", () => {
    const rect = { left: 100, top: 50, width: 640, height: 400 };
    expect(toPage(420, 250, rect, { width: 1280, height: 800 })).toEqual({ x: 640, y: 400 });
    expect(toPage(90, 250, rect, { width: 1280, height: 800 })).toBeNull();
    expect(toPage(1, 1, { left: 0, top: 0, width: 0, height: 0 }, { width: 1280, height: 800 })).toBeNull();
  });

  it("passes typing and named keys, keeps app shortcuts", () => {
    expect(keyInput(key("a"))).toEqual({ kind: "text", text: "a" });
    expect(keyInput(key("A", { shiftKey: true }))).toEqual({ kind: "text", text: "A" });
    expect(keyInput(key("Enter"))).toEqual({ kind: "key", key: "Enter" });
    expect(keyInput(key("Tab", { shiftKey: true }))).toEqual({ kind: "key", key: "Shift+Tab" });
    expect(keyInput(key("a", { ctrlKey: true }))).toEqual({ kind: "key", key: "Control+a" });
    expect(keyInput(key("k", { metaKey: true }))).toBeNull();
    expect(keyInput(key("Shift"))).toBeNull();
  });

  it("lists the newest activity first", () => {
    const e = (kind: string, at_ms: number) => ({ at_ms, by: "agent" as const, kind, target: null, ok: true, detail: null });
    const log = [e("open", 1), e("click", 2), e("mystery", 3)];
    expect(recent(log, 2).map((x) => x.at_ms)).toEqual([3, 2]);
    expect(verb(log[2]!)).toBe("other");
    expect(verb(log[1]!)).toBe("click");
  });

  it("names a capture after the page", () => {
    expect(pageName(" Orders ", "http://localhost:3000/orders")).toBe("Orders");
    expect(pageName("", "http://localhost:3000/orders/new")).toBe("new");
    expect(pageName("", "http://localhost:3000/")).toBe("localhost");
    expect(pageName("", "not an address")).toBe("");
  });

  it("names the new commands in the log and keeps unknown ones generic", () => {
    const e = (kind: string) => ({ at_ms: 0, by: "agent" as const, kind, target: null, ok: true, detail: null });
    expect(verb(e("drag"))).toBe("drag");
    expect(verb(e("profile"))).toBe("profile");
    expect(verb(e("teleport"))).toBe("other");
  });

  it("sizes the stage to the emulated device", () => {
    expect(ratio(null, { width: 1280, height: 800 })).toBeCloseTo(1.6);
    expect(ratio({ width: 393, height: 852 }, { width: 1280, height: 800 })).toBeCloseTo(393 / 852);
    expect(ratio({ width: 0, height: 0 }, { width: 0, height: 0 })).toBeCloseTo(1.6);
  });
});
