import type { FeatureView } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { currentStage, stageText } from "./stage";
import styles from "./StageBar.module.css";

const text: Dict<"thread"> = {
  en: { thread: "Feature thread" },
  ko: { thread: "기능 진행 단계" },
};

export function StageBar({ feature }: { feature: FeatureView }) {
  const t = useT(text);
  const stage = useT(stageText);
  const current = currentStage(feature)?.id;
  return (
    <nav aria-label={t("thread")} className={styles.bar}>
      {feature.stages.map((s, i) => (
        <span key={s.id} className={styles.step}>
          {i > 0 && <span className={`${styles.link} ${feature.stages[i - 1]?.status === "done" ? styles.linkDone : ""}`} />}
          <span className={`${styles.pill} ${s.id === current ? styles.current : ""}`} title={s.note}>
            <span className={`${styles.dot} ${styles[`dot_${s.status}`]}`} />
            {stage(s.id)}
          </span>
        </span>
      ))}
    </nav>
  );
}
