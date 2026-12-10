import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type MapRun } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { liveRows, outcome, Shot, shotIndexes, StepViewer, type LiveRow, type RunOutcome } from "../../entities/run";
import { BlockerCards, runText } from "../../entities/blocker";
import { clampWidth, useRunViewer } from "./runViewerStore";
import styles from "./RunViewer.module.css";

const text: Dict<
  | RunOutcome | "close" | "resize" | "starting" | "startingHelp" | "noRuns" | "steps" | "progressOne" | "progress" | "elapsed" | "took" | "replay" | "pause" | "play"
  | "noVideo" | "pass" | "fail" | "skip" | "now" | "next" | "open" | "loading" | "screen"
> = {
  en: {
    running: "Running",
    passed: "Passed",
    failed: "Failed",
    stopped: "Stopped",
    close: "Close",
    resize: "Resize the run panel",
    starting: "Getting the app ready…",
    startingHelp: "The command is starting what it needs, such as the simulator and the app. The screen shows up here as soon as it opens.",
    noRuns: "No runs yet.",
    steps: "Steps",
    progressOne: "{done} of {total} step",
    progress: "{done} of {total} steps",
    elapsed: "{time} so far",
    took: "took {time}",
    replay: "Replay",
    pause: "Pause",
    play: "Play",
    noVideo: "No recording, so the step screenshots play in order.",
    pass: "Passed",
    fail: "Failed",
    skip: "Skipped",
    now: "On screen now",
    next: "Still to come",
    open: "Open {name} full size",
    loading: "Loading…",
    screen: "The app’s screen",
  },
  ko: {
    running: "실행 중",
    passed: "통과",
    failed: "실패",
    stopped: "중단됨",
    close: "닫기",
    resize: "실행 화면 너비 바꾸기",
    starting: "앱을 띄우는 중…",
    startingHelp: "명령이 시뮬레이터와 앱처럼 필요한 것을 켜고 있어요. 화면이 열리면 바로 여기 보여요.",
    noRuns: "아직 실행 기록이 없어요.",
    steps: "단계",
    progressOne: "{total}단계 중 {done}단계",
    progress: "{total}단계 중 {done}단계",
    elapsed: "{time}째",
    took: "{time} 걸림",
    replay: "다시 보기",
    pause: "멈추기",
    play: "재생",
    noVideo: "녹화가 없어서 단계 스크린샷을 차례로 보여 줘요.",
    pass: "통과",
    fail: "실패",
    skip: "건너뜀",
    now: "지금 화면",
    next: "남은 단계",
    open: "{name} 크게 보기",
    loading: "불러오는 중…",
    screen: "앱 화면",
  },
};

/** The app's screen right now, refreshed while the run goes. Keeps the last frame so it never flashes blank. */
function LiveScreen({ repo, run }: { repo: string; run: MapRun }) {
  const t = useT(text);
  const live = useQuery({
    queryKey: ["runLive", repo, run.id, run.live],
    queryFn: () => call("map.run_file", { repo, run: run.id, name: run.live ?? "" }),
    enabled: Boolean(run.live),
    refetchInterval: 700,
    staleTime: 0,
    gcTime: 0,
    placeholderData: keepPreviousData,
    retry: false,
  });
  if (!live.data) {
    return (
      <div className={styles.waiting}>
        <span className={styles.pulseDot} aria-hidden />
        <strong>{t("starting")}</strong>
        <span>{t("startingHelp")}</span>
      </div>
    );
  }
  return <img className={styles.screen} src={live.data} alt={t("screen")} />;
}

/** A finished run played back: its recording, or its step screenshots one after another. */
function Replay({ repo, run }: { repo: string; run: MapRun }) {
  const t = useT(text);
  const video = useQuery({ queryKey: ["runFile", repo, run.id, run.video], queryFn: () => call("map.run_file", { repo, run: run.id, name: run.video ?? "" }), enabled: Boolean(run.video), staleTime: Infinity });
  const shots = shotIndexes(run);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  useEffect(() => {
    if (run.video || !playing || shots.length < 2) return;
    const id = window.setInterval(() => setFrame((f) => (f + 1) % shots.length), 1400);
    return () => window.clearInterval(id);
  }, [run.video, playing, shots.length]);
  if (run.video) {
    if (!video.data) return <div className={styles.waiting}>{t("loading")}</div>;
    return <video className={styles.screen} src={video.data} controls autoPlay muted playsInline aria-label={t("replay")} />;
  }
  const at = shots[frame % Math.max(1, shots.length)];
  const step = at !== undefined ? run.steps[at] : undefined;
  if (!step?.screenshot) return null;
  return (
    <div className={styles.flip}>
      <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.screen} alt={step.name} />
      <span className={styles.flipBar}>
        <Button kind="ghost" onClick={() => setPlaying(!playing)}>
          {playing ? t("pause") : t("play")}
        </Button>
        <span className={styles.meta}>{t("noVideo")}</span>
      </span>
    </div>
  );
}

