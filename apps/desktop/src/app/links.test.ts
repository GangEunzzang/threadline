import { describe, expect, it } from "vitest";
import { parseLink } from "./links";

describe("threadline:// links", () => {
  it("open a feature in a repository", () => {
    expect(parseLink("threadline://open?repo=%2FUsers%2Fme%2Fmy%20shop&feature=FEAT-3")).toEqual({ repo: "/Users/me/my shop", feature: "FEAT-3" });
    expect(parseLink("threadline://open?repo=%2Fr")).toEqual({ repo: "/r", feature: null });
    expect(parseLink("threadline://open?repo=%2Fr&feature=..%2Fx")).toEqual({ repo: "/r", feature: null });
    expect(parseLink("https://example.com/?repo=x")).toBeNull();
    expect(parseLink("threadline://open")).toBeNull();
    expect(parseLink("threadline://brief")).toEqual({ brief: true });
  });
});
