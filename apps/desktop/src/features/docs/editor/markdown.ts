import { Lexer, type Token, type Tokens } from "marked";

/** A ProseMirror node or mark as JSON: what the editor takes and gives back. */
export type Mark = { type: string; attrs?: Record<string, unknown> };
export type PMNode = { type: string; attrs?: Record<string, unknown>; content?: PMNode[]; marks?: Mark[]; text?: string };

/** One top-level block of the file: its exact text, the blank lines after it, and how its node read when the file was opened. */
export type Segment = { raw: string; gap: string; json: string; index: number };
export type Parsed = { front: string; lead: string; doc: PMNode; segments: Map<string, Segment>; crlf: boolean };

export const GENERATED_START = "<!-- threadline:generated:start";
export const GENERATED_END = "<!-- threadline:generated:end -->";

const ALERTS: Record<string, { icon: string; tone: string }> = { note: { icon: "ℹ️", tone: "blue" }, tip: { icon: "💡", tone: "green" }, important: { icon: "❗", tone: "purple" }, warning: { icon: "⚠️", tone: "yellow" }, caution: { icon: "🚨", tone: "red" } };
const EMOJI = /^(\p{Extended_Pictographic}(?:\uFE0F|\u200D\p{Extended_Pictographic})*)\s+/u;
const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: "\u00a0", "#39": "'" };

function decode(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+\d*);/gi, (m, name: string) => {
    if (/^#x/i.test(name)) return String.fromCodePoint(parseInt(name.slice(2), 16));
    if (name.startsWith("#") && name !== "#39") return String.fromCodePoint(parseInt(name.slice(1), 10));
    return ENTITIES[name.toLowerCase()] ?? m;
  });
}

/** Thrown for Markdown the editor has no block for; that block is then kept as it is and shown, not edited. */
class Unsupported extends Error {}

// ───────────────────────── Markdown → nodes ─────────────────────────

function text(value: string, marks: Mark[]): PMNode[] {
  const t = value.replace(/\n/g, " ");
  return t ? [marks.length ? { type: "text", text: t, marks } : { type: "text", text: t }] : [];
}

function inline(tokens: Token[] | undefined, marks: Mark[] = []): PMNode[] {
  const out: PMNode[] = [];
  for (const tok of tokens ?? []) {
    switch (tok.type) {
      case "text":
        if ("tokens" in tok && tok.tokens) out.push(...inline(tok.tokens, marks));
        else out.push(...text(decode(tok.text as string), marks));
        break;
      case "escape":
        out.push(...text(tok.text as string, marks));
        break;
      case "strong":
        out.push(...inline((tok as Tokens.Strong).tokens, [...marks, { type: "bold" }]));
        break;
      case "em":
        out.push(...inline((tok as Tokens.Em).tokens, [...marks, { type: "italic" }]));
        break;
      case "del":
        out.push(...inline((tok as Tokens.Del).tokens, [...marks, { type: "strike" }]));
        break;
      case "codespan":
        out.push(...text(tok.text as string, [...marks, { type: "code" }]));
        break;
      case "br":
        out.push({ type: "hardBreak" });
        break;
      case "link": {
        const l = tok as Tokens.Link;
        out.push(...inline(l.tokens, [...marks, { type: "link", attrs: { href: l.href, title: l.title ?? null } }]));
        break;
      }
      case "html":
        if (/^<br\s*\/?>$/i.test((tok.text as string).trim())) out.push({ type: "hardBreak" });
        else throw new Unsupported();
        break;
      case "checkbox":
        break;
      default:
        throw new Unsupported();
    }
  }
  return out;
}

const para = (content: PMNode[]): PMNode => (content.length ? { type: "paragraph", content } : { type: "paragraph" });

function calloutOf(quote: Tokens.Blockquote): { icon: string; tone: string | null; alert: string | null; source: string } | null {
  const lines = quote.raw.replace(/\n+$/, "").split("\n").map((l) => l.replace(/^\s*>\s?/, ""));
  const alert = /^\[!(\w+)\]\s*$/.exec(lines[0] ?? "")?.[1]?.toLowerCase();
  const known = alert ? ALERTS[alert] : undefined;
  if (alert && known) return { ...known, alert, source: lines.slice(1).join("\n") };
  const emoji = EMOJI.exec(lines[0] ?? "");
  if (emoji) return { icon: emoji[1] ?? "", tone: null, alert: null, source: [(lines[0] ?? "").slice(emoji[0].length), ...lines.slice(1)].join("\n") };
  return null;
}

