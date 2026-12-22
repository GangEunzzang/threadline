export type Inline = { kind: "text" | "strong" | "code"; text: string };
export type MdBlock =
  | { kind: "p"; inline: Inline[] }
  | { kind: "h"; inline: Inline[] }
  | { kind: "ul" | "ol"; items: Inline[][]; depths: number[] }
  | { kind: "table"; head: Inline[][]; rows: Inline[][][] }
  | { kind: "code"; text: string }
  | { kind: "hr" };

export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  const re = /(`[^`]+`|\*\*[^*]+\*\*)/g;
  let last = 0;
  for (const m of text.matchAll(re)) {
    const i = m.index ?? 0;
    if (i > last) out.push({ kind: "text", text: text.slice(last, i) });
    const token = m[0];
    out.push(token.startsWith("`") ? { kind: "code", text: token.slice(1, -1) } : { kind: "strong", text: token.slice(2, -2) });
    last = i + token.length;
  }
  if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
  return out;
}

const BULLET = /^([-*+]|\d+\.)\s+/;
const DIVIDER = /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/;

function cells(line: string): string[] {
  const inner = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return inner.split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
}

const indentOf = (line: string) => (line.match(/^\s*/)?.[0] ?? "").replace(/\t/g, "    ").length;

export function parseMarkdown(src: string): MdBlock[] {
  const lines = src.replace(/\r\n/g, "\n").split("\n");
  const blocks: MdBlock[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ kind: "p", inline: parseInline(para.join(" ")) });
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
      blocks.push({ kind: "h", inline: parseInline(trimmed.replace(/^#+\s*/, "")) });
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
      const items: Inline[][] = [];
      const depths: number[] = [];
      const levels: number[] = [];
      while (i < lines.length && BULLET.test((lines[i] ?? "").trim())) {
        const indent = indentOf(lines[i] ?? "");
        while (levels.length > 0 && indent < (levels[levels.length - 1] ?? 0)) levels.pop();
        if (levels.length === 0 || indent > (levels[levels.length - 1] ?? 0)) levels.push(indent);
        items.push(parseInline((lines[i] ?? "").trim().replace(BULLET, "")));
        depths.push(Math.min(levels.length - 1, 3));
        i++;
      }
      i--;
      blocks.push({ kind: ordered ? "ol" : "ul", items, depths });
    } else if (!trimmed) {
      flush();
    } else {
      para.push(trimmed);
    }
  }
  flush();
  return blocks;
}
