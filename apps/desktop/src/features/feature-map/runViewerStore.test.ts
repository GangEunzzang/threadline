import { describe, expect, it } from "vitest";
import { clampStage, quickSizeOf, readSizes, STAGE_MAX, STAGE_MIN } from "./runViewerStore";

describe("device size", () => {
  it("reads only sizes it knows, per repository", () => {
    expect(readSizes(JSON.stringify({ "/a": "fit", "/b": 610.4, "/c": "huge", "/d": null, "/e": 10 }))).toEqual({ "/a": "fit", "/b": 610, "/e": STAGE_MIN });
  });

  it("starts empty from nothing or junk", () => {
    expect(readSizes(null)).toEqual({});
    expect(readSizes("{")).toEqual({});
    expect(readSizes("[1]")).toEqual({});
  });

  it("names the quick size a dragged height lands on", () => {
    expect(quickSizeOf("fit")).toBe("fit");
    expect(quickSizeOf(720)).toBe("l");
    expect(quickSizeOf(600)).toBeNull();
  });

  it("keeps a dragged height in bounds", () => {
    expect(clampStage(0)).toBe(STAGE_MIN);
    expect(clampStage(99_999)).toBe(STAGE_MAX);
  });
});
