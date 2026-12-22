import type { Mark, PMNode } from "../editor/markdown";
import type { Adf } from "./adf";

/** Marks the editor has a control for, by their Confluence name. */
const MARKS: Record<string, string> = { strong: "bold", em: "italic", strike: "strike", code: "code", underline: "underline", link: "link" };
const BACK: Record<string, string> = Object.fromEntries(Object.entries(MARKS).map(([adf, pm]) => [pm, adf]));
/** Macros stay where they are: the editor can move them with the text around them but never change or drop one. */
const LOCKED = new Set(["extension", "bodiedExtension", "multiBodiedExtension"]);

const PANEL: Record<string, { icon: string; tone: string }> = {
  info: { icon: "ℹ️", tone: "blue" },
  note: { icon: "📝", tone: "purple" },
  tip: { icon: "💡", tone: "green" },
  success: { icon: "✅", tone: "green" },
  warning: { icon: "⚠️", tone: "yellow" },
  error: { icon: "⛔", tone: "red" },
};
const TONE_PANEL: Record<string, string> = { blue: "info", purple: "note", green: "success", yellow: "warning", orange: "warning", red: "error" };

/** What Confluence holds for a node that the editor has no control for; it goes back as it came. */
const keep = (n: Adf, more: Record<string, unknown> = {}): Record<string, unknown> => ({ adf: JSON.stringify({ type: n.type, attrs: n.attrs ?? null, marks: n.marks ?? null }), ...more });
const kept = (n: PMNode): { type?: string; attrs?: Record<string, unknown> | null; marks?: Adf["marks"] | null } => {
  try {
    return typeof n.attrs?.adf === "string" ? (JSON.parse(n.attrs.adf) as ReturnType<typeof kept>) : {};
  } catch {
    return {};
  }
};

const raw = (n: Adf): PMNode => ({ type: "rawBlock", attrs: { raw: JSON.stringify(n), locked: LOCKED.has(n.type) } });
const inlineRaw = (n: Adf, text: string): PMNode => ({ type: "inlineRaw", attrs: { json: JSON.stringify(n), text } });

function inlineText(n: Adf): string {
  const a = n.attrs ?? {};
  const s = (k: string) => (typeof a[k] === "string" ? (a[k] as string) : "");
  switch (n.type) {
    case "mention":
      return s("text") || "@";
    case "emoji":
      return s("text") || s("shortName");
    case "status":
      return s("text").toUpperCase();
    case "date": {
      const ms = Number(s("timestamp"));
      return Number.isFinite(ms) && ms ? new Date(ms).toISOString().slice(0, 10) : "";
    }
    case "inlineCard":
      return s("url");
    case "inlineExtension":
      return `[${s("extensionKey")}]`;
    default:
      return n.text ?? "";
  }
}

function inlines(nodes: Adf[] | undefined): PMNode[] {
  const out: PMNode[] = [];
  for (const n of nodes ?? []) {
    if (n.type === "hardBreak") out.push({ type: "hardBreak" });
    else if (n.type === "text") {
      if (!n.text) continue;
      const marks = n.marks ?? [];
      if (marks.some((m) => !MARKS[m.type])) out.push(inlineRaw(n, n.text));
      else out.push({ type: "text", text: n.text, ...(marks.length ? { marks: marks.map((m): Mark => ({ type: MARKS[m.type] ?? m.type, ...(m.type === "link" ? { attrs: { href: m.attrs?.href ?? "" } } : {}) })) } : {}) });
    } else out.push(inlineRaw(n, inlineText(n)));
  }
  return out;
}

const para = (nodes: Adf[] | undefined, from?: Adf): PMNode => ({ type: "paragraph", ...(from ? { attrs: keep(from) } : {}), content: inlines(nodes) });

/** A list item the editor can hold starts with a line of text. */
const listed = (item: Adf): boolean => item.type === "listItem" && item.content?.[0]?.type === "paragraph";

function tasks(n: Adf): PMNode {
  const items: PMNode[] = [];
  for (const item of n.content ?? []) {
    const last = items[items.length - 1];
    if (item.type === "taskList" && last) last.content = [...(last.content ?? []), tasks(item)];
    else if (item.type === "taskItem") items.push({ type: "taskItem", attrs: { checked: item.attrs?.state === "DONE", ...keep(item) }, content: [para(item.content)] });
  }
  return { type: "taskList", attrs: keep(n), content: items };
}

