import type { AppNote, NoteAnchor, NoteBox } from "@threadline/api-client";

export type Groups = { open: AppNote[]; sent: AppNote[]; resolved: AppNote[] };

/** Notes by where they stand: waiting to go, with the agent, or done. Newest first within each. */
export function groupNotes(notes: AppNote[]): Groups {
  const newest = (list: AppNote[]) => [...list].sort((a, b) => b.id - a.id);
  return {
    open: newest(notes.filter((n) => n.resolved_ms === null && n.sent_ms === null)),
    sent: newest(notes.filter((n) => n.resolved_ms === null && n.sent_ms !== null)),
    resolved: newest(notes.filter((n) => n.resolved_ms !== null)),
  };
}

/** The element as a person would name it: the last step of its selector and its words. */
export function anchorLabel(a: Pick<NoteAnchor, "selector" | "tag" | "text">): string {
  const last = a.selector.split(" > ").pop() || a.tag;
  const words = a.text.length > 28 ? `${a.text.slice(0, 28).trimEnd()}…` : a.text;
  return words ? `${last} “${words}”` : last;
}

/** The page a URL names, whatever host serves it, as the daemon compares them. */
export function pageKey(url: string): string {
  const rest = url.includes("://") ? url.slice(url.indexOf("://") + 3) : url;
  const slash = rest.indexOf("/");
  const path = (slash < 0 ? "/" : rest.slice(slash)).split(/[?#]/)[0]!.replace(/\/+$/, "");
  return path || "/";
}

export type Place = { left: number; top: number; width: number; height: number };

/** A rectangle of the page as percentages of the picture, clipped to it; null when none of it shows. */
export function placeIn(rect: NoteBox, page: { width: number; height: number }): Place | null {
  if (page.width <= 0 || page.height <= 0) return null;
  const left = Math.max(0, rect.x);
  const top = Math.max(0, rect.y);
  const right = Math.min(page.width, rect.x + rect.width);
  const bottom = Math.min(page.height, rect.y + rect.height);
  if (right <= left || bottom <= top) return null;
  const pct = (n: number, of: number) => Math.round((n / of) * 10000) / 100;
  return { left: pct(left, page.width), top: pct(top, page.height), width: pct(right - left, page.width), height: pct(bottom - top, page.height) };
}

/** Where the note box goes beside an element: below it when there's room, else above; kept inside the picture. All in percent. */
export function composerPlace(at: Place): { left: number; top: number | null; bottom: number | null } {
  const left = Math.min(Math.max(at.left, 1), 58);
  const below = at.top + at.height;
  return below < 62 ? { left, top: below + 1.5, bottom: null } : { left, top: null, bottom: 100 - at.top + 1.5 };
}

/** What the pane's script needs to find each open note's element again. */
export function pinList(notes: AppNote[]): { id: number; selector: string; text: string; tag: string; path: string }[] {
  return notes.filter((n) => n.resolved_ms === null).map((n) => ({ id: n.id, selector: n.anchor.selector, text: n.anchor.text, tag: n.anchor.tag, path: pageKey(n.anchor.url) }));
}

/** Reads the anchor the preview's script sends when an element is clicked while annotating. */
export function readAnchor(data: unknown): { token: string; anchor: NoteAnchor } | null {
  if (!data || typeof data !== "object") return null;
  const d = data as { threadline?: unknown; token?: unknown; anchor?: Record<string, unknown> };
  const a = d.anchor;
  if (d.threadline !== "note-picked" || typeof d.token !== "string" || !a || typeof a.selector !== "string" || typeof a.url !== "string") return null;
  const num = (n: unknown) => (typeof n === "number" && Number.isFinite(n) ? Math.round(n) : 0);
  const str = (s: unknown, max: number) => (typeof s === "string" && s ? s.slice(0, max) : null);
  const r = (a.rect ?? {}) as Record<string, unknown>;
  return {
    token: d.token,
    anchor: {
      selector: a.selector.slice(0, 500),
      tag: str(a.tag, 40) ?? "",
      text: str(a.text, 200) ?? "",
      rect: { x: num(r.x), y: num(r.y), width: Math.max(0, num(r.width)), height: Math.max(0, num(r.height)) },
      scroll_x: num(a.scroll_x),
      scroll_y: num(a.scroll_y),
      viewport_width: Math.max(1, num(a.viewport_width)),
      viewport_height: Math.max(1, num(a.viewport_height)),
      url: a.url,
      source: str(a.source, 1000),
      component: str(a.component, 80),
    },
  };
}
