export type Hunk = { title: string; text: string; lines: string[] };
export type SplitPatch = { header: string; hunks: Hunk[] };

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/;

/** A file patch cut into its header and its parts (hunks). */
export function splitPatch(patch: string): SplitPatch {
  const lines = patch.replace(/\n$/, "").split("\n");
  const first = lines.findIndex((l) => l.startsWith("@@"));
  if (first < 0) return { header: patch, hunks: [] };
  const header = lines.slice(0, first).join("\n");
  const hunks: Hunk[] = [];
  let current: string[] = [];
  const close = () => {
    if (current.length === 0) return;
    const m = HUNK.exec(current[0]!);
    hunks.push({ title: m?.[3]?.trim() || `Line ${m?.[2] ?? "1"}`, text: current.join("\n"), lines: current.slice(1).filter((l) => !l.startsWith("\\")) });
    current = [];
  };
  for (const line of lines.slice(first)) {
    if (line.startsWith("@@")) close();
    current.push(line);
  }
  close();
  return { header, hunks };
}

/** A patch with only one part, ready for `git apply --cached`. */
export function partPatch(split: SplitPatch, index: number): string | null {
  const hunk = split.hunks[index];
  if (!hunk || !split.header.includes("+++ ")) return null;
  return `${split.header}\n${hunk.text}\n`;
}
