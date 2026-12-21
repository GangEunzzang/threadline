export type TokenKind = "color" | "size" | "font" | "other";
/** `source` is the repository's design system, or a variable the design file itself defines. */
export type DesignToken = { name: string; value: string; kind: TokenKind; source: "system" | "design" };

/** What a property takes, which decides the tokens offered for it. */
export type Slot = "color" | "space" | "radius" | "fontSize" | "font" | "shadow" | "size" | "lineHeight" | "border";

export type Rgba = [number, number, number, number];

const NAMED: Record<string, Rgba> = { transparent: [0, 0, 0, 0], white: [255, 255, 255, 1], black: [0, 0, 0, 1] };

/** Reads hex and rgb() colours; anything else is left to the page to resolve. */
export function parseColor(value: string): Rgba | null {
  const v = value.trim().toLowerCase();
  if (NAMED[v]) return NAMED[v];
  const hex = /^#([0-9a-f]{3,8})$/.exec(v)?.[1];
  if (hex && [3, 4, 6, 8].includes(hex.length)) {
    const wide = hex.length <= 4 ? [...hex].map((c) => c + c).join("") : hex;
    const n = (i: number) => parseInt(wide.slice(i, i + 2), 16);
    return [n(0), n(2), n(4), wide.length === 8 ? Math.round((n(6) / 255) * 100) / 100 : 1];
  }
  const rgb = /^rgba?\(([^)]+)\)$/.exec(v)?.[1];
  if (rgb) {
    const parts = rgb.split(/[\s,/]+/).filter(Boolean);
    if (parts.length < 3) return null;
    const num = (p: string, scale: number) => (p.endsWith("%") ? (parseFloat(p) / 100) * scale : parseFloat(p));
    const out: Rgba = [num(parts[0]!, 255), num(parts[1]!, 255), num(parts[2]!, 255), parts[3] ? num(parts[3], 1) : 1];
    return out.some(Number.isNaN) ? null : [Math.round(out[0]), Math.round(out[1]), Math.round(out[2]), Math.round(out[3] * 100) / 100];
  }
  return null;
}

export function toHex(c: Rgba): string {
  const h = (n: number) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
  return `#${h(c[0])}${h(c[1])}${h(c[2])}${c[3] < 1 ? h(c[3] * 255) : ""}`;
}

/** Pixels for a length in px, rem or em (16px each); `null` for anything relative or computed. */
export function lengthPx(value: string): number | null {
  const m = /^(-?\d*\.?\d+)(px|rem|em)?$/.exec(value.trim().toLowerCase());
  if (!m) return null;
  const n = parseFloat(m[1]!);
  return m[2] === "rem" || m[2] === "em" ? n * 16 : n;
}

const HINTS: Record<Slot, RegExp> = {
  color: /./,
  space: /space|spacing|gap|pad|margin|gutter|inset/,
  radius: /radius|round|corner/,
  fontSize: /text|font-size|size|type/,
  font: /font|family|type/,
  shadow: /shadow|elevation/,
  size: /size|width|height|control|row/,
  lineHeight: /line|leading/,
  border: /border|stroke|line|width/,
};

const kindFor = (slot: Slot): TokenKind => (slot === "color" ? "color" : slot === "font" ? "font" : slot === "shadow" ? "other" : "size");

const looksLikeShadow = (t: DesignToken) => /shadow|elevation/.test(t.name) || /\d(px)?\s+\d.*(rgb|#|hsl)/.test(t.value);

/** The tokens that make sense for a property, the repository's first and the best-named first. */
export function tokensFor(slot: Slot, tokens: DesignToken[]): DesignToken[] {
  const kind = kindFor(slot);
  const fits = tokens.filter((t) => (slot === "shadow" ? looksLikeShadow(t) : t.kind === kind && !(kind === "size" && lengthPx(t.value) == null)));
  const named = (t: DesignToken) => HINTS[slot].test(t.name.toLowerCase());
  const other = (Object.keys(HINTS) as Slot[]).filter((s) => s !== slot && s !== "color" && s !== "size" && s !== "fontSize");
  const elsewhere = (t: DesignToken) => other.some((s) => HINTS[s].test(t.name.toLowerCase()));
  const plain = slot === "size" || slot === "color";
  const rank = (t: DesignToken) => (t.source === "system" ? 0 : 4) + (plain || named(t) ? 0 : elsewhere(t) ? 2 : 1);
  const sorted = fits.map((t, i) => ({ t, i })).sort((a, b) => rank(a.t) - rank(b.t) || a.i - b.i).map((x) => x.t);
  if (kind !== "size" || slot === "size") return sorted;
  const own = sorted.filter(named);
  return own.length ? own : sorted;
}

const sameColor = (a: Rgba, b: Rgba) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2] && Math.abs(a[3] - b[3]) < 0.01;