function block(n: Adf): PMNode {
  const kids = n.content ?? [];
  switch (n.type) {
    case "paragraph":
      return para(kids, n);
    case "heading":
      return { type: "heading", attrs: keep(n, { level: Math.min(Math.max(Number(n.attrs?.level ?? 1), 1), 6) }), content: inlines(kids) };
    case "bulletList":
    case "orderedList":
      if (!kids.every(listed)) return raw(n);
      return { type: n.type, attrs: keep(n, n.type === "orderedList" ? { start: Number(n.attrs?.order ?? 1) || 1 } : {}), content: kids.map((i) => ({ type: "listItem", attrs: keep(i), content: blocks(i.content) })) };
    case "taskList":
      return tasks(n);
    case "blockquote":
      return kids.length ? { type: "blockquote", attrs: keep(n), content: blocks(kids) } : raw(n);
    case "codeBlock":
      return { type: "codeBlock", attrs: keep(n, { language: typeof n.attrs?.language === "string" ? n.attrs.language : null }), content: kids.filter((k) => k.text).map((k) => ({ type: "text", text: k.text ?? "" })) };
    case "rule":
      return { type: "horizontalRule", attrs: keep(n) };
    case "panel": {
      const kind = typeof n.attrs?.panelType === "string" ? n.attrs.panelType : "info";
      if (kids.length === 0) return raw(n);
      const look = PANEL[kind] ?? { icon: typeof n.attrs?.panelIconText === "string" ? n.attrs.panelIconText : "💬", tone: "gray" };
      return { type: "callout", attrs: keep(n, { icon: look.icon, tone: look.tone }), content: blocks(kids) };
    }
    case "expand":
    case "nestedExpand":
      if (kids.length === 0) return raw(n);
      return { type: "toggle", attrs: keep(n, { open: true }), content: [{ type: "toggleSummary", content: typeof n.attrs?.title === "string" && n.attrs.title ? [{ type: "text", text: n.attrs.title }] : [] }, ...blocks(kids)] };
    case "table": {
      const rows = kids;
      const ok = rows.length > 0 && rows.every((r) => r.type === "tableRow" && (r.content ?? []).length > 0 && (r.content ?? []).every((c) => (c.type === "tableCell" || c.type === "tableHeader")));
      if (!ok) return raw(n);
      return {
        type: "table",
        attrs: keep(n),
        content: rows.map((r) => ({
          type: "tableRow",
          attrs: keep(r),
          content: (r.content ?? []).map((c) => ({
            type: c.type,
            attrs: keep(c, { colspan: Number(c.attrs?.colspan ?? 1) || 1, rowspan: Number(c.attrs?.rowspan ?? 1) || 1, colwidth: Array.isArray(c.attrs?.colwidth) ? c.attrs.colwidth : null }),
            content: (c.content ?? []).length ? blocks(c.content) : [{ type: "paragraph" }],
          })),
        })),
      };
    }
    case "mediaSingle": {
      const media = kids.find((k) => k.type === "media");
      const url = media?.attrs?.url;
      if (kids.length === 1 && typeof url === "string" && url) return { type: "image", attrs: keep(n, { src: url, alt: typeof media?.attrs?.alt === "string" ? media.attrs.alt : null }) };
      return raw(n);
    }
    default:
      return raw(n);
  }
}

function blocks(nodes: Adf[] | undefined): PMNode[] {
  return (nodes ?? []).map(block);
}

/** A Confluence page as the editor's document. What the editor can't type into is kept whole, as a block of its own or a piece of a line. */
export function fromAdf(doc: Adf): PMNode {
  const content = blocks(doc.content);
  return { type: "doc", content: content.length ? content : [{ type: "paragraph" }] };
}

function textsOut(nodes: PMNode[] | undefined): Adf[] {
  const out: Adf[] = [];
  for (const n of nodes ?? []) {
    if (n.type === "hardBreak") out.push({ type: "hardBreak" });
    else if (n.type === "inlineRaw") {
      try {
        out.push(JSON.parse(String(n.attrs?.json ?? "{}")) as Adf);
      } catch {
        out.push({ type: "text", text: String(n.attrs?.text ?? "") });
      }
    } else if (n.type === "text" && n.text) {
      const marks = (n.marks ?? []).filter((m) => BACK[m.type]).map((m) => ({ type: BACK[m.type] ?? m.type, ...(m.type === "link" ? { attrs: { href: String(m.attrs?.href ?? "") } } : {}) }));
      // Confluence takes no other mark beside code but a link.
      const allowed = marks.some((m) => m.type === "code") ? marks.filter((m) => m.type === "code" || m.type === "link") : marks;
      out.push({ type: "text", text: n.text, ...(allowed.length ? { marks: allowed } : {}) });
    }
  }
  return out;
}

const withKept = (n: PMNode, type: string, attrs: Record<string, unknown> = {}, content?: Adf[]): Adf => {
  const k = kept(n);
  const merged = { ...(k.attrs ?? {}), ...attrs };
  for (const key of Object.keys(merged)) if (merged[key] === null || merged[key] === undefined) delete merged[key];
  return { type, ...(Object.keys(merged).length ? { attrs: merged } : {}), ...(k.marks?.length ? { marks: k.marks } : {}), ...(content ? { content } : {}) };
};

let made = 0;
const localId = () => `tl-${Date.now().toString(36)}-${(made++).toString(36)}`;