function item(it: Tokens.ListItem, task: boolean): PMNode {
  const content: PMNode[] = [];
  for (const tok of it.tokens) {
    if (tok.type === "space" || tok.type === "checkbox") continue;
    if (tok.type === "text" && content.length === 0) content.push(para(inline("tokens" in tok && tok.tokens ? tok.tokens : [tok])));
    else content.push(...blocks([tok]));
  }
  if (content[0]?.type !== "paragraph") content.unshift(para([]));
  return task ? { type: "taskItem", attrs: { checked: !!it.checked }, content } : { type: "listItem", content };
}

function cell(type: string, c: Tokens.TableCell): PMNode {
  return { type, content: [para(inline(c.tokens))] };
}

function block(tok: Token): PMNode[] {
  switch (tok.type) {
    case "space":
      return [];
    case "heading": {
      const h = tok as Tokens.Heading;
      const content = inline(h.tokens);
      return [{ type: "heading", attrs: { level: Math.min(Math.max(h.depth, 1), 6) }, ...(content.length ? { content } : {}) }];
    }
    case "paragraph": {
      const p = tok as Tokens.Paragraph;
      const only = p.tokens.length === 1 ? p.tokens[0] : undefined;
      if (only?.type === "image") {
        const im = only as Tokens.Image;
        return [{ type: "image", attrs: { src: im.href, alt: im.text || null, title: im.title ?? null } }];
      }
      return [para(inline(p.tokens))];
    }
    case "text":
      return [para(inline("tokens" in tok && tok.tokens ? tok.tokens : [tok]))];
    case "code": {
      const c = tok as Tokens.Code;
      return [{ type: "codeBlock", attrs: { language: c.lang?.split(/\s/)[0] || null }, ...(c.text ? { content: [{ type: "text", text: c.text }] } : {}) }];
    }
    case "blockquote": {
      const q = tok as Tokens.Blockquote;
      const callout = calloutOf(q);
      if (callout) {
        const content = blocks(Lexer.lex(callout.source) as Token[]);
        return [{ type: "callout", attrs: { icon: callout.icon, tone: callout.tone, alert: callout.alert }, content: content.length ? content : [para([])] }];
      }
      const content = blocks(q.tokens);
      return [{ type: "blockquote", content: content.length ? content : [para([])] }];
    }
    case "list": {
      const l = tok as Tokens.List;
      const tasks = l.items.filter((i) => i.task).length;
      if (tasks > 0 && tasks < l.items.length) throw new Unsupported();
      if (tasks > 0) return [{ type: "taskList", content: l.items.map((i) => item(i, true)) }];
      if (l.ordered) return [{ type: "orderedList", attrs: { start: typeof l.start === "number" ? l.start : 1 }, content: l.items.map((i) => item(i, false)) }];
      return [{ type: "bulletList", content: l.items.map((i) => item(i, false)) }];
    }
    case "table": {
      const t = tok as Tokens.Table;
      const aligns = t.align.some(Boolean) ? t.align.map((a) => a ?? "") : null;
      return [{ type: "table", attrs: { aligns }, content: [{ type: "tableRow", content: t.header.map((c) => cell("tableHeader", c)) }, ...t.rows.map((r) => ({ type: "tableRow", content: r.map((c) => cell("tableCell", c)) }))] }];
    }
    case "hr":
      return [{ type: "horizontalRule" }];
    default:
      throw new Unsupported();
  }
}

function blocks(tokens: Token[]): PMNode[] {
  return tokens.flatMap(block);
}

type Piece = { raw: string; node: PMNode | null };

const rawBlock = (raw: string, locked = false): PMNode => ({ type: "rawBlock", attrs: { raw: raw.replace(/\n+$/, ""), locked } });

