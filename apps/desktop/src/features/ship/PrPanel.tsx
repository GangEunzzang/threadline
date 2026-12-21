import type { FeatureView, PrStatus } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { HOST_LABEL } from "../../shared/hosts";
import { useT, type Dict } from "../../shared/i18n";
import { usePrFeedback } from "./api";
import { MergeControls } from "./MergeControls";
import { ReviewRequest } from "./ReviewRequest";
import styles from "./Ship.module.css";

const text: Dict<
  | "pass" | "fail" | "pending" | "skipped" | "pr" | "OPEN" | "MERGED" | "CLOSED" | "checking" | "refresh" | "openGithub"
  | "logs" | "noCi" | "failingOne" | "failing" | "commentsOne" | "comments" | "and" | "feedback" | "sendAgent" | "draft"
> = {
  en: {
    pass: "Passed",
    fail: "Failed",
    pending: "Running",
    skipped: "Skipped",
    pr: "Pull request",
    OPEN: "open",
    MERGED: "merged",
    CLOSED: "closed",
    checking: "Checking…",
    refresh: "Refresh",
    openGithub: "Open on {host}",
    logs: "Logs",
    noCi: "No CI checks reported for this pull request.",
    failingOne: "{n} failing check",
    failing: "{n} failing checks",
    commentsOne: "{n} comment",
    comments: "{n} comments",
    and: " and ",
    feedback: "The agent gets {what} in one message, with the end of each failing job’s log. Ship again afterwards to push the fixes.",
    sendAgent: "Send to the agent",
    draft: "draft",
  },
  ko: {
    pass: "통과",
    fail: "실패",
    pending: "실행 중",
    skipped: "건너뜀",
    pr: "PR",
    OPEN: "열림",
    MERGED: "병합됨",
    CLOSED: "닫힘",
    checking: "확인 중…",
    refresh: "새로고침",
    openGithub: "{host}에서 열기",
    logs: "로그",
    noCi: "이 PR에 보고된 CI 점검이 없어요.",
    failingOne: "실패한 점검 {n}개",
    failing: "실패한 점검 {n}개",
    commentsOne: "의견 {n}개",
    comments: "의견 {n}개",
    and: "와 ",
    feedback: "{what}를 실패한 작업의 로그 끝부분과 함께 에이전트에게 한 번에 보내요. 고친 뒤 다시 출시하면 수정 사항이 올라가요.",
    sendAgent: "에이전트에게 보내기",
    draft: "초안",
  },
};

const STATES = ["OPEN", "MERGED", "CLOSED"] as const;

export function PrPanel({ repo, feature, status, loading, error, onRefresh }: { repo: string; feature: FeatureView; status?: PrStatus; loading: boolean; error: Error | null; onRefresh: () => void }) {
  const t = useT(text);
  const feedback = usePrFeedback(repo, feature.id);
  const url = feature.shipped?.url;
  if (!url) return null;
  const failing = status?.checks.filter((c) => c.state === "fail") ?? [];
  const hasFeedback = failing.length > 0 || (status?.comments.length ?? 0) > 0;
  const running = !!feature.last_run?.running;
  const state = status?.state.toUpperCase();
  const stateLabel = STATES.find((s) => s === state);
  const what = [
    failing.length > 0 ? t.plural(failing.length, "failingOne", "failing") : "",
    status && status.comments.length > 0 ? t.plural(status.comments.length, "commentsOne", "comments") : "",
  ]
    .filter(Boolean)
    .join(t("and"));
  return (
    <section className={styles.card} aria-label={t("pr")}>
      <div className={styles.cardHead}>
        <h3 className={styles.cardTitle}>
          {t("pr")}
          {status ? ` · ${stateLabel ? t(stateLabel) : status.state.toLowerCase()}` : ""}
          {status?.draft && stateLabel === "OPEN" ? ` · ${t("draft")}` : ""}
        </h3>
        <Button kind="ghost" onClick={onRefresh} disabled={loading}>
          {loading ? t("checking") : t("refresh")}
        </Button>
        <Button onClick={() => void openUrl(url)}>{t("openGithub", { host: HOST_LABEL[status?.host ?? "github"] })}</Button>
      </div>
      {error && <Notice>{error.message}</Notice>}
      {status && status.checks.length > 0 && (
        <ul className={styles.prChecks}>
          {status.checks.map((c) => (
            <li key={c.name} className={styles.prCheck}>
              <span className={c.state === "pass" ? styles.ok : c.state === "fail" ? styles.bad : styles.muted}>{t(c.state)}</span>
              <span className={styles.prCheckName}>{c.name}</span>
              {c.url && (
                <button className={styles.link} onClick={() => void openUrl(c.url!)}>
                  {t("logs")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {status && status.checks.length === 0 && <p className={styles.help}>{t("noCi")}</p>}
      {status && <MergeControls repo={repo} feature={feature} status={status} />}
      {status?.host === "github" && stateLabel === "OPEN" && !status.draft && status.head && (
        <ReviewRequest repo={repo} feature={feature.id} status={status} disabled={loading || running || !!feature.shipped?.stale || feature.screen_checks.some((check) => check.stale || !check.passed)} />
      )}
      {hasFeedback && status?.state.toUpperCase() === "OPEN" && (
        <div className={styles.prAction}>
          <span className={styles.help}>
            {t("feedback", { what })}
          </span>
          <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={feedback.isPending || running} onClick={() => feedback.mutate()}>
            {t("sendAgent")}
          </Button>
        </div>
      )}
      {feedback.error && <Notice onDismiss={() => feedback.reset()}>{feedback.error.message}</Notice>}
    </section>
  );
}
