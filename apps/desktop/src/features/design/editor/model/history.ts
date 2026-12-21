import type { Doc } from "./source";

/** One change in words, for the list of edits and for the agent. */
export type EditRecord = {
  /** Edits with the same key are one edit: the first `before` and the last `after`. */
  key: string;
  /** The element it is about. */
  target: number;
  /** The element was made by this edit, or taken out by it. */
  created?: boolean;
  removes?: boolean;
  /** The whole design was replaced, so earlier edits no longer describe it. `quiet` leaves no edit of its own: the design is back where the edits started. */
  resets?: boolean;
  quiet?: boolean;
  summary: string;
  /** Builds the summary again when two edits merge, from the merged before and after. */
  say?: (before: string, after: string) => string;
  selector: string;
  before: string;
  after: string;
  token?: string;
};

export type Entry = { doc: Doc; label: string; edits: EditRecord[]; selection: number[]; at: number; group?: string };
export type History = { entries: Entry[]; index: number };

export const COALESCE_MS = 1200;

export function start(doc: Doc, label: string, at = 0): History {
  return { entries: [{ doc, label, edits: [], selection: [], at }], index: 0 };
}

export const current = (h: History): Entry => h.entries[h.index]!;
export const canUndo = (h: History) => h.index > 0;
export const canRedo = (h: History) => h.index < h.entries.length - 1;

/** Adds a step and drops any undone ones. Steps of one `group` made in quick succession become a single step. */
export function push(h: History, entry: Entry): History {
  const last = current(h);
  const kept = h.entries.slice(0, h.index + 1);
  if (h.index > 0 && entry.group && last.group === entry.group && entry.at - last.at < COALESCE_MS) {
    const merged: Entry = { ...entry, edits: mergeEdits([...last.edits, ...entry.edits]) };
    return { entries: [...kept.slice(0, -1), merged], index: h.index };
  }
  return { entries: [...kept, entry], index: h.index + 1 };
}

export function undo(h: History): History {
  return canUndo(h) ? { ...h, index: h.index - 1 } : h;
}

export function redo(h: History): History {
  return canRedo(h) ? { ...h, index: h.index + 1 } : h;
}

export function jump(h: History, index: number): History {
  return index >= 0 && index < h.entries.length ? { ...h, index } : h;
}

/** Folds edits of the same thing into one and drops the ones that ended where they started. */
export function mergeEdits(edits: EditRecord[]): EditRecord[] {
  const out: EditRecord[] = [];
  for (const e of edits) {
    if (e.resets) {
      out.length = 0;
      if (!e.quiet) out.push(e);
      continue;
    }
    if (e.removes) {
      const made = out.some((x) => x.target === e.target && x.created);
      for (let k = out.length - 1; k >= 0; k--) if (out[k]!.target === e.target) out.splice(k, 1);
      if (!made) out.push(e);
      continue;
    }
    const i = out.findIndex((x) => x.key === e.key);
    if (i < 0) {
      out.push(e);
      continue;
    }
    const first = out[i]!;
    out.splice(i, 1);
    out.push({ ...e, before: first.before, summary: e.say ? e.say(first.before, e.after) : e.summary });
  }
  return out.filter((e) => e.before !== e.after);
}

/** Every edit of the steps that are not undone, oldest first, before any folding. */
export function stepEdits(h: History): EditRecord[] {
  return h.entries.slice(1, h.index + 1).flatMap((e) => e.edits);
}

/** Every edit that is still in effect, oldest first. */
export function editsOf(h: History): EditRecord[] {
  return mergeEdits(stepEdits(h));
}
