export type DiffLine =
  | { kind: "hunk"; text: string }
  | { kind: "add" | "del" | "same"; text: string; oldNo: number | null; newNo: number | null };

export type ParsedDiff = { binary: boolean; lines: DiffLine[]; added: boolean; deleted: boolean };

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/;

export function parseDiff(patch: string): ParsedDiff {
  const lines: DiffLine[] = [];
  let binary = false;
  let oldNo = 0;
  let newNo = 0;
  let inHunk = false;
  let added = false;
  let deleted = false;
  for (const raw of patch.replace(/\n$/, "").split("\n")) {
    const hunk = HUNK.exec(raw);
    if (hunk) {
      oldNo = Number(hunk[1]);
      newNo = Number(hunk[2]);
      inHunk = true;
      lines.push({ kind: "hunk", text: hunk[3]?.trim() || `Line ${newNo}` });
      continue;
    }
    if (!inHunk) {
      if (raw.startsWith("Binary files")) binary = true;
      if (raw.startsWith("new file mode")) added = true;
      if (raw.startsWith("deleted file mode")) deleted = true;
      continue;
    }
    if (raw.startsWith("\\")) continue;
    const mark = raw[0];
    const text = raw.slice(1);
    if (mark === "+") lines.push({ kind: "add", text, oldNo: null, newNo: newNo++ });
    else if (mark === "-") lines.push({ kind: "del", text, oldNo: oldNo++, newNo: null });
    else if (mark === " " || raw === "") lines.push({ kind: "same", text, oldNo: oldNo++, newNo: newNo++ });
  }
  return { binary, lines, added, deleted };
}
