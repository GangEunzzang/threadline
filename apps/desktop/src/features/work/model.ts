import type { Finished, RepoInfo } from "@threadline/api-client";
import { create } from "zustand";

export * from "../../entities/feature/rows";

export type DoneItem = { repo: RepoInfo; item: Finished };

const KEY = "threadline.done";
type Saved = { since: number; marks: Record<string, boolean>; archived: string[] };

function load(): Saved {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { since: 0, marks: {}, archived: [], ...(JSON.parse(raw) as Partial<Saved>) };
  } catch {
    return { since: Date.now(), marks: {}, archived: [] };
  }
  const first = { since: Date.now(), marks: {}, archived: [] };
  save(first);
  return first;
}

function save(s: Saved) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    return;
  }
}

export const doneKey = (repo: string, item: Finished) => `${repo}|${item.key}`;

/** Unread when it ended after the last "Mark all reviewed" and wasn't reviewed since, or was marked unread by hand. */
export function isUnreadDone(s: Pick<Saved, "since" | "marks">, key: string, at_ms: number): boolean {
  const mark = s.marks[key];
  return mark === undefined ? at_ms > s.since : !mark;
}

type DoneStore = Saved & {
  review: (keys: string[]) => void;
  unread: (key: string) => void;
  archive: (keys: string[]) => void;
  restore: (keys: string[]) => void;
  reviewAll: (now?: number) => void;
};

export const useDoneInbox = create<DoneStore>((set, get) => {
  const put = (next: Saved) => {
    save(next);
    set(next);
  };
  const saved = () => ({ since: get().since, marks: get().marks, archived: get().archived });
  return {
    ...load(),
    review: (keys) => put({ ...saved(), marks: { ...get().marks, ...Object.fromEntries(keys.map((k) => [k, true])) } }),
    unread: (key) => put({ ...saved(), marks: { ...get().marks, [key]: false } }),
    archive: (keys) => put({ ...saved(), archived: [...new Set([...get().archived, ...keys])].slice(-2000) }),
    restore: (keys) => put({ ...saved(), archived: get().archived.filter((k) => !keys.includes(k)) }),
    reviewAll: (now = Date.now()) => put({ since: now, marks: {}, archived: get().archived }),
  };
});

export function sortDone(items: DoneItem[]): DoneItem[] {
  return [...items].sort((a, b) => b.item.at_ms - a.item.at_ms);
}

/** A finished item with the older repeats of the same outcome for the same feature folded into it. */
export type DoneEntry = DoneItem & { same: DoneItem[] };

/** One row per outcome: "Checks failed" twice in a row for one feature is one row that says ×2. Expects newest first. */
export function collapseDone(sorted: DoneItem[]): DoneEntry[] {
  const out: DoneEntry[] = [];
  const seen = new Map<string, DoneEntry>();
  for (const d of sorted) {
    const key = d.item.feature ? `${d.repo.path}|${d.item.feature}|${d.item.kind}|${d.item.ok}` : "";
    const first = key ? seen.get(key) : undefined;
    if (first) first.same.push(d);
    else {
      const entry = { ...d, same: [] };
      if (key) seen.set(key, entry);
      out.push(entry);
    }
  }
  return out;
}

export const entryKeys = (e: DoneEntry) => [doneKey(e.repo.path, e.item), ...e.same.map((d) => doneKey(d.repo.path, d.item))];

/** New when any of its runs is. */
export const isUnreadEntry = (s: Pick<Saved, "since" | "marks">, e: DoneEntry) => [e, ...e.same].some((d) => isUnreadDone(s, doneKey(d.repo.path, d.item), d.item.at_ms));

/** Finished work in its two units: `runs` is what Done lists, `features` is what Review pages through. Both screens say both. */
export function doneUnits(entries: DoneEntry[]): { runs: number; features: number } {
  return { runs: entries.length, features: new Set(entries.filter((e) => e.item.feature).map((e) => `${e.repo.path}|${e.item.feature}`)).size };
}
