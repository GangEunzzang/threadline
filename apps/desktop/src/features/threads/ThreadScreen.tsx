import { useMutation, useQueryClient } from "@tanstack/react-query";
import { DecisionsHere } from "../../entities/decision";
import { ImpactCard } from "../../entities/api-links";
import { call, type CiView, type PrInfo, type PrWatch, type RepoInfo, type SessionPrompt, type ThreadDetail, type ThreadSession, type TimelineItem, type TimelineKind } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { useState } from "react";
import { asksAutoMerge, AutoMergeAsk, CiMark, CiProblemCard, PrChecks, useCi, watchedOf } from "../../entities/ci";
import { IssueBadge } from "../../entities/linear";
import { threadCounts, ThreadMark, useThread, useThreadStateText } from "../../entities/outside";
import { TermAgentDot } from "../../entities/term-agent";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./Thread.module.css";

const text: Dict<
  | "allWork" | "collected" | "collectedTitle" | "adopt" | "adoptTitle" | "openFeature" | "openIssue" | "branches"
  | "prs" | "checks" | "sessions" | "areas" | "timeline" | "commits" | "pr_open" | "pr_draft" | "pr_merged" | "pr_closed" | "noLink"
  | "prompts" | "promptsOne" | "files" | "filesOne" | "madeCommits" | "madeCommitsOne" | "live_working" | "live_waiting" | "ended" | "fromDisk" | "fromDiskTitle"
  | "showPrompts" | "hidePrompts" | "showAll" | "showLess" | "filesIn" | "filesInOne" | "missingTitle" | "missingBody" | "back" | "loading"
  | "k_session" | "k_prompt" | "k_commit" | "k_pr_opened" | "k_pr_merged" | "k_pr_closed" | "sessionsMeta" | "sessionsMetaOne" | "commitsMeta" | "commitsMetaOne" | "prsMeta" | "prsMetaOne" | "updated" | "topLevel"
