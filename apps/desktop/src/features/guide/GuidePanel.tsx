import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useGuide } from "../../shared/guide";
import { useT, type Dict } from "../../shared/i18n";
import { GUIDE_URL, ISSUES_URL } from "../../shared/links";
import styles from "./Guide.module.css";
import { STEPS, stepStates, stepText, type GuideStep } from "./steps";

const text: Dict<"guide" | "close" | "progress" | "count" | "showMe" | "fullGuide" | "shortcuts" | "ask"> = {
  en: {
    guide: "Getting started",
    close: "Close the guide",
    progress: "Guide progress",
    count: "{done} of {total}",
    showMe: "Show me where",
    fullGuide: "Read the full guide",
    shortcuts: "Keyboard shortcuts",
    ask: "Ask a question or report a problem",
  },
  ko: {
    guide: "시작 가이드",
    close: "가이드 닫기",
    progress: "가이드 진행률",
    count: "{total}개 중 {done}개",
    showMe: "어디인지 보기",
    fullGuide: "전체 가이드 읽기",
    shortcuts: "키보드 단축키",
    ask: "질문하거나 문제 알리기",
  },
};

type Props = { feature: FeatureView | null; onShow?: (tab: NonNullable<GuideStep["tab"]>) => void; onShortcuts: () => void };

export function GuidePanel({ feature, onShow, onShortcuts }: Props) {
  const t = useT(text);
  const step = useT(stepText);
  const setOpen = useGuide((s) => s.setOpen);
  const states = stepStates(feature);
  const done = states.filter((s) => s === "done").length;
  return (
    <aside className={styles.panel} aria-label={t("guide")}>
      <div className={styles.head}>
        <h2 className={styles.title}>{t("guide")}</h2>
        <button className={styles.close} aria-label={t("close")} onClick={() => setOpen(false)}>
          <Icon name="x" size={14} />
        </button>
      </div>
      <div className={styles.progress}>
        <span className={styles.track} role="progressbar" aria-valuenow={done} aria-valuemin={0} aria-valuemax={STEPS.length} aria-label={t("progress")}>
          <span className={`${styles.fill} ${styles[`fill${done}`]}`} />
        </span>
        <span className={styles.count}>
          {t("count", { done, total: STEPS.length })}
        </span>
      </div>
      <ol className={styles.steps}>
        {STEPS.map((s, i) => {
          const state = states[i];
          return (
            <li key={s.key} className={`${styles.step} ${state ? styles[`step_${state}`] : ""}`} aria-current={state === "current" ? "step" : undefined}>
              <span className={`${styles.mark} ${styles[state ?? "todo"]}`}>{state === "done" ? <Icon name="check" size={10} /> : i + 1}</span>
              <span className={styles.text}>
                <span className={styles.stepTitle}>{step(`${s.key}Title`)}</span>
                {state === "current" && <span className={styles.body}>{step(`${s.key}Body`)}</span>}
                {state === "current" && s.tab && onShow && (
                  <span>
                    <Button kind="primary" onClick={() => s.tab && onShow(s.tab)}>
                      {t("showMe")}
                    </Button>
                  </span>
                )}
              </span>
            </li>
          );
        })}
      </ol>
      <div className={styles.links}>
        <a href={GUIDE_URL} target="_blank" rel="noreferrer">
          <Icon name="docs" size={14} />
          {t("fullGuide")}
        </a>
        <button onClick={onShortcuts}>
          <Icon name="keyboard" size={14} />
          {t("shortcuts")}
        </button>
        <a href={ISSUES_URL} target="_blank" rel="noreferrer">
          <Icon name="comment" size={14} />
          {t("ask")}
        </a>
      </div>
    </aside>
  );
}
