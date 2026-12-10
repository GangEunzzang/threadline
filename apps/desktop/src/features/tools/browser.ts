export type Viewport = { id: "phone" | "tablet" | "desktop" | "fit" | "custom"; width: number; height: number };

export const PRESETS: Viewport[] = [
  { id: "phone", width: 390, height: 844 },
  { id: "tablet", width: 768, height: 1024 },
  { id: "desktop", width: 1280, height: 800 },
];

export const FIT: Viewport = { id: "fit", width: 0, height: 0 };

/** A custom size from what was typed, kept between 200 and 4000 CSS pixels. */
export function customSize(width: string, height: string): Viewport | null {
  const w = Math.round(Number(width));
  const h = Math.round(Number(height));
  if (!Number.isFinite(w) || !Number.isFinite(h) || w <= 0 || h <= 0) return null;
  const clamp = (n: number) => Math.min(4000, Math.max(200, n));
  return { id: "custom", width: clamp(w), height: clamp(h) };
}

export function rotate(v: Viewport): Viewport {
  return v.id === "fit" ? v : { ...v, width: v.height, height: v.width };
}

export type ConsoleLevel = "log" | "info" | "warn" | "error";
export type ConsoleEntry = { n: number; level: ConsoleLevel; text: string; source: string };

export const KEEP_ENTRIES = 300;

/** A console line from the script in the preview; anything else is ignored. */
export function readConsole(data: unknown): Omit<ConsoleEntry, "n"> | null {
  if (!data || typeof data !== "object") return null;
  const d = data as Record<string, unknown>;
  if (d.threadline !== "console" || typeof d.text !== "string") return null;
  const level: ConsoleLevel = d.level === "error" || d.level === "warn" || d.level === "info" ? d.level : "log";
  return { level, text: d.text.slice(0, 2000), source: typeof d.source === "string" ? d.source.slice(0, 200) : "" };
}

export function addEntry(list: ConsoleEntry[], entry: Omit<ConsoleEntry, "n">): ConsoleEntry[] {
  const n = (list[list.length - 1]?.n ?? 0) + 1;
  const next = [...list, { ...entry, n }];
  return next.length > KEEP_ENTRIES ? next.slice(next.length - KEEP_ENTRIES) : next;
}

/** Where the preview page is now, from the script's report. */
export function readLocation(data: unknown): string | null {
  if (!data || typeof data !== "object") return null;
  const d = data as Record<string, unknown>;
  return (d.threadline === "location" || d.threadline === "ready") && typeof d.url === "string" ? d.url : null;
}

function originOf(url: string): string {
  try {
    return new URL(url).origin;
  } catch {
    return "";
  }
}

/** The proxy serves the app from its own address; people see and type the app's own address. */
export function toApp(url: string, proxy: string, app: string): string {
  const from = originOf(proxy);
  return from && url.startsWith(from) ? originOf(app) + url.slice(from.length) : url;
}

/** What to load for a typed address: a path, or an address of the app itself. Null for other sites. */
export function toProxy(typed: string, proxy: string, app: string): string | null {
  const t = typed.trim();
  if (!t) return null;
  const appOrigin = originOf(app);
  const proxyOrigin = originOf(proxy) || appOrigin;
  if (t.startsWith("/")) return proxyOrigin + t;
  const withScheme = /^[a-z]+:\/\//i.test(t) ? t : `${new URL(app).protocol}//${t}`;
  const o = originOf(withScheme);
  if (o !== appOrigin) return null;
  return proxyOrigin + withScheme.slice(o.length);
}

/** The message that hands console errors to the agent. */
export function errorsMessage(entries: ConsoleEntry[], page: string, intro: string): string {
  const errors = entries.filter((e) => e.level === "error").slice(-20);
  const lines = errors.map((e) => `- ${e.text.replace(/\s+/g, " ").slice(0, 400)}${e.source ? ` (${e.source})` : ""}`);
  return `${intro} ${page}\n\n${lines.join("\n")}`;
}
