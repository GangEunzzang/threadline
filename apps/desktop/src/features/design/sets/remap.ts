import type { DesignSystemView } from "@threadline/api-client";
import { designTokens, lengthPx, parseColor } from "../editor/model/tokens";

export type Value = { name: string; value: string };
/** A token a design uses that the target set has no token for, and the closest one it does have. */
export type Missing = { name: string; value: string; suggestion: Value | null };
export type Remap = {
  /** Declarations that put the target set's values on the design's variables. */
  css: string;
  /** Variables the target set has under the same name. */
  same: string[];
  /** Variables that stand in for a differently named token of the target set. */
  mapped: { from: string; to: string }[];
  missing: Missing[];
};

const VAR = /var\(\s*(--[\w-]+)/g;

/** Every custom property a design reads, in the order it first reads them. */
export function usedVars(html: string): string[] {
  const out: string[] = [];
  for (const m of html.matchAll(VAR)) if (!out.includes(m[1]!)) out.push(m[1]!);
  return out;
}

/** The values a design declares for its own variables. */
export function ownVars(html: string): Record<string, string> {
  const css = [...html.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/gi)].map((m) => m[1]).join("\n");
  return Object.fromEntries(designTokens(css).map((t) => [t.name, t.value]));
}

/** A set's values under one of its themes: its own, with the theme's on top. */
export function themed(view: Pick<DesignSystemView, "tokens" | "themes">, theme: string | null): Value[] {
  const over = new Map((view.themes.find((t) => t.name === theme)?.tokens ?? []).map((t) => [t.name, t.value]));
  return view.tokens.map((t) => ({ name: t.name, value: over.get(t.name) ?? t.value }));
}

type Kind = "color" | "length" | "other";
const kindOf = (value: string): Kind => (parseColor(value) ? "color" : lengthPx(value) != null ? "length" : "other");

/** What a length is for, by its name; a radius never stands in for a font size. */
const ROLES: [string, RegExp][] = [
  ["radius", /radius|round|corner/],
  ["type", /font|text|type|leading|line-height|tracking/],
  ["space", /space|spacing|gap|pad|margin|gutter|inset/],
];
const roleOf = (name: string) => ROLES.find(([, re]) => re.test(name.toLowerCase()))?.[0] ?? null;
/** Words design systems use for the same thing, so `--brand-pressed` can stand in for `--color-brand-hover`. */
const ALIKE = [
  ["hover", "pressed", "active", "strong", "dark"],
  ["surface", "paper", "background", "bg", "canvas", "base"],
  ["text", "ink", "foreground", "fg", "content"],
  ["border", "line", "stroke", "divider", "outline"],
  ["muted", "subtle", "secondary", "dim", "soft"],
  ["brand", "primary", "accent"],
  ["danger", "error", "critical", "destructive"],
  ["success", "ok", "positive"],
  ["radius", "rounded", "corner"],
  ["space", "spacing", "gap"],
];
const word = (w: string) => ALIKE.find((group) => group.includes(w))?.[0] ?? w;
const words = (name: string) => name.replace(/^--/, "").toLowerCase().split(/[-_]+/).filter(Boolean).map(word);

/** How alike two names are, from 0 to 1: the words they share over the words either has, the last word counting double. */
function nameScore(a: string, b: string): number {
  const [x, y] = [words(a), words(b)];
  const all = new Set([...x, ...y]);
  const shared = x.filter((w) => y.includes(w)).length;
  const tail = x[x.length - 1] === y[y.length - 1] ? 1 : 0;
  return all.size ? (shared + tail) / (all.size + 1) : 0;
}

function valueScore(a: string, b: string, kind: Kind): number {
  if (kind === "color") {
    const [p, q] = [parseColor(a), parseColor(b)];
    if (!p || !q) return 0;
    const d = Math.sqrt((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2 + (p[2] - q[2]) ** 2);
    return 1 - Math.min(1, d / 220);
  }
  if (kind === "length") {
    const [p, q] = [lengthPx(a), lengthPx(b)];
    if (p == null || q == null) return 0;
    return 1 - Math.min(1, Math.abs(p - q) / Math.max(8, Math.abs(p), Math.abs(q)));
  }
  return a.replace(/["'\s]/g, "").toLowerCase() === b.replace(/["'\s]/g, "").toLowerCase() ? 1 : 0;
}

/** The token of a set that best stands in for a variable it doesn't have: the same kind of value, with a like name or a close value. */
export function suggest(name: string, value: string, target: Value[]): Value | null {
  const kind = kindOf(value);
  let best: Value | null = null;
  let score = 0.34;
  const role = kind === "length" ? roleOf(name) : null;
  for (const t of target) {
    if (kindOf(t.value) !== kind) continue;
    const other = kind === "length" ? roleOf(t.name) : null;
    if (role && other && role !== other) continue;
    const s = nameScore(name, t.name) * 0.6 + valueScore(value, t.value, kind) * 0.4;
    if (s > score) [best, score] = [t, s];
  }
  return best;
}

/** How a design drawn with one set shows under another: each variable it reads gets the target's value, by name, by a saved pairing, or not at all. */
export function remap(used: string[], own: Record<string, string>, target: Value[], saved: Record<string, string> = {}): Remap {
  const byName = new Map(target.map((t) => [t.name, t.value]));
  const lines: string[] = [];
  const out: Remap = { css: "", same: [], mapped: [], missing: [] };
  for (const name of used) {
    const direct = byName.get(name);
    if (direct != null) {
      out.same.push(name);
      lines.push(`${name}: ${direct} !important;`);
      continue;
    }
    const to = saved[name];
    const via = to ? byName.get(to) : undefined;
    if (to && via != null) {
      out.mapped.push({ from: name, to });
      lines.push(`${name}: ${via} !important;`);
      continue;
    }
    const value = own[name] ?? "";
    out.missing.push({ name, value, suggestion: value ? suggest(name, value, target) : null });
  }
  out.css = lines.length ? `:root, body { ${lines.join(" ")} }` : "";
  return out;
}

/** A design's HTML with a stylesheet added after its own, so the values in it win. */
export function underSet(html: string, css: string): string {
  if (!css) return html;
  const sheet = `<style data-tl-set>${css}</style>`;
  const head = /<\/head\s*>/i.exec(html);
  if (head) return html.slice(0, head.index) + sheet + html.slice(head.index);
  const body = /<body[^>]*>/i.exec(html);
  return body ? html.slice(0, body.index) + sheet + html.slice(body.index) : sheet + html;
}

/** A set under one of its themes, as the switcher names it. */
export type Look = { set: string; theme: string | null };
export const lookKey = (l: Look) => (l.theme ? `${l.set}/${l.theme}` : l.set);
