import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import styles from "./CriteriaList.module.css";

const LABEL = { done: "Done", partial: "Partly done", todo: "Not done" } as const;

/** Each "Done when" item with the agent's latest report on it. */
export function CriteriaList({ feature, only }: { feature: FeatureView; only?: "build" | "verify" }) {
  if (feature.criteria.length === 0) return null;
  const report = feature.progress && (!only || feature.progress.purpose === only) ? feature.progress : null;
  const done = report ? report.items.filter((i) => i.status === "done").length : 0;
  return (
    <section className={styles.box} aria-label="Done when">
      <div className={styles.head}>
        <span className={styles.title}>Done when</span>
        <span className={styles.count}>{report ? `${done} of ${feature.criteria.length} met` : "No report yet"}</span>
      </div>
      <ul className={styles.list}>
        {feature.criteria.map((c) => {
          const item = report?.items.find((i) => i.criterion.trim().toLowerCase() === c.trim().toLowerCase()) ?? report?.items[feature.criteria.indexOf(c)];
          const state = item?.status ?? null;
          return (
            <li key={c} className={styles.item}>
              <span className={`${styles.mark} ${state ? styles[state] : styles.none}`} aria-label={state ? LABEL[state] : "No report"}>
                {state === "done" ? <Icon name="check" size={11} /> : state === "partial" ? "½" : null}
              </span>
              <span className={styles.text}>
                <span>{c}</span>
                {item?.note && <span className={styles.note}>{item.note}</span>}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
