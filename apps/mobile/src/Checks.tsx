import { useQuery } from "@tanstack/react-query";
import type { EvidenceStep, FeatureView, MapRun } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useState } from "react";
import { call } from "./api";
import { ago, useT, type Dict } from "./i18n";
import styles from "./Checks.module.css";
import ui from "./ui.module.css";

const text: Dict<"loading" | "loadFailed" | "retry" | "none" | "noneMeta" | "noRuns" | "passed" | "failed" | "running" | "stopped" | "steps" | "shot" | "back" | "noShot" | "output"> = {
  en: {
    loading: "Loading…",
    loadFailed: "Couldn’t load the checks.",
    retry: "Try again",
    none: "No screen checks",
    noneMeta: "Screens this feature changes show here once they’re on the feature map.",
    noRuns: "Not run yet",
    passed: "Passed",
    failed: "Failed",
    running: "Running",
    stopped: "Stopped",
    steps: "{passed} of {total} steps · {when}",
    shot: "Screenshot of {name}",
    back: "All runs",
    noShot: "No screenshot",
    output: "Output",
  },
  ko: {
    loading: "불러오는 중…",
    loadFailed: "점검을 불러오지 못했어요.",
    retry: "다시 시도",
    none: "화면 점검 없음",
    noneMeta: "기능 지도에 있는 화면을 바꾸면 여기에 표시",
    noRuns: "아직 실행 안 함",
    passed: "통과",
    failed: "실패",
    running: "실행 중",
    stopped: "중단됨",
    steps: "{total}단계 중 {passed} · {when}",
    shot: "{name} 스크린샷",
    back: "전체 실행",
    noShot: "스크린샷 없음",
    output: "출력",
  },
};

function outcome(run: MapRun): "passed" | "failed" | "running" | "stopped" {
  if (run.finished_ms === null) return run.interrupted ? "stopped" : "running";
  return run.exit_code === 0 && run.steps.every((s) => s.status !== "fail") ? "passed" : "failed";
}

const toneOf = { passed: "ok", failed: "bad", running: "working", stopped: "idle" } as const;

export function Checks({ repo, f }: { repo: string; f: FeatureView }) {
  const t = useT(text);
  const screens = useQuery({ queryKey: ["screens", repo, f.id], queryFn: () => call("qa.screens", { repo, id: f.id }) });
  const [open, setOpen] = useState<MapRun | null>(null);

  if (open) return <RunView repo={repo} run={open} onBack={() => setOpen(null)} />;
  const list = screens.data?.screens ?? [];
  return (
    <div className={styles.page}>
      {screens.isLoading && <p className={ui.empty}>{t("loading")}</p>}
      {screens.isError && (
        <div className={ui.error} role="alert">
          {t("loadFailed")}{" "}
          <button className={ui.secondary} onClick={() => void screens.refetch()}>
            {t("retry")}
          </button>
        </div>
      )}
      {screens.isSuccess && list.length === 0 && (
        <div className={ui.emptyBox}>
          <span className={ui.emptyTitle}>{t("none")}</span>
          <span className={ui.emptyMeta}>{t("noneMeta")}</span>
        </div>
      )}
      {list.map((s) => (
        <section key={s.id}>
          <h2 className={ui.section}>
            {s.name} <span className={styles.route}>{s.route}</span>
          </h2>
          {s.runs.length === 0 && <p className={ui.note}>{t("noRuns")}</p>}
          <ul className={ui.list}>
            {s.runs.slice(0, 5).map((run) => {
              const o = outcome(run);
              const passed = run.steps.filter((x) => x.status === "pass").length;
              return (
                <li key={run.id}>
                  <button className={`${ui.row} ${styles.runRow}`} onClick={() => setOpen(run)}>
                    <span className={`${ui.dot} ${ui[toneOf[o]]}`} aria-hidden />
                    <span className={ui.rowText}>
                      <span className={ui.rowTitle}>{t(o)}</span>
                      <span className={ui.rowMeta}>{t("steps", { passed, total: run.steps.length, when: ago(run.started_ms) })}</span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

function Shot({ repo, run, step }: { repo: string; run: string; step: EvidenceStep }) {
  const t = useT(text);
  const name = step.screenshot ?? "";
  const file = useQuery({ queryKey: ["runFile", repo, run, name], queryFn: () => call("map.run_file", { repo, run, name }), enabled: !!step.screenshot, staleTime: Infinity });
  if (!step.screenshot) return <span className={styles.noShot}>{t("noShot")}</span>;
  return file.data?.startsWith("data:image") ? <img className={styles.shot} src={file.data} alt={t("shot", { name: step.name })} loading="lazy" /> : <span className={styles.shotWait} aria-hidden />;
}

function RunView({ repo, run, onBack }: { repo: string; run: MapRun; onBack: () => void }) {
  const t = useT(text);
  const o = outcome(run);
  return (
    <div className={styles.page}>
      <button className={styles.back} onClick={onBack}>
        <Icon name="back" size={16} />
        {t("back")}
      </button>
      <p className={`${ui.sub} ${ui[toneOf[o]]}`}>
        {t(o)} · {ago(run.started_ms)}
      </p>
      <ol className={styles.steps}>
        {run.steps.map((s, i) => (
          <li key={`${s.journey}-${s.id}-${i}`} className={styles.step}>
            <span className={styles.stepHead}>
              <span className={`${ui.dot} ${ui[s.status === "pass" ? "ok" : s.status === "fail" ? "bad" : "idle"]}`} aria-hidden />
              <span className={ui.rowTitle}>{s.name}</span>
            </span>
            {s.detail && <span className={ui.rowMetaWrap}>{s.detail}</span>}
            <Shot repo={repo} run={run.id} step={s} />
          </li>
        ))}
      </ol>
      {run.steps.length === 0 && run.output && (
        <>
          <h2 className={ui.section}>{t("output")}</h2>
          <pre className={styles.output}>{run.output}</pre>
        </>
      )}
    </div>
  );
}
