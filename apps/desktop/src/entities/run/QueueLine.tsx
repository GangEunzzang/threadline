import type { QueueView } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { queueParts } from "./runModel";
import styles from "./QueueLine.module.css";

const text: Dict<"running" | "runningFor" | "waitingOne" | "waitingMany" | "auto" | "label"> = {
  en: {
    running: "Running {screen}",
    runningFor: "Running {screen} for {feature}",
    waitingOne: "{n} more waiting",
    waitingMany: "{n} more waiting",
    auto: "Auto-run",
    label: "Run queue",
  },
  ko: {
    running: "{screen} 실행 중",
    runningFor: "{feature}의 {screen} 실행 중",
    waitingOne: "{n}개 대기",
    waitingMany: "{n}개 대기",
    auto: "자동 실행",
    label: "실행 대기열",
  },
};

/** What the repository's run queue is doing, in one line. Nothing when it is empty. */
export function QueueLine({ queue }: { queue: QueueView }) {
  const t = useT(text);
  const { current, waiting, auto } = queueParts(queue);
  if (!current) return null;
  const feature = queue.current?.feature;
  return (
    <p className={styles.line} role="status" aria-label={t("label")}>
      <span className={styles.dot} aria-hidden />
      {auto && <span className={styles.auto}>{t("auto")}</span>}
      <span>{feature ? t("runningFor", { screen: current, feature }) : t("running", { screen: current })}</span>
      {waiting > 0 && <span className={styles.meta}>· {t.plural(waiting, "waitingOne", "waitingMany", { n: waiting })}</span>}
    </p>
  );
}
