import type { PinView } from "@threadline/api-client";

export const FRAME_W = 1280;
export const FRAME_H = 800;
export const GAP = 160;
export const HEAD = 120;
export const MIN_ZOOM = 0.05;
export const MAX_ZOOM = 2;

export type View = { x: number; y: number; z: number };

export function clampZoom(z: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
}

export function worldSize(count: number, cols = count): { width: number; height: number } {
  const n = Math.max(1, count);
  const c = Math.max(1, Math.min(cols, n));
  const rows = Math.ceil(n / c);
  return { width: c * FRAME_W + (c - 1) * GAP, height: rows * (FRAME_H + HEAD) + (rows - 1) * GAP };
}

/** Side by side when there's room; in a narrow box the options wrap into rows so they stay readable. */
export function bestColumns(count: number, width: number, height: number, margin = 32): number {
  let best = Math.max(1, count);
  let bestZ = 0;
  for (let c = Math.max(1, count); c >= 1; c--) {
    const world = worldSize(count, c);
    const z = Math.min((width - margin * 2) / world.width, (height - margin * 2) / world.height);
    if (z > bestZ * 1.15) {
      best = c;
      bestZ = z;
    }
  }
  return best;
}

/** The view that shows every frame, centered, with a margin. */
export function fit(count: number, width: number, height: number, cols = count, margin = 32): View {
  const world = worldSize(count, cols);
  const z = clampZoom(Math.min((width - margin * 2) / world.width, (height - margin * 2) / world.height));
  return { z, x: (width - world.width * z) / 2, y: (height - world.height * z) / 2 + HEAD * z };
}

/** Zooms by `factor` keeping the point under (px, py) in place. */
export function zoomAt(v: View, factor: number, px: number, py: number): View {
  const z = clampZoom(v.z * factor);
  const k = z / v.z;
  return { z, x: px - (px - v.x) * k, y: py - (py - v.y) * k };
}

export function framePos(index: number, cols: number): { left: number; top: number } {
  const c = Math.max(1, cols);
  return { left: (index % c) * (FRAME_W + GAP), top: Math.floor(index / c) * (FRAME_H + HEAD + GAP) };
}

/** Where a click lands in an option's own pixels, from where it lands on screen. */
export function toFrame(clientX: number, clientY: number, rect: { left: number; top: number; width: number; height: number }): { x: number; y: number } {
  const x = ((clientX - rect.left) / rect.width) * FRAME_W;
  const y = ((clientY - rect.top) / rect.height) * FRAME_H;
  return { x: Math.round(Math.min(FRAME_W, Math.max(0, x))), y: Math.round(Math.min(FRAME_H, Math.max(0, y))) };
}

/** Pins are numbered per option, in the order they were added, resolved ones included so numbers never shift. */
export function numbered(pins: PinView[], round: number, key: string): (PinView & { n: number })[] {
  return pins.filter((p) => p.round === round && p.key === key).map((p, i) => ({ ...p, n: i + 1 }));
}

export function openPins(pins: PinView[], round: number): PinView[] {
  return pins.filter((p) => p.round === round && !p.resolved && !p.sent);
}
