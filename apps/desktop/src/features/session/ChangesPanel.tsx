import type { FeatureView } from "@threadline/api-client";
import { Button, StateCard } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { CriteriaList } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useCommitStatus, useSend } from "./api";
import { commentsMessage, useComments } from "./comments";
import { CommitPanel } from "./CommitPanel";
import { ProgressPanel } from "./ProgressPanel";
import { RunCostFooter } from "./RunCost";
import { ReviewPanel } from "./ReviewPanel";
import { useAllowCommands } from "../../shared/useAllowCommands";
import styles from "./Changes.module.css";

const text: Dict<"empty" | "emptyTitle" | "commentsOne" | "comments" | "discard" | "sendAgent" | "pending" | "noFiles" | "view" | "review" | "commit" | "progress"> = {
  en: {
    emptyTitle: "No changes yet",
    empty: "When the agent starts, it works in its own folder on a new branch.",
    commentsOne: "{n} comment on the diff, not sent yet",
    comments: "{n} comments on the diff, not sent yet",
    discard: "Discard",
    sendAgent: "Send to the agent",
    pending: "Changes show up here when the agent finishes this run.",
    noFiles: "This run didn’t change any files.",
    view: "Progress, changes or commit",
    progress: "Progress",
    review: "Changes",
    commit: "Commit",
  },
  ko: {
    emptyTitle: "아직 변경 없음",
    empty: "에이전트가 시작하면 새 브랜치의 기능 폴더에서 작업해요.",
    commentsOne: "아직 보내지 않은 의견 {n}개가 있어요",
    comments: "아직 보내지 않은 의견 {n}개가 있어요",
    discard: "버리기",
    sendAgent: "에이전트에게 보내기",
    pending: "에이전트가 이번 작업을 끝내면 변경 내용이 여기에 나와요.",
    noFiles: "이번 작업에서 바뀐 파일이 없어요.",
    view: "진행, 변경 내용, 커밋",
    progress: "진행",
    review: "변경 내용",
    commit: "커밋",
  },
};

/** `extra`: an action the screen adds next to the views, such as trying several ways. */
type Props = { repo: string; feature: FeatureView; wide: boolean; onWide: (wide: boolean) => void; extra?: ReactNode };

export function ChangesPanel({ repo, feature, wide, onWide, extra }: Props) {
  const t = useT(text);
  const run = feature.last_run;
  const comments = useComments((s) => s.byFeature[feature.id]) ?? [];
  const clearComments = useComments((s) => s.clear);
  const send = useSend(repo, feature.id);
  const [allowCommands] = useAllowCommands();
  const [view, setView] = useState<"progress" | "review" | "commit">("progress");
  const status = useCommitStatus(repo, feature);
  const uncommitted = status.data?.files.length ?? 0;
  if (!run) {
    return (
      <div className={styles.emptyPanel}>
        <StateCard icon="branch" title={t("emptyTitle")} actions={extra}>
          {t("empty")}
        </StateCard>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {comments.length > 0 && (
        <div className={styles.review} role="status">
          <span className={styles.reviewText}>{t.plural(comments.length, "commentsOne", "comments")}</span>
          <Button kind="ghost" onClick={() => clearComments(feature.id)}>
            {t("discard")}
          </Button>
          <Button
            disabled={send.isPending || !!run.running}
            onClick={() => send.mutate({ text: commentsMessage(comments), allowCommands }, { onSuccess: () => clearComments(feature.id) })}
          >
            {t("sendAgent")}
          </Button>
        </div>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      <span className={styles.viewRow}>
        <span className={styles.segment} role="tablist" aria-label={t("view")}>
          <button role="tab" aria-selected={view === "progress"} className={view === "progress" ? styles.segOn : styles.seg} onClick={() => setView("progress")}>
            {t("progress")}
          </button>
          <button role="tab" aria-selected={view === "review"} className={view === "review" ? styles.segOn : styles.seg} onClick={() => setView("review")}>
            {t("review")}
            {feature.files.length > 0 && <span className={styles.count}>{feature.files.length}</span>}
          </button>
          <button role="tab" aria-selected={view === "commit"} className={view === "commit" ? styles.segOn : styles.seg} onClick={() => setView("commit")}>
            {t("commit")}
            {uncommitted > 0 && <span className={styles.count}>{uncommitted}</span>}
          </button>
        </span>
        {extra}
      </span>
      {!wide && view !== "progress" && (
        <div className={styles.criteria}>
          <CriteriaList key={view} feature={feature} expects="build" fold />
        </div>
      )}
      {view === "progress" ? (
        <ProgressPanel repo={repo} feature={feature} />
      ) : view === "commit" ? (
        <CommitPanel repo={repo} feature={feature} />
      ) : feature.files.length === 0 ? (
        <p className={styles.note}>{run.running ? t("pending") : t("noFiles")}</p>
      ) : (
        <ReviewPanel repo={repo} feature={feature} wide={wide} onWide={onWide} />
      )}
      <RunCostFooter repo={repo} feature={feature} />
    </div>
  );
}
