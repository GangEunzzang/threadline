const HOME = /(^|[\s"'`(=:])(?:\/(?:Users|home)\/[^/\s"'`]+|\/root)(?=\/|[\s"'`):]|$)/g;
const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Text with machine paths made readable: a path under one of `roots` becomes relative to it, and the home folder becomes `~`. */
export function shortPaths(text: string, roots: (string | null | undefined)[] = []): string {
  let out = text;
  const known = roots
    .filter((r): r is string => !!r && r.length > 1)
    .map((r) => r.replace(/\/+$/, "").replace(/^\/private(?=\/(var|tmp)\/)/, ""))
    .sort((a, b) => b.length - a.length);
  for (const root of known) {
    out = out.replace(new RegExp(`(?:/private)?${escape(root)}(/|(?![\\w.-]))`, "g"), (_m, slash: string) => (slash ? "" : "."));
  }
  return out.replace(HOME, "$1~");
}
