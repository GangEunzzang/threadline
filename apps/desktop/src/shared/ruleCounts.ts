import type { RuleFinding, RulesView } from "@threadline/api-client";

/** A finding with a file in the repository can be settled here; one between files of the person's own setup cannot. */
export function inRepo(f: RuleFinding): boolean {
  return f.files.some((p) => !p.startsWith("~") && !p.startsWith("/"));
}

/** What the Rules page asks the person to settle: each finding the repository can fix. The sidebar badge and the page's heading both count through this. Folders outside the repository that wait for an answer are a quiet line on the page, not something to settle. */
export function rulesWaiting(view: RulesView | undefined): number {
  return view ? view.findings.filter(inRepo).length : 0;
}
