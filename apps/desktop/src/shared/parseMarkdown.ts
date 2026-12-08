export type Inline = { kind: "text" | "strong" | "code"; text: string };
export type MdBlock =
  | { kind: "p"; inline: Inline[] }
  | { kind: "h"; inline: Inline[] }
  | { kind: "ul" | "ol"; items: Inline[][] }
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
    } else if (/^([-*]|\d+\.)\s+/.test(trimmed)) {
      flush();
      const ordered = /^\d+\./.test(trimmed);
      const items: Inline[][] = [];
      while (i < lines.length && /^([-*]|\d+\.)\s+/.test((lines[i] ?? "").trim())) {
        items.push(parseInline((lines[i] ?? "").trim().replace(/^([-*]|\d+\.)\s+/, "")));
        i++;
      }
      i--;
      blocks.push({ kind: ordered ? "ol" : "ul", items });
    } else if (!trimmed) {
      flush();
    } else {
      para.push(trimmed);
    }
  }
  flush();
  return blocks;
}
