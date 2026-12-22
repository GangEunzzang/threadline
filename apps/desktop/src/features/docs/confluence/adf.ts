import type { ConfluenceDoc, ConfluenceView } from "@threadline/api-client";
import { slug, type Heading, type TreeNode } from "../page/notion";

/** A node of an Atlassian Document Format tree, as Confluence stores a page. */
export type Adf = { type: string; text?: string; attrs?: Record<string, unknown>; marks?: { type: string; attrs?: Record<string, unknown> }[]; content?: Adf[] };

export const attr = (n: Adf, key: string): string => {
  const v = n.attrs?.[key];
  return typeof v === "string" ? v : typeof v === "number" ? String(v) : "";
};
export const num = (n: Adf, key: string): number | undefined => {
  const v = n.attrs?.[key];
  return typeof v === "number" ? v : undefined;
};

/** The text of a node and everything inside it. */
export function textOf(n: Adf): string {
  if (n.type === "text") return n.text ?? "";
  if (n.type === "mention" || n.type === "emoji" || n.type === "status") return attr(n, "text") || attr(n, "shortName");
  if (n.type === "hardBreak") return " ";
  return (n.content ?? []).map(textOf).join("");
}

/** Every heading of a page with an anchor of its own, wherever it sits: in a panel, a column or a table cell. */
export function adfHeadings(doc: Adf): Map<Adf, Heading> {
  const out = new Map<Adf, Heading>();
  const seen = new Map<string, number>();
  const walk = (n: Adf) => {
    if (n.type === "heading") {
      const text = textOf(n).trim();
      const base = slug(text) || "section";
      const count = seen.get(base) ?? 0;
      seen.set(base, count + 1);
      out.set(n, { id: count ? `${base}-${count}` : base, level: num(n, "level") ?? 1, text });
    }
    for (const c of n.content ?? []) walk(c);
  };
  walk(doc);
  return out;
}

export type Tone = "gray" | "red" | "orange" | "yellow" | "green" | "blue" | "purple";

/** The nearest of the app's tints to a colour Confluence stores as hex, so a cell or a word keeps its meaning in both themes. */
export function toneOf(hex: string | undefined): Tone | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex?.trim() ?? "");
  if (!m?.[1]) return null;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(m[1]!.slice(i, i + 2), 16) / 255) as [number, number, number];
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (max > 0.97 && d < 0.02) return null;
  if (d < 0.06) return "gray";
  const h = (max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4) * 60;
  if (h < 15 || h >= 335) return "red";
  if (h < 40) return "orange";
  if (h < 70) return "yellow";
  if (h < 170) return "green";
  if (h < 240) return "blue";
  return "purple";
}

const STATUS: Record<string, Tone> = { neutral: "gray", purple: "purple", blue: "blue", red: "red", yellow: "yellow", green: "green" };
export const statusTone = (color: string): Tone => STATUS[color] ?? toneOf(color) ?? "gray";

/** The page id a Confluence link points at. */
export function pageIdOf(href: string): string | null {
  return /\/pages\/(\d+)/.exec(href)?.[1] ?? /[?&]pageId=(\d+)/.exec(href)?.[1] ?? null;
}

/** The issue key of a Jira link, like `ABC-123`. */
export function jiraKey(href: string): string | null {
  return /\/browse\/([A-Z][A-Z0-9_]+-\d+)/.exec(href)?.[1] ?? /[?&]selectedIssue=([A-Z][A-Z0-9_]+-\d+)/.exec(href)?.[1] ?? null;
}

/** A macro's parameter, wherever Confluence put it. */
export function macroParam(n: Adf, name: string): string {
  const params = (n.attrs?.parameters as { macroParams?: Record<string, { value?: unknown }> } | undefined)?.macroParams;
  const v = params?.[name]?.value;
  return typeof v === "string" ? v : "";
}

/** A day the way the reader's language writes it, from the milliseconds a date node holds. */
export function dayOf(timestamp: string, locale: string): string {
  const ms = Number(timestamp);
  if (!Number.isFinite(ms) || !timestamp) return "";
  return new Date(ms).toLocaleDateString(locale, { year: "numeric", month: "short", day: "numeric", timeZone: "UTC" });
}

/** A layout column's width as one of the shares the page lays out. */
export function share(width: number | undefined): "25" | "33" | "50" | "66" | "75" | "100" {
  const w = width ?? 50;
  return w < 29 ? "25" : w < 42 ? "33" : w < 58 ? "50" : w < 71 ? "66" : w < 90 ? "75" : "100";
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** The picked spaces and pages as Confluence nests them: source → pages → pages below. A page whose parent wasn't read sits at the top of its source. */
export function confluenceTree(view: Pick<ConfluenceView, "sources" | "docs">): TreeNode[] {
  const ids = new Set(view.docs.map((d) => d.page));
  const kids = new Map<string, ConfluenceDoc[]>();
  for (const d of view.docs) {
    const key = d.parent && ids.has(d.parent) ? d.parent : `source:${d.source}`;
    kids.set(key, [...(kids.get(key) ?? []), d]);
  }
  const node = (d: ConfluenceDoc, depth: number): TreeNode => ({ key: d.page, title: d.title, icon: null, path: d.path, children: depth > 12 ? [] : (kids.get(d.page) ?? []).map((k) => node(k, depth + 1)) });
  return view.sources.flatMap((s): TreeNode[] => {
    const top = (kids.get(`source:${s.id}`) ?? []).map((d) => node(d, 0));
    if (s.kind === "page") return top;
    return top.length > 0 ? [{ key: `space:${s.id}`, title: s.title, icon: null, database: undefined, children: top }] : [];
  });
}
