import type { AreaHealth, DocEntry, DocKind, DocsScore, GapKind, NavItem, PendingDocChange, Purpose } from "@threadline/api-client";
import { Lexer, type Token, type Tokens } from "marked";
import { KINDS } from "../../entities/ia";

export type TreeNode = { kind: "folder"; name: string; path: string; children: TreeNode[] } | { kind: "doc"; name: string; doc: DocEntry };

const isReadme = (name: string) => /^readme\./i.test(name);

function sortNodes(nodes: TreeNode[]): TreeNode[] {
  nodes.sort((a, b) => {
    if (a.kind !== b.kind) return a.kind === "doc" ? -1 : 1;
    if (a.kind === "doc" && isReadme(a.name) !== isReadme(b.name)) return isReadme(a.name) ? -1 : 1;
    return a.name.localeCompare(b.name);
  });
  for (const n of nodes) if (n.kind === "folder") sortNodes(n.children);
  return nodes;
}

/** Root docs first (README on top), then folders, each sorted the same way. */
export function buildTree(docs: DocEntry[]): TreeNode[] {
  const root: TreeNode[] = [];
  for (const doc of docs) {
    const parts = doc.path.split("/");
    let level = root;
    for (let i = 0; i < parts.length - 1; i++) {
      const path = parts.slice(0, i + 1).join("/");
      let folder = level.find((n): n is Extract<TreeNode, { kind: "folder" }> => n.kind === "folder" && n.path === path);
      if (!folder) {
        folder = { kind: "folder", name: parts[i] ?? "", path, children: [] };
        level.push(folder);
      }
      level = folder.children;
    }
    level.push({ kind: "doc", name: parts[parts.length - 1] ?? doc.path, doc });
  }
  return squash(sortNodes(root));
}

/** A folder that holds nothing but one folder reads as one row: `docs/api/v2`. */
function squash(nodes: TreeNode[], depth = 0): TreeNode[] {
  return nodes.map((n) => {
    if (n.kind !== "folder") return n;
    let at = n;
    let name = n.name;
    while (at.children.length === 1 && at.children[0]?.kind === "folder") {
      at = at.children[0];
      name = `${name}/${at.name}`;
    }
    const children = sortNodes(squash(at.children, depth + 1));
    // Below the top level, a folder that holds one doc and nothing else is that doc: its path is on the row's hover.
    if (depth > 0 && children.length === 1 && children[0]?.kind === "doc") return children[0];
    return { kind: "folder", name, path: at.path, children };
  });
}

export type LinkTarget =
  | { kind: "external"; url: string }
  | { kind: "anchor"; id: string }
  | { kind: "doc"; path: string; anchor: string | null }
  | { kind: "file"; path: string; line: number }
  | { kind: "outside" };

/** Resolves `href` as written in the doc at `from` (both relative to the repository root). */
export function resolveLink(from: string, href: string): LinkTarget {
  const h = href.trim();
  if (/^[a-z][a-z0-9+.-]*:/i.test(h)) return { kind: "external", url: h };
  if (h.startsWith("#")) return { kind: "anchor", id: decodeURIComponent(h.slice(1)) };
  const [rawPath = "", hash] = h.split("#", 2);
  const clean = decodeURIComponent(rawPath.split("?")[0] ?? "");
  const parts = clean.startsWith("/") ? [] : from.split("/").slice(0, -1);
  for (const seg of clean.split("/")) {
    if (seg === "" || seg === ".") continue;
    if (seg === "..") {
      if (parts.length === 0) return { kind: "outside" };
      parts.pop();
    } else parts.push(seg);
  }
  const path = parts.join("/");
  if (!path) return { kind: "outside" };
  if (/\.(md|markdown|mdx)$/i.test(path)) return { kind: "doc", path, anchor: hash ? decodeURIComponent(hash) : null };
  const line = /^L(\d+)/.exec(hash ?? "");
  return { kind: "file", path, line: line ? Number(line[1]) : 1 };
}

