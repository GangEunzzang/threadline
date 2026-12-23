export type Inline = { kind: "text" | "strong" | "em" | "del" | "code"; text: string } | { kind: "link"; text: string; href: string };
export type MdBlock =
  | { kind: "p"; inline: Inline[] }
  | { kind: "h"; level: number; inline: Inline[] }
  | { kind: "ul" | "ol"; items: Inline[][]; depths: number[]; /** The number an ordered item shows; null for a bullet. */ marks: (number | null)[]; /** A task box: ticked, empty, or not a task. */ tasks: (boolean | null)[] }
  | { kind: "table"; head: Inline[][]; rows: Inline[][][] }
  | { kind: "code"; text: string }
  | { kind: "hr" };

const LINK = /^!?\[([^\]\n]+)\]\((\S+?)(?:\s+"[^"\n]*")?\)$/;
const INLINE = /(`[^`]+`|!?\[[^\]\n]+\]\((?:[^()\s]|\([^()\s]*\))+(?:\s+"[^"\n]*")?\)|\*\*[^*]+\*\*|~~[^~]+~~|(?<![\w*])\*(?![\s*])[^*\n]*[^\s*]\*(?![\w*])|(?<![\w_])_(?![\s_])[^_\n]*[^\s_]_(?![\w_]))/g;

export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    const i = m.index ?? 0;
    if (i > last) out.push({ kind: "text", text: text.slice(last, i) });
    const token = m[0];
    const link = LINK.exec(token);
    if (link) out.push({ kind: "link", text: (link[1] ?? "").replace(/[`*]/g, ""), href: link[2] ?? "" });
    else if (token.startsWith("`")) out.push({ kind: "code", text: token.slice(1, -1) });
    else if (token.startsWith("**")) out.push({ kind: "strong", text: token.slice(2, -2) });
    else if (token.startsWith("~~")) out.push({ kind: "del", text: token.slice(2, -2) });
    else out.push({ kind: "em", text: token.slice(1, -1) });
    last = i + token.length;
  }
  if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
  return out;
}

const BULLET = /^([-*+]|\d+\.)\s+/;
const TASK = /^\[([ xX])\]\s+/;
const DIVIDER = /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/;

function cells(line: string): string[] {
  const inner = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return inner.split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
}

const indentOf = (line: string) => (line.match(/^\s*/)?.[0] ?? "").replace(/\t/g, "    ").length;

/** `breaks` keeps a paragraph's own line breaks, for text a person typed. */
export function parseMarkdown(src: string, { breaks = false }: { breaks?: boolean } = {}): MdBlock[] {
  const lines = src.replace(/\r\n/g, "\n").split("\n");
  const blocks: MdBlock[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ kind: "p", inline: parseInline(para.join(breaks ? "\n" : " ")) });
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    const trimmed = line.trim();
    if (trimmed.startsWith("```")) {
      flush();
      const body: string[] = [];
      while (++i < lines.length && !(lines[i] ?? "").trim().startsWith("```")) body.push(lines[i] ?? "");
      blocks.push({ kind: "code", text: body.join("\n") });
    } else if (/^(-{3,}|\*{3,})$/.test(trimmed)) {
      flush();
      blocks.push({ kind: "hr" });
    } else if (/^#{1,6}\s/.test(trimmed)) {
      flush();
      blocks.push({ kind: "h", level: /^#+/.exec(trimmed)?.[0].length ?? 1, inline: parseInline(trimmed.replace(/^#+\s*/, "")) });
    } else if (trimmed.includes("|") && DIVIDER.test((lines[i + 1] ?? "").trim()) && (lines[i + 1] ?? "").includes("|")) {
      flush();
      const head = cells(trimmed).map(parseInline);
      const rows: Inline[][][] = [];
      i++;
      while (i + 1 < lines.length && (lines[i + 1] ?? "").trim().includes("|")) {
        const row = cells(lines[++i] ?? "");
        rows.push(head.map((_, c) => parseInline(row[c] ?? "")));
      }
      blocks.push({ kind: "table", head, rows });
    } else if (BULLET.test(trimmed)) {
      flush();
      const ordered = /^\d+\./.test(trimmed);
      const raw: string[] = [];
      const depths: number[] = [];
      const marks: (number | null)[] = [];
      const tasks: (boolean | null)[] = [];
      const levels: number[] = [];
      const counters: number[] = [];
      for (; i < lines.length; i++) {
        const row = lines[i] ?? "";
        const text = row.trim();
        if (!BULLET.test(text)) {
          // An indented line under an item is the rest of that item, not a new paragraph.
          if (text && raw.length > 0 && indentOf(row) > (levels[levels.length - 1] ?? 0) && !text.startsWith("```")) {
            raw[raw.length - 1] += ` ${text}`;
            continue;
          }
          break;
        }
        const indent = indentOf(row);
        while (levels.length > 0 && indent < (levels[levels.length - 1] ?? 0)) levels.pop();
        if (levels.length === 0 || indent > (levels[levels.length - 1] ?? 0)) levels.push(indent);
        const depth = Math.min(levels.length - 1, 3);
        counters.length = depth + 1;
        const number = /^(\d+)\./.exec(text);
        if (number) {
          counters[depth] = counters[depth] === undefined ? Number(number[1]) : (counters[depth] ?? 0) + 1;
          marks.push(counters[depth] ?? 1);
        } else marks.push(null);
        const body = text.replace(BULLET, "");
        const task = TASK.exec(body);
        tasks.push(task ? task[1] !== " " : null);
        raw.push(task ? body.slice(task[0].length) : body);
        depths.push(depth);
      }
      i--;
      blocks.push({ kind: ordered ? "ol" : "ul", items: raw.map(parseInline), depths, marks, tasks });
    } else if (!trimmed) {
      flush();
    } else {
      para.push(trimmed);
    }
  }
  flush();
  return blocks;
}
