import { call, onDaemonEvent, type DaemonEvent } from "@threadline/api-client";

export type PaneEvent = { kind: "data"; at: number; bytes: Uint8Array } | { kind: "exit"; code: number | null; asleep: boolean };

const handlers = new Map<string, (e: PaneEvent) => void>();
let listening: Promise<unknown> | null = null;

export function decode(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function route(msg: DaemonEvent) {
  if (msg.kind === "term_data") handlers.get(msg.pane)?.({ kind: "data", at: msg.at, bytes: decode(msg.data) });
  else if (msg.kind === "term_exit") handlers.get(msg.pane)?.({ kind: "exit", code: msg.code, asleep: msg.asleep });
}

export function subscribe(pane: string, handler: (e: PaneEvent) => void): () => void {
  listening ??= onDaemonEvent(route);
  handlers.set(pane, handler);
  return () => {
    if (handlers.get(pane) === handler) handlers.delete(pane);
  };
}

/**
 * What of a live chunk is new to a pane that has shown `shown` bytes so far.
 * `gap` means bytes went missing in between, so the pane should load its output again.
 */
export function fresh(shown: number, at: number, bytes: Uint8Array): { bytes: Uint8Array | null; gap: boolean } {
  if (at > shown) return { bytes: null, gap: true };
  const end = at + bytes.length;
  if (end <= shown) return { bytes: null, gap: false };
  return { bytes: bytes.subarray(shown - at), gap: false };
}

/** Sends typing to a pane one batch at a time, so keys arrive in order and fast typing travels together. */
export function writer(repo: string, pane: string, onError: (e: Error) => void) {
  let pending = "";
  let busy = false;
  const flush = async () => {
    if (busy || !pending) return;
    busy = true;
    while (pending) {
      const data = pending;
      pending = "";
      try {
        await call("term.write", { repo, pane, data });
      } catch (e) {
        onError(e as Error);
      }
    }
    busy = false;
  };
  return (data: string) => {
    pending += data;
    void flush();
  };
}

/** Output from before a restart, dimmed, with a divider line between it and the new shell. */
export function restoredBlock(text: string, label: string): string {
  const dim = "\x1b[2m";
  const reset = "\x1b[0m";
  return `${dim}${text.replace(/\r?\n/g, "\r\n")}${reset}\r\n${dim}── ${label} ──${reset}\r\n`;
}
