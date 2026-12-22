import type { CheckKind, CheckRow, CorrectionCluster, EnforceView, RuleCheck } from "@threadline/api-client";

export type KindName = CheckKind["kind"];

export const KINDS: KindName[] = ["diff_pattern", "message_pattern", "protect_branch", "touch_together", "comment_density", "command"];

/** A fresh check of a kind, with the values most rules want. */
export function blank(kind: KindName): CheckKind {
  switch (kind) {
    case "diff_pattern":
      return { kind, pattern: "", paths: [] };
    case "message_pattern":
      return { kind, pattern: "" };
    case "protect_branch":
      return { kind, branches: ["main", "master"] };
    case "touch_together":
      return { kind, when: [], require: [], new_only: true };
    case "comment_density":
      return { kind, max_percent: 20, paths: [] };
    case "command":
      return { kind, run: "" };
  }
}

/** A comma-separated field as a list. */
export function list(text: string): string[] {
  return text
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}

/** A typed id as it will be saved: lowercase words joined by hyphens. Korean and other scripts are spelled out by the service, so they pass through here. */
export function idOf(typed: string): string {
  return typed
    .trim()
    .toLowerCase()
    .replace(/[\s_]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

/** The short form of what a check looks for, for one line in a list. `smallest` says the fewest added lines a comment-share check measures. */
export function detail(c: CheckKind, smallest?: string): string {
  switch (c.kind) {
    case "diff_pattern":
      return c.paths.length ? `${c.pattern} · ${c.paths.join(", ")}` : c.pattern;
    case "message_pattern":
      return c.pattern;
    case "protect_branch":
      return c.branches.join(", ");
    case "touch_together":
      return `${c.when.join(", ")} → ${c.require.join(", ")}`;
    case "comment_density":
      return smallest ? `≤ ${c.max_percent}% · ${smallest}` : `≤ ${c.max_percent}%`;
    case "command":
      return c.run;
  }
}

export function checksFor(view: EnforceView | undefined, file: string): CheckRow[] {
  return view?.checks.filter((r) => r.check.file === file) ?? [];
}

export function checkFor(view: EnforceView | undefined, file: string, rule: string): CheckRow | undefined {
  return view?.checks.find((r) => r.check.file === file && r.check.rule === rule);
}

/** Bar heights 0–4 for a few weeks of counts, scaled to the busiest week. */
export function levels(weeks: number[]): number[] {
  const top = Math.max(0, ...weeks);
  return weeks.map((n) => (n === 0 || top === 0 ? 0 : Math.max(1, Math.round((n / top) * 4))));
}

/** Where a quote came from, as a route. */
export function linkOf(link: string | null): { name: "feature"; id: string } | { name: "thread"; id: string } | null {
  if (!link) return null;
  if (link.startsWith("feature:")) return { name: "feature", id: link.slice(8) };
  if (link.startsWith("thread:")) return { name: "thread", id: link.slice(7) };
  return null;
}

/** A new check for a rule line: what Threadline guessed, else a pattern to fill in. */
export function draftFor(rule: string, file: string, guess: CheckKind | null): RuleCheck {
  return { id: "", rule, file, check: guess ?? blank("diff_pattern") };
}

export function sum(weeks: number[]): number {
  return weeks.reduce((a, b) => a + b, 0);
}

/** Corrections first that no rule covers yet, then the most repeated. */
export function ordered(groups: CorrectionCluster[]): CorrectionCluster[] {
  return [...groups].sort((a, b) => Number(!!a.rule) - Number(!!b.rule) || b.count - a.count);
}
