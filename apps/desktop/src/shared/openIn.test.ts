import { describe, expect, it } from "vitest";
import { appKind, pickApp } from "./openIn";

describe("pickApp", () => {
  it("uses the chosen app while it is installed", () => {
    expect(pickApp(["cursor", "zed", "finder"], "zed")).toBe("zed");
  });

  it("falls back to the first editor, then Finder", () => {
    expect(pickApp(["cursor", "zed", "finder"], "vs_code")).toBe("cursor");
    expect(pickApp(["terminal", "webstorm", "finder"], null)).toBe("webstorm");
    expect(pickApp(["terminal", "ghostty", "finder"], null)).toBe("finder");
    expect(pickApp(["terminal", "ghostty", "finder"], "ghostty")).toBe("ghostty");
    expect(pickApp(["finder"], null)).toBe("finder");
    expect(pickApp([], null)).toBe("finder");
    expect(pickApp(["terminal"], null)).toBe("terminal");
  });

  it("tells editors, terminals and Finder apart", () => {
    expect(["rustrover", "warp", "finder"].map((a) => appKind(a as never))).toEqual(["editor", "terminal", "finder"]);
  });
});
