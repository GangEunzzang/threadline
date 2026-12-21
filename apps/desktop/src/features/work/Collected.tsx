import type { CiView, RepoInfo, WorkThread } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useState } from "react";
import { CiMark, mostPressing, watchedOf } from "../../entities/ci";
import { liveOf, threadCounts, threadTag, ThreadMark, useThreadStateText } from "../../entities/outside";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { relativeTime } from "../../shared/time";
import styles from "./Work.module.css";

const text: Dict<"collected" | "collectedTitle" | "open" | "sessions" | "sessionsOne" | "commits" | "commitsOne" | "prs" | "prsOne" | "agentWorking" | "pr" | "noBranch" | "more" | "showAll" | "showFewer"> = {
  en: {
    collected: "Collected",
    collectedTitle: "Agent sessions, commits and pull requests from outside Threadline, grouped by issue, branch or pull request",
    open: "Open collected work {name} in {repo}",
    sessions: "{n} sessions",
    sessionsOne: "{n} session",
    commits: "{n} commits",
    commitsOne: "{n} commit",
    prs: "{n} PRs",
    prsOne: "{n} PR",
    agentWorking: "{agent} working",
    pr: "Pull request #{n}",
    noBranch: "No branch",
    more: "+{n}",
    showAll: "Show all {n}",
    showFewer: "Show fewer",
  },
  ko: {
    collected: "수집됨",
    collectedTitle: "Threadline 밖의 에이전트 세션, 커밋, PR을 이슈·브랜치·PR별로 묶은 작업",
    open: "{repo}의 수집된 작업 {name} 열기",
    sessions: "세션 {n}",
    sessionsOne: "세션 {n}",
    commits: "커밋 {n}",
    commitsOne: "커밋 {n}",
    prs: "PR {n}",
    prsOne: "PR {n}",
    agentWorking: "{agent} 작업 중",
    pr: "PR #{n}",
    noBranch: "브랜치 없음",
    more: "+{n}",
    showAll: "{n}개 모두 보기",
    showFewer: "줄여 보기",
  },
};

/** Opens a collected thread in its own repository, switching to it first. */
export function useOpenThread() {
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const go = useRoute((s) => s.go);
  return (repo: RepoInfo, id: string) => {
    if (repo.path !== current?.path) setRepo(repo);
    go({ name: "thread", id });
  };
}

/** What a thread holds, as one muted line: "4 PRs · 12 commits · 6 sessions". */
export function useThreadSummary() {
  const t = useT(text);
  return (thread: WorkThread) => {
    const c = threadCounts(thread);
    return [c.prs > 0 && t.plural(c.prs, "prsOne", "prs"), c.commits > 0 && t.plural(c.commits, "commitsOne", "commits"), c.sessions > 0 && t.plural(c.sessions, "sessionsOne", "sessions")].filter(Boolean).join(" · ");
  };
}

function Row({ repo, thread, ci }: { repo: RepoInfo; thread: WorkThread; ci?: CiView }) {
  const t = useT(text);
  const open = useOpenThread();
  const stateText = useThreadStateText();
  const summary = useThreadSummary();
  const live = liveOf(thread);
  const tag = threadTag(thread);
  const pr = thread.prs[thread.prs.length - 1];
  const branch = thread.branches[thread.branches.length - 1];
  const who = live?.state === "working" ? t("agentWorking", { agent: agentName(live.agent) }) : stateText(thread.state);
  const dot = thread.state === "waiting" ? "you" : thread.state === "working" ? "running" : thread.state === "merged" ? "done" : "idle";
  const name = tag ? `${tag} ${thread.title}` : thread.title;
  const checks = live ? null : mostPressing(watchedOf(ci, thread).filter((p) => p.state !== "none"));
  return (
    <button className={styles.row} data-nav onClick={() => open(repo, thread.id)} aria-label={t("open", { name, repo: repo.name })}>
      <ThreadMark state={thread.state} />
      <span className={styles.tag}>{tag}</span>
      <span className={styles.name} title={thread.title}>
        {thread.title}
      </span>
      {checks ? (
        <span className={styles.noteMark}>
          <CiMark pr={checks} />
        </span>
      ) : (
        <span className={styles.note} title={live?.detail ?? live?.title ?? summary(thread)}>
          {live?.detail ?? (live ? live.title : summary(thread))}
        </span>
      )}
      <span className={styles.whoCell}>
        <span className={styles.who}>
          <span className={`${styles.dot} ${styles[`dot_${dot}`] ?? ""}`} aria-hidden />
          {who}
        </span>
      </span>
      <span className={styles.ref} title={pr ? pr.url || `#${pr.number}` : (branch ?? "")}>
        <Icon name={pr ? "release" : "branch"} size={11} />
        <span className={styles.refText}>{pr ? `#${pr.number}` : (branch ?? t("noBranch"))}</span>
        {thread.prs.length > 1 && <span className={styles.refMore}>{t("more", { n: thread.prs.length - 1 })}</span>}
      </span>
      <span className={styles.when}>{relativeTime(thread.updated_ms)}</span>
    </button>
  );
}

const FEW = 12;

/** A repository's collected threads, under its features and marked as collected. */
export function CollectedCard({ repo, threads, ci }: { repo: RepoInfo; threads: WorkThread[]; ci?: CiView }) {
  const t = useT(text);
  const [all, setAll] = useState(false);
  if (threads.length === 0) return null;
  const shown = all ? threads : threads.slice(0, FEW);
  return (
    <div className={styles.collected} role="group" aria-label={t("collected")}>
      <div className={styles.collectedHead} title={t("collectedTitle")}>
        <Icon name="stack" size={12} />
        <span>{t("collected")}</span>
        <span className={styles.groupCount}>{threads.length}</span>
      </div>
      <div className={styles.card}>
        {shown.map((thread) => (
          <Row key={thread.id} repo={repo} thread={thread} ci={ci} />
        ))}
        {threads.length > FEW && (
          <button className={styles.showAll} onClick={() => setAll((v) => !v)} aria-expanded={all}>
            {all ? t("showFewer") : t("showAll", { n: threads.length })}
          </button>
        )}
      </div>
    </div>
  );
}
