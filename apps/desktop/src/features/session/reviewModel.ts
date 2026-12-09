import type { LineNote } from "@threadline/api-client";
import { highlightLines, languageOf, type LinePart } from "../../shared/highlight";
import type { LineComment } from "./comments";
import { parseDiff } from "./parseDiff";

export type Side = "old" | "new";
export type LineKind = "add" | "del" | "same";
export type Cell = { no: number; kind: LineKind; text: string; parts: LinePart[] | null };

type Item = { kind: "hunk"; text: string; start: boolean } | { kind: LineKind; text: string; oldNo: number | null; newNo: number | null; parts: LinePart[] | null };

export type FileModel = { binary: boolean; added: boolean; deleted: boolean; items: Item[] };

/** One file's diff, coloured as whole old and new texts so multi-line strings and comments keep their colour. */
export function fileModel(patch: string, path: string): FileModel {
  const parsed = parseDiff(patch);
  const lang = languageOf(path);
  const lines = parsed.lines.filter((l) => l.kind !== "hunk");
  const oldText = lines.filter((l) => l.kind !== "add").map((l) => l.text).join("\n");
  const newText = lines.filter((l) => l.kind !== "del").map((l) => l.text).join("\n");
  const oldParts = lang ? highlightLines(oldText, lang) : null;
  const newParts = lang ? highlightLines(newText, lang) : null;
  let oi = 0;
  let ni = 0;
  let first = true;
  const items: Item[] = parsed.lines.map((l) => {
    if (l.kind === "hunk") {
      const item: Item = { kind: "hunk", text: l.text, start: first };
      first = false;
      return item;
    }
    let parts: LinePart[] | null = null;
    if (l.kind === "del") parts = oldParts?.[oi++] ?? null;
    else {
      parts = newParts?.[ni++] ?? null;
      if (l.kind === "same") oi++;
    }
    return { kind: l.kind, text: l.text, oldNo: l.oldNo, newNo: l.newNo, parts };
  });
  return { binary: parsed.binary, added: parsed.added, deleted: parsed.deleted, items };
}

export type Row =
  | { type: "file"; key: string; path: string }
  | { type: "note"; key: string; path: string; note: "loading" | "binary" | "noLines" | "error"; message?: string }
  | { type: "fold"; key: string; path: string; id: string; count: number; text: string | null }
  | { type: "line"; key: string; path: string; cell: Cell; oldNo: number | null; newNo: number | null; side: Side; changeStart: boolean }
  | { type: "pair"; key: string; path: string; left: Cell | null; right: Cell | null; changeStart: boolean }
  | { type: "comment"; key: string; path: string; side: Side; line: number; code: string }
  | { type: "agentNote"; key: string; path: string; line: number; text: string }
  | { type: "image"; key: string; path: string };

export type EditTarget = { path: string; side: Side; line: number };

export type FileState = FileModel | { loading: true } | { error: string };

export type RowsInput = {
  files: string[];
  states: Map<string, FileState>;
  split: boolean;
  fold: boolean;
  expanded: Set<string>;
  collapsed: Set<string>;
  comments: LineComment[];
  editing: EditTarget | null;
  notes?: LineNote[];
};

const IMAGE = /\.(png|jpe?g|gif|webp|avif|bmp|ico|svg)$/i;
export const isImage = (path: string) => IMAGE.test(path);

export type Rows = { rows: Row[]; fileStarts: number[]; changeStarts: number[] };

const CONTEXT = 3;

/** Which unchanged lines of a file stay visible when folding: three around every change. */
function visibleSame(items: Item[], fold: boolean, expanded: Set<string>, path: string): { hidden: Set<number>; folds: Map<number, { id: string; count: number }> } {
  const hidden = new Set<number>();
  const folds = new Map<number, { id: string; count: number }>();
  if (!fold) return { hidden, folds };
  const changed = (it: Item) => it.kind === "add" || it.kind === "del";
  const firstChange = items.findIndex(changed);
  let lastChange = -1;
  items.forEach((it, k) => {
    if (changed(it)) lastChange = k;
  });
  let i = 0;
  while (i < items.length) {
    if (items[i]!.kind !== "same") {
      i++;
      continue;
    }
    let end = i;
    while (end < items.length && items[end]!.kind === "same") end++;
    const before = firstChange >= 0 && firstChange < i;
    const after = lastChange >= end;
    const head = before ? CONTEXT : 0;
    const tail = after ? CONTEXT : 0;
    const count = end - i - head - tail;
    const id = `${path}:${i}`;
    if (count > 1 && !expanded.has(id)) {
      for (let k = i + head; k < end - tail; k++) hidden.add(k);
      folds.set(i + head, { id, count });
    }
    i = end;
  }
  return { hidden, folds };
}

const sideOf = (kind: LineKind): Side => (kind === "del" ? "old" : "new");

