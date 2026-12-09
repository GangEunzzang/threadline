import { heartbeat, recordCrash } from "@threadline/api-client";

const BEAT_MS = 1000;
const MAX_PER_SESSION = 20;

export function makeRecorder(send: typeof recordCrash, now: () => number = Date.now) {
  const recent = new Map<string, number>();
  let count = 0;
  return (message: string, details: string) => {
    const at = now();
    const last = recent.get(message);
    if (count >= MAX_PER_SESSION || (last !== undefined && at - last < 60_000)) return;
    recent.set(message, at);
    count++;
    void send(message, details);
  };
}

export const record = makeRecorder(recordCrash);

export function describe(reason: unknown): [string, string] {
  if (reason instanceof Error) return [reason.name === "Error" ? reason.message : `${reason.name}: ${reason.message}`, reason.stack ?? ""];
  return [String(reason), ""];
}

/** Errors go to the crash folder; the app shell's watchdog reports a freeze when these heartbeats stop. */
export function startCrashCapture(where: () => string) {
  const onError = (e: ErrorEvent) => {
    const [message, stack] = describe(e.error ?? e.message);
    record(message, e.filename ? `${stack}\n${e.filename}:${e.lineno}:${e.colno}`.trim() : stack);
  };
  const onRejection = (e: PromiseRejectionEvent) => {
    const [message, stack] = describe(e.reason);
    record(`Unhandled promise rejection: ${message}`, stack);
  };
  let first = true;
  const beat = () => {
    void heartbeat(document.visibilityState === "visible", where(), first);
    first = false;
  };
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  document.addEventListener("visibilitychange", beat);
  beat();
  const timer = window.setInterval(beat, BEAT_MS);
  return () => {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
    document.removeEventListener("visibilitychange", beat);
    window.clearInterval(timer);
  };
}
