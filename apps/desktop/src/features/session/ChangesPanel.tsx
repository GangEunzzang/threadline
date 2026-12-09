import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { CriteriaList } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useSend } from "./api";
import { commentsMessage, useComments } from "./comments";
import { DiffView } from "./DiffView";
import { useAllowCommands } from "../../shared/useAllowCommands";
import styles from "./Changes.module.css";

const text: Dict<
  | "empty" | "commentsOne" | "comments" | "discard" | "sendAgent" | "branch" | "folder" | "basedOn" | "filesOne" | "files"
  | "collapseAll" | "expandAll" | "pending" | "noFiles"
> = {
  en: {
    empty: "No changes yet. When the agent starts, it works in its own folder on a new branch.",
    commentsOne: "{n} comment on the diff, not sent yet",
    comments: "{n} comments on the diff, not sent yet",
    discard: "Discard",
    sendAgent: "Send to the agent",
    branch: "Branch",
    folder: "Folder",
    basedOn: "Based on",
    filesOne: "{n} file changed",
    files: "{n} files changed",
    collapseAll: "Collapse all",
    expandAll: "Expand all",
    pending: "Changes show up here when the agent finishes this run.",
    noFiles: "This run didn’t change any files.",
  },
  ko: {
    empty: "아직 변경이 없어요. 에이전트가 시작하면 새 브랜치의 자기 기능 폴더에서 작업해요.",
    commentsOne: "아직 보내지 않은 의견 {n}개가 있어요",
    comments: "아직 보내지 않은 의견 {n}개가 있어요",
    discard: "버리기",
    sendAgent: "에이전트에게 보내기",
    branch: "브랜치",
    folder: "기능 폴더",
    basedOn: "기준 커밋",
    filesOne: "파일 {n}개 변경",
    files: "파일 {n}개 변경",
    collapseAll: "모두 접기",
    expandAll: "모두 펼치기",
    pending: "에이전트가 이번 작업을 끝내면 변경 내용이 여기에 나와요.",
    noFiles: "이번 작업에서 바뀐 파일이 없어요.",
  },
};

export function ChangesPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const run = feature.last_run;
  const comments = useComments((s) => s.byFeature[feature.id]) ?? [];
  const clearComments = useComments((s) => s.clear);
  const send = useSend(repo, feature.id);
  const [allowCommands] = useAllowCommands();
  const [open, setOpen] = useState<Set<string>>(() => new Set(feature.files.length === 1 ? [feature.files[0]!.path] : []));
  const toggle = (path: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  const allOpen = feature.files.length > 0 && feature.files.every((f) => open.has(f.path));
  const added = feature.files.reduce((n, f) => n + f.added, 0);
  const removed = feature.files.reduce((n, f) => n + f.removed, 0);
  if (!run) {
    return (
      <div className={styles.empty}>
        <Icon name="branch" size={20} color="var(--tl-muted)" />
        <p>{t("empty")}</p>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {comments.length > 0 && (
        <div className={styles.review} role="status">
          <span className={styles.reviewText}>
            {t.plural(comments.length, "commentsOne", "comments")}
          </span>
          <Button kind="ghost" onClick={() => clearComments(feature.id)}>
            {t("discard")}
          </Button>
          <Button
            kind="primary"
            disabled={send.isPending || !!run?.running}
            onClick={() => send.mutate({ text: commentsMessage(comments), allowCommands }, { onSuccess: () => clearComments(feature.id) })}
          >
            {t("sendAgent")}
          </Button>
        </div>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      <CriteriaList feature={feature} only="build" />
      <dl className={styles.meta}>
        <dt>{t("branch")}</dt>
        <dd data-selectable>{run.branch}</dd>
        <dt>{t("folder")}</dt>
        <dd data-selectable title={run.worktree}>
          {run.worktree}
        </dd>
        <dt>{t("basedOn")}</dt>
        <dd data-selectable>{run.base.slice(0, 7)}</dd>
      </dl>
      <div className={styles.head}>
        <span>
          {t.plural(feature.files.length, "filesOne", "files")}
        </span>
        <span className={styles.headRight}>
          <span>
            <span className={styles.add}>+{added}</span> <span className={styles.del}>−{removed}</span>
          </span>
          {feature.files.length > 1 && (
            <button className={styles.link} onClick={() => setOpen(allOpen ? new Set() : new Set(feature.files.map((f) => f.path)))}>
              {allOpen ? t("collapseAll") : t("expandAll")}
            </button>
          )}
        </span>
      </div>
      {feature.files.length === 0 && (
        <p className={styles.note}>{run.running ? t("pending") : t("noFiles")}</p>
      )}
      {feature.files.length > 0 && (
      <ul className={styles.list}>
        {feature.files.map((f) => (
          <li key={f.path} className={styles.item}>
            <button className={styles.file} title={f.path} aria-expanded={open.has(f.path)} onClick={() => toggle(f.path)}>
              <span className={styles.chev} aria-hidden>
                <Icon name="chev" size={12} />
              </span>
              <span className={styles.path}>{f.path}</span>
              <span>
                <span className={styles.add}>+{f.added}</span> <span className={styles.del}>−{f.removed}</span>
              </span>
            </button>
            {open.has(f.path) && <DiffView repo={repo} id={feature.id} path={f.path} version={feature.updated_ms} />}
          </li>
        ))}
      </ul>
      )}
    </div>
  );
}
