import type { DaemonEvent, DeviceView, Method, ParamsOf, Results } from "@threadline/api-client";
import { lang } from "./i18n";
import { errorText } from "./say";

const TOKEN = "threadline.token";

export class Unpaired extends Error {}
export class RpcError extends Error {}

export function token(): string | null {
  try {
    return localStorage.getItem(TOKEN);
  } catch {
    return null;
  }
}

export function forget(): void {
  try {
    localStorage.removeItem(TOKEN);
  } catch {
    // Private browsing can refuse storage; there's nothing to remove then.
  }
}

function headers(): Record<string, string> {
  const t = token();
  const base = { "Content-Type": "application/json", "X-Threadline-Lang": lang };
  return t ? { ...base, Authorization: `Bearer ${t}` } : base;
}

async function send(path: string, init: RequestInit = {}): Promise<Response> {
  const res = await fetch(path, { ...init, headers: { ...headers(), ...(init.headers ?? {}) } });
  if (res.status === 401) {
    forget();
    throw new Unpaired();
  }
  return res;
}

export async function call<M extends Method>(method: M, ...params: ParamsOf<M> extends undefined ? [] : [ParamsOf<M>]): Promise<Results[M]> {
  const res = await send("/api/rpc", { method: "POST", body: JSON.stringify(params[0] === undefined ? { method } : { method, params: params[0] }) });
  const body = (await res.json().catch(() => ({}))) as { ok?: boolean; result?: unknown; error?: string };
  if (res.status === 403) throw new RpcError(errorText(body.error ?? "not_from_phone"));
  if (!body.ok) throw new RpcError(errorText(typeof body.result === "string" ? body.result : (body.error ?? "error")));
  return body.result as Results[M];
}

export type PairResult = { ok: true; device: DeviceView } | { ok: false; error: "wrong_code" | "expired_code" | "network" };

export async function pair(code: string, name?: string): Promise<PairResult> {
  try {
    const res = await fetch("/api/pair", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ code, name }) });
    const body = (await res.json()) as { token?: string; device?: DeviceView; error?: string };
    if (res.ok && body.token && body.device) {
      localStorage.setItem(TOKEN, body.token);
      return { ok: true, device: body.device };
    }
    return { ok: false, error: body.error === "expired_code" ? "expired_code" : "wrong_code" };
  } catch {
    return { ok: false, error: "network" };
  }
}

export async function me(): Promise<{ device: DeviceView; mac: string }> {
  const res = await send("/api/me");
  if (!res.ok) throw new RpcError("error");
  return (await res.json()) as { device: DeviceView; mac: string };
}

export async function unpair(): Promise<void> {
  await send("/api/unpair", { method: "POST" }).catch(() => undefined);
  forget();
}

/** Thread events as they happen; reconnects until stopped. `onState` reports whether the stream is up. */
export function streamEvents(onEvent: (e: DaemonEvent) => void, onState: (up: boolean) => void, onUnpaired: () => void): () => void {
  let stopped = false;
  let controller: AbortController | null = null;
  const run = async () => {
    let wait = 1000;
    while (!stopped) {
      controller = new AbortController();
      try {
        const res = await send("/api/events", { signal: controller.signal });
        if (!res.ok || !res.body) throw new Error("stream");
        onState(true);
        wait = 1000;
        const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
        let buffer = "";
        for (;;) {
          const { value, done } = await reader.read();
          if (done) break;
          buffer += value;
          const lines = buffer.split("\n");
          buffer = lines.pop() ?? "";
          for (const line of lines) {
            if (!line.trim()) continue;
            try {
              onEvent(JSON.parse(line) as DaemonEvent);
            } catch {
              // A half-written line after a reconnect; the next refetch covers it.
            }
          }
        }
      } catch (e) {
        if (e instanceof Unpaired) {
          onUnpaired();
          return;
        }
      }
      if (stopped) return;
      onState(false);
      await new Promise((r) => setTimeout(r, wait));
      wait = Math.min(wait * 2, 15_000);
    }
  };
  void run();
  return () => {
    stopped = true;
    controller?.abort();
  };
}

function b64ToBytes(b64: string): Uint8Array<ArrayBuffer> {
  const s = atob(b64.replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

export type PushState = "unsupported" | "install" | "denied" | "off" | "on";

/** iOS only offers push to an app added to the Home Screen. */
export async function pushState(): Promise<PushState> {
  if (!("serviceWorker" in navigator) || !("PushManager" in window) || !("Notification" in window)) {
    const ios = /iphone|ipad/i.test(navigator.userAgent);
    return ios && !matchMedia("(display-mode: standalone)").matches ? "install" : "unsupported";
  }
  if (Notification.permission === "denied") return "denied";
  const reg = await navigator.serviceWorker.getRegistration();
  const sub = await reg?.pushManager.getSubscription();
  return sub ? "on" : "off";
}

export async function registerWorker(): Promise<void> {
  if ("serviceWorker" in navigator) await navigator.serviceWorker.register("/sw.js").catch(() => undefined);
}

export async function turnOnPush(): Promise<PushState> {
  if ((await Notification.requestPermission()) !== "granted") return "denied";
  const reg = await navigator.serviceWorker.register("/sw.js");
  await navigator.serviceWorker.ready;
  const key = (await (await send("/api/key")).json()) as { key: string };
  const sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: b64ToBytes(key.key) });
  const res = await send("/api/push", { method: "POST", body: JSON.stringify({ ...sub.toJSON(), lang }) });
  if (!res.ok) throw new RpcError("push");
  return "on";
}

export async function turnOffPush(): Promise<PushState> {
  const reg = await navigator.serviceWorker.getRegistration();
  await (await reg?.pushManager.getSubscription())?.unsubscribe();
  await send("/api/push", { method: "DELETE" });
  return "off";
}
