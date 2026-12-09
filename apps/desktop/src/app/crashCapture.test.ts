import { describe as suite, expect, it, vi } from "vitest";
import { describe, makeRecorder } from "./crashCapture";

suite("crash capture", () => {
  it("drops repeats of the same message within a minute", () => {
    let now = 0;
    const send = vi.fn(() => Promise.resolve());
    const record = makeRecorder(send, () => now);
    record("boom", "");
    record("boom", "");
    now = 61_000;
    record("boom", "");
    record("other", "");
    expect(send).toHaveBeenCalledTimes(3);
  });

  it("keeps the error name only when it says something", () => {
    expect(describe(new Error("nope"))[0]).toBe("nope");
    expect(describe(new TypeError("bad"))[0]).toBe("TypeError: bad");
    expect(describe("plain")).toEqual(["plain", ""]);
  });
});
