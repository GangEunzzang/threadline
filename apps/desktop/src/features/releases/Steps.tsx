import type { Release, ReleaseStep } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { duration } from "../../shared/time";
import { stepMs } from "./model";
import styles from "./Releases.module.css";

const text: Dict<
  | "build" | "deploy" | "health" | "smoke" | "waiting" | "running" | "passed" | "failed" | "cancelled" | "skipped" | "approval"
  | "noOutput" | "smokeStepsOne" | "smokeSteps" | "smokePassed" | "smokeFailed" | "openMap" | "steps" | "showLog" | "hideLog"
> = {
  en: {
    build: "Build",
    deploy: "Deploy to {env}",
    health: "Health check on {env}",
    smoke: "Smoke run on {env}",
    waiting: "Waiting",
    running: "Running · {time}",
    passed: "Passed · {time}",
    failed: "Failed · {time}",
    cancelled: "Cancelled · {time}",
    skipped: "Skipped",
    approval: "Needs approval",
    noOutput: "No output.",
    smokeStepsOne: "{passed} of {total} step passed",
    smokeSteps: "{passed} of {total} steps passed",
    smokePassed: "Passed",
    smokeFailed: "Failed",
    openMap: "Open the map",
    steps: "Steps",
    showLog: "Show the log of {step}",
    hideLog: "Hide the log of {step}",
  },
  ko: {
    build: "빌드",
    deploy: "{env}에 배포",
    health: "{env} 상태 확인",
    smoke: "{env} 스모크 점검",
    waiting: "대기",
    running: "실행 중 · {time}",
    passed: "통과 · {time}",
    failed: "실패 · {time}",
    cancelled: "취소됨 · {time}",
    skipped: "건너뜀",
    approval: "승인 필요",
    noOutput: "출력이 없어요.",
    smokeStepsOne: "{total}단계 중 {passed}단계 통과",
    smokeSteps: "{total}단계 중 {passed}단계 통과",
    smokePassed: "통과",
    smokeFailed: "실패",
    openMap: "지도 열기",
    steps: "단계",
    showLog: "{step} 로그 보기",
    hideLog: "{step} 로그 숨기기",
  },
};

function Log({ log, live }: { log: string; live: boolean }) {
  const t = useT(text);
  const ref = useRef<HTMLPreElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (el && live) el.scrollTop = el.scrollHeight;
  }, [log, live]);
  return (
    <pre ref={ref} className={styles.log} data-selectable>
      {log.trim() ? log : t("noOutput")}
    </pre>
  );
}

function Step({ step, index, release }: { step: ReleaseStep; index: number; release: Release }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const [open, setOpen] = useState<boolean | null>(null);
  const shown = open ?? (step.state === "running" || step.state === "failed");
  const env = step.environment ?? "";
  const label = step.kind === "build" ? t("build") : t(step.kind, { env });
  const ms = stepMs(step);
  const time = ms == null ? "" : duration(ms);
  const needsApproval = step.state === "waiting" && step.production && release.state === "waiting_for_user";
  const state = needsApproval ? t("approval") : step.state === "waiting" || step.state === "skipped" ? t(step.state) : t(step.state, { time });
  return (
    <li className={styles.step}>
      <button className={styles.stepRow} aria-expanded={shown} aria-label={t(shown ? "hideLog" : "showLog", { step: label })} onClick={() => setOpen(!shown)}>
        <span className={`${styles.mark} ${styles[`mark_${step.state}`]}`} aria-hidden>
          {step.state === "passed" ? <Icon name="check" size={12} /> : step.state === "failed" || step.state === "cancelled" ? <Icon name="x" size={12} /> : step.state === "skipped" ? "–" : index + 1}
        </span>
        <span className={styles.stepText}>
          <span className={styles.stepName}>{label}</span>
          {step.command && <code className={styles.command}>{step.command}</code>}
        </span>
        <span className={`${styles.stepState} ${needsApproval ? styles.you : styles[step.state]}`}>{state}</span>
      </button>
      {step.smoke.length > 0 && (
        <ul className={styles.smoke}>
          {step.smoke.map((s) => (
            <li key={s.run} className={styles.smokeRow}>
              <span className={styles.smokeName}>{s.name}</span>
              <span className={s.passed ? styles.passed : styles.failed}>{s.steps > 0 ? t.plural(s.steps, "smokeStepsOne", "smokeSteps", { passed: s.steps_passed, total: s.steps }) : s.passed ? t("smokePassed") : t("smokeFailed")}</span>
              <button className={styles.link} onClick={() => go({ name: "map" })}>
                {t("openMap")}
              </button>
            </li>
          ))}
        </ul>
      )}
      {shown && <Log log={step.log} live={step.state === "running"} />}
    </li>
  );
}

export function Steps({ release }: { release: Release }) {
  const t = useT(text);
  return (
    <ol className={styles.steps} aria-label={t("steps")}>
      {release.steps.map((s, i) => (
        <Step key={i} step={s} index={i} release={release} />
      ))}
    </ol>
  );
}
