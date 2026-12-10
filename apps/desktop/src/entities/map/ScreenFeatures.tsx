import { useQuery } from "@tanstack/react-query";
import { call, type MapRun, type ScreenChange } from "@threadline/api-client";
import { Shot } from "../run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ago } from "../../shared/time";
import styles from "./MapLinks.module.css";

const text: Dict<"title" | "none" | "shipped" | "inProgress" | "notRun" | "passed" | "failed" | "running" | "steps"> = {
  en: {
    title: "Features that changed it",
    none: "No feature has changed this screen yet.",
    shipped: "Shipped",
    inProgress: "In progress",
    notRun: "Not run in the feature",
    passed: "Passed",
    failed: "Failed",
    running: "Running",
    steps: "{passed}/{total}",
  },
  ko: {
    title: "이 화면을 바꾼 기능",
    none: "이 화면을 바꾼 기능 없음",
    shipped: "출시됨",
    inProgress: "진행 중",
    notRun: "기능에서 실행 안 함",
    passed: "통과",
    failed: "실패",
    running: "실행 중",
    steps: "{passed}/{total}",
  },
};

function outcome(run: MapRun | undefined): "passed" | "failed" | "running" | "notRun" {
  if (!run) return "notRun";
  if (run.finished_ms === null) return "running";
  return run.exit_code === 0 && !run.interrupted && !run.steps.some((s) => s.status === "fail") ? "passed" : "failed";
}

const dotClass = { passed: styles.dotOk, failed: styles.dotBad, running: styles.dotAccent, notRun: styles.dotNone };

/** The features that changed a map screen, each with its newest run of the screen. Pass `changedBy` when the map is already loaded. */
export function ScreenFeatures({ repo, screen, changedBy }: { repo: string; screen: string; changedBy?: ScreenChange[] }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const map = useQuery({ queryKey: ["map", repo], queryFn: () => call("map.get", { repo }), enabled: !changedBy });
  const runs = useQuery({ queryKey: ["mapRuns", repo, screen, null], queryFn: () => call("map.runs", { repo, screen, feature: null }), refetchInterval: 5000 });
  const features = changedBy ?? map.data?.screens.find((s) => s.id === screen)?.changed_by ?? [];
  const error = map.error ?? runs.error;
  return (
    <section className={styles.features} aria-label={t("title")}>
      <span className={styles.label}>{t("title")}</span>
      {error && <Notice>{error.message}</Notice>}
      {features.length === 0 && (changedBy || map.data) && <span className={styles.muted}>{t("none")}</span>}
      {features.length > 0 && (
        <ul className={styles.featureList}>
          {features.map((c) => {
            const latest = runs.data?.find((r) => r.feature === c.feature);
            const state = outcome(latest);
            const passed = latest?.steps.filter((s) => s.status === "pass").length ?? 0;
            const cover = latest ? [...latest.steps].reverse().find((s) => s.screenshot)?.screenshot : null;
            return (
              <li key={c.feature}>
                <button className={styles.featureRow} onClick={() => go({ name: "feature", id: c.feature })}>
                  {latest && cover ? <Shot repo={repo} run={latest.id} name={cover} className={styles.mini} alt="" /> : <span className={styles.miniEmpty} aria-hidden />}
                  <span className={styles.featureId}>{c.feature}</span>
                  <span className={styles.featureTitle} title={c.title}>
                    {c.title}
                  </span>
                  <span className={styles.featureMeta}>{c.shipped ? t("shipped") : t("inProgress")}</span>
                  <span className={styles.result}>
                    <span className={`${styles.dot} ${dotClass[state]}`} aria-hidden />
                    {latest && latest.steps.length > 0 ? t("steps", { passed, total: latest.steps.length }) : t(state)}
                    {latest && ` · ${ago(latest.started_ms)}`}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
