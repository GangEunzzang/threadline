/** A short label for each path: the file name, with as many parent folders as it takes to tell same-named files apart. */
export function fileLabels(paths: string[]): Map<string, string> {
  const parts = new Map(paths.map((p) => [p, p.split("/").filter(Boolean)]));
  const label = (p: string, depth: number) => (parts.get(p) ?? [p]).slice(-depth).join("/");
  const out = new Map<string, string>();
  for (const p of paths) {
    const max = parts.get(p)?.length ?? 1;
    let depth = 1;
    while (depth < max && paths.some((other) => other !== p && label(other, depth) === label(p, depth))) depth++;
    out.set(p, label(p, depth));
  }
  return out;
}