/** `<details>` … `</details>` as one toggle, each other token as its own block; a block the editor can't hold stays as its text. */
function pieces(tokens: Token[]): Piece[] {
  const out: Piece[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (!tok) continue;
    if (tok.type === "space") {
      out.push({ raw: tok.raw, node: null });
      continue;
    }
    if (tok.type === "html" && /^\s*<details[\s>]/i.test(tok.raw)) {
      let depth = 0;
      let end = i;
      for (let k = i; k < tokens.length; k++) {
        const raw = tokens[k]?.raw ?? "";
        if (tokens[k]?.type === "html") depth += (raw.match(/<details[\s>]/gi)?.length ?? 0) - (raw.match(/<\/details>/gi)?.length ?? 0);
        end = k;
        if (depth <= 0) break;
      }
      const raw = tokens.slice(i, end + 1).map((t) => t.raw).join("");
      const closes = tokens[end]?.type === "html" && /^\s*<\/details>\s*$/i.test(tokens[end]?.raw ?? "");
      const opens = /^\s*<details>\s*\n\s*<summary>([^\n]*?)<\/summary>\s*$/i.exec(tok.raw);
      let node: PMNode;
      try {
        if (!opens || !closes || end === i) throw new Unsupported();
        const body = blocks(tokens.slice(i + 1, end));
        node = { type: "toggle", content: [{ type: "toggleSummary", content: inline(Lexer.lexInline(opens[1] ?? "") as Token[]) }, ...(body.length ? body : [para([])])] };
        if (!node.content?.[0]?.content?.length) delete node.content?.[0]?.content;
      } catch (e) {
        if (!(e instanceof Unsupported)) throw e;
        node = rawBlock(raw);
      }
      out.push({ raw, node });
      i = end;
      continue;
    }
    let node: PMNode;
    try {
      const made = block(tok);
      node = made.length === 1 && made[0] ? made[0] : rawBlock(tok.raw);
    } catch (e) {
      if (!(e instanceof Unsupported)) throw e;
      node = rawBlock(tok.raw);
    }
    out.push({ raw: tok.raw, node });
  }
  return out;
}

/** The text cut into what an agent keeps current (from its start marker to its end marker, never edited here) and everything else. */
function regions(body: string): { locked: boolean; text: string }[] {
  const out: { locked: boolean; text: string }[] = [];
  let rest = body;
  for (;;) {
    const start = rest.indexOf(GENERATED_START);
    const lineStart = start < 0 ? -1 : rest.lastIndexOf("\n", start) + 1;
    const end = start < 0 ? -1 : rest.indexOf(GENERATED_END, start);
    if (start < 0 || end < 0 || rest.slice(lineStart, start).trim() !== "") break;
    const after = rest.indexOf("\n", end);
    const stop = after < 0 ? rest.length : after + 1;
    if (lineStart > 0) out.push({ locked: false, text: rest.slice(0, lineStart) });
    out.push({ locked: true, text: rest.slice(lineStart, stop) });
    rest = rest.slice(stop);
  }
  if (rest) out.push({ locked: false, text: rest });
  return out;
}

const FRONT = /^\uFEFF?---\r?\n[\s\S]*?\r?\n---[ \t]*(\r?\n|$)/;

/**
 * A Markdown file as the editor's document. Every top-level block remembers the exact text it came from, so saving
 * writes untouched blocks back byte for byte. Null when the file can't be cut into blocks without changing it.
 */
export function parseMarkdown(source: string): Parsed | null {
  const front = FRONT.exec(source)?.[0] ?? (source.startsWith("\uFEFF") ? "\uFEFF" : "");
  const rest = source.slice(front.length);
  const crlf = rest.includes("\r\n");
  const body = crlf ? rest.replace(/\r\n/g, "\n") : rest;
  if (body.includes("\r")) return null;
  const all: Piece[] = [];
  for (const r of regions(body)) {
    if (r.locked) {
      all.push({ raw: r.text, node: rawBlock(r.text, true) });
      continue;
    }
    const tokens = Lexer.lex(r.text) as Token[];
    if (tokens.map((t) => t.raw).join("") !== r.text) return null;
    all.push(...pieces(tokens));
  }
  const segments = new Map<string, Segment>();
  const content: PMNode[] = [];
  let lead = "";
  let last: Segment | null = null;
  for (const p of all) {
    if (!p.node) {
      if (last) last.gap += p.raw;
      else lead += p.raw;
      continue;
    }
    const key = `b${content.length}`;
    last = { raw: p.raw, gap: "", json: "", index: content.length };
    segments.set(key, last);
    content.push({ ...p.node, attrs: { ...p.node.attrs, key } });
  }
  return { front, lead, doc: { type: "doc", content: content.length ? content : [para([])] }, segments, crlf };
}

function unkeyed(node: PMNode): string {
  const attrs = Object.fromEntries(Object.entries(node.attrs ?? {}).filter(([k]) => k !== "key" && k !== "open"));
  return JSON.stringify({ ...node, attrs });
}

/** Remembers how each block reads in the editor right after loading; a block that still reads so later is untouched. */
export function snapshot(parsed: Parsed, doc: PMNode): void {
  for (const node of doc.content ?? []) {
    const seg = segments(parsed, node);
    if (seg) seg.json = unkeyed(node);
  }
}

function segments(parsed: Parsed, node: PMNode): Segment | undefined {
  const key = node.attrs?.key;
  return typeof key === "string" ? parsed.segments.get(key) : undefined;
}

// ───────────────────────── nodes → Markdown ─────────────────────────

const WORD = /[\p{L}\p{N}]/u;

