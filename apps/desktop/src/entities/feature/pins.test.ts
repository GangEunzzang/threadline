import { describe, expect, it } from "vitest";
import { movePin, togglePin } from "./pins";

describe("pins", () => {
  it("adds to the end and removes on toggle", () => {
    expect(togglePin(["FEAT-1"], "FEAT-2")).toEqual(["FEAT-1", "FEAT-2"]);
    expect(togglePin(["FEAT-1", "FEAT-2"], "FEAT-1")).toEqual(["FEAT-2"]);
  });

  it("moves a pin to a new place", () => {
    const ids = ["FEAT-1", "FEAT-2", "FEAT-3"];
    expect(movePin(ids, 0, 2)).toEqual(["FEAT-2", "FEAT-3", "FEAT-1"]);
    expect(movePin(ids, 2, 0)).toEqual(["FEAT-3", "FEAT-1", "FEAT-2"]);
    expect(movePin(ids, 1, 9)).toEqual(["FEAT-1", "FEAT-3", "FEAT-2"]);
    expect(movePin(ids, 5, 0)).toBe(ids);
  });
});
