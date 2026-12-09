import { describe, expect, it } from "vitest";
import { afterCheck, readBlocker, type UpdateInfo } from "./update";

const found: UpdateInfo = { available: true, version: "0.2.0", notes: null, from_source: false, behind: 0 };
const none: UpdateInfo = { ...found, available: false };

describe("updates", () => {
  it("installs on its own only in automatic mode", () => {
    expect(afterCheck("auto", found)).toBe("install");
    expect(afterCheck("ask", found)).toBe("notify");
    expect(afterCheck("off", found)).toBe("notify");
    expect(afterCheck("auto", none)).toBe("none");
  });

  it("reads why an install did not start", () => {
    expect(readBlocker("busy:2")).toEqual({ kind: "busy", running: 2 });
    expect(readBlocker("dirty")).toEqual({ kind: "dirty" });
    expect(readBlocker("branch")).toEqual({ kind: "branch" });
    expect(readBlocker("build:error: linker failed")).toEqual({ kind: "build", log: "error: linker failed" });
    expect(readBlocker(new Error("network down"))).toEqual({ kind: "other", message: "network down" });
  });
});