function escapeText(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s[i] ?? "";
    const prev = s[i - 1] ?? "";
    const next = s[i + 1] ?? "";
    if (c === "\\" || c === "`" || c === "*" || c === "[") out += `\\${c}`;
    else if (c === "_" && !(WORD.test(prev) && WORD.test(next))) out += "\\_";
    else if (c === "<" && /[a-zA-Z/!]/.test(next)) out += "\\<";
    else if (c === "&" && /^&#?\w+;/.test(s.slice(i))) out += "\\&";
    else if (c === "~" && next === "~") out += "\\~";
    else out += c;
  }
  return out;
}

function wrap(node: PMNode): string {
  const value = node.text ?? "";
  const has = (type: string) => node.marks?.some((m) => m.type === type) ?? false;
  const lead = /^\s*/.exec(value)?.[0] ?? "";
  const core = value.trim();
  if (!core) return value;
  const trail = value.slice(lead.length + core.length);
  let s = has("code") ? (core.includes("`") ? `\`\` ${core} \`\`` : `\`${core}\``) : escapeText(core);
  if (has("bold")) s = `**${s}**`;
  if (has("italic")) s = `*${s}*`;
  if (has("strike")) s = `~~${s}~~`;
  const link = node.marks?.find((m) => m.type === "link");
  const href = typeof link?.attrs?.href === "string" ? link.attrs.href : "";
  if (link && href) {
    const title = typeof link.attrs?.title === "string" && link.attrs.title ? ` "${link.attrs.title.replace(/"/g, '\\"')}"` : "";
    s = `[${s}](${/[\s()]/.test(href) ? `<${href}>` : href}${title})`;
  }
  return `${lead}${s}${trail}`;
}

function inlineMd(nodes: PMNode[] | undefined, br = "\\\n"): string {
  return (nodes ?? []).map((n) => (n.type === "hardBreak" ? br : n.type === "text" ? wrap(n) : "")).join("");
}

