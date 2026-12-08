import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { CriteriaList } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { useSend } from "./api";
import { commentsMessage, useComments } from "./comments";
import { DiffView } from "./DiffView";
import { useAllowCommands } from "./useAllowCommands";
import styles from "./Changes.module.css";

export function ChangesPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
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
        <p>No changes yet. When the agent starts, it works in its own folder on a new branch.</p>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {comments.length > 0 && (
        <div className={styles.review} role="status">
          <span className={styles.reviewText}>
            {comments.length} comment{comments.length === 1 ? "" : "s"} on the diff, not sent yet
          </span>
          <Button kind="ghost" onClick={() => clearComments(feature.id)}>
            Discard
          </Button>
          <Button
            kind="primary"
            disabled={send.isPending || !!run?.running}
            onClick={() => send.mutate({ text: commentsMessage(comments), allowCommands }, { onSuccess: () => clearComments(feature.id) })}
          >
            Send to the agent
          </Button>
        </div>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      <CriteriaList feature={feature} only="build" />
      <dl className={styles.meta}>
        <dt>Branch</dt>
        <dd data-selectable>{run.branch}</dd>
        <dt>Folder</dt>
        <dd data-selectable title={run.worktree}>
          {run.worktree}
        </dd>
        <dt>Based on</dt>
        <dd data-selectable>{run.base.slice(0, 7)}</dd>
      </dl>
      <div className={styles.head}>
        <span>
          {feature.files.length} file{feature.files.length === 1 ? "" : "s"} changed
        </span>
        <span className={styles.headRight}>
          <span>
            <span className={styles.add}>+{added}</span> <span className={styles.del}>−{removed}</span>
          </span>
          {feature.files.length > 1 && (
            <button className={styles.link} onClick={() => setOpen(allOpen ? new Set() : new Set(feature.files.map((f) => f.path)))}>
              {allOpen ? "Collapse all" : "Expand all"}
            </button>
          )}
        </span>
      </div>
      {feature.files.length === 0 && (
        <p className={styles.note}>{run.running ? "Changes show up here when the agent finishes this run." : "This run didn’t change any files."}</p>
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
