import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type LinearIssue, type LinearIssuePage, type LinearView, type ThreadDetail } from "@threadline/api-client";
import { Button, StatusIcon } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { CiMark, useCi } from "../../entities/ci";
import { DecisionsHere, useDecisions } from "../../entities/decision";
import { statusOf } from "../../entities/feature";
import { ThreadMark, useThreads, useThreadStateText } from "../../entities/outside";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useIssueEdit } from "./api";
import styles from "./Issues.module.css";
import { labelOf } from "./model";
import { useParts } from "./parts";
import { text } from "./text";
import { docsTouched, hasWork, updateDraft, workFor, type Work } from "./work";

/** What Threadline has for an issue, read from what it already tracks: features, collected threads, pull requests and their checks. */
export function useIssueWork(repo: string, issue: LinearIssue | undefined) {
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }), staleTime: 15_000 });
  const threads = useThreads(repo);
  const ci = useCi(repo);
  const work = useMemo(() => (issue ? workFor(issue.key, features.data ?? [], threads.data ?? [], ci.data) : null), [issue, features.data, threads.data, ci.data]);
  const ids = (threads.data ?? []).filter((t) => issue && t.issue_key?.toLowerCase() === issue.key.toLowerCase()).map((t) => t.id);
  const details = useQueries({
    queries: ids.map((id) => ({ queryKey: keys.thread_(repo, id), queryFn: () => call("threads.get", { repo, id }), staleTime: 30_000 })),
    combine: (results) => results.map((r) => r.data).filter((d): d is ThreadDetail => !!d),
  });
  return { work, details, links: [...(work?.features.map((f) => `feature:${f.id}`) ?? []), ...ids.map((id) => `thread:${id}`)] };
}

export function IssueWork({ repo, work, details, links }: { repo: string; work: Work; details: ThreadDetail[]; links: string[] }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const stateText = useThreadStateText();
  const docs = docsTouched(details);
  return (
    <section className={styles.section} aria-label={t("inThreadline")}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("inThreadline")}</h2>
        {work.sessions + work.commits > 0 && <span className={styles.groupCount}>{work.sessions ? t("sessionsCommits", { sessions: work.sessions, commits: work.commits }) : t("commitsOnly", { commits: work.commits })}</span>}
      </div>
      {!hasWork(work) && <p className={styles.workEmpty}>{t("noWork")}</p>}
      {work.features.map((f) => {
        const s = statusOf(f);
        return (
          <div key={f.id} className={styles.line} data-feature={f.id}>
            <span className={styles.cellButton}>
              <StatusIcon state={s.state} progress={s.progress} />
            </span>
            <span className={styles.key}>{f.id}</span>
            <button type="button" className={styles.title} title={f.title} onClick={() => go({ name: "feature", id: f.id })}>
              {f.title}
            </button>
            <span className={styles.lineMeta}>{f.status_line}</span>
          </div>
        );
      })}
      {work.threads.map((th) => (
        <div key={th.id} className={styles.line} data-thread={th.id}>
          <span className={styles.cellButton}>
            <ThreadMark state={th.state} />
          </span>
          <button type="button" className={styles.title} title={th.title} onClick={() => go({ name: "thread", id: th.id })}>
            {th.title}
          </button>
          <span className={styles.lineMeta}>{stateText(th.state)}</span>
        </div>
      ))}
      {work.prs.length > 0 && <h3 className={styles.subHead}>{t("pullRequests")}</h3>}
      {work.prs.map((p) => (
        <div key={p.number} className={styles.line} data-pr={p.number}>
          <span className={styles.key}>#{p.number}</span>
          <button type="button" className={styles.title} title={p.url} onClick={() => void openUrl(p.url)}>
            {p.title}
          </button>
          {p.watch && (p.state === "open" || p.state === "draft") && <CiMark pr={p.watch} names={false} />}
          <span className={styles.lineMeta}>{t(`pr_${p.state}`)}</span>
        </div>
      ))}
      {links.map((link) => (
        <DecisionsHere key={link} repo={repo} link={link} />
      ))}
      {docs.length > 0 && <h3 className={styles.subHead}>{t("docsTouched")}</h3>}
      {docs.slice(0, 8).map((d) => (
        <div key={d} className={styles.line}>
          <button type="button" className={styles.docPath} onClick={() => go({ name: "docs", path: d })}>
            {d}
          </button>
        </div>
      ))}
    </section>
  );
}

type StartPrefs = { move: boolean; assign: boolean };
const startKey = (repo: string) => `threadline.issues.start.${repo}`;

function startPrefs(repo: string): StartPrefs {
  try {
    return { move: false, assign: false, ...(JSON.parse(localStorage.getItem(startKey(repo)) ?? "{}") as Partial<StartPrefs>) };
  } catch {
    return { move: false, assign: false };
  }
}

