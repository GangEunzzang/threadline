import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./CriteriaList.module.css";

const text: Dict<"done" | "partial" | "todo" | "doneWhen" | "met" | "noReportYet" | "noReport"> = {
  en: { done: "Done", partial: "Partly done", todo: "Not done", doneWhen: "Done when", met: "{done} of {total} met", noReportYet: "No report yet", noReport: "No report" },
  ko: { done: "완료", partial: "일부 완료", todo: "미완료", doneWhen: "완료 조건", met: "{total}개 중 {done}개 충족", noReportYet: "아직 보고가 없어요", noReport: "보고 없음" },
};

/** Each "Done when" item with the agent's latest report on it. */
export function CriteriaList({ feature, only }: { feature: FeatureView; only?: "build" | "verify" }) {
  const t = useT(text);
  if (feature.criteria.length === 0) return null;
  const report = feature.progress && (!only || feature.progress.purpose === only) ? feature.progress : null;
  const done = report ? report.items.filter((i) => i.status === "done").length : 0;
  return (
    <section className={styles.box} aria-label={t("doneWhen")}>
      <div className={styles.head}>
        <span className={styles.title}>{t("doneWhen")}</span>
        <span className={styles.count}>{report ? t("met", { done, total: feature.criteria.length }) : t("noReportYet")}</span>
      </div>
      <ul className={styles.list}>
        {feature.criteria.map((c) => {
          const item = report?.items.find((i) => i.criterion.trim().toLowerCase() === c.trim().toLowerCase()) ?? report?.items[feature.criteria.indexOf(c)];
          const state = item?.status ?? null;
          return (
            <li key={c} className={styles.item}>
              <span className={`${styles.mark} ${state ? styles[state] : styles.none}`} aria-label={t(state ?? "noReport")}>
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