export function buildRows(input: RowsInput): Rows {
  const rows: Row[] = [];
  const fileStarts: number[] = [];
  const changeStarts: number[] = [];
  for (const path of input.files) {
    fileStarts.push(rows.length);
    rows.push({ type: "file", key: `f:${path}`, path });
    if (input.collapsed.has(path)) continue;
    const state = input.states.get(path);
    if (!state || "loading" in state) {
      rows.push({ type: "note", key: `n:${path}`, path, note: "loading" });
      continue;
    }
    if ("error" in state) {
      rows.push({ type: "note", key: `n:${path}`, path, note: "error", message: state.error });
      continue;
    }
    if (state.binary) {
      rows.push(isImage(path) ? { type: "image", key: `i:${path}`, path } : { type: "note", key: `n:${path}`, path, note: "binary" });
      continue;
    }
    if (!state.items.some((it) => it.kind !== "hunk")) {
      rows.push({ type: "note", key: `n:${path}`, path, note: "noLines" });
      continue;
    }
    const mine = input.comments.filter((c) => c.path === path);
    const agentNotes = (input.notes ?? []).filter((n) => n.path === path);
    const noteRows = (line: number, key: string) => {
      agentNotes.filter((n) => n.line === line).forEach((n, k) => rows.push({ type: "agentNote", key: `a:${key}:${k}`, path, line, text: n.text }));
    };
    const commentRows = (side: Side, line: number, code: string, key: string) => {
      const editing = input.editing?.path === path && input.editing.side === side && input.editing.line === line;
      if (editing || mine.some((c) => (c.side ?? "new") === side && c.line === line)) rows.push({ type: "comment", key: `c:${key}:${side}`, path, side, line, code });
    };
    const { hidden, folds } = visibleSame(state.items, input.fold, input.expanded, path);
    let inChange = false;
    let block: { dels: Cell[]; adds: Cell[] } | null = null;
    const flush = () => {
      if (!block) return;
      const n = Math.max(block.dels.length, block.adds.length);
      for (let k = 0; k < n; k++) {
        const left = block.dels[k] ?? null;
        const right = block.adds[k] ?? null;
        const key = `p:${path}:${left?.no ?? "-"}:${right?.no ?? "-"}`;
        if (k === 0) changeStarts.push(rows.length);
        rows.push({ type: "pair", key, path, left, right, changeStart: k === 0 });
        if (right) noteRows(right.no, key);
        if (left) commentRows("old", left.no, left.text, key);
        if (right) commentRows("new", right.no, right.text, key);
      }
      block = null;
    };
    state.items.forEach((it, i) => {
      if (it.kind === "hunk") {
        flush();
        inChange = false;
        const next = state.items[i + 1];
        const atTop = it.start && next !== undefined && next.kind !== "hunk" && (next.oldNo ?? 1) <= 1 && (next.newNo ?? 1) <= 1;
        if (!atTop) {
          rows.push({ type: "fold", key: `h:${path}:${i}`, path, id: `${path}:h${i}`, count: 0, text: it.text });
        }
        return;
      }
      const fold = folds.get(i);
      if (fold) {
        flush();
        rows.push({ type: "fold", key: `z:${fold.id}`, path, id: fold.id, count: fold.count, text: null });
      }
      if (hidden.has(i)) {
        inChange = false;
        return;
      }
      const cell: Cell = { no: (it.kind === "del" ? it.oldNo : it.newNo) ?? 0, kind: it.kind, text: it.text, parts: it.parts };
      if (input.split) {
        if (it.kind === "same") {
          flush();
          const left: Cell = { ...cell, no: it.oldNo ?? 0 };
          const key = `p:${path}:${it.oldNo}:${it.newNo}`;
          rows.push({ type: "pair", key, path, left, right: cell, changeStart: false });
          noteRows(cell.no, key);
          commentRows("new", cell.no, it.text, key);
        } else {
          block ??= { dels: [], adds: [] };
          if (it.kind === "del") block.dels.push(cell);
          else block.adds.push(cell);
        }
        return;
      }
      const changeStart = it.kind !== "same" && !inChange;
      inChange = it.kind !== "same";
      if (changeStart) changeStarts.push(rows.length);
      const key = `l:${path}:${it.oldNo ?? "-"}:${it.newNo ?? "-"}`;
      rows.push({ type: "line", key, path, cell, oldNo: it.oldNo, newNo: it.newNo, side: sideOf(it.kind), changeStart });
      if (it.newNo !== null) noteRows(it.newNo, key);
      commentRows(sideOf(it.kind), cell.no, it.text, key);
    });
    flush();
  }
  return { rows, fileStarts, changeStarts };
}

export type TreeGroup = { dir: string; files: { path: string; name: string }[] };

/** Files grouped by folder, folders and names in order; this is also the order the diff lists them. */
export function fileTree(paths: string[]): TreeGroup[] {
  const groups = new Map<string, { path: string; name: string }[]>();
  for (const path of paths) {
    const at = path.lastIndexOf("/");
    const dir = at < 0 ? "" : path.slice(0, at);
    groups.set(dir, [...(groups.get(dir) ?? []), { path, name: path.slice(at + 1) }]);
  }
  return [...groups.entries()]
    .sort(([a], [b]) => (a === "" ? -1 : b === "" ? 1 : a.localeCompare(b)))
    .map(([dir, files]) => ({ dir, files: files.sort((a, b) => a.name.localeCompare(b.name)) }));
}

/** The row index to go to: the first start after `from`, or before it going back; null at the ends. */
export function nextStart(starts: number[], from: number, step: 1 | -1): number | null {
  if (step === 1) return starts.find((s) => s > from) ?? null;
  for (let i = starts.length - 1; i >= 0; i--) if (starts[i]! < from) return starts[i]!;
  return null;
}
