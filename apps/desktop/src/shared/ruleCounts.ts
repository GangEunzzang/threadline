import type { RuleFinding, RulesView } from "@threadline/api-client";

/** A finding with a file in the repository can be settled here; one between files of the person's own setup cannot. */
export function inRepo(f: RuleFinding): boolean {
  return f.files.some((p) => !p.startsWith("~") && !p.startsWith("/"));
}

/** What the Rules page asks the person to settle: one answer for the folders outside the repository, and each finding the repository can fix. The sidebar badge and the page's heading both count through this. */
export function rulesWaiting(view: RulesView | undefined): number {
  if (!view) return 0;
  return (view.asks.length > 0 ? 1 : 0) + view.findings.filter(inRepo).length;
}
