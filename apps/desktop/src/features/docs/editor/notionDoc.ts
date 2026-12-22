import { bodyOf, fileUrl, kidsOf, plain, runs, tint, type Annotations, type Block, type BlockBody, type Rich } from "../page/notion";
import type { Mark, PMNode } from "./markdown";

/** Notion cuts rich text at this many characters per piece. */
const MAX_TEXT = 2000;

const LIST: Record<string, [list: string, item: string]> = { bulleted_list_item: ["bulletList", "listItem"], numbered_list_item: ["orderedList", "listItem"], to_do: ["taskList", "taskItem"] };
const ITEM: Record<string, string> = { bulletList: "bulleted_list_item", orderedList: "numbered_list_item", taskList: "to_do" };

// ───────────────────────── Notion → the editor ─────────────────────────

function inline(rich: Rich[] | undefined): PMNode[] {
  const out: PMNode[] = [];
  for (const r of rich ?? []) {
    if (r.type && r.type !== "text") {
      out.push({ type: "inlineRaw", attrs: { json: JSON.stringify(r), text: r.plain_text ?? "" } });
      continue;
    }
    const a = r.annotations ?? {};
    const marks: Mark[] = [];
    const href = r.text?.link?.url ?? r.href ?? null;
    if (href) marks.push({ type: "link", attrs: { href } });
    if (a.bold) marks.push({ type: "bold" });
    if (a.italic) marks.push({ type: "italic" });
    if (a.strikethrough) marks.push({ type: "strike" });
    if (a.underline) marks.push({ type: "underline" });
    if (a.code) marks.push({ type: "code" });
    if (a.color && a.color !== "default") marks.push({ type: "tint", attrs: { color: a.color } });
    const lines = (r.text?.content ?? r.plain_text ?? "").split("\n");
    lines.forEach((line, i) => {
      if (i > 0) out.push({ type: "hardBreak" });
      if (line) out.push(marks.length ? { type: "text", text: line, marks } : { type: "text", text: line });
    });
  }
  return out;
}

const para = (rich: Rich[] | undefined, attrs: Record<string, unknown> = {}): PMNode => {
  const content = inline(rich);
  return { type: "paragraph", attrs, ...(content.length ? { content } : {}) };
};

const colorOf = (v: BlockBody) => (v.color && v.color !== "default" ? v.color : null);

/** A block the editor shows as Notion does and moves as a whole, without typing into it. */
const raw = (b: Block): PMNode => ({ type: "rawBlock", attrs: { key: b.id ?? null, raw: JSON.stringify(b), locked: b.type === "child_page" || b.type === "child_database" } });

function one(b: Block): PMNode {
  const v = bodyOf(b);
  const key = b.id ?? null;
  const kids = kidsOf(b);
  switch (b.type) {
    case "paragraph":
      return kids.length ? raw(b) : para(v.rich_text, { key, ncolor: colorOf(v) });
    case "heading_1":
    case "heading_2":
    case "heading_3": {
      if (v.is_toggleable || kids.length) return raw(b);
      const content = inline(v.rich_text);
      return { type: "heading", attrs: { key, level: Number(b.type.slice(-1)), ncolor: colorOf(v) }, ...(content.length ? { content } : {}) };
    }
    case "quote":
      return { type: "blockquote", attrs: { key, ncolor: colorOf(v) }, content: [para(v.rich_text), ...many(kids)] };
    case "callout":
      return { type: "callout", attrs: { key, icon: v.icon?.emoji ?? "💡", iconRaw: v.icon && !v.icon.emoji ? JSON.stringify(v.icon) : null, tone: tint(v.color).fill ?? (tint(v.color).ink ? null : "gray"), ncolor: colorOf(v) }, content: [para(v.rich_text), ...many(kids)] };
    case "toggle": {
      const summary = inline(v.rich_text);
      const body = many(kids);
      return { type: "toggle", attrs: { key, ncolor: colorOf(v) }, content: [{ type: "toggleSummary", ...(summary.length ? { content: summary } : {}) }, ...(body.length ? body : [para(undefined)])] };
    }
    case "divider":
      return { type: "horizontalRule", attrs: { key } };
    case "code": {
      const code = plain(v.rich_text);
      return { type: "codeBlock", attrs: { key, language: v.language ?? "plain text", caption: v.caption?.length ? JSON.stringify(v.caption) : null }, ...(code ? { content: [{ type: "text", text: code }] } : {}) };
    }
    case "image": {
      const src = fileUrl(v);
      if (!src) return raw(b);
      return { type: "image", attrs: { key, src, alt: plain(v.caption) || null, caption: v.caption?.length ? JSON.stringify(v.caption) : null, hosted: v.type === "file" } };
    }
    case "table": {
      const rows = kids.filter((r) => r.type === "table_row");
      if (rows.length === 0 || rows.length !== kids.length) return raw(b);
      const width = Math.max(v.table_width ?? 0, ...rows.map((r) => bodyOf(r).cells?.length ?? 0));
      return {
        type: "table",
        attrs: { key, rowHeader: !!v.has_row_header, columnHeader: !!v.has_column_header },
        content: rows.map((r, i) => ({
          type: "tableRow",
          attrs: { key: r.id ?? null },
          content: Array.from({ length: width }, (_, c) => ({ type: v.has_column_header && i === 0 ? "tableHeader" : "tableCell", content: [para(bodyOf(r).cells?.[c])] })),
        })),
      };
    }
    default:
      return raw(b);
  }
}

