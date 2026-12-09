import { create } from "zustand";
import { persist } from "zustand/middleware";

export type FeatureFiles = { tabs: string[]; active: string | null; expanded: string[]; changedOnly: boolean };
export type Reveal = { path: string; line: number; at: number };

const EMPTY: FeatureFiles = { tabs: [], active: null, expanded: [], changedOnly: false };
const MAX_TABS = 12;

type State = {
  byFeature: Record<string, FeatureFiles>;
  dirty: Record<string, true>;
  quickOpen: string | null;
  reveal: Reveal | null;
  open: (key: string, path: string, line?: number) => void;
  close: (key: string, path: string) => void;
  activate: (key: string, path: string) => void;
  toggleDir: (key: string, dir: string) => void;
  expandTo: (key: string, path: string) => void;
  setChangedOnly: (key: string, on: boolean) => void;
  setDirty: (key: string, path: string, dirty: boolean) => void;
  showQuickOpen: (key: string | null) => void;
  /** A file or folder got a new path: tabs, open folders and unsaved marks follow it. */
  moved: (key: string, from: string, to: string) => void;
  /** A file or folder is gone: its tabs close and its unsaved marks are dropped. */
  removed: (key: string, path: string) => void;
};

export const under = (path: string, root: string) => path === root || path.startsWith(`${root}/`);
const swap = (path: string, from: string, to: string) => (under(path, from) ? `${to}${path.slice(from.length)}` : path);

export const featureKey = (repo: string, id: string) => `${repo}\n${id}`;
export const dirtyKey = (key: string, path: string) => `${key}\n${path}`;

function parents(path: string): string[] {
  const parts = path.split("/");
  return parts.slice(0, -1).map((_, i) => parts.slice(0, i + 1).join("/"));
}

function update(s: State, key: string, fn: (f: FeatureFiles) => Partial<FeatureFiles>) {
  const cur = s.byFeature[key] ?? EMPTY;
  return { byFeature: { ...s.byFeature, [key]: { ...cur, ...fn(cur) } } };
}

/** Open tabs, folders and quick open per feature; tabs and folders survive a restart. */
export const useFiles = create<State>()(
  persist(
    (set) => ({
      byFeature: {},
      dirty: {},
      quickOpen: null,
      reveal: null,
      open: (key, path, line) =>
        set((s) => ({
          ...update(s, key, (f) => {
            const tabs = f.tabs.includes(path) ? f.tabs : [...f.tabs, path];
            const overflow = tabs.length - MAX_TABS;
            const keep = overflow > 0 ? tabs.filter((t, i) => i >= overflow || t === path || s.dirty[dirtyKey(key, t)]) : tabs;
            return { tabs: keep, active: path, expanded: [...new Set([...f.expanded, ...parents(path)])] };
          }),
          reveal: line ? { path, line, at: Date.now() } : s.reveal,
        })),
      close: (key, path) =>
        set((s) =>
          update(s, key, (f) => {
            const i = f.tabs.indexOf(path);
            const tabs = f.tabs.filter((t) => t !== path);
            const active = f.active === path ? (tabs[Math.min(i, tabs.length - 1)] ?? null) : f.active;
            return { tabs, active };
          }),
        ),
      activate: (key, path) => set((s) => update(s, key, () => ({ active: path }))),
      toggleDir: (key, dir) => set((s) => update(s, key, (f) => ({ expanded: f.expanded.includes(dir) ? f.expanded.filter((d) => d !== dir) : [...f.expanded, dir] }))),
      expandTo: (key, path) => set((s) => update(s, key, (f) => ({ expanded: [...new Set([...f.expanded, ...parents(path)])] }))),
      setChangedOnly: (key, on) => set((s) => update(s, key, () => ({ changedOnly: on }))),
      setDirty: (key, path, dirty) =>
        set((s) => {
          const k = dirtyKey(key, path);
          if (!!s.dirty[k] === dirty) return s;
          const next = { ...s.dirty };
          if (dirty) next[k] = true;
          else delete next[k];
          return { dirty: next };
        }),
      showQuickOpen: (key) => set({ quickOpen: key }),
      moved: (key, from, to) =>
        set((s) => ({
          ...update(s, key, (f) => ({
            tabs: f.tabs.map((t) => swap(t, from, to)),
            active: f.active ? swap(f.active, from, to) : null,
            expanded: f.expanded.map((d) => swap(d, from, to)),
          })),
          dirty: Object.fromEntries(Object.entries(s.dirty).map(([k, v]) => (k.startsWith(`${key}\n`) ? [`${key}\n${swap(k.slice(key.length + 1), from, to)}`, v] : [k, v]))),
        })),
      removed: (key, path) =>
        set((s) => ({
          ...update(s, key, (f) => {
            const tabs = f.tabs.filter((t) => !under(t, path));
            return { tabs, active: f.active && under(f.active, path) ? (tabs[tabs.length - 1] ?? null) : f.active, expanded: f.expanded.filter((d) => !under(d, path)) };
          }),
          dirty: Object.fromEntries(Object.entries(s.dirty).filter(([k]) => !(k.startsWith(`${key}\n`) && under(k.slice(key.length + 1), path)))),
        })),
    }),
    { name: "threadline.files", partialize: (s) => ({ byFeature: s.byFeature }) },
  ),
);

