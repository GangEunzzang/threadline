export type PathMatch = { start: number; end: number; path: string; line: number | null; column: number | null };

const PATH = /(?:~\/|\.{1,2}\/|\/)?(?:[\w.@+-]+\/)*[\w.@+-]*[A-Za-z_][\w@+-]*\.[A-Za-z][A-Za-z0-9]{0,7}(?::\d+(?::\d+)?|\(\d+(?:,\d+)?\))?/g;
const URL_SPAN = /\b[a-z][a-z0-9+.-]*:\/\/\S+/gi;
const PY_LINE = /^",? line (\d+)/;
const NOT_FILES = /^(?:e\.g|i\.e|etc|vs|v?\d+(?:\.\d+)+)\.?$/i;

/** File paths in one line of terminal output, with the `:line:column` or `(line,column)` after them. */
export function findPaths(text: string): PathMatch[] {
  const out: PathMatch[] = [];
  const urls = [...text.matchAll(URL_SPAN)].map((u) => [u.index ?? 0, (u.index ?? 0) + u[0].length] as const);
  for (const m of text.matchAll(PATH)) {
    const raw = m[0];
    const at = m.index ?? 0;
    if (urls.some(([from, to]) => at < to && at + raw.length > from)) continue;
    if (/[\w@:~]$/.test(text.slice(Math.max(0, at - 1), at))) continue;
    const pos = /(?::(\d+)(?::(\d+))?|\((\d+)(?:,(\d+))?\))$/.exec(raw);
    const path = pos ? raw.slice(0, pos.index) : raw;
    const python = pos ? null : PY_LINE.exec(text.slice(at + raw.length));
    const line = pos ? Number(pos[1] ?? pos[3]) : python ? Number(python[1]) : null;
    const column = pos && (pos[2] ?? pos[4]) ? Number(pos[2] ?? pos[4]) : null;
    if (!path.includes("/") && line === null) continue;
    if (NOT_FILES.test(path) || path.endsWith(".")) continue;
    out.push({ start: at, end: at + raw.length, path, line, column });
  }
  return out;
}

/** The path as the feature folder knows it: relative to `root`, or null when it points outside it. */
export function inFolder(path: string, root: string | null): string | null {
  let p = path;
  if (p.startsWith("~/")) return null;
  if (p.startsWith("/")) {
    const base = root?.replace(/\/+$/, "");
    if (!base || !(p === base || p.startsWith(`${base}/`))) return null;
    p = p.slice(base.length + 1);
  }
  const parts: string[] = [];
  for (const part of p.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (parts.length === 0) return null;
      parts.pop();
    } else parts.push(part);
  }
  return parts.length ? parts.join("/") : null;
}

/** Addresses of the app under development, which open in the feature's Browser pane; the rest open in the person's browser. */
export function isLocalUrl(url: string): boolean {
  try {
    const host = new URL(url).hostname.toLowerCase();
    return host === "localhost" || host.endsWith(".localhost") || host === "[::1]" || host === "0.0.0.0" || /^127(?:\.\d{1,3}){3}$/.test(host);
  } catch {
    return false;
  }
}

/** A search box's text as the pattern the terminal looks for; null when a regular expression doesn't compile. */
export function searchPattern(query: string, regex: boolean): string | null {
  if (!regex) return query;
  try {
    new RegExp(query);
    return query;
  } catch {
    return null;
  }
}
