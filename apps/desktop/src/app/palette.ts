export type Command = { id: string; label: string; hint?: string; group: "Features" | "Go to" | "Actions"; run: () => void };

/** Prefix beats substring beats in-order letters; lower is better, null is no match. */
export function score(label: string, query: string): number | null {
  const l = label.toLowerCase();
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  if (l.startsWith(q)) return 0;
  const at = l.indexOf(q);
  if (at >= 0) return 1 + at / 100;
  let i = 0;
  for (const ch of l) if (ch === q[i]) i++;
  return i === q.length ? 3 : null;
}

export function filterCommands(commands: Command[], query: string): Command[] {
  if (!query.trim()) return commands;
  return commands
    .map((c) => ({ c, s: score(`${c.label} ${c.hint ?? ""}`, query) }))
    .filter((x): x is { c: Command; s: number } => x.s !== null)
    .sort((a, b) => a.s - b.s || a.c.label.length - b.c.label.length)
    .map((x) => x.c);
}