function Row({ row, onOpen }: { row: LiveRow; onOpen: (i: number) => void }) {
  const t = useT(text);
  const name = row.step.name || row.step.id;
  const body = (
    <>
      <span className={`${styles.mark} ${styles[row.state]}`} aria-hidden>
        {row.state === "pass" ? <Icon name="check" size={12} /> : row.state === "fail" ? <Icon name="x" size={12} /> : null}
      </span>
      <span className={styles.rowText}>
        <span className={styles.rowName}>{name}</span>
        {row.state === "fail" && row.step.detail && <span className={styles.rowDetail}>{row.step.detail}</span>}
        {row.state === "now" && <span className={styles.rowNow}>{t("now")}</span>}
      </span>
      {row.step.ms !== null && row.index !== null && <span className={styles.meta}>{duration(row.step.ms)}</span>}
    </>
  );
  if (row.index !== null && row.step.screenshot) {
    const i = row.index;
    return (
      <li>
        <button className={`${styles.row} ${styles.rowButton}`} onClick={() => onOpen(i)} aria-label={t("open", { name })}>
          {body}
        </button>
      </li>
    );
  }
  return (
    <li className={styles.row} aria-current={row.state === "now" ? "step" : undefined}>
      {body}
    </li>
  );
}

function useNow(every: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), every);
    return () => window.clearInterval(id);
  }, [every]);
  return now;
}

function Resizer() {
  const t = useT(text);
  const width = useRunViewer((s) => s.width);
  const setWidth = useRunViewer((s) => s.setWidth);
  const start = useRef<{ x: number; w: number } | null>(null);
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t("resize")}
      aria-valuenow={width}
      tabIndex={0}
      className={styles.resizer}
      onPointerDown={(e) => {
        start.current = { x: e.clientX, w: width };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        if (start.current) setWidth(clampWidth(start.current.w + start.current.x - e.clientX));
      }}
      onPointerUp={() => (start.current = null)}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") setWidth(width + 24);
        if (e.key === "ArrowRight") setWidth(width - 24);
      }}
    />
  );
}

/** The right-hand panel: the app moving through a run live, then the recording and every step. */
export function RunViewer({ repo, screenName, onSent, onRunAgain }: { repo: string; screenName: string; onSent: (id: FeatureId) => void; onRunAgain?: () => void }) {
  const t = useT(text);
  const screen = useRunViewer((s) => s.screen);
  const chosen = useRunViewer((s) => s.run);
  const width = useRunViewer((s) => s.width);
  const close = useRunViewer((s) => s.close);
  const runs = useQuery({
    queryKey: ["mapRuns", repo, screen, null],
    queryFn: () => call("map.runs", { repo, screen: screen ?? "", feature: null }),
    enabled: Boolean(screen),
    refetchInterval: (q) => (q.state.data?.some((r) => r.finished_ms === null) ? 700 : false),
  });
  const [openedAt, setOpenedAt] = useState<{ run: string; step: number } | null>(null);
  const now = useNow(1000);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.style.setProperty("--run-panel-width", `${width}px`);
  }, [width, screen]);
  const run = runs.data?.find((r) => r.id === chosen) ?? runs.data?.[0];
  const opened = openedAt && openedAt.run === run?.id ? openedAt.step : null;
  const setOpened = (step: number | null) => setOpenedAt(step === null || !run ? null : { run: run.id, step });
  if (!screen) return null;
  const state = run ? outcome(run) : null;
  const rows = run ? liveRows(run) : [];
  const done = run?.steps.length ?? 0;
  return (
    <aside
      ref={panel}
      className={styles.panel}
      aria-label={screenName}
      onKeyDown={(e) => {
        if (e.key === "Escape" && opened === null) close();
      }}
    >
      <Resizer />
      <header className={styles.head}>
        <span className={styles.title}>
          <span className={styles.name}>{screenName}</span>
          {run && state && (
            <span className={styles.meta}>
              <span className={`${styles.status} ${styles[state]}`}>{t(state)}</span>
              {rows.length > 0 && ` · ${t.plural(rows.length, "progressOne", "progress", { done, total: rows.length })}`}
              {state === "running" ? ` · ${t("elapsed", { time: duration(now - Number(run.started_ms)) })}` : run.finished_ms !== null && ` · ${t("took", { time: duration(Number(run.finished_ms) - Number(run.started_ms)) })} · ${ago(Number(run.started_ms))}`}
            </span>
          )}
        </span>
        <Button kind="ghost" aria-label={t("close")} onClick={close}>
          <Icon name="x" />
        </Button>
      </header>
      {runs.error && <Notice>{runs.error.message}</Notice>}
      {runs.data && !run && <p className={styles.meta}>{t("noRuns")}</p>}
      {run && (
        <>
          {state === "failed" && run.id === runs.data?.[0]?.id && <BlockerCards repo={repo} text={runText(run)} needs={run.needs} onRetry={onRunAgain} />}
          <div className={styles.stage}>{state === "running" ? <LiveScreen repo={repo} run={run} /> : <Replay key={run.id} repo={repo} run={run} />}</div>
          <ol className={styles.rows} aria-label={t("steps")}>
            {rows.map((r, i) => (
              <Row key={`${r.step.journey}/${r.step.id}/${i}`} row={r} onOpen={setOpened} />
            ))}
          </ol>
        </>
      )}
      {run && opened !== null && <StepViewer repo={repo} run={run} start={opened} onClose={() => setOpened(null)} onSent={onSent} />}
    </aside>
  );
}
