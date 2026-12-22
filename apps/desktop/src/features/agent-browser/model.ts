import type { BrowserInput, BrowserLogEntry, BrowserState } from "@threadline/api-client";

export type Driver = "agent" | "you" | "idle";

export function driver(s: Pick<BrowserState, "you_control" | "agent_active">): Driver {
  if (s.you_control) return "you";
  return s.agent_active ? "agent" : "idle";
}

/** Where a click on the picture lands in the page, in its CSS pixels. */
export function toPage(clientX: number, clientY: number, rect: { left: number; top: number; width: number; height: number }, page: { width: number; height: number }) {
  if (rect.width <= 0 || rect.height <= 0) return null;
  const x = ((clientX - rect.left) / rect.width) * page.width;
  const y = ((clientY - rect.top) / rect.height) * page.height;
  if (x < 0 || y < 0 || x > page.width || y > page.height) return null;
  return { x: Math.round(x), y: Math.round(y) };
}

const NAMED = new Set(["Enter", "Tab", "Escape", "Backspace", "Delete", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown"]);

/** A key pressed on the picture, as the browser should get it; null for keys that stay with Threadline. */
export function keyInput(e: { key: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean; shiftKey: boolean }): BrowserInput | null {
  const mods = [e.ctrlKey && "Control", e.altKey && "Alt", e.metaKey && "Meta"].filter(Boolean) as string[];
  if (e.key.length === 1 && mods.length === 0) return { kind: "text", text: e.key };
  if (e.key === " " && mods.length === 0) return { kind: "text", text: " " };
  if (NAMED.has(e.key)) return { kind: "key", key: [...mods, ...(e.shiftKey ? ["Shift"] : []), e.key].join("+") };
  if (e.key.length === 1 && mods.length > 0 && !e.metaKey) return { kind: "key", key: [...mods, e.key].join("+") };
  return null;
}

const KNOWN = [
  "open", "goto", "back", "forward", "reload", "click", "hover", "type", "fill", "select", "press", "scroll", "screenshot", "wait",
  "tab_new", "tab_switch", "tab_close", "eval", "close", "input", "take_over", "hand_back",
  "dblclick", "check", "uncheck", "focus", "clear", "drag", "upload", "download", "highlight", "mouse", "device", "offline", "media",
  "headers", "credentials", "clipboard", "dialog", "storage", "profile",
] as const;

export type LogVerb = (typeof KNOWN)[number] | "other";

const VERBS = new Set<string>(KNOWN);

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

/** The picture's width over its height, for the stage; desktop until a frame says otherwise. */
export function ratio(frame: { width: number; height: number } | null, state: { width: number; height: number }): number {
  const w = frame?.width || state.width || 1280;
  const h = frame?.height || state.height || 800;
  return w > 0 && h > 0 ? w / h : 1.6;
}

/** What to call a capture of the page: its title, else the last part of its address. */
export function pageName(title: string, url: string): string {
  const named = title.trim();
  if (named) return named.slice(0, 60);
  try {
    const u = new URL(url);
    const last = u.pathname.split("/").filter(Boolean).pop();
    return last ?? u.hostname;
  } catch {
    return "";
  }
}