function many(blocks: Block[]): PMNode[] {
  const out: PMNode[] = [];
  for (const run of runs(blocks)) {
    if (run.kind === "block") {
      out.push(one(run.block));
      continue;
    }
    const [list, item] = LIST[run.type] ?? ["bulletList", "listItem"];
    out.push({
      type: list,
      content: run.items.map((b) => {
        const v = bodyOf(b);
        const attrs: Record<string, unknown> = { key: b.id ?? null, ncolor: colorOf(v) };
        if (item === "taskItem") attrs.checked = !!v.checked;
        return { type: item, attrs, content: [para(v.rich_text), ...many(kidsOf(b))] };
      }),
    });
  }
  return out;
}

/** A Notion page's blocks as the editor's document. Every block keeps its Notion id, so a save can tell which ones changed. */
export function fromNotion(blocks: Block[]): PMNode {
  const content = many(blocks);
  return { type: "doc", content: content.length ? content : [para(undefined)] };
}

// ───────────────────────── the editor → Notion ─────────────────────────

function pieces(content: string, link: string | null, annotations: Annotations): Rich[] {
  const out: Rich[] = [];
  const chars = [...content];
  for (let i = 0; i < chars.length; i += MAX_TEXT) out.push({ type: "text", text: { content: chars.slice(i, i + MAX_TEXT).join(""), link: link ? { url: link } : null }, annotations });
  return out;
}

function rich(nodes: PMNode[] | undefined): Rich[] {
  const out: Rich[] = [];
  for (const n of nodes ?? []) {
    if (n.type === "inlineRaw") {
      try {
        out.push(JSON.parse(String(n.attrs?.json ?? "{}")) as Rich);
      } catch {
        out.push(...pieces(String(n.attrs?.text ?? ""), null, {}));
      }
      continue;
    }
    if (n.type === "hardBreak") {
      const last = out[out.length - 1];
      if (last?.type === "text" && last.text) last.text.content = `${last.text.content ?? ""}\n`;
      else out.push(...pieces("\n", null, {}));
      continue;
    }
    if (n.type !== "text" || !n.text) continue;
    const has = (type: string) => n.marks?.some((m) => m.type === type) ?? false;
    const link = n.marks?.find((m) => m.type === "link")?.attrs?.href;
    const color = n.marks?.find((m) => m.type === "tint")?.attrs?.color;
    const annotations = { bold: has("bold"), italic: has("italic"), strikethrough: has("strike"), underline: has("underline"), code: has("code"), color: typeof color === "string" ? color : "default" };
    out.push(...pieces(n.text, typeof link === "string" && link ? link : null, annotations));
  }
  return out;
}

const idOf = (n: PMNode): string | undefined => (typeof n.attrs?.key === "string" ? n.attrs.key : undefined);
/** A block the editor made that Notion has never held. */
const isNew = (n: PMNode) => !idOf(n) || idOf(n)?.startsWith("new:");
const parsed = <T>(json: unknown): T | undefined => {
  try {
    return typeof json === "string" ? (JSON.parse(json) as T) : undefined;
  } catch {
    return undefined;
  }
};

function block(type: string, n: PMNode, body: BlockBody, children?: Block[]): Block {
  const color = typeof n.attrs?.ncolor === "string" ? n.attrs.ncolor : undefined;
  const full: BlockBody = { ...body, ...(color ? { color } : {}), ...(children?.length ? { children } : {}) };
  return { ...(idOf(n) ? { id: idOf(n) } : {}), type, [type]: full } as Block;
}

