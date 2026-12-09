import type { FileChange } from "@threadline/api-client";
import { useState } from "react";

const keyOf = (repo: string, id: string) => `threadline.viewed.${repo}.${id}`;
const signature = (f: FileChange) => `${f.added}:${f.removed}`;

function read(key: string): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "{}") as Record<string, string>;
  } catch {
    return {};
  }
}

/** Files marked viewed, per feature. A file that changed since it was marked counts as not viewed again. */
export function useViewed(repo: string, id: string, files: FileChange[]) {
  const key = keyOf(repo, id);
  const [stored, setStored] = useState(() => ({ key, marks: read(key) }));
  if (stored.key !== key) setStored({ key, marks: read(key) });
  const marks = stored.key === key ? stored.marks : read(key);
  const setMarks = (next: Record<string, string>) => setStored({ key, marks: next });
  const viewed = new Set(files.filter((f) => marks[f.path] === signature(f)).map((f) => f.path));
  const set = (path: string, on: boolean) => {
    const file = files.find((f) => f.path === path);
    if (!file) return;
    const next = { ...marks };
    if (on) next[path] = signature(file);
    else delete next[path];
    setMarks(next);
    try {
      localStorage.setItem(key, JSON.stringify(next));
    } catch {
      // Storage full or blocked: the mark still holds until the app restarts.
    }
  };
  return { viewed, set };
}

const PREFS = "threadline.diff.prefs";
export type DiffPrefs = { split: boolean; wrap: boolean; fold: boolean; whitespace: boolean };
const DEFAULTS: DiffPrefs = { split: false, wrap: false, fold: true, whitespace: false };

export function useDiffPrefs() {
  const [prefs, setPrefs] = useState<DiffPrefs>(() => {
    try {
      return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(PREFS) ?? "{}") as Partial<DiffPrefs>) };
    } catch {
      return DEFAULTS;
    }
  });
  const update = (patch: Partial<DiffPrefs>) => {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    try {
      localStorage.setItem(PREFS, JSON.stringify(next));
    } catch {
      // Not saved; it still applies until the app restarts.
    }
  };
  return [prefs, update] as const;
}