> = {
  en: {
    allWork: "All work",
    collected: "Collected",
    collectedTitle: "Gathered from agent sessions, commits and pull requests outside Threadline. It stays on this Mac.",
    adopt: "Make it a feature",
    adoptTitle: "Starts a Threadline feature from this work, with spec, design and build. This history stays here.",
    openFeature: "Open {id}",
    openIssue: "Open the issue",
    sessionsMeta: "{n} sessions",
    sessionsMetaOne: "{n} session",
    commitsMeta: "{n} commits",
    commitsMetaOne: "{n} commit",
    prsMeta: "{n} pull requests",
    prsMetaOne: "{n} pull request",
    updated: "last activity {when}",
    topLevel: "Top folder",
    branches: "Branches",
    prs: "Pull requests",
    checks: "Remote checks",
    sessions: "Agent sessions",
    areas: "Where it changed",
    timeline: "Timeline",
    commits: "Commits",
    pr_open: "Open",
    pr_draft: "Draft",
    pr_merged: "Merged",
    pr_closed: "Closed",
    noLink: "Known from its merge commit",
    prompts: "{n} prompts",
    promptsOne: "{n} prompt",
    files: "{n} files",
    filesOne: "{n} file",
    madeCommits: "{n} commits",
    madeCommitsOne: "{n} commit",
    live_working: "Working",
    live_waiting: "Waiting for you",
    ended: "Ended",
    fromDisk: "From saved session",
    fromDiskTitle: "Read from the agent's own session file; nothing was reported live.",
    showPrompts: "Show what was asked",
    hidePrompts: "Hide what was asked",
    showAll: "Show all {n}",
    showLess: "Show fewer",
    filesIn: "{n} files",
    filesInOne: "{n} file",
    missingTitle: "This collected work isn't here any more",
    missingBody: "It may be older than the days Threadline reads back, or what was collected was deleted.",
    back: "Back to All work",
    loading: "Reading what was collected…",
    k_session: "Session",
    k_prompt: "Asked",
    k_commit: "Commit",
    k_pr_opened: "Pull request opened",
    k_pr_merged: "Pull request merged",
    k_pr_closed: "Pull request closed",
  },
  ko: {
    allWork: "전체 작업",
    collected: "수집됨",
    collectedTitle: "Threadline 밖의 에이전트 세션, 커밋, PR에서 모았어요. 이 Mac에만 저장돼요.",
    adopt: "기능으로 만들기",
    adoptTitle: "이 작업으로 Threadline 기능을 시작해요. 스펙, 디자인, 빌드를 쓸 수 있고 이 기록은 그대로 남아요.",
    openFeature: "{id} 열기",
    openIssue: "이슈 열기",
    sessionsMeta: "세션 {n}",
    sessionsMetaOne: "세션 {n}",
    commitsMeta: "커밋 {n}",
    commitsMetaOne: "커밋 {n}",
    prsMeta: "PR {n}",
    prsMetaOne: "PR {n}",
    updated: "마지막 활동 {when}",
    topLevel: "최상위 폴더",
    branches: "브랜치",
    prs: "PR",
    checks: "원격 점검",
    sessions: "에이전트 세션",
    areas: "바뀐 곳",
    timeline: "타임라인",
    commits: "커밋",
    pr_open: "열림",
    pr_draft: "초안",
    pr_merged: "병합됨",
    pr_closed: "닫힘",
    noLink: "병합 커밋에서 읽음",
    prompts: "요청 {n}",
    promptsOne: "요청 {n}",
    files: "파일 {n}",
    filesOne: "파일 {n}",
    madeCommits: "커밋 {n}",
    madeCommitsOne: "커밋 {n}",
    live_working: "작업 중",
    live_waiting: "나를 기다림",
    ended: "종료",
    fromDisk: "저장된 세션에서 읽음",
    fromDiskTitle: "에이전트의 세션 파일에서 읽었어요. 실시간으로 보고된 건 아니에요.",
    showPrompts: "요청 내용 보기",
    hidePrompts: "요청 내용 숨기기",
    showAll: "{n}개 모두 보기",
    showLess: "줄여 보기",
    filesIn: "파일 {n}",
    filesInOne: "파일 {n}",
    missingTitle: "이 수집된 작업은 더 이상 없어요",
    missingBody: "읽어 오는 기간보다 오래됐거나 수집한 내용을 지웠을 수 있어요.",
    back: "전체 작업으로",
    loading: "수집한 내용을 읽는 중…",
    k_session: "세션",
    k_prompt: "요청",
    k_commit: "커밋",
    k_pr_opened: "PR 열림",
    k_pr_merged: "PR 병합",
    k_pr_closed: "PR 닫힘",
  },
};

const FEW = 8;