/** A line that would read as a heading, quote, list or rule keeps its first character as text. */
function guardStart(line: string): string {
  return /^(#{1,6}\s|>|[-+]\s|\d+[.)]\s|(-{3,}|_{3,}|\*{3,})\s*$|```|~~~|\|)/.test(line) ? `\\${line}` : line;
}

function indent(text: string, by: number): string {
  const pad = " ".repeat(by);
  return text.split("\n").map((l) => (l ? pad + l : l)).join("\n");
}

function listMd(node: PMNode): string {
  const start = typeof node.attrs?.start === "number" ? node.attrs.start : 1;
  return (node.content ?? [])
    .map((it, i) => {
      const marker = node.type === "orderedList" ? `${start + i}. ` : node.type === "taskList" ? `- [${it.attrs?.checked ? "x" : " "}] ` : "- ";
      const width = node.type === "orderedList" ? marker.length : 2;
      const [first, ...rest] = it.content ?? [];
      let out = marker + (first?.type === "paragraph" ? inlineMd(first.content) : "");
      const more = first?.type === "paragraph" ? rest : (it.content ?? []);
      let prev: PMNode | undefined = first;
      for (const child of more) {
        const md = blockMd(child);
        if (!md) continue;
        const isList = /List$/.test(child.type);
        out += `${isList && prev?.type === "paragraph" ? "\n" : "\n\n"}${indent(md, width)}`;
        prev = child;
      }
      return out;
    })
    .join("\n");
}

function cellMd(c: PMNode): string {
  return (c.content ?? []).map((b) => (b.type === "paragraph" ? inlineMd(b.content, "<br>") : blockMd(b).replace(/\n+/g, "<br>"))).filter(Boolean).join("<br>").replace(/\|/g, "\\|");
}

function tableMd(node: PMNode): string {
  const rows = (node.content ?? []).map((r) => (r.content ?? []).map(cellMd));
  const width = Math.max(1, ...rows.map((r) => r.length));
  const aligns = Array.isArray(node.attrs?.aligns) ? (node.attrs.aligns as string[]) : [];
  const line = (cells: string[]) => `| ${Array.from({ length: width }, (_, i) => cells[i] ?? "").join(" | ")} |`;
  const rule = Array.from({ length: width }, (_, i) => (aligns[i] === "center" ? ":---:" : aligns[i] === "right" ? "---:" : aligns[i] === "left" ? ":---" : "---"));
  const [head, ...body] = rows;
  return [line(head ?? []), `| ${rule.join(" | ")} |`, ...body.map(line)].join("\n");
}

const many = (nodes: PMNode[] | undefined): string => (nodes ?? []).map(blockMd).filter(Boolean).join("\n\n");
const quoted = (text: string): string => text.split("\n").map((l) => (l ? `> ${l}` : ">")).join("\n");

/** One block as Markdown, without a trailing newline. Empty for a paragraph with nothing in it. */
export function blockMd(node: PMNode): string {
  switch (node.type) {
    case "paragraph":
      return inlineMd(node.content).split("\n").map(guardStart).join("\n");
    case "heading":
      return `${"#".repeat(Number(node.attrs?.level ?? 1))} ${inlineMd(node.content, " ")}`.trimEnd();
    case "codeBlock": {
      const code = (node.content ?? []).map((n) => n.text ?? "").join("");
      const fence = code.includes("```") ? "````" : "```";
      return `${fence}${typeof node.attrs?.language === "string" ? node.attrs.language : ""}\n${code}\n${fence}`;
    }
    case "blockquote":
      return quoted(many(node.content));
    case "callout": {
      const body = many(node.content);
      const alert = typeof node.attrs?.alert === "string" ? node.attrs.alert : "";
      if (alert) return quoted(`[!${alert.toUpperCase()}]${body ? `\n${body}` : ""}`);
      return quoted(`${String(node.attrs?.icon ?? "💡")} ${body}`.trimEnd());
    }
    case "bulletList":
    case "orderedList":
    case "taskList":
      return listMd(node);
    case "horizontalRule":
      return "---";
    case "table":
      return tableMd(node);
    case "image": {
      const title = typeof node.attrs?.title === "string" && node.attrs.title ? ` "${node.attrs.title.replace(/"/g, '\\"')}"` : "";
      return `![${String(node.attrs?.alt ?? "").replace(/[[\]]/g, "\\$&")}](${String(node.attrs?.src ?? "")}${title})`;
    }
    case "toggle": {
      const [summary, ...body] = node.content ?? [];
      return `<details>\n<summary>${inlineMd(summary?.content, " ")}</summary>\n\n${many(body)}\n\n</details>`.replace(/\n\n\n+/g, "\n\n");
    }
    case "rawBlock":
      return String(node.attrs?.raw ?? "");
    default:
      return many(node.content);
  }
}

/**
 * The document as the file's text. A block that reads as it did when the file was opened is written with its original
 * bytes, and so are the blank lines between two such blocks that were neighbours; only what changed is written anew.
 */
export function serializeMarkdown(doc: PMNode, parsed: Parsed): string {
  let out = parsed.lead;
  const used = new Set<Segment>();
  let prev: Segment | null = null;
  let wrote = false;
  const blank = () => {
    if (!wrote) return;
    out = `${out.replace(/\n+$/, "")}\n\n`;
  };
  for (const node of doc.content ?? []) {
    const seg = segments(parsed, node);
    const kept = seg && !used.has(seg) && seg.json !== "" && seg.json === unkeyed(node) ? seg : null;
    if (kept) {
      used.add(kept);
      if (!(prev && prev.index + 1 === kept.index)) blank();
      out += kept.raw + kept.gap;
      prev = kept;
      wrote = true;
      continue;
    }
    const md = blockMd(node);
    if (!md) continue;
    blank();
    // A changed block keeps the line ends and blank lines that followed it, so the block after it stays where it was.
    const tail = seg && !used.has(seg) ? (/\n*$/.exec(seg.raw)?.[0] ?? "") + seg.gap : "";
    if (seg) used.add(seg);
    out += md + (tail || "\n");
    prev = seg && tail ? seg : null;
    wrote = true;
  }
  if (!prev || prev.index !== parsed.segments.size - 1) out = wrote ? `${out.replace(/\n+$/, "")}\n` : out;
  const body = parsed.crlf ? out.replace(/\n/g, "\r\n") : out;
  return parsed.front + body;
}

/** Ticks or clears the `n`th to-do box of a doc (as the reader counts them, from 0), touching that one character. */
export function toggleTask(source: string, n: number): string | null {
  const lines = source.split("\n");
  let fence: string | null = null;
  let seen = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    const mark = /^\s*(?:>\s*)*(```+|~~~+)/.exec(line)?.[1];
    if (mark && (!fence || mark.startsWith(fence))) {
      fence = fence ? null : mark.slice(0, 3);
      continue;
    }
    if (fence) continue;
    const m = /^(\s*(?:>\s*)*(?:[-*+]|\d+[.)])\s+\[)([ xX])(\]\s)/.exec(line);
    if (!m) continue;
    if (seen++ === n) {
      lines[i] = `${m[1]}${m[2] === " " ? "x" : " "}${m[3]}${line.slice(m[0].length)}`;
      return lines.join("\n");
    }
  }
  return null;
}
