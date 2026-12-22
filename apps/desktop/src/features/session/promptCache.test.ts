import { describe, expect, it } from "vitest";
import { cacheLeft, clock, lapsingSoon } from "./promptCache";

describe("prompt cache timer", () => {
  const cache = { at_ms: 1_000_000, ttl_s: 300 };

  it("counts down from the latest request and ends when the cache lapses", () => {
    expect(cacheLeft(cache, 1_000_000)).toBe(300);
    expect(cacheLeft(cache, 1_000_000 + 45_500)).toBe(255);
    expect(cacheLeft(cache, 1_000_000 + 300_000)).toBeNull();
    expect(cacheLeft(null, 0)).toBeNull();
  });

  it("never shows more than the cache's lifetime when clocks disagree", () => {
    expect(cacheLeft(cache, 900_000)).toBe(300);
  });

  it("reads as minutes and seconds, or whole minutes for long caches", () => {
    expect(clock(255)).toBe("4:15");
    expect(clock(9)).toBe("0:09");
    expect(clock(3540)).toBe("59 min");
  });

  it("warns in the last minute, or the last tenth of an hour-long cache", () => {
    expect(lapsingSoon(61, 300)).toBe(false);
    expect(lapsingSoon(60, 300)).toBe(true);
    expect(lapsingSoon(360, 3600)).toBe(true);
    expect(lapsingSoon(400, 3600)).toBe(false);
  });
});
