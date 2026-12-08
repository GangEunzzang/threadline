import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import styles from "./Changes.module.css";

export function ChangesPanel({ feature }: { feature: FeatureView }) {
  const run = feature.last_run;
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
        <span>
          <span className={styles.add}>+{added}</span> <span className={styles.del}>−{removed}</span>
        </span>
      </div>
      {feature.files.length === 0 && (
        <p className={styles.note}>{run.running ? "Changes show up here when the agent finishes this run." : "This run didn’t change any files."}</p>
      )}
      {feature.files.length > 0 && (
      <ul className={styles.list}>
        {feature.files.map((f) => (
          <li key={f.path} className={styles.file} title={f.path}>
            <span className={styles.path}>{f.path}</span>
            <span>
              <span className={styles.add}>+{f.added}</span> <span className={styles.del}>−{f.removed}</span>
            </span>
          </li>
        ))}
      </ul>
      )}
    </div>
  );
}
