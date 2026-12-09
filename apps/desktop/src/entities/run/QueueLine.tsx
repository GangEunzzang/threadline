import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type QueuedRun, type QueueView } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./QueueLine.module.css";

const text: Dict<"running" | "runningFor" | "waiting" | "waitingFor" | "auto" | "label" | "stop" | "stopLabel" | "remove" | "removeLabel" | "stopping"> = {
  en: {
    running: "Running {screen}",
    runningFor: "Running {screen} for {feature}",
    waiting: "{screen}",
    waitingFor: "{screen} for {feature}",
    auto: "Auto-run",
    label: "Run queue",
    stop: "Stop",
    stopLabel: "Stop the run of {screen}",
    remove: "Remove",
    removeLabel: "Take {screen} off the queue",
    stopping: "Stopping…",
  },
  ko: {
    running: "{screen} 실행 중",
    runningFor: "{feature}의 {screen} 실행 중",
    waiting: "{screen}",
    waitingFor: "{feature}의 {screen}",
    auto: "자동 실행",
    label: "실행 대기열",
    stop: "멈추기",
    stopLabel: "{screen} 실행 멈추기",
    remove: "빼기",
    removeLabel: "대기열에서 {screen} 빼기",
    stopping: "멈추는 중…",
  },
};

/** What the repository's run queue is doing, with a way to stop the run now or take a waiting one off. Nothing when it is empty. */
export function QueueLine({ repo, queue }: { repo: string; queue: QueueView }) {
  const t = useT(text);
  const client = useQueryClient();
  const cancel = useMutation({
    mutationFn: (r: QueuedRun) => call("map.cancel", { repo, feature: r.feature, screen: r.screen }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ["map", repo] });
      void client.invalidateQueries({ queryKey: ["screen-checks", repo] });
    },
  });
  const current = queue.current;
  if (!current) return null;
  const auto = current.auto || queue.waiting.some((q) => q.auto);
  const busy = (r: QueuedRun) => cancel.isPending && cancel.variables?.screen === r.screen && cancel.variables.feature === r.feature;
  return (
    <div className={styles.queue} role="status" aria-label={t("label")}>
      <p className={styles.line}>
        <span className={styles.dot} aria-hidden />
        {auto && <span className={styles.auto}>{t("auto")}</span>}
        <span>{current.feature ? t("runningFor", { screen: current.name, feature: current.feature }) : t("running", { screen: current.name })}</span>
        <button className={styles.action} disabled={busy(current)} aria-label={t("stopLabel", { screen: current.name })} onClick={() => cancel.mutate(current)}>
          {busy(current) ? t("stopping") : t("stop")}
        </button>
      </p>
      {queue.waiting.length > 0 && (
        <ul className={styles.waiting}>
          {queue.waiting.map((r) => (
            <li key={`${r.feature ?? ""}-${r.screen}`} className={styles.item}>
              <span>{r.feature ? t("waitingFor", { screen: r.name, feature: r.feature }) : t("waiting", { screen: r.name })}</span>
              <button className={styles.action} disabled={busy(r)} aria-label={t("removeLabel", { screen: r.name })} onClick={() => cancel.mutate(r)}>
                {t("remove")}
              </button>
            </li>
          ))}
        </ul>
      )}
      {cancel.error && <Notice onDismiss={() => cancel.reset()}>{cancel.error.message}</Notice>}
    </div>
  );
}
