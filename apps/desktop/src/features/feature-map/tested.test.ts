import { describe, expect, it } from "vitest";
import { testedCode } from "./tested";

describe("the code a run tested", () => {
  it("shows the short commit and its pull request title", () => {
    expect(testedCode({ commit: "4e6671ca23f2b14d00696b386a42f48b59cce456", title: "#215 Category keywords", dirty: false })).toBe("4e6671c · #215 Category keywords");
    expect(testedCode({ commit: "4e6671ca23f2", title: "", dirty: true })).toBe("4e6671c");
  });
});
