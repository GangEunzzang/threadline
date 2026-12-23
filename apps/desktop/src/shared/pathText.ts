const HOME = /^(?:\/Users\/[^/]+|\/home\/[^/]+|[A-Za-z]:\\Users\\[^\\]+)(?=$|[\\/])/;

/** `/Users/me/code/app` → `~/code/app`. Other paths are left as they are. */
export function homeRelative(path: string): string {
  return path.replace(HOME, "~");
}

/** The last `keep` segments of a path, for a label: `…/code/app`. */
export function shortPath(path: string, keep = 2): string {
  const rel = homeRelative(path);
  const parts = rel.split("/").filter(Boolean);
  if (parts.length <= keep + 1) return rel;
  return `…/${parts.slice(-keep).join("/")}`;
}
