import { describe, expect, it } from "vitest";
import { size, used, withCurrent } from "./storage";

describe("run storage", () => {
  it("writes sizes the short way", () => {
    expect(size(512)).toBe("512 B");
    expect(size(145 * 1024 ** 2)).toBe("145 MB");
    expect(size(1.25 * 1024 ** 3)).toBe("1.3 GB");
  });

  it("keeps a saved value that isn't a preset among the choices", () => {
    expect(withCurrent([1, 2, 5], 2)).toEqual([1, 2, 5]);
    expect(withCurrent([1, 2, 5], 4)).toEqual([1, 2, 4, 5]);
  });

  it("says how full storage is against the cap", () => {
    const view = { total_bytes: 512 * 1024 ** 2, video_bytes: 0, runs: 3, pinned: 0, settings: { keep_videos: 2, cap_mb: 1024 } };
    expect(used(view)).toBe(50);
    expect(used({ ...view, total_bytes: 4 * 1024 ** 3 })).toBe(100);
  });
});
