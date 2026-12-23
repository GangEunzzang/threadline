import type { CiProblem, CiView, RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { ConnectBlock, useConnections } from "../../shared/connect/Connect";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { resetTime } from "../../shared/time";
import { BlockerCards } from "../blocker";
import styles from "./Ci.module.css";
import { useRefreshCi, useSetCi } from "./api";

const text: Dict<
  | "signInTitle" | "signInMeta" | "fixLabel" | "until" | "checkAgain" | "otherHost" | "noRemote" | "rateLimited" | "failed" | "retry"
  | "askTitle" | "askBody" | "askBodyPlain" | "turnOn" | "notNow" | "m_squash" | "m_merge" | "m_rebase"
> = {
  en: {
    signInTitle: "Sign in to GitHub to watch pull request checks",
    signInMeta: "Threadline reads your open pull requests and their CI through the GitHub CLI.",
    fixLabel: "Pull request checks of {repo}",
    until: "The checks of {repo}’s pull requests are watched once this is done.",
    checkAgain: "Check again",
    otherHost: "Checks are read from GitHub. {repo} pushes to {host}, so its pull requests aren’t watched.",
    noRemote: "{repo} has no origin remote, so there are no pull requests to watch.",
    rateLimited: "GitHub’s rate limit is used up. Checking again at {when}; what you see is from the last look.",
    failed: "Couldn’t read the checks of {repo}: {message}",
    retry: "Try again",
    askTitle: "Merge automatically when checks pass?",
    askBody: "Pull request {pr} in {repo} can be merged now. Turn this on and Threadline merges your next ones by itself once checks pass and reviews are satisfied, with {method}.",
    askBodyPlain: "Pull request {pr} in {repo} can be merged now. Turn this on and Threadline merges your next ones by itself once checks pass and reviews are satisfied.",
    turnOn: "Turn on",
    notNow: "Not now",
    m_squash: "squash and merge",
    m_merge: "a merge commit",
    m_rebase: "rebase and merge",
  },
  ko: {
    signInTitle: "PR 점검을 보려면 GitHub 로그인",
    signInMeta: "GitHub CLI로 내 열린 PR과 CI를 읽어요.",
    fixLabel: "{repo}의 PR 점검",
    until: "이걸 마치면 {repo}의 PR 점검을 지켜봐요.",
    checkAgain: "다시 확인",
    otherHost: "점검은 GitHub에서 읽어요. {repo}은(는) {host}에 푸시해서 PR을 지켜보지 않아요.",
    noRemote: "{repo}에는 origin 원격이 없어 지켜볼 PR이 없어요.",
    rateLimited: "GitHub 요청 한도를 다 썼어요. {when}에 다시 확인해요. 지금 보이는 건 마지막으로 읽은 상태예요.",
    failed: "{repo}의 점검을 읽지 못했어요: {message}",
    retry: "다시 시도",
    askTitle: "점검을 통과하면 자동으로 병합할까요?",
    askBody: "{repo}의 PR {pr}: 지금 병합할 수 있어요. 켜면 다음부터 점검을 통과하고 리뷰 조건이 맞을 때 Threadline이 {method} 방식으로 병합해요.",
    askBodyPlain: "{repo}의 PR {pr}: 지금 병합할 수 있어요. 켜면 다음부터 점검을 통과하고 리뷰 조건이 맞을 때 Threadline이 병합해요.",
    turnOn: "켜기",
    notNow: "나중에",
    m_squash: "스쿼시 병합",
    m_merge: "병합 커밋",
    m_rebase: "리베이스 병합",
  },
};

/** What stops a repository's checks from being read, as a card that fixes it: install the GitHub CLI, or sign in. The rest is one quiet line. */
export function CiProblemCard({ repo, problem, quiet = true, onDismiss }: { repo: RepoInfo; problem: CiProblem; quiet?: boolean; onDismiss?: () => void }) {
  const t = useT(text);
  const refresh = useRefreshCi(repo.path);
  const connections = useConnections();
  if (problem.kind === "no_cli" || problem.kind === "signed_out") {
    return (
      <div className={styles.fixGroup} role="group" aria-label={t("fixLabel", { repo: repo.name })}>
        {problem.kind === "no_cli" ? (
          <BlockerCards repo={repo.path} probes={[{ kind: "cli", name: "gh" }]} onRetry={() => refresh.mutate()} retryLabel={t("checkAgain")} />
        ) : (
          <div className={styles.fix}>
            <ConnectBlock connection={connections.data?.find((c) => c.service === "github")} mark="GH" title={t("signInTitle")} meta={t("signInMeta")} refresh={[keys.ci(repo.path)]} />
          </div>
        )}
        <p className={styles.quiet}>
          <span>{t("until", { repo: repo.name })}</span>
          {onDismiss && (
            <button className={styles.link} onClick={onDismiss}>
              {t("notNow")}
            </button>
          )}
        </p>
      </div>
    );
  }
  if (!quiet) return null;
  const words =
    problem.kind === "other_host" ? t("otherHost", { repo: repo.name, host: problem.host })
    : problem.kind === "no_remote" ? t("noRemote", { repo: repo.name })
    : problem.kind === "rate_limited" ? t("rateLimited", { when: resetTime(problem.until_ms) })
    : t("failed", { repo: repo.name, message: problem.message });
  return (
    <p className={styles.quiet} role="status">
      <Icon name="info" size={12} />
      <span>{words}</span>
      {problem.kind === "failed" && (
        <button className={styles.link} disabled={refresh.isPending} onClick={() => refresh.mutate()}>
          {t("retry")}
        </button>
      )}
    </p>
  );
}

/** Asked once per repository, the first time one of your pull requests is ready to merge. */
export function AutoMergeAsk({ repo, view }: { repo: RepoInfo; view: CiView }) {
  const t = useT(text);
  const save = useSetCi(repo.path);
  const answer = (auto_merge: boolean) => save.mutate({ ...view.settings, auto_merge, auto_merge_asked: true });
  const ready = view.prs.find((p) => p.state === "ready");
  const pr = ready ? `#${ready.number}` : "";
  return (
    <div className={styles.ask} role="group" aria-label={t("askTitle")}>
      <span className={styles.askIcon}>
        <Icon name="release" size={18} />
      </span>
      <span className={styles.askText}>
        <span className={styles.askTitle}>{t("askTitle")}</span>
        <span className={styles.askBody}>{view.method ? t("askBody", { repo: repo.name, pr, method: t(`m_${view.method}`) }) : t("askBodyPlain", { repo: repo.name, pr })}</span>
      </span>
      <Button disabled={save.isPending} onClick={() => answer(true)}>
        {t("turnOn")}
      </Button>
      <Button kind="ghost" disabled={save.isPending} onClick={() => answer(false)}>
        {t("notNow")}
      </Button>
    </div>
  );
}
