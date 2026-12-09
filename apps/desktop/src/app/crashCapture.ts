import { recordCrash } from "@threadline/api-client";

const TICK_MS = 1000;
export const HANG_MS = 5000;
const MAX_PER_SESSION = 20;

/** Seconds the window was frozen, or null; ticks while hidden or unfocused are throttled by the OS and don't count. */
export function frozenFor(prev: { at: number; awake: boolean }, now: number, awake: boolean): number | null {
  const gap = now - prev.at - TICK_MS;
  return prev.awake && awake && gap >= HANG_MS ? Math.round(gap / 1000) : null;
}

export function makeRecorder(send: typeof recordCrash, now: () => number = Date.now) {
  const recent = new Map<string, number>();
  let count = 0;
  return (kind: "error" | "hang", message: string, details: string) => {
    const at = now();
    const last = recent.get(message);
    if (count >= MAX_PER_SESSION || (last !== undefined && at - last < 60_000)) return;
    recent.set(message, at);
    count++;
    void send(kind, message, details);
  };
}

export const record = makeRecorder(recordCrash);

export function describe(reason: unknown): [string, string] {
  if (reason instanceof Error) return [reason.name === "Error" ? reason.message : `${reason.name}: ${reason.message}`, reason.stack ?? ""];
  return [String(reason), ""];
}

export function startCrashCapture(where: () => string) {
  const onError = (e: ErrorEvent) => {
    const [message, stack] = describe(e.error ?? e.message);
    record("error", message, e.filename ? `${stack}\n${e.filename}:${e.lineno}:${e.colno}`.trim() : stack);
  };
  const onRejection = (e: PromiseRejectionEvent) => {
    const [message, stack] = describe(e.reason);
    record("error", `Unhandled promise rejection: ${message}`, stack);
  };
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  const awake = () => document.visibilityState === "visible" && document.hasFocus();
  let prev = { at: Date.now(), awake: awake() };
  const timer = window.setInterval(() => {
    const now = Date.now();
    const state = awake();
    const seconds = frozenFor(prev, now, state);
    if (seconds !== null) record("hang", `The window stopped responding for ${seconds} s`, `Screen: ${where()}`);
    prev = { at: now, awake: state };
  }, TICK_MS);
  return () => {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
    window.clearInterval(timer);
  };
}