/** GitHub's heading ids, so links like `guide.md#install` land on the heading. */
export function slugify(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{Nd}\p{Pc}\- ]/gu, "")
    .replace(/ /g, "-");
}

const unescape = (s: string) => s.replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, e: string) => ({ amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", nbsp: " " })[e] ?? "");

/** A heading as a reader sees it: link labels and code without their marks, no tags or images. */
export function headingText(tokens: Token[] | undefined): string {
  let out = "";
  for (const t of tokens ?? []) {
    if (t.type === "image" || t.type === "html") continue;
    if (t.type === "codespan" || t.type === "escape") out += unescape((t as Tokens.Codespan).text);
    else if ("tokens" in t && t.tokens) out += headingText(t.tokens);
    else if (t.type === "text") out += unescape((t as Tokens.Text).text);
    else if (t.type === "br") out += " ";
  }
  return out;
}

/** The id GitHub gives a heading, before repeats are numbered. */
export function headingId(heading: Tokens.Heading): string {
  return slugify(headingText(heading.tokens).replace(/\s*\{:?\s*#[^\s}]+[^}]*\}\s*$/, ""));
}

const loose = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

/** The heading a link's `#anchor` means among `ids`: exact first, then the ids other renderers would have given it. */
export function findHeading(ids: string[], anchor: string): string | null {
  let a = anchor;
  try {
    a = decodeURIComponent(anchor);
  } catch {
    a = anchor;
  }
  const want = loose(a);
  const unnumbered = (s: string) => loose(s).replace(/^\p{N}+/u, "");
  return ids.find((i) => i === a) ?? ids.find((i) => i === a.toLowerCase()) ?? (want ? (ids.find((i) => loose(i) === want) ?? ids.find((i) => unnumbered(i) === unnumbered(a) && unnumbered(a) !== "")) : undefined) ?? null;
}

export function uniqueSlugger() {
  const seen = new Map<string, number>();
  const used = new Set<string>();
  return (heading: string | Tokens.Heading) => {
    const base = typeof heading === "string" ? slugify(heading) : headingId(heading);
    let id = base;
    while (used.has(id)) {
      const n = (seen.get(base) ?? 0) + 1;
      seen.set(base, n);
      id = `${base}-${n}`;
    }
    used.add(id);
    return id;
  };
}

export type DiffBlock = { kind: "same" | "add" | "remove"; raw: string };

const blocks = (text: string) =>
  Lexer.lex(text)
    .filter((t) => t.type !== "space" && t.type !== "def")
    .map((t) => t.raw.replace(/\n+$/, ""));

/** Top-level Markdown blocks of `before` and `after`, lined up so each block is kept, removed or added. */
export function diffBlocks(before: string, after: string): DiffBlock[] {
  const a = blocks(before);
  const b = blocks(after);
  const lcs: number[][] = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
    }
  }
  const out: DiffBlock[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      out.push({ kind: "same", raw: a[i]! });
      i++;
      j++;
    } else if (j < b.length && (i === a.length || lcs[i]![j + 1]! >= lcs[i + 1]![j]!)) {
      out.push({ kind: "add", raw: b[j]! });
      j++;
    } else {
      out.push({ kind: "remove", raw: a[i]! });
      i++;
    }
  }
  return reorder(out);
}

/** Within a run of changes, removals read before additions. */
function reorder(list: DiffBlock[]): DiffBlock[] {
  const out: DiffBlock[] = [];
  let run: DiffBlock[] = [];
  const flush = () => {
    out.push(...run.filter((d) => d.kind === "remove"), ...run.filter((d) => d.kind === "add"));
    run = [];
  };
  for (const d of list) {
    if (d.kind === "same") {
      flush();
      out.push(d);
    } else run.push(d);
  }
  flush();
  return out;
}

export function countChanges(diff: DiffBlock[]) {
  return { added: diff.filter((d) => d.kind === "add").length, removed: diff.filter((d) => d.kind === "remove").length };
}

export function openChanges(pending: PendingDocChange[], path?: string): PendingDocChange[] {
  return pending.filter((p) => !p.dismissed && (path === undefined || p.change.path === path));
}

export const changeKey = (p: PendingDocChange) => `${p.feature}:${p.change.path}`;

/** The doc as it reads: no front matter, and no MDX `import`/`export` lines outside code. */
export function docBody(source: string): string {
  let text = source.replace(/^\uFEFF/, "");
  const fm = /^---\r?\n[\s\S]*?\r?\n---[ \t]*(\r?\n|$)/.exec(text);
  if (fm) text = text.slice(fm[0].length);
  if (!/^(?:import|export)\s|^\s*<\/?[A-Z]|\{\/\*|^\s{4,}\|/m.test(text)) return text;
  let fence = false;
  let depth = 0;
  const out: string[] = [];
  for (const raw of text.split("\n")) {
    const line = depth > 0 ? raw.replace(new RegExp(`^ {0,${depth * 2}}`), "") : raw;
    if (/^\s*(```|~~~)/.test(line)) fence = !fence;
    if (fence || /^\s*(```|~~~)/.test(line)) {
      out.push(line);
      continue;
    }
    if (/^(import|export)\s.+(from\s+['"].+['"]|;)\s*$/.test(line)) continue;
    const tag = /^\s*<(\/?)([A-Z][\w.]*)(\s[^>]*)?(\/?)>\s*$/.exec(line);
    const file = tag?.[4] ? /\b(?:file|path|filename)="([^"]+)"/.exec(tag[3] ?? "")?.[1] : undefined;
    if (file) {
      out.push(`\`${file}\``);
      continue;
    }
    if (tag) {
      if (tag[1]) depth = Math.max(0, depth - 1);
      else if (!tag[4]) depth++;
      out.push("");
      continue;
    }
    out.push(line.replace(/\{\/\*[\s\S]*?\*\/\}\s*/g, "").replace(/^\s{4,}(\|.*\|)\s*$/, "$1"));
  }
  return out.join("\n");
}

/** The doc with its front-matter title as a heading when the text has no top-level heading of its own. */
export function withTitle(body: string, title: string): string {
  return /^#\s/m.test(body) || !title.trim() ? body : `# ${title}\n\n${body.replace(/^\s+/, "")}`;
}

export type AreaBlock = { area: string | null; docs: DocEntry[] };
export type KindGroup = { key: DocKind | "unsorted" | "obsolete"; docs: DocEntry[]; blocks: AreaBlock[] };

const isReadmePath = (p: string) => /(^|\/)readme\.[a-z]+$/i.test(p);
const byTitle = (a: DocEntry, b: DocEntry) => Number(isReadmePath(b.path)) - Number(isReadmePath(a.path)) || a.title.localeCompare(b.title);

/** Docs by kind in a fixed order, unsorted ones on their own, each kind split by the map area its docs belong to. */
export function byKind(docs: DocEntry[], showMeta: boolean): KindGroup[] {
  const groups: KindGroup[] = [];
  const old = docs.filter((d) => d.obsolete);
  docs = docs.filter((d) => !d.obsolete);
  const unsorted = docs.filter((d) => d.placed === "guess");
  if (unsorted.length) groups.push({ key: "unsorted", docs: unsorted, blocks: [{ area: null, docs: [...unsorted].sort(byTitle) }] });
  for (const k of KINDS) {
    if (k === "meta" && !showMeta) continue;
    const list = docs.filter((d) => d.kind === k && d.placed !== "guess");
    if (!list.length) continue;
    const areas = new Map<string | null, DocEntry[]>();
    for (const d of list) {
      const a = d.areas[0] ?? null;
      areas.set(a, [...(areas.get(a) ?? []), d]);
    }
    const named = [...areas.keys()].filter((a): a is string => a !== null).sort((a, b) => a.localeCompare(b));
    const blocks: AreaBlock[] = named.length === 0 ? [{ area: null, docs: list.sort(byTitle) }] : [...named.map((a) => ({ area: a, docs: (areas.get(a) ?? []).sort(byTitle) })), ...(areas.has(null) ? [{ area: null, docs: (areas.get(null) ?? []).sort(byTitle) }] : [])];
    groups.push({ key: k, docs: list, blocks });
  }
  if (old.length) groups.push({ key: "obsolete", docs: old, blocks: [{ area: null, docs: [...old].sort(byTitle) }] });
  return groups;
}

/** Paths a docs-site sidebar lists, so the docs it leaves out can be shown after it. */
export function navPaths(items: NavItem[], out = new Set<string>()): Set<string> {
  for (const i of items) {
    if (i.path) out.add(i.path);
    navPaths(i.items, out);
  }
  return out;
}

export type DocFilter = "all" | "stale" | "unsorted" | "dup" | "pins";

export function filterDocs(docs: DocEntry[], f: DocFilter): DocEntry[] {
  if (f === "stale") return docs.filter((d) => d.stale);
  if (f === "pins") return docs.filter((d) => d.stale_pins > 0);
  if (f === "unsorted") return docs.filter((d) => d.placed === "guess" && !d.obsolete);
  if (f === "dup") return docs.filter((d) => d.dup_of);
  return docs;
}

/** The page a part of a split reference page belongs to: `threadline/reference/api/orders.md` → `threadline/reference/api.md`. */
export function partOf(path: string): string | null {
  const m = /^(threadline\/reference\/[^/]+)\/[^/]+\.md$/.exec(path);
  return m ? `${m[1]}.md` : null;
}

/** What the Docs screen counts, all from one list of docs, so no two places can disagree. */
export function docCounts(docs: DocEntry[]) {
  return {
    total: docs.length,
    stale: docs.filter((d) => d.stale).length,
    pins: docs.reduce((n, d) => n + d.stale_pins, 0),
    unsorted: docs.filter((d) => d.placed === "guess" && !d.obsolete).length,
    dup: docs.filter((d) => d.dup_of).length,
    meta: docs.filter((d) => d.kind === "meta").length,
  };
}

export const PURPOSES: Purpose[] = ["tutorial", "how_to", "reference", "explanation"];

export type PurposeGroup = { key: Purpose | "other"; docs: DocEntry[]; blocks: AreaBlock[] };

function areaBlocks(list: DocEntry[]): AreaBlock[] {
  const areas = new Map<string | null, DocEntry[]>();
  for (const d of list) {
    const a = d.areas[0] ?? null;
    areas.set(a, [...(areas.get(a) ?? []), d]);
  }
  const named = [...areas.keys()].filter((a): a is string => a !== null).sort((a, b) => a.localeCompare(b));
  if (named.length === 0) return [{ area: null, docs: [...list].sort(byTitle) }];
  return [...named.map((a) => ({ area: a, docs: (areas.get(a) ?? []).sort(byTitle) })), ...(areas.has(null) ? [{ area: null, docs: (areas.get(null) ?? []).sort(byTitle) }] : [])];
}

/** Docs by what a reader comes for (Diátaxis), each split by area; changelogs, agent files and repo meta last. */
export function byPurpose(docs: DocEntry[]): PurposeGroup[] {
  const live = docs.filter((d) => !d.obsolete);
  const groups: PurposeGroup[] = [];
  for (const p of PURPOSES) {
    const list = live.filter((d) => d.purpose === p);
    if (list.length) groups.push({ key: p, docs: list, blocks: areaBlocks(list) });
  }
  const other = live.filter((d) => !d.purpose);
  if (other.length) groups.push({ key: "other", docs: other, blocks: [{ area: null, docs: [...other].sort(byTitle) }] });
  return groups;
}

export type Band = "ok" | "you" | "bad";

export function band(score: number): Band {
  return score >= 80 ? "ok" : score >= 50 ? "you" : "bad";
}

/** Gaps a docs round can draft; copies go to Tidy instead. */
export const DRAFTABLE: GapKind[] = ["no_docs", "no_overview", "no_reference", "no_how_to", "stale", "broken"];

/** The area a docs round started from the health view is for, from its marker. */
export function draftArea(doc: string | null | undefined): string | null {
  return doc?.startsWith("area:") ? doc.slice(5) : null;
}

/** Where a heading a page used to hold went, when the page now only links to it: `[orders](database/sales.md#orders)` on a split reference page. */
export function movedAnchor(text: string, path: string, anchor: string): { path: string; anchor: string } | null {
  const id = slugify(anchor);
  for (const m of text.matchAll(/\]\(([^)\s]+#[^)\s]+)\)/g)) {
    const target = resolveLink(path, m[1] ?? "");
    if (target.kind === "doc" && target.path !== path && target.anchor && slugify(target.anchor) === id) return { path: target.path, anchor: target.anchor };
  }
  return null;
}

/** How many docs the score counts: the freshness part is measured over every scored doc. */
export function scoredDocs(score: DocsScore): number {
  return score.parts.find((p) => p.part === "freshness")?.of ?? 0;
}

/** Areas with something to fix, weakest first. */
export function withGaps(areas: AreaHealth[]): AreaHealth[] {
  return areas.filter((a) => a.gaps.length > 0);
}

export type DiffLine = { kind: "same" | "add" | "remove"; text: string };

/** Lines of `before` and `after`, lined up so each is kept, removed or added. */
export function lineDiff(before: string, after: string): DiffLine[] {
  const a = before.split("\n");
  const b = after.split("\n");
  const lcs: number[][] = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      out.push({ kind: "same", text: a[i]! });
      i++;
      j++;
    } else if (i < a.length && (j === b.length || lcs[i + 1]![j]! >= lcs[i]![j + 1]!)) {
      out.push({ kind: "remove", text: a[i]! });
      i++;
    } else {
      out.push({ kind: "add", text: b[j]! });
      j++;
    }
  }
  return out;
}

export function isWikiPath(path: string): boolean {
  return path.startsWith("threadline/wiki/");
}

export function wikiName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1).replace(/\.[a-z]+$/i, "");
}

/** The wiki's overview and tour first, then its area pages under their groups, in the order they were written. */
export function wikiGroups<P extends { kind: string; group: string }>(pages: P[]): { start: P[]; groups: { name: string; pages: P[] }[] } {
  const groups: { name: string; pages: P[] }[] = [];
  for (const p of pages.filter((p) => p.kind === "area")) {
    const g = groups.find((g) => g.name === p.group);
    if (g) g.pages.push(p);
    else groups.push({ name: p.group, pages: [p] });
  }
  return { start: pages.filter((p) => p.kind !== "area"), groups };
}

const PIECES: GapKind[] = ["no_docs", "no_overview", "no_reference", "no_how_to"];

export type GapGroup = { id: string; kinds: GapKind[]; areas: AreaHealth[] };

/**
 * The areas with gaps, grouped by what they lack, worst first: areas missing the same pieces are one group
 * ("no overview and no how-to"), then one group each for stale docs, broken links and copies. Inside a group the
 * weakest area comes first. An area with a missing piece and a stale doc is in both groups, once for each.
 */
export function gapGroups(areas: AreaHealth[]): GapGroup[] {
  const by = new Map<string, GapGroup>();
  const put = (kinds: GapKind[], a: AreaHealth) => {
    const id = kinds.join("+");
    const g = by.get(id) ?? { id, kinds, areas: [] };
    g.areas.push(a);
    by.set(id, g);
  };
  for (const a of areas) {
    const missing = PIECES.filter((k) => a.gaps.some((g) => g.kind === k));
    if (missing.length) put(missing, a);
    for (const g of a.gaps) if (!PIECES.includes(g.kind)) put([g.kind], a);
  }
  const weight = (g: GapGroup) => (g.kinds.includes("no_docs") ? 4 : PIECES.includes(g.kinds[0] ?? "stale") ? g.kinds.length : g.kinds[0] === "stale" ? 0.3 : g.kinds[0] === "broken" ? 0.2 : 0.1);
  const out = [...by.values()];
  for (const g of out) g.areas.sort((x, y) => x.score - y.score || x.name.localeCompare(y.name));
  return out.sort((x, y) => weight(y) - weight(x) || y.areas.length - x.areas.length);
}
