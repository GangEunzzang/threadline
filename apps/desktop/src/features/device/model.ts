import type { BrowserLogEntry, DeviceInfo, DeviceInput, DeviceState } from "@threadline/api-client";

export type Driver = "agent" | "you" | "idle";

export function driver(s: Pick<DeviceState, "you_control" | "agent_active">): Driver {
  if (s.you_control) return "you";
  return s.agent_active ? "agent" : "idle";
}

export type Point = { x: number; y: number };
type Rect = { left: number; top: number; width: number; height: number };

const round = (n: number) => Math.round(n * 1000) / 1000;

/** Where a pointer on the picture is on the device's screen, 0..1 from its top left; null outside it. */
export function toScreen(clientX: number, clientY: number, rect: Rect): Point | null {
  if (rect.width <= 0 || rect.height <= 0) return null;
  const x = (clientX - rect.left) / rect.width;
  const y = (clientY - rect.top) / rect.height;
  if (x < 0 || y < 0 || x > 1 || y > 1) return null;
  return { x: round(x), y: round(y) };
}

/** A press that moved less than this share of the screen is a tap, not a swipe. */
export const TAP_SLOP = 0.02;
export const HOLD_MS = 500;

/** What a press from `from` to `to` lasting `ms` means on a touch screen. */
export function gesture(from: Point, to: Point, ms: number): DeviceInput {
  const moved = Math.hypot(to.x - from.x, to.y - from.y);
  if (moved < TAP_SLOP) return ms >= HOLD_MS ? { kind: "long_press", x: from.x, y: from.y } : { kind: "tap", x: from.x, y: from.y };
  return { kind: "swipe", x1: from.x, y1: from.y, x2: to.x, y2: to.y, ms: Math.round(Math.min(2000, Math.max(80, ms))) };
}

/** A key pressed on the picture, as the device should get it; null for keys that stay with Threadline. */
export function keyInput(e: { key: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean }): DeviceInput | null {
  if (e.metaKey || e.ctrlKey || e.altKey) return null;
  if (e.key === "Enter" || e.key === "Backspace") return { kind: "key", key: e.key.toLowerCase() };
  return e.key.length === 1 ? { kind: "text", text: e.key } : null;
}

/** The corner radius of the device's body as a share of its shorter side: phones are rounder than tablets. */
export function bezelRadius(width: number, height: number, ios: boolean): number {
  const ratio = Math.max(width, height) / Math.max(1, Math.min(width, height));
  if (ratio < 1.6) return 0.05;
  return ios ? 0.14 : 0.09;
}

export type LogVerb =
  | "attach" | "detach" | "tap" | "long_press" | "swipe" | "pinch" | "type" | "button" | "rotate" | "open_url" | "install" | "launch" | "screenshot" | "record" | "wait"
  | "take_over" | "hand_back" | "other";

const VERBS = new Set<string>(["attach", "detach", "tap", "long_press", "swipe", "pinch", "type", "button", "rotate", "open_url", "install", "launch", "screenshot", "record", "wait", "take_over", "hand_back"]);

export function verb(e: BrowserLogEntry): LogVerb {
  return VERBS.has(e.kind) ? (e.kind as LogVerb) : "other";
}

/** Newest first, at most `max`. */
export function recent(log: BrowserLogEntry[], max = 60): BrowserLogEntry[] {
  return log.slice(-max).reverse();
}

export function clock(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/** What a boot fix starts, read from its command: a simulator this Mac listed, or an Android virtual device by its name. */
export function bootTarget(command: string, devices: Pick<DeviceInfo, "id" | "name" | "os" | "platform">[]): { name: string; os: string; emulator: boolean } | null {
  const listed = devices.find((d) => command.includes(d.id));
  if (listed) return { name: listed.name, os: listed.os, emulator: listed.platform !== "ios" };
  const avd = /\s-avd\s+(\S+)/.exec(command)?.[1];
  return avd ? { name: avd.replaceAll("_", " "), os: "Android", emulator: true } : null;
}
