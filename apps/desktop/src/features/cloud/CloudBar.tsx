import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useCloudActions } from "./api";
import { costSoFar, dollars, upMinutes } from "./model";
import styles from "./Cloud.module.css";

const text: Dict<
  | "label" | "running" | "starting" | "stopping" | "stopped" | "stoppedIdle" | "failed" | "up" | "used" | "spent" | "sleep" | "back" | "bringing"
  | "stop" | "start" | "free" | "busy"
> = {
  en: {
    label: "Cloud machine",
    running: "Running in the cloud · {label}",
    starting: "Starting {label}…",
    stopping: "Stopping {label}…",
    stopped: "Stopped · {label}",
    stoppedIdle: "Stopped after {min} min idle · {label}",
    failed: "{label} failed",
    up: "up {min} min",
    used: "ran {min} min",
    spent: "{cost} so far",
    sleep: "your Mac can sleep",
    back: "Bring it to this Mac",
    bringing: "Bringing it back…",
    stop: "Stop",
    start: "Start",
    free: "free",
    busy: "Wait for the agent to finish first.",
  },
  ko: {
    label: "클라우드 머신",
    running: "클라우드에서 실행 중 · {label}",
    starting: "{label} 시작하는 중…",
    stopping: "{label} 멈추는 중…",
    stopped: "멈춤 · {label}",
    stoppedIdle: "{min}분 쉬어서 멈춤 · {label}",
    failed: "{label} 문제 발생",
    up: "{min}분째 실행",
    used: "{min}분 실행",
    spent: "지금까지 {cost}",
    sleep: "Mac은 잠자기해도 돼요",
    back: "이 Mac으로 가져오기",
    bringing: "가져오는 중…",
    stop: "멈추기",
    start: "시작",
    free: "무료",
    busy: "에이전트 작업이 끝난 뒤에 할 수 있어요.",
  },
};

function useNow(every: number) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), every);
    return () => window.clearInterval(id);
  }, [every]);
  return now;
}

/** One line on where the feature runs: uptime, cost so far, and what can be done now. */
export function CloudStatus({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const now = useNow(30_000);
  const actions = useCloudActions(repo, feature.id);
  const c = feature.cloud;
  if (!c) return null;
  const min = upMinutes(c, now);
  const cost = costSoFar(c, now);
  const busy = !!feature.last_run?.running;
  const title =
    c.state === "ready"
      ? t("running", { label: c.label })
      : c.state === "starting"
        ? t("starting", { label: c.label })
        : c.state === "stopping"
          ? t("stopping", { label: c.label })
          : c.state === "stopped"
            ? c.stopped_by === "idle"
              ? t("stoppedIdle", { min: c.idle_min, label: c.label })
              : t("stopped", { label: c.label })
            : t("failed", { label: c.label });
  const facts = [c.machine, c.region, c.state === "ready" ? t("up", { min }) : min > 0 ? t("used", { min }) : null, cost != null ? t("spent", { cost: dollars(cost) }) : t("free"), c.state === "ready" ? t("sleep") : null].filter(Boolean);
  const pending = actions.back.isPending || actions.stop.isPending || actions.resume.isPending;
  const error = actions.back.error ?? actions.stop.error ?? actions.resume.error;
  const tone = c.state === "failed" ? styles.statusBad : c.state === "ready" ? styles.statusOn : styles.status;
  return (
    <div className={styles.statusWrap}>
      <div className={tone} role="status" aria-label={t("label")}>
        <span className={c.state === "starting" || c.state === "stopping" ? styles.pulse : styles.statusIcon}>
          {c.state !== "starting" && c.state !== "stopping" && <Icon name="cloud" size={14} />}
        </span>
        <span className={styles.statusText}>
          <span className={styles.statusTitle}>{title}</span>
          <span className={styles.statusFacts} title={facts.join(" · ")}>
            {c.state === "failed" && c.error ? c.error : c.state === "starting" && c.step ? c.step : facts.join(" · ")}
          </span>
        </span>
        <span className={styles.statusActions}>
          {(c.state === "ready" || c.state === "stopped") && (
            <Button icon={<Icon name="down" size={12} />} disabled={busy || pending} title={busy ? t("busy") : undefined} onClick={() => actions.back.mutate()}>
              {actions.back.isPending ? t("bringing") : t("back")}
            </Button>
          )}
          {c.state === "ready" && (
            <Button kind="ghost" disabled={busy || pending} title={busy ? t("busy") : undefined} onClick={() => actions.stop.mutate()}>
              {t("stop")}
            </Button>
          )}
          {c.state === "stopped" && (
            <Button kind="ghost" disabled={pending} onClick={() => actions.resume.mutate()}>
              {t("start")}
            </Button>
          )}
        </span>
      </div>
      {error && <Notice>{error.message}</Notice>}
    </div>
  );
}

/** Shown above the stage panel while a feature runs on a cloud machine. */
export function CloudBar({ repo, feature }: { repo: string; feature: FeatureView }) {
  if (!feature.cloud) return null;
  return (
    <div className={styles.bar}>
      <CloudStatus repo={repo} feature={feature} />
    </div>
  );
}
