import { describe, expect, it } from "vitest";
import { pickApp } from "./openIn";

describe("pickApp", () => {
  it("uses the chosen app while it is installed", () => {
    expect(pickApp(["cursor", "zed", "finder"], "zed")).toBe("zed");
  });

  it("falls back to the first editor, then Finder", () => {
    expect(pickApp(["cursor", "zed", "finder"], "vs_code")).toBe("cursor");
    expect(pickApp(["finder"], null)).toBe("finder");
    expect(pickApp([], null)).toBe("finder");
  });
});