const VAR = /var\(\s*(--[\w-]+)/;

/** The token a value is bound to: by name when it is written as `var(--token)`, otherwise by value. */
export function matchToken(slot: Slot, authored: string | undefined, computed: string, tokens: DesignToken[]): DesignToken | null {
  const name = authored ? VAR.exec(authored)?.[1] : undefined;
  if (name) return tokens.find((t) => t.name === name) ?? { name, value: computed, kind: kindFor(slot), source: "design" };
  const list = tokensFor(slot, tokens);
  if (slot === "color") {
    const c = parseColor(computed);
    return c ? (list.find((t) => { const tc = parseColor(t.value); return !!tc && sameColor(tc, c); }) ?? null) : null;
  }
  if (slot === "font" || slot === "shadow") {
    const norm = (s: string) => s.replace(/["'\s]/g, "").toLowerCase();
    return list.find((t) => norm(t.value) === norm(computed)) ?? null;
  }
  const px = lengthPx(computed);
  return px == null ? null : (list.find((t) => lengthPx(t.value) === px) ?? null);
}

/** The closest token to a value that matches none, to offer as the fix. */
export function nearestToken(slot: Slot, computed: string, tokens: DesignToken[]): DesignToken | null {
  const list = tokensFor(slot, tokens).filter((t) => t.source === "system");
  if (slot === "color") {
    const c = parseColor(computed);
    if (!c || c[3] === 0) return null;
    let best: DesignToken | null = null;
    let bestD = Infinity;
    for (const t of list) {
      const tc = parseColor(t.value);
      if (!tc) continue;
      const d = (tc[0] - c[0]) ** 2 + (tc[1] - c[1]) ** 2 + (tc[2] - c[2]) ** 2;
      if (d < bestD) [best, bestD] = [t, d];
    }
    return best;
  }
  const px = lengthPx(computed);
  if (px == null) return null;
  let best: DesignToken | null = null;
  for (const t of list) {
    const v = lengthPx(t.value);
    if (v == null) continue;
    if (!best || Math.abs(v - px) < Math.abs(lengthPx(best.value)! - px)) best = t;
  }
  return best;
}

/** What to write for a token: the variable itself when the design defines it, with the value as a fallback when it doesn't. */
export function cssFor(token: DesignToken, defined: boolean): string {
  return defined ? `var(${token.name})` : `var(${token.name}, ${token.value})`;
}

export const tokenLabel = (name: string) => name.replace(/^--/, "");

/** A value is off-system when the repository has tokens for that kind of property and it uses none of them. */
export function offSystem(slot: Slot, authored: string | undefined, computed: string, tokens: DesignToken[]): boolean {
  if (!tokensFor(slot, tokens).some((t) => t.source === "system")) return false;
  if (slot === "color" && parseColor(computed)?.[3] === 0) return false;
  if ((slot === "space" || slot === "radius" || slot === "border") && lengthPx(computed) === 0) return false;
  if (slot === "shadow" && computed === "none") return false;
  if (slot !== "color" && slot !== "font" && slot !== "shadow" && lengthPx(computed) == null) return false;
  return matchToken(slot, authored, computed, tokens) == null;
}

/** Variables a design declares in its own CSS, read as tokens of that design. */
export function designTokens(css: string): DesignToken[] {
  const out: DesignToken[] = [];
  const re = /(--[\w-]+)\s*:\s*([^;{}]+)[;}]/g;
  for (let m = re.exec(css); m; m = re.exec(css)) {
    const name = m[1]!;
    const value = m[2]!.trim();
    if (out.some((t) => t.name === name) || value.startsWith("var(")) continue;
    out.push({ name, value, source: "design", kind: parseColor(value) || /^(rgb|hsl|oklch|oklab|color)\(/.test(value) ? "color" : lengthPx(value) != null ? "size" : /font|family/.test(name) ? "font" : "other" });
  }
  return out;
}
