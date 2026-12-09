import type { PinView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { FRAME_H, FRAME_W, GAP, HEAD, bestColumns, fit, framePos, numbered, openPins, toFrame, worldSize, zoomAt } from "./canvasModel";

const pin = (id: string, key: string, extra: Partial<PinView> = {}): PinView => ({
  id,
  round: 1,
  key,
  x: 1,
  y: 1,
  text: id,
  by: "person",
  resolved: false,
  sent: false,
  at_ms: 0,
  ...extra,
});

describe("design canvas", () => {
  it("fits all options side by side inside the box", () => {
    const v = fit(3, 1000, 500);
    const world = worldSize(3);
    expect(world.width).toBe(3 * FRAME_W + 2 * GAP);
    expect(world.width * v.z).toBeLessThanOrEqual(1000 - 64 + 0.001);
    expect(v.x).toBeGreaterThanOrEqual(32 - 0.001);
    expect(framePos(2, 3)).toEqual({ left: 2 * (FRAME_W + GAP), top: 0 });
  });

  it("wraps options into rows when the box is narrow and tall", () => {
    expect(bestColumns(3, 1600, 500)).toBe(3);
    expect(bestColumns(3, 420, 560)).toBe(1);
    expect(framePos(2, 2)).toEqual({ left: 0, top: FRAME_H + HEAD + GAP });
    expect(worldSize(3, 2).height).toBe(2 * (FRAME_H + HEAD) + GAP);
  });

  it("zooms around the pointer", () => {
    const v = zoomAt({ x: 10, y: 20, z: 0.5 }, 2, 110, 220);
    expect(v.z).toBe(1);
    const before = { x: (110 - 10) / 0.5, y: (220 - 20) / 0.5 };
    expect({ x: (110 - v.x) / v.z, y: (220 - v.y) / v.z }).toEqual(before);
    expect(zoomAt({ x: 0, y: 0, z: 2 }, 4, 0, 0).z).toBe(2);
  });

  it("turns a click into option pixels", () => {
    expect(toFrame(150, 100, { left: 100, top: 50, width: 320, height: 200 })).toEqual({ x: 200, y: 200 });
    expect(toFrame(0, 0, { left: 100, top: 50, width: 320, height: 200 })).toEqual({ x: 0, y: 0 });
  });

  it("numbers pins per option and lists the ones still to send", () => {
    const pins = [pin("a", "A"), pin("b", "B"), pin("c", "A", { resolved: true }), pin("d", "A", { sent: true }), pin("e", "A", { round: 2 })];
    expect(numbered(pins, 1, "A").map((p) => [p.id, p.n])).toEqual([["a", 1], ["c", 2], ["d", 3]]);
    expect(openPins(pins, 1).map((p) => p.id)).toEqual(["a", "b"]);
  });
});
