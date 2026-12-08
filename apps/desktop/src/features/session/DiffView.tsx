import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { Fragment, useMemo, useState } from "react";
import { keys } from "../../shared/queryKeys";
import { useComments } from "./comments";
import styles from "./Diff.module.css";
import { parseDiff } from "./parseDiff";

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
  const [text, setText] = useState(initial);
  return (
    <div className={styles.comment}>
      <textarea
        aria-label="Comment for the agent"
        className={styles.commentInput}
        autoFocus
        rows={2}
        value={text}
        placeholder="What should the agent change here?"
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && text.trim())
            onSave(text);
          if (e.key === "Escape") onCancel();
        }}
      />
      <span className={styles.commentActions}>
        {onDelete && (
          <Button kind="ghost" onClick={onDelete}>
            Delete
          </Button>
        )}
        <Button kind="ghost" onClick={onCancel}>
          Cancel
        </Button>
        <Button
          kind="primary"
          disabled={!text.trim()}
          onClick={() => onSave(text)}
        >
          Add comment
        </Button>
      </span>
    </div>
  );
}

export function DiffView({ repo, id, path, version }: Props) {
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
  if (!parsed) return <p className={styles.note}>Loading the diff…</p>;
  if (parsed.binary)
    return (
      <p className={styles.note}>Binary file. There is no text diff to show.</p>
    );
  if (parsed.lines.length === 0)
    return (
      <p className={styles.note}>
        No line changes. The file may have only been renamed or had its mode
        changed.
      </p>
    );

  return (
    <div
      className={styles.diff}
      data-selectable
      role="table"
      aria-label={`Changes in ${path}`}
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
                title={`Comment on line ${line}`}
                aria-label={`Comment on line ${line}`}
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
                    ? "added"
                    : l.kind === "del"
                      ? "removed"
                      : undefined
                }
              >
                {l.kind === "add" ? "+" : l.kind === "del" ? "−" : ""}
              </span>
              <code className={styles.code}>{l.text || " "}</code>
              <button
                className={styles.addComment}
                onClick={() => setEditing(i)}
                aria-label={`Comment on line ${line}`}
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
                      aria-label={`Your comment on line ${line}: ${saved.text}`}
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
