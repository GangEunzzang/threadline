import { useSyncExternalStore } from "react";

export type View = "chat" | "spec" | "checks";
export type Tab = "features" | "inbox" | "agents" | "settings";
export type Route = { name: "tab"; tab: Tab } | { name: "feature"; repo: string; id: string; view: View };

export function parse(hash: string): Route {
  const path = hash.replace(/^#/, "");
  const f = /^\/f\/([^/]+)\/([^/]+)(?:\/(checks|spec))?$/.exec(path);
  if (f?.[1] && f[2]) return { name: "feature", repo: decodeURIComponent(f[1]), id: decodeURIComponent(f[2]), view: (f[3] as View | undefined) ?? "chat" };
  const tab = path.replace(/^\//, "");
  if (tab === "inbox" || tab === "agents" || tab === "settings") return { name: "tab", tab };
  return { name: "tab", tab: "features" };
}

export function href(r: Route): string {
  if (r.name === "feature") return `#/f/${encodeURIComponent(r.repo)}/${encodeURIComponent(r.id)}${r.view === "chat" ? "" : `/${r.view}`}`;
  return r.tab === "features" ? "#/" : `#/${r.tab}`;
}

export function go(r: Route): void {
  location.hash = href(r);
}

function subscribe(fn: () => void) {
  addEventListener("hashchange", fn);
  return () => removeEventListener("hashchange", fn);
}

export function useRoute(): Route {
  const hash = useSyncExternalStore(subscribe, () => location.hash);
  return parse(hash);
}

/** `#pair=CODE` from the QR code, read once and dropped from the address. */
export function takePairCode(): string | null {
  const m = /pair=([A-Za-z0-9-]+)/.exec(location.hash);
  if (!m?.[1]) return null;
  history.replaceState(null, "", location.pathname);
  return m[1];
}
