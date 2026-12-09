import type { FeatureView, PendingDocChange } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useMemo, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { isSendKey } from "../../shared/isSendKey";
import { useDraft } from "../../shared/useDraft";
import { useDocActions } from "./api";
import { DocMarkdown, type DocContext } from "./DocMarkdown";
import { countChanges, diffBlocks } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "proposed" | "newDoc" | "summary" | "accept" | "acceptEdited" | "edit" | "dismiss" | "cancel" | "editLabel" | "preview" | "stale" | "again" | "hide" | "show" | "empty" | "editHelp"
> = {
  en: {
    proposed: "Proposed after {id} · {title} shipped",
    newDoc: "New doc proposed after {id} · {title} shipped",
    summary: "{added} added · {removed} removed",
    accept: "Accept",
    acceptEdited: "Accept edited",
    edit: "Edit",
    dismiss: "Dismiss",
    cancel: "Cancel",
    editLabel: "Proposed text of {path}",
    preview: "Preview",
    stale: "This doc changed after the draft, so accepting would undo those edits. Draft again to start from the current text.",
    again: "Draft again",
    hide: "Show current doc",
    show: "Show changes",
    empty: "The doc can’t be empty.",
    editHelp: "Your edits are kept as you type. ⌘Enter accepts.",
  },
  ko: {
    proposed: "{id} · {title} 출시 뒤 제안된 변경",
    newDoc: "{id} · {title} 출시 뒤 제안된 새 문서",
    summary: "추가 {added} · 삭제 {removed}",
    accept: "반영",
    acceptEdited: "고친 대로 반영",
    edit: "고치기",
    dismiss: "닫기",
    cancel: "취소",
    editLabel: "{path} 제안 내용",
    preview: "미리보기",
    stale: "초안 뒤에 문서가 바뀌어서, 반영하면 그 수정이 사라져요. 지금 문서로 다시 만들어 주세요.",
    again: "다시 만들기",
    hide: "지금 문서 보기",
    show: "변경 보기",
    empty: "문서가 비어 있으면 안 돼요.",
    editHelp: "입력하는 대로 저장돼요. ⌘Enter로 반영해요.",
  },
};

type Props = {
  repo: string;
  change: PendingDocChange;
  current: string | null | undefined;
  ctx: DocContext;
  onAccepted: (feature: FeatureView) => void;
  onDismissed: (change: PendingDocChange) => void;
};

export function ChangeReview({ repo, change, current, ctx, onAccepted, onDismissed }: Props) {
  const t = useT(text);
  const { accept, dismiss, draft } = useDocActions(repo);
  const key = `docs.${repo}.${change.feature}.${change.change.path}.${change.at_ms}`;
  const [saved, setSaved, clearSaved] = useDraft(key);
  const [editText, setEditText] = useState<string | null>(saved !== "" ? saved : null);
  const editing = editText !== null;
  const edit = (value: string | null) => {
    setEditText(value);
    if (value === null) clearSaved();
    else setSaved(value);
  };
  const [showDiff, setShowDiff] = useState(true);
  const proposed = editText ?? change.change.after;
  const diff = useMemo(() => diffBlocks(change.change.before, proposed), [change.change.before, proposed]);
  const counts = countChanges(diff);
  const stale = current !== undefined && (current ?? "") !== change.change.before && current !== change.change.after;
  const target = { id: change.feature, path: change.change.path };
  const busy = accept.isPending || dismiss.isPending;
  const isNew = change.change.before === "";

  const doAccept = () => {
    if (editing && !proposed.trim()) return;
    accept.mutate(
      { ...target, text: editing ? proposed : undefined },
      {
        onSuccess: (f) => {
          clearSaved();
          onAccepted(f);
        },
      },
    );
  };
  const error = accept.error ?? dismiss.error ?? draft.error;

  return (
    <section className={styles.review} aria-label={t(isNew ? "newDoc" : "proposed", { id: change.feature, title: change.feature_title })}>
      <div className={styles.reviewHead}>
        <div className={styles.reviewText}>
          <span className={styles.reviewTitle}>{t(isNew ? "newDoc" : "proposed", { id: change.feature, title: change.feature_title })}</span>
          {change.change.reason && <span className={styles.reason}>{change.change.reason}</span>}
          <span className={styles.counts}>
            <span className={styles.plus}>+{counts.added}</span> <span className={styles.minus}>−{counts.removed}</span>
            <span className={styles.srOnly}>{t("summary", counts)}</span>
          </span>
        </div>
        <div className={styles.reviewActions}>
          {!editing && !isNew && (
            <Button kind="ghost" onClick={() => setShowDiff(!showDiff)} aria-pressed={!showDiff}>
              {showDiff ? t("hide") : t("show")}
            </Button>
          )}
          <Button kind="ghost" disabled={busy} onClick={() => onDismissed(change)}>
            {t("dismiss")}
          </Button>
          {editing ? (
            <Button
              kind="ghost"
              disabled={busy}
              onClick={() => edit(null)}
            >
              {t("cancel")}
            </Button>
          ) : (
            <Button
              disabled={busy}
              onClick={() => {
                edit(change.change.after);
                setShowDiff(true);
              }}
            >
              {t("edit")}
            </Button>
          )}
          <Button kind="primary" disabled={busy || stale || (editing && !proposed.trim())} onClick={doAccept}>
            {editing ? t("acceptEdited") : t("accept")}
          </Button>
        </div>
      </div>
      {stale && (
        <div className={styles.staleRow}>
          <Notice tone="info">{t("stale")}</Notice>
          <Button disabled={draft.isPending} onClick={() => draft.mutate(change.feature)}>
            {t("again")}
          </Button>
        </div>
      )}
      {error && (
        <Notice
          onDismiss={() => {
            accept.reset();
            dismiss.reset();
            draft.reset();
          }}
        >
          {error.message}
        </Notice>
      )}
      {editing && (
        <div className={styles.editor}>
          <textarea
            className={styles.editArea}
            value={editText ?? ""}
            spellCheck={false}
            aria-label={t("editLabel", { path: change.change.path })}
            onChange={(e) => edit(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") e.currentTarget.blur();
              else if ((e.metaKey || e.ctrlKey) && isSendKey(e)) {
                e.preventDefault();
                doAccept();
              }
            }}
          />
          <span className={styles.muted}>{proposed.trim() ? t("editHelp") : t("empty")}</span>
          <h3 className={styles.previewTitle}>{t("preview")}</h3>
        </div>
      )}
      {showDiff || editing ? <DocMarkdown diff={diff} ctx={ctx} /> : <DocMarkdown source={current ?? change.change.before} ctx={ctx} />}
    </section>
  );
}