/** A task list as Confluence nests it: a list inside an item becomes a list beside it. */
function tasksOut(n: PMNode): Adf {
  const content: Adf[] = [];
  for (const item of n.content ?? []) {
    const [first, ...rest] = item.content ?? [];
    const k = kept(item).attrs ?? {};
    content.push({ type: "taskItem", attrs: { ...k, localId: typeof k.localId === "string" ? k.localId : localId(), state: item.attrs?.checked ? "DONE" : "TODO" }, content: textsOut(first?.content) });
    for (const more of rest) {
      if (more.type === "taskList") content.push(tasksOut(more));
      else if (more.type === "paragraph" && more.content?.length) content.push({ type: "taskItem", attrs: { localId: localId(), state: "TODO" }, content: textsOut(more.content) });
    }
  }
  const k = kept(n).attrs ?? {};
  return { type: "taskList", attrs: { ...k, localId: typeof k.localId === "string" ? k.localId : localId() }, content };
}

function blockOut(n: PMNode, inExpand = false): Adf | null {
  const kids = n.content ?? [];
  switch (n.type) {
    case "paragraph":
      return withKept(n, "paragraph", {}, kids.length ? textsOut(kids) : undefined);
    case "heading":
      return withKept(n, "heading", { level: Number(n.attrs?.level ?? 1) }, kids.length ? textsOut(kids) : undefined);
    case "bulletList":
      return withKept(n, "bulletList", {}, kids.map((i) => withKept(i, "listItem", {}, blocksOut(i.content))));
    case "orderedList":
      return withKept(n, "orderedList", { order: Number(n.attrs?.start ?? 1) || 1 }, kids.map((i) => withKept(i, "listItem", {}, blocksOut(i.content))));
    case "taskList":
      return tasksOut(n);
    case "blockquote":
      return withKept(n, "blockquote", {}, blocksOut(kids));
    case "codeBlock": {
      const text = kids.map((k) => k.text ?? "").join("");
      return withKept(n, "codeBlock", { language: typeof n.attrs?.language === "string" && n.attrs.language ? n.attrs.language : null }, text ? [{ type: "text", text }] : []);
    }
    case "horizontalRule":
      return { type: "rule" };
    case "callout": {
      const was = kept(n).attrs?.panelType;
      const tone = typeof n.attrs?.tone === "string" ? n.attrs.tone : "";
      return withKept(n, "panel", { panelType: typeof was === "string" ? was : (TONE_PANEL[tone] ?? "info") }, blocksOut(kids));
    }
    case "toggle": {
      const [summary, ...body] = kids;
      const title = (summary?.content ?? []).map((t) => t.text ?? String(t.attrs?.text ?? "")).join("");
      const type = kept(n).type === "nestedExpand" || inExpand ? "nestedExpand" : "expand";
      return withKept(n, type, { title }, blocksOut(body, true));
    }
    case "table":
      return withKept(n, "table", {}, kids.map((r) => withKept(r, "tableRow", {}, (r.content ?? []).map((c) => {
        const span = { colspan: Number(c.attrs?.colspan ?? 1) > 1 ? Number(c.attrs?.colspan) : null, rowspan: Number(c.attrs?.rowspan ?? 1) > 1 ? Number(c.attrs?.rowspan) : null, colwidth: Array.isArray(c.attrs?.colwidth) ? c.attrs.colwidth : null };
        const cell = withKept(c, c.type === "tableHeader" ? "tableHeader" : "tableCell", {}, blocksOut(c.content));
        const attrs = { ...(cell.attrs ?? {}), ...span } as Record<string, unknown>;
        for (const key of Object.keys(attrs)) if (attrs[key] === null) delete attrs[key];
        return Object.keys(attrs).length ? { ...cell, attrs } : { type: cell.type, ...(cell.marks ? { marks: cell.marks } : {}), ...(cell.content ? { content: cell.content } : {}) };
      }))));
    case "image": {
      const src = String(n.attrs?.src ?? "");
      if (!src) return null;
      const k = kept(n);
      return { type: "mediaSingle", attrs: { layout: "center", ...(k.attrs ?? {}) }, content: [{ type: "media", attrs: { type: "external", url: src, ...(typeof n.attrs?.alt === "string" && n.attrs.alt ? { alt: n.attrs.alt } : {}) } }] };
    }
    case "rawBlock":
      try {
        return JSON.parse(String(n.attrs?.raw ?? "")) as Adf;
      } catch {
        return { type: "paragraph", content: [{ type: "text", text: String(n.attrs?.raw ?? "") }] };
      }
    default:
      return kids.length ? withKept(n, "paragraph", {}, textsOut(kids)) : null;
  }
}

function blocksOut(nodes: PMNode[] | undefined, inExpand = false): Adf[] {
  return (nodes ?? []).map((n) => blockOut(n, inExpand)).filter((n): n is Adf => n !== null);
}

const blank = (n: Adf | undefined): boolean => n?.type === "paragraph" && !(n.content ?? []).length;

/** The editor's document as Confluence stores a page. Blocks that weren't touched go back with every attribute they came with.
 * The editor keeps an empty line at the end to type on; it is only sent when the page ended with one (`endsBlank`). */
export function toAdf(doc: PMNode, endsBlank = true): Adf & { version: 1 } {
  const content = blocksOut(doc.content);
  if (!endsBlank) while (blank(content[content.length - 1])) content.pop();
  return { version: 1, type: "doc", content };
}

/** Whether a page ends with an empty line of its own. */
export const endsBlank = (doc: Adf): boolean => blank(doc.content?.[doc.content.length - 1]);