export function useFeatureFiles(key: string): FeatureFiles {
  return useFiles((s) => s.byFeature[key]) ?? EMPTY;
}

/** `src/a.ts:12` or `:12` → the path and line; a bare query has no line. */
export function parseQuery(query: string): { query: string; line: number | null } {
  const m = /^(.*?):(\d+)(?::\d+)?\s*$/.exec(query.trim());
  if (!m) return { query: query.trim(), line: null };
  return { query: (m[1] ?? "").trim(), line: Number(m[2]) };
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export function dirName(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}

/** Splits `text` into runs marked by the matched character positions. */
export function marked(text: string, positions: number[], offset = 0): { text: string; on: boolean }[] {
  const hit = new Set(positions.map((p) => p - offset));
  const out: { text: string; on: boolean }[] = [];
  [...text].forEach((ch, i) => {
    const on = hit.has(i);
    const last = out[out.length - 1];
    if (last && last.on === on) last.text += ch;
    else out.push({ text: ch, on });
  });
  return out;
}

export type ViewerKind = "code" | "markdown" | "mermaid" | "csv" | "image" | "pdf" | "binary";

export function viewerFor(path: string, kind: "text" | "image" | "pdf" | "binary"): ViewerKind {
  if (kind !== "text") return kind;
  const ext = path.slice(path.lastIndexOf(".") + 1).toLowerCase();
  if (ext === "md" || ext === "markdown" || ext === "mdx") return "markdown";
  if (ext === "mmd" || ext === "mermaid") return "mermaid";
  if (ext === "csv" || ext === "tsv") return "csv";
  return "code";
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** A sensible name: one path segment, not "." or "..". */
export function nameProblem(name: string): boolean {
  const n = name.trim();
  return n === "" || n === "." || n === ".." || n.includes("/") || n.includes("\\");
}

export const DRAG_TYPE = "application/x-threadline-path";

/** The folder a drop lands in: a folder row is itself, a file row is its folder, the empty tree is the top. */
export function dropDirOf(el: Element | null, within: Element | null): string | null {
  const hit = el?.closest("[data-drop-dir]");
  if (!hit || !within?.contains(hit)) return null;
  return hit.getAttribute("data-drop-dir");
}

/** Where `from` ends up when dropped in `dir`; null when that's where it already is or inside itself. */
export function moveTarget(from: string, dir: string): string | null {
  if (dir === from || dir.startsWith(`${from}/`) || dirName(from) === dir) return null;
  const name = baseName(from);
  return dir ? `${dir}/${name}` : name;
}
