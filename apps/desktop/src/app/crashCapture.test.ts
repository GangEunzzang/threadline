import { describe, expect, it, vi } from "vitest";
import { frozenFor, makeRecorder } from "./crashCapture";

describe("crash capture", () => {
  it("counts a stall only while the window is visible and focused", () => {
    expect(frozenFor({ at: 0, awake: true }, 7000, true)).toBe(6);
    expect(frozenFor({ at: 0, awake: true }, 2000, true)).toBeNull();
    expect(frozenFor({ at: 0, awake: false }, 9000, true)).toBeNull();
    expect(frozenFor({ at: 0, awake: true }, 9000, false)).toBeNull();
  });

  it("drops repeats of the same message within a minute", () => {
    let now = 0;
    const send = vi.fn(() => Promise.resolve());
    const record = makeRecorder(send, () => now);
    record("error", "boom", "");
    record("error", "boom", "");
    now = 61_000;
    record("error", "boom", "");
    record("hang", "slow", "");
    expect(send).toHaveBeenCalledTimes(3);
  });
});
