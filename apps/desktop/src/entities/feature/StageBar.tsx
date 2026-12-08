import type { FeatureView } from "@threadline/api-client";
import { currentStage, STAGE_LABEL } from "./stage";
import styles from "./StageBar.module.css";

export function StageBar({ feature }: { feature: FeatureView }) {
  const current = currentStage(feature)?.id;
  return (
    <nav aria-label="Feature thread" className={styles.bar}>
      {feature.stages.map((s, i) => (
        <span key={s.id} className={styles.step}>
          {i > 0 && <span className={`${styles.link} ${feature.stages[i - 1]?.status === "done" ? styles.linkDone : ""}`} />}
          <span className={`${styles.pill} ${s.id === current ? styles.current : ""}`} title={s.note}>
            <span className={`${styles.dot} ${styles[`dot_${s.status}`]}`} />
            {STAGE_LABEL[s.id]}
          </span>
        </span>
      ))}
    </nav>
  );
}