/** A container's own text is its first paragraph; what follows are its child blocks. */
function split(n: PMNode): [PMNode[] | undefined, PMNode[]] {
  const [first, ...rest] = n.content ?? [];
  return first?.type === "paragraph" ? [first.content, rest] : [undefined, n.content ?? []];
}

function blocksOf(nodes: PMNode[] | undefined): Block[] {
  const out: Block[] = [];
  for (const n of nodes ?? []) {
    switch (n.type) {
      case "paragraph":
        // The empty line the editor keeps at the end, or one just opened, isn't a block to send.
        if (!n.content?.length && isNew(n)) break;
        out.push(block("paragraph", n, { rich_text: rich(n.content) }));
        break;
      case "heading": {
        const level = Math.min(Math.max(Number(n.attrs?.level ?? 1), 1), 3);
        out.push(block(`heading_${level}`, n, { rich_text: rich(n.content), is_toggleable: false }));
        break;
      }
      case "bulletList":
      case "orderedList":
      case "taskList": {
        const type = ITEM[n.type] ?? "bulleted_list_item";
        for (const it of n.content ?? []) {
          const [own, rest] = split(it);
          out.push(block(type, it, { rich_text: rich(own), ...(type === "to_do" ? { checked: !!it.attrs?.checked } : {}) }, blocksOf(rest)));
        }
        break;
      }
      case "blockquote": {
        const [own, rest] = split(n);
        out.push(block("quote", n, { rich_text: rich(own) }, blocksOf(rest)));
        break;
      }
      case "callout": {
        const [own, rest] = split(n);
        const icon = parsed<BlockBody["icon"]>(n.attrs?.iconRaw) ?? { type: "emoji", emoji: String(n.attrs?.icon ?? "💡") };
        out.push(block("callout", n, { rich_text: rich(own), icon, ...(n.attrs?.ncolor ? {} : { color: typeof n.attrs?.tone === "string" && n.attrs.tone !== "gray" ? `${n.attrs.tone}_background` : "default" }) }, blocksOf(rest)));
        break;
      }
      case "toggle": {
        const [summary, ...rest] = n.content ?? [];
        out.push(block("toggle", n, { rich_text: rich(summary?.content) }, blocksOf(rest)));
        break;
      }
      case "horizontalRule":
        out.push(block("divider", n, {}));
        break;
      case "codeBlock": {
        const code = (n.content ?? []).map((t) => t.text ?? "").join("");
        out.push(block("code", n, { rich_text: pieces(code, null, {}), language: typeof n.attrs?.language === "string" && n.attrs.language ? n.attrs.language : "plain text", caption: parsed<Rich[]>(n.attrs?.caption) ?? [] }));
        break;
      }
      case "image": {
        const url = String(n.attrs?.src ?? "");
        const caption = parsed<Rich[]>(n.attrs?.caption) ?? [];
        out.push(block("image", n, n.attrs?.hosted ? { type: "file", file: { url }, caption } : { type: "external", external: { url }, caption }));
        break;
      }
      case "table": {
        const rows = n.content ?? [];
        const width = Math.max(1, ...rows.map((r) => r.content?.length ?? 0));
        const cells = (r: PMNode) => Array.from({ length: width }, (_, c) => rich((r.content?.[c]?.content ?? []).flatMap((p, i) => [...(i > 0 ? [{ type: "hardBreak" }] : []), ...(p.content ?? [])])));
        const head = rows[0]?.content?.every((c) => c.type === "tableHeader") ?? false;
        const body: BlockBody = { table_width: width, has_column_header: head, has_row_header: !!n.attrs?.rowHeader };
        out.push(block("table", n, body, rows.map((r) => block("table_row", r, { cells: cells(r) }))));
        break;
      }
      case "rawBlock": {
        const kept = parsed<Block>(n.attrs?.raw);
        if (kept) out.push(kept);
        break;
      }
      default:
        out.push(...blocksOf(n.content));
    }
  }
  return out;
}

/** The editor's document as Notion blocks. A block keeps its id, so the service can send only what changed. */
export function toNotion(doc: PMNode): Block[] {
  return blocksOf(doc.content);
}

/** The page's blocks with one to-do ticked or cleared. */
export function withChecked(blocks: Block[], id: string, checked: boolean): Block[] {
  return blocks.map((b) => {
    const v = bodyOf(b);
    if (b.id === id && b.type === "to_do") return { ...b, to_do: { ...v, checked } } as Block;
    return v.children?.length ? ({ ...b, [b.type]: { ...v, children: withChecked(v.children, id, checked) } } as Block) : b;
  });
}
