import type { FeatureView } from "@threadline/api-client";
import { Button, StateCard } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { Segmented } from "../../shared/ui";
import { useCommitStatus, useSend } from "./api";
import { commentsMessage, useComments } from "./comments";
import { CommitPanel } from "./CommitPanel";
import { ProgressPanel } from "./ProgressPanel";
import { RunCostFooter } from "./RunCost";
import { ReviewPanel } from "./ReviewPanel";
import { useAllowCommands } from "../../shared/useAllowCommands";
import styles from "./Changes.module.css";

export type BuildView = "progress" | "review" | "commit";

const text: Dict<"empty" | "emptyTitle" | "notYet" | "notYetTitle" | "commentsOne" | "comments" | "discard" | "sendAgent" | "pending" | "noFiles" | "view" | "review" | "commit" | "progress"> = {
  en: {
    emptyTitle: "No changes yet",
    empty: "When the agent starts, it works in its own folder on a new branch.",
    notYetTitle: "Nothing is built yet",
    notYet: "The build starts once the spec is approved. Steps, changed files and the diff show up here.",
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
    emptyTitle: "아직 변경이 없어요",
    empty: "에이전트가 시작하면 새 브랜치의 기능 폴더에서 작업해요.",
    notYetTitle: "아직 빌드 전이에요",
    notYet: "스펙을 승인하면 빌드가 시작돼요. 진행 단계와 바뀐 파일, 변경 내용이 여기에 나와요.",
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

/**
 * `extra`: an action the screen adds next to the views, such as trying several ways. `fill`: the diff takes the whole stage,
 * and `next` is the feature's next step as one line beside the views.
 */
type Props = { repo: string; feature: FeatureView; wide: boolean; onWide: (wide: boolean) => void; view: BuildView; onView: (view: BuildView) => void; fill?: boolean; next?: ReactNode; extra?: ReactNode };

export function ChangesPanel({ repo, feature, wide, onWide, view, onView, fill, next, extra }: Props) {
  const t = useT(text);
  const run = feature.last_run;
  const comments = useComments((s) => s.byFeature[feature.id]) ?? [];
  const clearComments = useComments((s) => s.clear);
  const send = useSend(repo, feature.id);
  const [allowCommands] = useAllowCommands();
  const status = useCommitStatus(repo, feature);
  const uncommitted = status.data?.files.length ?? 0;
  const [focus, setFocus] = useState<string | undefined>();
  if (!run || !feature.build_started) {
    return (
      <div className={styles.emptyPanel}>
        <StateCard icon="branch" title={t(run ? "notYetTitle" : "emptyTitle")} actions={extra}>
          {t(run ? "notYet" : "empty")}
        </StateCard>
      </div>
    );
  }
  return (
    <div className={fill ? `${styles.panel} ${styles.fill}` : styles.panel}>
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
      <div className={styles.viewRow}>
        <Segmented
          label={t("view")}
          value={view}
          onChange={onView}
          options={[
            { value: "progress", label: t("progress") },
            { value: "review", label: t("review"), count: feature.files.length > 0 ? feature.files.length : undefined },
            { value: "commit", label: t("commit"), count: uncommitted > 0 ? uncommitted : undefined },
          ]}
        />
        <span className={styles.viewTools}>
          {next}
          {extra}
        </span>
      </div>
      {view === "progress" ? (
        <ProgressPanel repo={repo} feature={feature} onReview={(path) => (setFocus(path), onView("review"))} />
      ) : view === "commit" ? (
        <CommitPanel repo={repo} feature={feature} />
      ) : feature.files.length === 0 ? (
        <p className={styles.note}>{run.running ? t("pending") : t("noFiles")}</p>
      ) : (
        <div className={styles.diff}>
          <ReviewPanel repo={repo} feature={feature} wide={wide} onWide={onWide} focus={focus} />
        </div>
      )}
      {view !== "review" && <RunCostFooter repo={repo} feature={feature} />}
    </div>
  );
}
