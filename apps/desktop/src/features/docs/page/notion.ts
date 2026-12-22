import type { NotionCell, NotionColumn, NotionDatabase, NotionDbRef, NotionDoc, NotionRow, NotionView } from "@threadline/api-client";

/** Notion's own objects, as far as the reader looks into them. */
export type Annotations = { bold?: boolean; italic?: boolean; strikethrough?: boolean; underline?: boolean; code?: boolean; color?: string };
export type Rich = {
  type?: string;
  plain_text?: string;
  href?: string | null;
  annotations?: Annotations;
  text?: { content?: string; link?: { url?: string } | null };
  mention?: { type?: string; page?: { id?: string }; database?: { id?: string }; date?: { start?: string; end?: string | null }; user?: { name?: string } };
  equation?: { expression?: string };
};
export type FileRef = { type?: string; external?: { url?: string }; file?: { url?: string }; url?: string; name?: string; caption?: Rich[] };
export type BlockBody = FileRef & {
  rich_text?: Rich[];
  children?: Block[];
  checked?: boolean;
  color?: string;
  icon?: { type?: string; emoji?: string; external?: { url?: string }; file?: { url?: string } } | null;
  language?: string;
  is_toggleable?: boolean;
  title?: string;
  expression?: string;
  cells?: Rich[][];
  table_width?: number;
  has_column_header?: boolean;
  has_row_header?: boolean;
  page_id?: string;
  database_id?: string;
};
export type Block = { id?: string; type: string; has_children?: boolean } & { [kind: string]: BlockBody | string | boolean | undefined };

export const bodyOf = (b: Block): BlockBody => (b[b.type] as BlockBody | undefined) ?? {};
export const kidsOf = (b: Block): Block[] => bodyOf(b).children ?? [];
export const plain = (rich: Rich[] | undefined): string => (rich ?? []).map((r) => r.plain_text ?? r.text?.content ?? "").join("");
export const fileUrl = (v: FileRef): string => v.external?.url ?? v.file?.url ?? v.url ?? "";

const LIST = new Set(["bulleted_list_item", "numbered_list_item", "to_do"]);

export type Run = { kind: "list"; type: string; items: Block[] } | { kind: "block"; block: Block };

/** Consecutive list items of one kind read as one list. */
export function runs(blocks: Block[]): Run[] {
  const out: Run[] = [];
  for (const block of blocks) {
    const last = out[out.length - 1];
    if (LIST.has(block.type) && last?.kind === "list" && last.type === block.type) last.items.push(block);
    else if (LIST.has(block.type)) out.push({ kind: "list", type: block.type, items: [block] });
    else out.push({ kind: "block", block });
  }
  return out;
}

export function slug(text: string): string {
  return text.trim().toLowerCase().replace(/[^\p{L}\p{N}\s-]/gu, "").replace(/\s+/g, "-");
}

export type Heading = { id: string; level: number; text: string };

/** Every heading of the page with the id it scrolls to; the same text twice gets `-1`, `-2`… */
export function headings(blocks: Block[]): Map<Block, Heading> {
  const out = new Map<Block, Heading>();
  const seen = new Map<string, number>();
  const walk = (list: Block[]) => {
    for (const b of list) {
      const m = /^heading_(\d)$/.exec(b.type);
      if (m) {
        const text = plain(bodyOf(b).rich_text);
        const base = slug(text) || "section";
        const n = seen.get(base) ?? 0;
        seen.set(base, n + 1);
        out.set(b, { id: n ? `${base}-${n}` : base, level: Number(m[1]), text });
      }
      if (b.type !== "child_page" && b.type !== "child_database") walk(kidsOf(b));
    }
  };
  walk(blocks);
  return out;
}

const COLORS = new Set(["gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red"]);

/** A Notion colour name as the reader's own: `{ ink: "red" }` for text, `{ fill: "red" }` for `red_background`. */
export function tint(color: string | undefined): { ink?: string; fill?: string } {
  if (!color || color === "default") return {};
  const fill = color.endsWith("_background") ? color.slice(0, -"_background".length) : null;
  if (fill) return COLORS.has(fill) ? { fill } : {};
  return COLORS.has(color) ? { ink: color } : {};
}

