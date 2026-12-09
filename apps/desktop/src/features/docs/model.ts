import type { DocEntry, PendingDocChange } from "@threadline/api-client";
import { Lexer } from "marked";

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
  return sortNodes(root);
}

export type LinkTarget =
  | { kind: "external"; url: string }
  | { kind: "anchor"; id: string }
  | { kind: "doc"; path: string; anchor: string | null }
  | { kind: "file"; path: string }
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
  return /\.(md|markdown)$/i.test(path) ? { kind: "doc", path, anchor: hash ? decodeURIComponent(hash) : null } : { kind: "file", path };
}

/** GitHub-style heading ids, so links like `guide.md#install` land on the heading. */
export function slugify(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

export function uniqueSlugger() {
  const seen = new Map<string, number>();
  return (text: string) => {
    const base = slugify(text);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n === 0 ? base : `${base}-${n}`;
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
