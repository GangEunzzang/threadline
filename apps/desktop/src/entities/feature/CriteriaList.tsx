import { useState } from "react";
import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { InlineMarkdown } from "../../shared/Markdown";
import { plainText } from "../../shared/plainText";
import { CappedList, Quote } from "../../shared/ui";
import { doneWhenOf, reportedBy } from "./doneWhen";
import styles from "./CriteriaList.module.css";

const text: Dict<"done" | "partial" | "todo" | "doneWhen" | "met" | "noReportYet" | "noReport" | "fromBuild" | "fromVerify" | "evidence"> = {
  en: { done: "Done", partial: "Partly done", todo: "Not done", doneWhen: "Done when", met: "{done} of {total} met", noReportYet: "No report yet", noReport: "No report", fromBuild: "from the build", fromVerify: "from the check", evidence: "Agent’s evidence" },
  ko: { done: "완료", partial: "일부 완료", todo: "미완료", doneWhen: "완료 조건", met: "{total}개 중 {done}개 충족", noReportYet: "아직 보고가 없어요", noReport: "보고 없음", fromBuild: "빌드 보고 기준", fromVerify: "점검 보고 기준", evidence: "에이전트 근거" },
};

/**
 * Each "Done when" item with the agent's latest report on it. `fold` starts it as one line that opens on a click.
 * `expects` names the kind of run this place is about; a report from the other kind still shows, and says where it came from.
 * `limit` shows that many items and **Show n more**, where the list is not what the place is for.
 */
export function CriteriaList({ feature, expects, fold, limit }: { feature: FeatureView; expects?: "build" | "verify"; fold?: boolean; limit?: number }) {
  const t = useT(text);
  const [open, setOpen] = useState(!fold);
  const view = doneWhenOf(feature);
  if (view.total === 0) return null;
  const by = reportedBy(feature);
  const from = expects && by && by !== expects ? ` · ${t(by === "build" ? "fromBuild" : "fromVerify")}` : "";
  const count = view.reported ? `${t("met", { done: view.met, total: view.total })}${from}` : t("noReportYet");
  return (
    <section className={fold ? `${styles.box} ${styles.fold}` : styles.box} aria-label={t("doneWhen")}>
      {fold ? (
        <button className={styles.toggle} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={open ? styles.chevronOpen : styles.chevron}>
            <Icon name="down" size={12} />
          </span>
          <span className={styles.title}>{t("doneWhen")}</span>
          <span className={styles.count}>{count}</span>
        </button>
      ) : (
        <div className={styles.head}>
          <span className={styles.title}>{t("doneWhen")}</span>
          <span className={styles.count}>{count}</span>
        </div>
      )}
      {open && (
        <CappedList
          className={styles.list}
          items={view.items}
          limit={limit ?? view.items.length}
          render={(item) => (
            <li key={item.id} className={styles.item}>
              <span className={`${styles.mark} ${item.status ? styles[item.status] : styles.none}`} aria-label={t(item.status ?? "noReport")}>
                {item.status === "done" ? <Icon name="check" size={11} /> : item.status === "partial" ? "½" : null}
              </span>
              <span className={styles.text}>
                <span data-doc>
                  <InlineMarkdown text={item.text} />
                </span>
                {item.details.length > 0 && (
                  <span className={styles.details}>
                    {item.details.map((d, i) => (
                      <InlineMarkdown key={i} text={d} className={styles.detail} />
                    ))}
                  </span>
                )}
                {item.note && (
                  <Quote label={t("evidence")} title={plainText(item.note)} className={styles.note}>
                    <InlineMarkdown text={item.note} />
                  </Quote>
                )}
              </span>
            </li>
          )}
        />
      )}
    </section>
  );
}