function clock(ms: number): string {
  const d = new Date(ms);
  return `${d.toLocaleDateString(undefined, { month: "short", day: "numeric" })} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** A list that shows its first few rows until asked for the rest. */
function useFew<T>(items: T[], few = FEW) {
  const [all, setAll] = useState(false);
  return { shown: all ? items : items.slice(0, few), more: items.length > few, all, toggle: () => setAll((v) => !v) };
}

function More({ total, all, onToggle }: { total: number; all: boolean; onToggle: () => void }) {
  const t = useT(text);
  return (
    <button className={styles.more} onClick={onToggle} aria-expanded={all}>
      {all ? t("showLess") : t("showAll", { n: total })}
    </button>
  );
}

function PrRow({ pr, watch }: { pr: PrInfo; watch?: PrWatch }) {
  const t = useT(text);
  const tone = pr.state === "merged" ? "ok" : pr.state === "closed" ? "neutral" : "accent";
  const body = (
    <>
      <Icon name="release" size={14} />
      <span className={styles.mono}>#{pr.number}</span>
      <span className={styles.rowTitle} title={pr.title}>
        {pr.title}
      </span>
      {pr.branch && (
        <span className={styles.branch} title={pr.branch}>
          {pr.branch}
        </span>
      )}
      {watch && watch.state !== "none" && (
        <span className={styles.checksCell}>
          <CiMark pr={watch} names={false} />
        </span>
      )}
      <Badge tone={tone}>{t(`pr_${pr.state}`)}</Badge>
      <span className={styles.when}>{relativeTime(pr.at_ms)}</span>
    </>
  );
  return pr.url ? (
    <a className={styles.row} href={pr.url} target="_blank" rel="noreferrer">
      {body}
    </a>
  ) : (
    <div className={styles.row} title={t("noLink")}>
      {body}
    </div>
  );
}

function SessionRow({ session, prompts }: { session: ThreadSession; prompts: SessionPrompt[] }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const [full, setFull] = useState<number | null>(null);
  const state = session.live ? t(session.state === "waiting" ? "live_waiting" : "live_working") : t("ended");
  const facts = [
    t.plural(session.prompts, "promptsOne", "prompts"),
    session.files > 0 && t.plural(session.files, "filesOne", "files"),
    session.commits.length > 0 && t.plural(session.commits.length, "madeCommitsOne", "madeCommits"),
  ].filter(Boolean);
  return (
    <div className={styles.session}>
      <button className={styles.row} onClick={() => setOpen((v) => !v)} aria-expanded={open} aria-label={`${open ? t("hidePrompts") : t("showPrompts")}: ${session.title}`}>
        <span className={open ? styles.chevOpen : styles.chev}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.agent}>{agentName(session.agent)}</span>
        <span className={styles.rowTitle} title={session.title}>
          {session.title}
        </span>
        <span className={styles.facts}>{facts.join(" · ")}</span>
        {session.live ? (
          <span className={styles.live}>
            <TermAgentDot state={session.state} />
            {state}
          </span>
        ) : (
          session.backfilled && (
            <span className={styles.faint} title={t("fromDiskTitle")}>
              {t("fromDisk")}
            </span>
          )
        )}
        <span className={styles.when}>{relativeTime(session.ended_ms)}</span>
      </button>
      {open && (
        <ol className={styles.prompts}>
          {session.detail && session.live && <li className={styles.detail}>{session.detail}</li>}
          {prompts.map((p, i) => (
            <li key={i} className={styles.prompt}>
              <button className={styles.promptLine} onClick={() => setFull(full === i ? null : i)} aria-expanded={full === i} disabled={p.text.trim() === p.title}>
                <span className={styles.promptAt}>{p.at_ms ? clock(p.at_ms) : String(i + 1).padStart(2, "0")}</span>
                <span className={styles.promptTitle}>{p.title}</span>
              </button>
              {full === i && <pre className={styles.promptText}>{p.text}</pre>}
            </li>
          ))}
          <li className={styles.where}>
            <Icon name="folder" size={12} />
            <span className={styles.path} title={session.worktree}>
              {session.worktree}
            </span>
            {session.branch && (
              <>
                <Icon name="branch" size={12} />
                <span className={styles.path}>{session.branch}</span>
              </>
            )}
          </li>
        </ol>
      )}
    </div>
  );
}

const KIND_ICON: Record<TimelineKind, "agents" | "comment" | "check" | "release" | "x"> = { session: "agents", prompt: "comment", commit: "check", pr_opened: "release", pr_merged: "release", pr_closed: "x" };

function TimelineRow({ item }: { item: TimelineItem }) {
  const t = useT(text);
  const byAgent = item.kind === "session" || item.kind === "prompt";
  return (
    <li className={styles.event}>
      <span className={styles.eventAt}>{clock(item.at_ms)}</span>
      <span className={`${styles.eventIcon} ${item.kind === "pr_merged" ? styles.eventOk : ""}`} title={t(`k_${item.kind}`)}>
        <Icon name={KIND_ICON[item.kind]} size={12} />
      </span>
      <span className={styles.eventKind}>{t(`k_${item.kind}`)}</span>
      <span className={styles.rowTitle} title={item.title}>
        {item.title}
      </span>
      <span className={byAgent ? styles.faint : styles.eventMark}>{byAgent ? agentName(item.mark) : item.mark}</span>
    </li>
  );
}

function Body({ detail, repo, ci }: { detail: ThreadDetail; repo: RepoInfo; ci?: CiView }) {
  const t = useT(text);
  const stateText = useThreadStateText();
  const thread = detail.thread;
  const counts = threadCounts(thread);
  const top = Math.max(1, ...thread.areas.map((a) => a.files));
  const commits = useFew(detail.commits);
  const events = useFew([...detail.timeline].reverse(), 12);
  const sessions = useFew(thread.sessions, 6);
  const promptsOf = (id: string) => detail.prompts.find((p) => p.session === id)?.prompts ?? [];
  const watched = watchedOf(ci, thread);
  const open = thread.prs.some((p) => p.state === "open" || p.state === "draft");
  return (
    <div className={`${screenStyles.body} ${styles.page}`}>
      <section className={styles.head} aria-label={thread.title}>
        <div className={styles.titleRow}>
          <ThreadMark state={thread.state} size={16} />
          {thread.issue_key &&
            (thread.issue_url ? (
              <a className={styles.key} href={thread.issue_url} target="_blank" rel="noreferrer" title={t("openIssue")}>
                {thread.issue_key}
              </a>
            ) : (
              <span className={styles.key}>{thread.issue_key}</span>
            ))}
          <h1 className={styles.title}>{thread.title}</h1>
        </div>
        <p className={styles.sub}>
          <span title={t("collectedTitle")}>
            <Badge>{t("collected")}</Badge>
          </span>
          <span>{stateText(thread.state)}</span>
          <span className={styles.subSep}>·</span>
          <span>
            {[counts.sessions > 0 && t.plural(counts.sessions, "sessionsMetaOne", "sessionsMeta"), counts.commits > 0 && t.plural(counts.commits, "commitsMetaOne", "commitsMeta"), counts.prs > 0 && t.plural(counts.prs, "prsMetaOne", "prsMeta")]
              .filter(Boolean)
              .join(" · ")}
          </span>
          <span className={styles.subSep}>·</span>
          <span>{t("updated", { when: relativeTime(thread.updated_ms) })}</span>
        </p>
        {thread.branches.length > 0 && (
          <p className={styles.branches} aria-label={t("branches")}>
            <Icon name="branch" size={12} />
            {thread.branches.map((b) => (
              <span key={b} className={styles.branchChip} title={b}>
                {b}
              </span>
            ))}
          </p>
        )}
        <DecisionsHere repo={repo.path} link={`thread:${thread.id}`} />
        <ImpactCard repo={repo.path} of={{ thread: thread.id }} stamp={thread.updated_ms} />
      </section>

      {thread.prs.length > 0 && (
        <section className={styles.section} aria-label={t("prs")}>
          <h2 className={styles.sectionTitle}>
            {t("prs")} <span className={styles.count}>{thread.prs.length}</span>
          </h2>
          <div className={styles.card}>
            {thread.prs.map((pr) => (
              <PrRow key={pr.number} pr={pr} watch={watched.find((w) => w.number === pr.number)} />
            ))}
          </div>
        </section>
      )}

      {open && ci?.problem && <CiProblemCard repo={repo} problem={ci.problem} />}
      {watched.length > 0 && (
        <section className={styles.section} aria-label={t("checks")}>
          <h2 className={styles.sectionTitle}>{t("checks")}</h2>
          {ci && asksAutoMerge(ci) && watched.some((p) => p.state === "ready") && <AutoMergeAsk repo={repo} view={ci} />}
          {watched.map((pr) => (
            <PrChecks key={pr.number} repo={repo.path} pr={pr} />
          ))}
        </section>
      )}

      {thread.areas.length > 0 && (
        <section className={styles.section} aria-label={t("areas")}>
          <h2 className={styles.sectionTitle}>
            {t("areas")} <span className={styles.count}>{t.plural(thread.files, "filesInOne", "filesIn")}</span>
          </h2>
          <ul className={`${styles.card} ${styles.areas}`}>
            {thread.areas.map((a) => (
              <li key={a.dir} className={styles.area}>
                <span className={a.dir === "." ? styles.areaTop : styles.areaDir} title={a.dir}>
                  {a.dir === "." ? t("topLevel") : a.dir}
                </span>
                <progress className={styles.meter} value={a.files} max={top} aria-hidden />
                <span className={styles.areaCount}>{a.files}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {thread.sessions.length > 0 && (
        <section className={styles.section} aria-label={t("sessions")}>
          <h2 className={styles.sectionTitle}>
            {t("sessions")} <span className={styles.count}>{thread.sessions.length}</span>
          </h2>
          <div className={styles.card}>
            {sessions.shown.map((s) => (
              <SessionRow key={s.id} session={s} prompts={promptsOf(s.id)} />
            ))}
            {sessions.more && <More total={thread.sessions.length} all={sessions.all} onToggle={sessions.toggle} />}
          </div>
        </section>
      )}

      {detail.timeline.length > 0 && (
        <section className={styles.section} aria-label={t("timeline")}>
          <h2 className={styles.sectionTitle}>{t("timeline")}</h2>
          <div className={styles.card}>
            <ol className={styles.events}>
              {events.shown.map((item, i) => (
                <TimelineRow key={`${item.at_ms}-${item.mark}-${i}`} item={item} />
              ))}
            </ol>
            {events.more && <More total={detail.timeline.length} all={events.all} onToggle={events.toggle} />}
          </div>
        </section>
      )}

      {detail.commits.length > 0 && (
        <section className={styles.section} aria-label={t("commits")}>
          <h2 className={styles.sectionTitle}>
            {t("commits")} <span className={styles.count}>{detail.commits.length}</span>
          </h2>
          <div className={styles.card}>
            {commits.shown.map((c) => (
              <div key={c.sha} className={styles.row} title={c.files.join("\n")}>
                <span className={styles.mono}>{c.sha.slice(0, 8)}</span>
                <span className={styles.rowTitle}>{c.subject}</span>
                <span className={styles.faint}>{c.author}</span>
                <span className={styles.when}>{relativeTime(c.at_ms)}</span>
              </div>
            ))}
            {commits.more && <More total={detail.commits.length} all={commits.all} onToggle={commits.toggle} />}
          </div>
        </section>
      )}
      <p className={styles.note}>{t("collectedTitle")}</p>
    </div>
  );
}

/** One thread of work collected outside Threadline: its pull requests, sessions with what was asked, changed folders, timeline and commits. */
export function ThreadScreen({ repo, id }: { repo: RepoInfo; id: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const detail = useThread(repo.path, id);
  const ci = useCi(repo.path);
  const adopt = useMutation({
    mutationFn: () => call("threads.adopt", { repo: repo.path, id }),
    onSuccess: (feature) => {
      void client.invalidateQueries({ queryKey: keys.threads(repo.path) });
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: feature.id });
    },
  });
  const thread = detail.data?.thread;
  const name = thread ? (thread.issue_key ?? thread.title) : id;
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("allWork"), to: { name: "work" } }, { label: repo.name }, { label: name }]}
        right={
          thread && (
            <span className={styles.tools}>
              {thread.issue_key && <IssueBadge repo={repo.path} issueKey={thread.issue_key} />}
              {thread.issue_url && (
                <a className={styles.link} href={thread.issue_url} target="_blank" rel="noreferrer">
                  <Icon name="popOut" size={14} />
                  {t("openIssue")}
                </a>
              )}
              {thread.adopted ? (
                <Button kind="primary" onClick={() => thread.adopted && go({ name: "feature", id: thread.adopted })}>
                  {t("openFeature", { id: thread.adopted })}
                </Button>
              ) : (
                <Button kind="primary" icon={<Icon name="plus" size={14} />} title={t("adoptTitle")} disabled={adopt.isPending} onClick={() => adopt.mutate()}>
                  {t("adopt")}
                </Button>
              )}
            </span>
          )
        }
      />
      {adopt.error && (
        <div className={styles.notice}>
          <Notice onDismiss={() => adopt.reset()}>{adopt.error.message}</Notice>
        </div>
      )}
      {detail.data ? (
        <Body detail={detail.data} repo={repo} ci={ci.data} />
      ) : detail.error ? (
        <div className={`${screenStyles.body} ${styles.page}`}>
          <StateCard size="page" icon="stack" title={t("missingTitle")} actions={<Button onClick={() => go({ name: "work" })}>{t("back")}</Button>}>
            {t("missingBody")}
          </StateCard>
        </div>
      ) : (
        <div className={`${screenStyles.body} ${styles.page}`} aria-busy>
          <div className={styles.skeleton} />
          <div className={styles.skeletonWide} />
          <p className={styles.note}>{t("loading")}</p>
        </div>
      )}
    </>
  );
}
