export type DiffLine = { kind: "add" | "del" | "hunk" | "meta" | "same"; text: string };

/** Lines of a unified diff, tagged for colour; the file headers git prints first are dropped. */
export function diffLines(diff: string): DiffLine[] {
  const lines = diff.split("\n");
  const start = lines.findIndex((l) => l.startsWith("@@"));
  return (start < 0 ? lines : lines.slice(start))
    .filter((l, i, all) => !(i === all.length - 1 && l === ""))
    .map((text) => ({
      text,
      kind: text.startsWith("@@") ? "hunk" : text.startsWith("+") ? "add" : text.startsWith("-") ? "del" : text.startsWith("\\") ? "meta" : "same",
    }));
}
