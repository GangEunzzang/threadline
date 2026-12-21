import { attrOf, el, setAttr, type Doc } from "./source";

export type Decl = { prop: string; value: string; important: boolean; raw: string };

/** Splits an inline style on the semicolons that end declarations, not the ones inside quotes, brackets or urls. */
function split(style: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let quote = "";
  let from = 0;
  for (let i = 0; i < style.length; i++) {
    const c = style[i]!;
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = "";
    } else if (c === '"' || c === "'") quote = c;
    else if (c === "(") depth++;
    else if (c === ")") depth = Math.max(0, depth - 1);
    else if (c === ";" && depth === 0) {
      out.push(style.slice(from, i));
      from = i + 1;
    }
  }
  out.push(style.slice(from));
  return out;
}

export function parseStyle(style: string): Decl[] {
  return split(style).flatMap((raw) => {
    const colon = raw.indexOf(":");
    if (colon < 0 || !raw.slice(0, colon).trim()) return [];
    const prop = raw.slice(0, colon).trim();
    const full = raw.slice(colon + 1).trim();
    const important = /!\s*important$/i.test(full);
    return [{ prop: prop.startsWith("--") ? prop : prop.toLowerCase(), value: important ? full.replace(/\s*!\s*important$/i, "") : full, important, raw }];
  });
}

const FAMILIES: Record<string, string[]> = {
  inset: ["top", "right", "bottom", "left"],
  gap: ["row-gap", "column-gap"],
  "border-radius": ["border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius"],
  flex: ["flex-grow", "flex-shrink", "flex-basis"],
};

/** One of the two is a shorthand that sets the other, so their order in the style decides which wins. */
export function overlaps(a: string, b: string): boolean {
  if (a === b) return true;
  if (a.startsWith("--") || b.startsWith("--")) return false;
  if (a.startsWith(`${b}-`) || b.startsWith(`${a}-`)) return true;
  return !!FAMILIES[a]?.includes(b) || !!FAMILIES[b]?.includes(a);
}

const covers = (short: string, long: string) => !short.startsWith("--") && (long.startsWith(`${short}-`) || !!FAMILIES[short]?.includes(long));

export type StylePatch = Record<string, string | null>;

/** Writes declarations into an inline style and keeps the others as they were written. `null` removes one. */
export function patchStyle(style: string, patch: StylePatch, important: string[] = []): string {
  const compact = style.trim() !== "" && !/:\s/.test(style);
  const write = (prop: string, value: string) => `${prop}:${compact ? "" : " "}${value}${important.includes(prop) ? " !important" : ""}`;
  let parts = split(style).map((raw) => ({ raw, decl: parseStyle(raw)[0] }));
  for (const [prop, value] of Object.entries(patch)) {
    if (value != null) parts = parts.filter((p) => !p.decl || !covers(prop, p.decl.prop));
    const at = parts.findIndex((p) => p.decl?.prop === prop);
    if (value == null) {
      if (at >= 0) parts.splice(at, 1);
      continue;
    }
    const shadowed = at >= 0 && parts.slice(at + 1).some((p) => p.decl && overlaps(p.decl.prop, prop));
    if (at >= 0 && !shadowed) {
      const lead = /^\s*/.exec(parts[at]!.raw)![0];
      parts[at] = { raw: lead + write(prop, value), decl: { prop, value, important: important.includes(prop), raw: "" } };
      continue;
    }
    if (at >= 0) parts.splice(at, 1);
    while (parts.length && !parts[parts.length - 1]!.decl && !parts[parts.length - 1]!.raw.trim()) parts.pop();
    const lead = parts.length ? (compact ? "" : " ") : "";
    parts.push({ raw: lead + write(prop, value), decl: { prop, value, important: false, raw: "" } });
  }
  const kept = parts.filter((p) => p.decl || p.raw.trim());
  if (!kept.length) return "";
  const joined = kept.map((p) => p.raw).join(";");
  const text = /^\s/.test(style) ? joined : joined.trimStart();
  return /;\s*$/.test(style) ? `${text};` : text;
}

export function styleOf(doc: Doc, id: number): Decl[] {
  const n = el(doc, id);
  return n ? parseStyle(attrOf(n, "style") ?? "") : [];
}

export function inlineValue(doc: Doc, id: number, prop: string): string | undefined {
  const all = styleOf(doc, id);
  for (let i = all.length - 1; i >= 0; i--) if (all[i]!.prop === prop) return all[i]!.value;
  return undefined;
}

/** Writes style declarations on an element's own `style` attribute. */
export function setStyle(doc: Doc, id: number, patch: StylePatch, important: string[] = []): Doc {
  const n = el(doc, id);
  if (!n) return doc;
  const before = attrOf(n, "style") ?? "";
  const now = parseStyle(before);
  const same = Object.entries(patch).every(([prop, value]) => {
    const last = [...now].reverse().find((d) => overlaps(d.prop, prop));
    return value == null ? !now.some((d) => d.prop === prop) : last?.prop === prop && last.value === value && last.important === important.includes(prop);
  });
  if (same) return doc;
  const after = patchStyle(before, patch, important);
  return setAttr(doc, id, "style", after === "" ? null : after);
}