/** A 32-hex page id with its dashes, from a Notion link or a bare id. */
export function pageIdOf(href: string): string | null {
  const tail = href.split(/[?#]/)[0]?.replace(/\/$/, "").split("/").pop() ?? "";
  const hex = tail.replace(/-/g, "").slice(-32);
  if (!/^[0-9a-f]{32}$/i.test(hex) || (/^[a-z]+:/i.test(href) && !/notion\.(so|site)/i.test(href))) return null;
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`.toLowerCase();
}

export const isImageIcon = (icon: string | null | undefined): boolean => !!icon && /^(https?:|data:|\/)/.test(icon);

export function host(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}

// ───────────────────────── the page tree ─────────────────────────

export type TreeNode = { key: string; title: string; icon: string | null; path?: string; database?: string; changed?: boolean; children: TreeNode[] };

/** The picked pages and databases with what sits below each, as Notion nests them. */
export function notionTree(view: Pick<NotionView, "sources" | "docs" | "databases">): TreeNode[] {
  const byPage = new Map(view.docs.map((d) => [d.page, d]));
  const dbs = view.databases ?? [];
  const seen = new Set<string>();
  const page = (d: NotionDoc, depth: number): TreeNode => {
    seen.add(d.page);
    const children: TreeNode[] = [];
    if (depth < 8) {
      for (const c of d.children) {
        const db = c.startsWith("db:") ? dbs.find((x) => x.database === c.slice(3)) : undefined;
        const sub = byPage.get(c);
        if (db) children.push(database(db, depth + 1));
        else if (sub && !seen.has(sub.page)) children.push(page(sub, depth + 1));
      }
    }
    return { key: d.page, title: d.title, icon: d.icon ?? null, path: d.path, changed: d.state !== "current", children };
  };
  const database = (db: NotionDbRef, depth: number): TreeNode => {
    const rows = view.docs.filter((d) => d.parent === `db:${db.id}`).sort((a, b) => a.title.localeCompare(b.title));
    return { key: `db:${db.id}`, title: db.title, icon: db.icon ?? null, database: db.id, children: rows.map((r) => page(r, depth + 1)) };
  };
  const roots: TreeNode[] = [];
  for (const s of view.sources) {
    const db = s.kind === "database" ? dbs.find((x) => x.id === s.id) : undefined;
    const doc = byPage.get(s.id);
    if (db) roots.push(database(db, 0));
    else if (doc && !seen.has(doc.page)) roots.push(page(doc, 0));
  }
  // A page whose parent wasn't read still shows, at the top.
  for (const d of view.docs) if (!seen.has(d.page) && !(d.parent && (byPage.has(d.parent) || d.parent.startsWith("db:")))) roots.push(page(d, 0));
  return roots;
}

/** The keys of every node on the way to the open page or database, so the tree opens down to it. */
export function pathTo(nodes: TreeNode[], hit: (n: TreeNode) => boolean): string[] | null {
  for (const n of nodes) {
    if (hit(n)) return [];
    const below = pathTo(n.children, hit);
    if (below) return [n.key, ...below];
  }
  return null;
}

// ───────────────────────── a database as a view ─────────────────────────

export type Sort = { column: string; dir: "asc" | "desc" } | null;
export type TagFilter = { column: string; tag: string } | null;

const EMPTY: NotionCell = { text: "", tags: [], checked: null, number: null, url: null };
export const cellOf = (row: NotionRow, column: string): NotionCell => row.cells[column] ?? EMPTY;

function compare(a: NotionCell, b: NotionCell): number {
  if (a.number != null || b.number != null) return (a.number ?? -Infinity) - (b.number ?? -Infinity);
  if (a.checked != null || b.checked != null) return Number(a.checked ?? false) - Number(b.checked ?? false);
  return a.text.localeCompare(b.text, undefined, { numeric: true, sensitivity: "base" });
}

/** Rows that hold the words typed and the tag picked, in the order asked for. Empty cells sort last either way. */
export function viewRows(db: Pick<NotionDatabase, "rows" | "columns">, query: string, sort: Sort, tag: TagFilter = null): NotionRow[] {
  const q = query.trim().toLowerCase();
  let rows = db.rows.filter((r) => {
    if (tag && !cellOf(r, tag.column).tags.some((t) => t.name === tag.tag)) return false;
    return !q || r.title.toLowerCase().includes(q) || db.columns.some((c) => cellOf(r, c.name).text.toLowerCase().includes(q));
  });
  if (sort) {
    const blank = (r: NotionRow) => {
      const c = cellOf(r, sort.column);
      return c.text === "" && c.checked == null;
    };
    const sign = sort.dir === "asc" ? 1 : -1;
    rows = [...rows].sort((a, b) => Number(blank(a)) - Number(blank(b)) || sign * compare(cellOf(a, sort.column), cellOf(b, sort.column)) || a.title.localeCompare(b.title));
  }
  return rows;
}

export const nextSort = (sort: Sort, column: string): Sort => (sort?.column !== column ? { column, dir: "asc" } : sort.dir === "asc" ? { column, dir: "desc" } : null);

/** The column a board groups by: the first status, else the first select. */
export function boardColumn(columns: NotionColumn[]): NotionColumn | null {
  return columns.find((c) => c.kind === "status") ?? columns.find((c) => c.kind === "select") ?? null;
}

export type Lane = { name: string; color: string; rows: NotionRow[] };

/** Rows in lanes by one column's value, in the order Notion lists its choices; rows without a value come last. */
export function lanes(rows: NotionRow[], column: NotionColumn): Lane[] {
  const out: Lane[] = column.options.map((o) => ({ name: o.name, color: o.color, rows: [] }));
  const none: Lane = { name: "", color: "default", rows: [] };
  for (const r of rows) {
    const t = cellOf(r, column.name).tags[0];
    if (!t) {
      none.rows.push(r);
      continue;
    }
    let lane = out.find((l) => l.name === t.name);
    if (!lane) {
      lane = { name: t.name, color: t.color, rows: [] };
      out.push(lane);
    }
    lane.rows.push(r);
  }
  return none.rows.length ? [...out, none] : out;
}
