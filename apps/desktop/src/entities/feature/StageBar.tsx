import type { FeatureView, StageStatus } from "@threadline/api-client";
import { currentStage, STAGE_LABEL } from "./stage";
import styles from "./StageBar.module.css";

const dot: Record<StageStatus, string> = {
  done: "var(--tl-ok)",
  active: "var(--tl-accent)",
  needs_you: "var(--tl-you)",
  failed: "var(--tl-bad)",
  waiting: "transparent",
  skipped: "transparent",
};

export function StageBar({ feature }: { feature: FeatureView }) {
  const current = currentStage(feature)?.id;
  return (
    <nav aria-label="Feature thread" className={styles.bar}>
      {feature.stages.map((s, i) => (
        <span key={s.id} style={{ display: "inline-flex", alignItems: "center", gap: 2 }}>
          {i > 0 && <span className={`${styles.link} ${feature.stages[i - 1]?.status === "done" ? styles.linkDone : ""}`} />}
          <span className={`${styles.pill} ${s.id === current ? styles.current : ""}`} title={s.note}>
            <span
              className={styles.dot}
              style={{ background: dot[s.status], border: dot[s.status] === "transparent" ? "1.5px solid var(--tl-line-strong)" : "none" }}
            />
            {STAGE_LABEL[s.id]}
          </span>
        </span>
      ))}
    </nav>
  );
}
