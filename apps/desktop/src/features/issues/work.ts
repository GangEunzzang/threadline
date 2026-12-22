import type { CiView, DecisionDraft, FeatureView, PrState, PrWatch, ThreadDetail, WorkThread } from "@threadline/api-client";

export type WorkPr = { number: number; title: string; url: string; state: PrState; watch?: PrWatch };
/** Threadline's side of an issue: the features started from it, the outside work collected under its key, and their pull requests. */
export type Work = { features: FeatureView[]; threads: WorkThread[]; prs: WorkPr[]; sessions: number; commits: number };

const same = (a: string | null | undefined, b: string) => !!a && a.toLowerCase() === b.toLowerCase();

export function workFor(key: string, features: FeatureView[], threads: WorkThread[], ci: CiView | undefined): Work {
  const mine = threads.filter((t) => same(t.issue_key, key));
  const adopted = new Set(mine.map((t) => t.adopted).filter((id) => !!id));
  const feats = features.filter((f) => same(f.issue?.key, key) || adopted.has(f.id));
  const prs = new Map<number, WorkPr>();
  for (const p of mine.flatMap((t) => t.prs)) prs.set(p.number, { number: p.number, title: p.title, url: p.url, state: p.state });
  for (const w of ci?.prs ?? []) {
    const known = prs.get(w.number);
    if (known) known.watch = w;
    else if (w.feature && feats.some((f) => f.id === w.feature)) prs.set(w.number, { number: w.number, title: w.title, url: w.url, state: w.draft ? "draft" : "open", watch: w });
  }
  return {
    features: feats,
    threads: mine.filter((t) => !t.adopted || !feats.some((f) => f.id === t.adopted)),
    prs: [...prs.values()].sort((a, b) => b.number - a.number),
    sessions: mine.reduce((n, t) => n + t.sessions.length, 0),
    commits: mine.reduce((n, t) => n + t.commits, 0),
  };
}

export const hasWork = (w: Work) => w.features.length + w.threads.length + w.prs.length > 0;

/** Docs a thread's commits touched: Markdown files, newest commit first, each once. */
export function docsTouched(details: ThreadDetail[]): string[] {
  const seen = new Set<string>();
  for (const d of details) for (const c of d.commits) for (const f of c.files) if (/\.(md|mdx)$/i.test(f)) seen.add(f);
  return [...seen];
}

export type UpdateWords = {
  heading: string;
  prs: string;
  changed: string;
  decisions: string;
  docs: string;
  pr: Record<PrState, string>;
  ci: Record<PrWatch["state"], string>;
  /** `{sessions}` and `{commits}` are replaced. */
  totals: string;
  /** For work with commits and no agent session; `{commits}` is replaced. */
  commits: string;
};

/** What to tell the issue: where the work stands, its pull requests with their checks, what changed, and what was decided. Plain Markdown the person reads and edits before anything is posted. */
export function updateDraft(work: Work, details: ThreadDetail[], decisions: Pick<DecisionDraft, "title">[], words: UpdateWords): string {
  const out: string[] = [`**${words.heading}**`];
  if (work.sessions || work.commits) out.push("", (work.sessions ? words.totals : words.commits).replace("{sessions}", String(work.sessions)).replace("{commits}", String(work.commits)));
  if (work.prs.length) {
    out.push("", `**${words.prs}**`);
    for (const p of work.prs) {
      const ci = p.watch && p.watch.state !== "none" && (p.state === "open" || p.state === "draft") ? ` · ${words.ci[p.watch.state]}` : "";
      out.push(`- [#${p.number} ${p.title}](${p.url}) — ${words.pr[p.state]}${ci}`);
    }
  }
  const subjects = details.flatMap((d) => d.commits).sort((a, b) => b.at_ms - a.at_ms).map((c) => c.subject).filter((s, i, all) => s && all.indexOf(s) === i).slice(0, 8);
  if (subjects.length) out.push("", `**${words.changed}**`, ...subjects.map((s) => `- ${s}`));
  if (decisions.length) out.push("", `**${words.decisions}**`, ...decisions.map((d) => `- ${d.title}`));
  const docs = docsTouched(details).slice(0, 8);
  if (docs.length) out.push("", `**${words.docs}**`, ...docs.map((d) => `- \`${d}\``));
  return out.join("\n");
}
