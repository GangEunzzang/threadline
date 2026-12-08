import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { Fragment, useMemo, useState } from "react";
import { keys } from "../../shared/queryKeys";
import { useT, type Dict } from "../../shared/i18n";
import { useComments } from "./comments";
import styles from "./Diff.module.css";
import { parseDiff } from "./parseDiff";

const text: Dict<
  | "commentLabel" | "commentPh" | "delete" | "cancel" | "addComment" | "loading" | "binary" | "noLines" | "changesIn"
  | "commentOn" | "added" | "removed" | "yourComment"
> = {
  en: {
    commentLabel: "Comment for the agent",
    commentPh: "What should the agent change here?",
    delete: "Delete",
    cancel: "Cancel",
    addComment: "Add comment",
    loading: "Loading the diff…",
    binary: "Binary file. There is no text diff to show.",
    noLines: "No line changes. The file may have only been renamed or had its mode changed.",
    changesIn: "Changes in {path}",
    commentOn: "Comment on line {line}",
    added: "added",
    removed: "removed",
    yourComment: "Your comment on line {line}: {text}",
  },
  ko: {
    commentLabel: "에이전트에게 남길 의견",
    commentPh: "여기서 에이전트가 무엇을 바꾸면 될까요?",
    delete: "삭제",
    cancel: "취소",
    addComment: "의견 추가",
    loading: "변경 내용을 불러오는 중…",
    binary: "바이너리 파일이라 텍스트로 보여 줄 변경이 없어요.",
    noLines: "바뀐 줄이 없어요. 파일 이름이나 권한만 바뀌었을 수 있어요.",
    changesIn: "{path}의 변경",
    commentOn: "{line}번 줄에 의견 남기기",
    added: "추가됨",
    removed: "삭제됨",
    yourComment: "{line}번 줄에 남긴 의견: {text}",
  },
};

type Props = { repo: string; id: FeatureId; path: string; version: number };

function CommentBox({
  initial,
  onSave,
  onCancel,
  onDelete,
}: {
  initial: string;
  onSave: (t: string) => void;
  onCancel: () => void;
  onDelete?: () => void;
}) {
  const t = useT(text);
  const [value, setValue] = useState(initial);
  return (
    <div className={styles.comment}>
      <textarea
        aria-label={t("commentLabel")}
        className={styles.commentInput}
        autoFocus
        rows={2}
        value={value}
        placeholder={t("commentPh")}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && value.trim())
            onSave(value);
          if (e.key === "Escape") onCancel();
        }}
      />
      <span className={styles.commentActions}>
        {onDelete && (
          <Button kind="ghost" onClick={onDelete}>
            {t("delete")}
          </Button>
        )}
        <Button kind="ghost" onClick={onCancel}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={!value.trim()}
          onClick={() => onSave(value)}
        >
          {t("addComment")}
        </Button>
      </span>
    </div>
  );
}

export function DiffView({ repo, id, path, version }: Props) {
  const t = useT(text);
  const diff = useQuery({
    queryKey: keys.diff(repo, id, path, version),
    queryFn: () => call("feature.diff", { repo, id, path }),
    staleTime: Infinity,
  });
  const parsed = useMemo(
    () => (diff.data == null ? null : parseDiff(diff.data)),
    [diff.data],
  );
  const all = useComments((s) => s.byFeature[id]);
  const add = useComments((s) => s.add);
  const remove = useComments((s) => s.remove);
  const [editing, setEditing] = useState<number | null>(null);

  if (diff.error) return <p className={styles.note}>{diff.error.message}</p>;
  if (!parsed) return <p className={styles.note}>{t("loading")}</p>;
  if (parsed.binary)
    return (
      <p className={styles.note}>{t("binary")}</p>
    );
  if (parsed.lines.length === 0)
    return (
      <p className={styles.note}>
        {t("noLines")}
      </p>
    );

  return (
    <div
      className={styles.diff}
      data-selectable
      role="table"
      aria-label={t("changesIn", { path })}
    >
      {parsed.lines.map((l, i) => {
        if (l.kind === "hunk")
          return (
            <div key={i} className={styles.hunk} role="row">
              {l.text}
            </div>
          );
        const line = l.newNo ?? l.oldNo ?? 0;
        const saved = (all ?? []).find(
          (c) => c.path === path && c.line === line && l.kind !== "del",
        );
        return (
          <Fragment key={i}>
            <div className={`${styles.line} ${styles[l.kind]}`} role="row">
              <button
                className={styles.no}
                onClick={() => setEditing(i)}
                title={t("commentOn", { line })}
                aria-label={t("commentOn", { line })}
              >
                {l.oldNo ?? ""}
              </button>
              <span className={styles.no} aria-hidden>
                {l.newNo ?? ""}
              </span>
              <span
                className={styles.mark}
                aria-label={
                  l.kind === "add"
                    ? t("added")
                    : l.kind === "del"
                      ? t("removed")
                      : undefined
                }
              >
                {l.kind === "add" ? "+" : l.kind === "del" ? "−" : ""}
              </span>
              <code className={styles.code}>{l.text || " "}</code>
              <button
                className={styles.addComment}
                onClick={() => setEditing(i)}
                aria-label={t("commentOn", { line })}
              >
                +
              </button>
            </div>
            {editing === i ? (
              <div role="row">
                <div role="cell">
                  <CommentBox
                    initial={saved?.text ?? ""}
                    onCancel={() => setEditing(null)}
                    onDelete={
                      saved
                        ? () => (remove(id, path, line), setEditing(null))
                        : undefined
                    }
                    onSave={(text) => {
                      add(id, { path, line, code: l.text, text });
                      setEditing(null);
                    }}
                  />
                </div>
              </div>
            ) : (
              saved && (
                <div role="row">
                  <div role="cell">
                    <button
                      className={styles.savedComment}
                      onClick={() => setEditing(i)}
                      aria-label={t("yourComment", { line, text: saved.text })}
                    >
                      {saved.text}
                    </button>
                  </div>
                </div>
              )
            )}
          </Fragment>
        );
      })}
    </div>
  );
}
