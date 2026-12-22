export type DiffLine = { kind: "same" | "gone" | "new"; text: string };

/** Lines of `mine` and `theirs` side by side: what only one side has is marked on that side. */
export function sideBySide(mine: string, theirs: string): { mine: DiffLine[]; theirs: DiffLine[] } {
  const a = mine.replace(/\n+$/, "").split("\n");
  const b = theirs.replace(/\n+$/, "").split("\n");
  const n = a.length;
  const m = b.length;
  const lcs: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
  const left: DiffLine[] = [];
  const right: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) {
      left.push({ kind: "same", text: a[i]! });
      right.push({ kind: "same", text: b[j]! });
      i++;
      j++;
    } else if (j >= m || (i < n && lcs[i + 1]![j]! >= lcs[i]![j + 1]!)) left.push({ kind: "gone", text: a[i++]! });
    else right.push({ kind: "new", text: b[j++]! });
  }
  return { mine: left, theirs: right };
}

/** A doc's text without its front matter, which Notion never shows. */
export function body(text: string): string {
  const m = /^---\n[\s\S]*?\n---\n+/.exec(text);
  return m ? text.slice(m[0].length) : text;
}