/** Starting work from an issue: a feature is made here, and Linear changes only by the boxes the person ticks. */
export function StartWork({ repo, view, issue, description, onClose }: { repo: string; view: LinearView; issue: LinearIssue; description: string; onClose: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const edit = useIssueEdit(repo);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [prefs, setPrefs] = useState(() => startPrefs(repo));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const team = view.teams.find((x) => x.id === issue.team);
  const now = team?.states.find((s) => s.id === issue.state);
  const started = team?.states.find((s) => s.kind === "started");
  const canMove = !!started && !!now && (now.kind === "triage" || now.kind === "backlog" || now.kind === "unstarted");
  const me = view.workspace?.me ?? null;
  const canAssign = !!me && issue.assignee !== me;
  const set = (next: StartPrefs) => {
    setPrefs(next);
    localStorage.setItem(startKey(repo), JSON.stringify(next));
  };
  const start = () => {
    setBusy(true);
    setError(null);
    const labels = issue.labels.map((l) => labelOf(view, l)?.name).filter((l): l is string => !!l);
    call("feature.from_issue", { repo, issue: { source: "linear", key: issue.key, title: issue.title, body: description, url: issue.url, labels } }).then(
      (feature) => {
        void client.invalidateQueries({ queryKey: keys.features(repo) });
        const move = prefs.move && canMove && started ? { state: started.id } : {};
        const assign = prefs.assign && canAssign && me ? { assignee: me } : {};
        if (Object.keys(move).length + Object.keys(assign).length) void edit(issue, { ...move, ...assign });
        go({ name: "feature", id: feature.id });
      },
      (e: Error) => {
        setError(t("startFailed", { message: e.message }));
        setBusy(false);
      },
    );
  };
  return (
    <dialog ref={ref} className={styles.sheet} aria-labelledby={id} onClose={onClose}>
      <h2 id={id} className={styles.sheetTitle}>
        {t("startTitle", { key: issue.key })}
      </h2>
      <p className={styles.sheetBody}>{t("startBody")}</p>
      <label className={styles.check}>
        <input type="checkbox" checked={prefs.move && canMove} disabled={!canMove} onChange={(e) => set({ ...prefs, move: e.target.checked })} />
        {t("startMove", { state: started?.name ?? "In Progress" })}
      </label>
      <label className={styles.check}>
        <input type="checkbox" checked={prefs.assign && canAssign} disabled={!canAssign} onChange={(e) => set({ ...prefs, assign: e.target.checked })} />
        {t("startAssign")}
      </label>
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      <div className={styles.createFoot}>
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={busy} onClick={start}>
          {busy ? t("starting") : t("start")}
        </Button>
      </div>
    </dialog>
  );
}

/** The update Threadline offers to post: shown as it will read, editable, and sent only by the button. */
export function PostUpdate({ repo, issue, work, details, links, onClose }: { repo: string; issue: LinearIssue; work: Work; details: ThreadDetail[]; links: string[]; onClose: () => void }) {
  const t = useT(text);
  const { Rendered } = useParts();
  const client = useQueryClient();
  const decisions = useDecisions(repo);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const drafted = useMemo(
    () =>
      updateDraft(work, details, (decisions.data?.proposals ?? []).filter((p) => p.link && links.includes(p.link)), {
        heading: t("updateHeading"),
        prs: t("pullRequests"),
        changed: t("whatChanged"),
        decisions: t("decisions"),
        docs: t("docsTouched"),
        totals: t("updateTotals"),
        commits: t("updateCommits"),
        pr: { open: t("pr_open"), draft: t("pr_draft"), merged: t("pr_merged"), closed: t("pr_closed") },
        ci: { none: "", running: t("ci_running"), failed: t("ci_failed"), passed: t("ci_passed"), ready: t("ci_ready") },
      }),
    [work, details, decisions.data, links, t],
  );
  const [edited, setEdited] = useState<string | null>(null);
  const [mode, setMode] = useState<"preview" | "write">("preview");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const body = edited ?? drafted;
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const post = () => {
    setBusy(true);
    setError(null);
    call("linear.comment", { issue: issue.id, body }).then(
      (saved) => {
        client.setQueryData<LinearIssuePage>(keys.linearIssue(issue.id), (p) => (p ? { ...p, comments: [...p.comments, saved] } : p));
        ref.current?.close();
      },
      (e: Error) => {
        setError(t("changeFailed", { message: e.message }));
        setBusy(false);
      },
    );
  };
  return (
    <dialog ref={ref} className={`${styles.sheet} ${styles.sheetWide}`} aria-labelledby={id} onClose={onClose}>
      <div className={styles.sheetHead}>
        <h2 id={id} className={styles.sheetTitle}>
          {t("postTitle", { key: issue.key })}
        </h2>
        <span className={styles.grow} />
        <span className={styles.seg} role="tablist" aria-label={t("preview")}>
          {(["preview", "write"] as const).map((m) => (
            <button key={m} type="button" role="tab" aria-selected={mode === m} className={styles.segItem} onClick={() => setMode(m)}>
              {t(m)}
            </button>
          ))}
        </span>
      </div>
      {mode === "preview" ? (
        <div className={styles.updatePreview} data-update-preview>
          <Rendered repo={repo} source={body} />
        </div>
      ) : (
        <textarea className={styles.updateInput} value={body} rows={14} aria-label={t("postUpdate")} onChange={(e) => setEdited(e.target.value)} />
      )}
      <p className={styles.sheetNote}>{t("postNote")}</p>
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      <div className={styles.createFoot}>
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={busy || !body.trim()} onClick={post}>
          {busy ? t("posting") : t("post", { key: issue.key })}
        </Button>
      </div>
    </dialog>
  );
}
