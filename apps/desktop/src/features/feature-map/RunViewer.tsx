import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type MapRun } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { liveRows, outcome, Shot, shotIndexes, StepViewer, type LiveRow, type RunOutcome } from "../../entities/run";
import { BlockerCards, runText } from "../../entities/blocker";
import { clampWidth, useRunViewer } from "./runViewerStore";
import styles from "./RunViewer.module.css";
import { playDeviceVideo } from "./deviceVideo";

const text: Dict<
  | RunOutcome | "close" | "resize" | "starting" | "startingHelp" | "pausedState" | "pausedHelp" | "noRuns" | "steps" | "progressOne" | "progress" | "elapsed" | "took" | "replay" | "pause" | "play"
  | "noVideo" | "pass" | "fail" | "skip" | "now" | "next" | "open" | "loading" | "screen" | "stay" | "follow" | "stayHint" | "followHint" | "live" | "startingScreen"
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
    pausedState: "Paused · getting the Mac ready",
    pausedHelp: "Stopped here because of something on the Mac. This screen runs again once it’s ready.",
    startingScreen: "Starting {screen}…",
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
    stay: "Stay on this screen",
    follow: "Follow the run",
    stayHint: "Keep this screen when the run moves on (P)",
    followHint: "Move to whatever runs next (P)",
    live: "Live",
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
    pausedState: "일시정지 · Mac 준비 중",
    pausedHelp: "Mac 환경 문제로 여기서 멈춤. 준비되면 이 화면 다시 실행",
    startingScreen: "{screen} 시작하는 중…",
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
    stay: "이 화면에 머물기",
    follow: "실행 따라가기",
    stayHint: "실행이 넘어가도 이 화면 유지 (P)",
    followHint: "다음 실행으로 이동 (P)",
    live: "실시간",
  },
};

type Layer = { id: number; src: string; ready: boolean };

/**
 * The app's screen as frames: each new picture fades in over the last one once it has loaded, so nothing blanks
 * between steps or screens. With no picture yet it keeps the last one under `overlay`.
 */
const lastFrame: { src: string | null; at: number; aspect: string } = { src: null, at: 0, aspect: "" };
const FRAME_KEPT_MS = 10_000;

/** Keeps a shown frame for the next Frames, so a remount between screens starts from it; returns its aspect ratio. */
function remember(img: HTMLImageElement): string {
  if (img.naturalWidth && img.naturalHeight) lastFrame.aspect = `${img.naturalWidth} / ${img.naturalHeight}`;
  if (!img.src.startsWith("http")) lastFrame.src = img.src;
  lastFrame.at = Date.now();
  return lastFrame.aspect;
}

/** Keeps the video's last picture the same way, when the panel moves on from a live run. */
function rememberCanvas(canvas: HTMLCanvasElement) {
  if (!canvas.width || !canvas.height) return;
  lastFrame.aspect = `${canvas.width} / ${canvas.height}`;
  lastFrame.src = canvas.toDataURL("image/jpeg", 0.8);
  lastFrame.at = Date.now();
}

function keptFrame(): Layer[] {
  return lastFrame.src && Date.now() - lastFrame.at < FRAME_KEPT_MS ? [{ id: 0, src: lastFrame.src, ready: true }] : [];
}

function touchFrame() {
  lastFrame.at = Date.now();
}

function keptAspect(): string {
  return lastFrame.aspect;
}

/** The device video on a canvas over the frames, once its first picture is drawn. */
function useDeviceVideo(video: string | null, canvas: RefObject<HTMLCanvasElement | null>, box: RefObject<HTMLDivElement | null>, onBroken?: () => void): boolean {
  const [playing, setPlaying] = useState(false);
  const broken = useRef(onBroken);
  useEffect(() => {
    broken.current = onBroken;
  }, [onBroken]);
  useEffect(() => {
    const el = canvas.current;
    if (!video || !el) return;
    let first = true;
    const playback = playDeviceVideo(video, el, {
      frame: (w, h) => {
        if (!first) return;
        first = false;
        box.current?.style.setProperty("--frame-aspect", `${w} / ${h}`);
        setPlaying(true);
      },
      broken: () => broken.current?.(),
    });
    return () => {
      if (!first) rememberCanvas(el);
      playback.stop();
      setPlaying(false);
    };
  }, [video, canvas, box]);
  return playing;
}

function Frames({ src, video, overlay, help, onBroken }: { src: string | null; video: string | null; overlay: string | null; help?: string; onBroken?: () => void }) {
  const t = useT(text);
  const [layers, setLayers] = useState<Layer[]>(keptFrame);
  useEffect(() => touchFrame, []);
  const next = useRef(0);
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const playing = useDeviceVideo(video, canvas, box, onBroken);
  const videoShown = useRef(false);
  useEffect(() => {
    if (playing) videoShown.current = true;
  }, [playing]);
  useEffect(() => {
    if (video || !videoShown.current) return;
    videoShown.current = false;
    const kept = keptFrame();
    setLayers((ls) => (ls.length ? ls : kept.map((l) => ({ ...l, id: ++next.current }))));
  }, [video]);
  useEffect(() => {
    if (!src) return;
    setLayers((ls) => (ls.at(-1)?.src === src ? ls : [...ls.filter((l) => l.ready).slice(-1), { id: ++next.current, src, ready: false }]));
  }, [src]);
  const shown = (id: number, img: HTMLImageElement) => {
    const aspect = remember(img);
    if (aspect) box.current?.style.setProperty("--frame-aspect", aspect);
    setLayers((ls) => ls.map((l) => (l.id === id ? { ...l, ready: true } : l)));
    window.setTimeout(() => setLayers((ls) => ls.filter((l) => l.id >= id)), 200);
  };
  const pending = layers.at(-1);
  useEffect(() => {
    if (!pending || pending.ready || !pending.src.startsWith("http")) return;
    const id = window.setTimeout(() => setLayers((ls) => ls.map((l) => (l.id === pending.id ? { ...l, ready: true } : l))), 800);
    return () => window.clearTimeout(id);
  }, [pending]);
  const waiting = layers.length === 0 && !playing && (
    <div className={`${styles.waiting} ${video ? styles.waitingOver : ""}`}>
      <span className={`${styles.pulseDot} ${help ? styles.pausedDot : ""}`} aria-hidden />
      <strong>{overlay ?? t("starting")}</strong>
      <span>{help ?? t("startingHelp")}</span>
    </div>
  );
  if (waiting && !video) return waiting;
  return (
    <div
      ref={(el) => {
        box.current = el;
        const aspect = keptAspect();
        if (el && aspect) el.style.setProperty("--frame-aspect", aspect);
      }}
      className={styles.frames}
      data-dim={overlay ? "" : undefined}
    >
      {layers.map((l) => (
        <img
          key={l.id}
          className={styles.frame}
          data-ready={l.ready ? "" : undefined}
          src={l.src}
          alt={t("screen")}
          onLoad={(e) => shown(l.id, e.currentTarget)}
          onError={() => {
            setLayers((ls) => ls.filter((x) => x.id !== l.id));
            onBroken?.();
          }}
        />
      ))}
      {video && <canvas ref={canvas} className={styles.frame} data-ready={playing ? "" : undefined} role="img" aria-label={t("screen")} />}
      {waiting}
      {overlay && !waiting && (
        <span className={styles.overlay} role="status">
          <span className={styles.pulseDot} aria-hidden />
          {overlay}
        </span>
      )}
    </div>
  );
}

/** The live picture of a run: its stream when the command serves one, else its screenshot refreshed as the run goes. */
function useLiveSource(repo: string, run: MapRun | undefined, running: boolean): { src: string | null; video: string | null; streaming: boolean; broken: () => void } {
  const [broken, setBroken] = useState<string | null>(null);
  const stream = running && run?.stream && broken !== run.stream.url && ["mjpeg", "h264"].includes(run.stream.kind) ? run.stream : null;
  const live = useQuery({
    queryKey: ["runLive", repo, run?.id, run?.live],
    queryFn: () => call("map.run_file", { repo, run: run?.id ?? "", name: run?.live ?? "" }),
    enabled: running && !stream && Boolean(run?.live),
    refetchInterval: 500,
    staleTime: 0,
    gcTime: 0,
    placeholderData: keepPreviousData,
    retry: false,
  });
  const still = running && live.data ? live.data : null;
  return { src: stream?.kind === "mjpeg" ? stream.url : still, video: stream?.kind === "h264" ? stream.url : null, streaming: !!stream, broken: () => run?.stream && setBroken(run.stream.url) };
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
  const ref = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (row.state !== "now") return;
    const calm = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    ref.current?.scrollIntoView?.({ block: "nearest", behavior: calm ? "auto" : "smooth" });
  }, [row.state, name]);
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
      <li ref={ref}>
        <button className={`${styles.row} ${styles.rowButton}`} onClick={() => onOpen(i)} aria-label={t("open", { name })}>
          {body}
        </button>
      </li>
    );
  }
  return (
    <li ref={ref} className={styles.row} aria-current={row.state === "now" ? "step" : undefined}>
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

const typing = (el: EventTarget | null) => el instanceof HTMLElement && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName));

/**
 * The right-hand panel: the app moving through a run live, then the recording and every step.
 * `followable` when something is running it can follow; `expectRun` when it follows a screen whose run is about to start.
 */
export function RunViewer({
  repo,
  screenName,
  followKey,
  followable = false,
  expectRun = false,
  onSent,
  onRunAgain,
  paused = false,
}: {
  repo: string;
  screenName: string;
  followKey?: string | null;
  followable?: boolean;
  expectRun?: boolean;
  onSent: (id: FeatureId) => void;
  onRunAgain?: () => void;
  /** The run is paused on this screen while the Mac is made ready. */
  paused?: boolean;
}) {
  const t = useT(text);
  const screen = useRunViewer((s) => s.screen);
  const chosen = useRunViewer((s) => s.run);
  const width = useRunViewer((s) => s.width);
  const follow = useRunViewer((s) => s.follow);
  const setFollow = useRunViewer((s) => s.setFollow);
  const close = useRunViewer((s) => s.close);
  const runs = useQuery({
    queryKey: ["mapRuns", repo, screen, null],
    queryFn: () => call("map.runs", { repo, screen: screen ?? "", feature: null }),
    enabled: Boolean(screen),
    placeholderData: keepPreviousData,
    refetchInterval: (q) => (expectRun || q.state.data?.some((r) => r.finished_ms === null) ? 500 : false),
  });
  const [openedAt, setOpenedAt] = useState<{ run: string; step: number } | null>(null);
  const now = useNow(1000);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.style.setProperty("--run-panel-width", `${width}px`);
  }, [width, screen]);
  const data = runs.data?.[0]?.screen === screen || !runs.isPlaceholderData ? runs.data : undefined;
  const newest = data?.[0];
  const run = data?.find((r) => r.id === chosen) ?? newest;
  const waitingForRun = expectRun && chosen === null && (!newest || newest.finished_ms !== null);
  const state = run && !waitingForRun ? outcome(run) : null;
  const running = waitingForRun || state === "running";
  const source = useLiveSource(repo, running ? run : undefined, state === "running");
  const opened = openedAt && openedAt.run === run?.id ? openedAt.step : null;
  const setOpened = (step: number | null) => setOpenedAt(step === null || !run ? null : { run: run.id, step });

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || typing(e.target) || opened !== null) return;
      if ((e.key === "p" || e.key === "P") && followable) {
        e.preventDefault();
        setFollow(!follow);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [followable, follow, setFollow, opened]);

  if (!screen) return null;
  const rows = run && !waitingForRun ? liveRows(run) : [];
  const done = run?.steps.length ?? 0;
  return (
    <aside
      ref={panel}
      className={styles.panel}
      aria-label={screenName}
      onKeyDown={(e) => {
        if (e.key === "Escape" && opened === null) close(followKey ?? null);
      }}
    >
      <Resizer />
      <header className={styles.head}>
        <span key={screen} className={styles.title}>
          <span className={styles.name}>
            {screenName}
            {source.streaming && <span className={styles.liveTag}>{t("live")}</span>}
          </span>
          {paused ? (
            <span className={styles.meta} role="status">
              <span className={`${styles.status} ${styles.paused}`}>{t("pausedState")}</span>
            </span>
          ) : waitingForRun ? (
            <span className={styles.meta}>
              <span className={`${styles.status} ${styles.running}`}>{t("running")}</span>
            </span>
          ) : (
            run &&
            state && (
              <span className={styles.meta}>
                <span className={`${styles.status} ${styles[state]}`}>{t(state)}</span>
                {rows.length > 0 && ` · ${t.plural(rows.length, "progressOne", "progress", { done, total: rows.length })}`}
                {state === "running" ? ` · ${t("elapsed", { time: duration(now - Number(run.started_ms)) })}` : run.finished_ms !== null && ` · ${t("took", { time: duration(Number(run.finished_ms) - Number(run.started_ms)) })} · ${ago(Number(run.started_ms))}`}
              </span>
            )
          )}
        </span>
        <span className={styles.headActions}>
          {followable && (
            <Button kind="ghost" aria-pressed={!follow} title={follow ? t("stayHint") : t("followHint")} icon={<Icon name="pin" size={13} />} onClick={() => setFollow(!follow)}>
              {follow ? t("stay") : t("follow")}
            </Button>
          )}
          <Button kind="ghost" aria-label={t("close")} onClick={() => close(followKey ?? null)}>
            <Icon name="x" />
          </Button>
        </span>
      </header>
      {runs.error && <Notice>{runs.error.message}</Notice>}
      {data && !run && !expectRun && <p className={styles.meta}>{t("noRuns")}</p>}
      {(run || expectRun) && (
        <>
          {!paused && state === "failed" && run && run.id === newest?.id && <BlockerCards repo={repo} text={runText(run)} needs={run.needs} command={run.command} onRetry={onRunAgain} />}
          <div className={styles.stage}>
            {paused && !(state === "running") ? (
              <Frames src={null} video={null} overlay={t("pausedState")} help={t("pausedHelp")} />
            ) : running ? (
              <Frames src={source.src} video={source.video} overlay={waitingForRun ? t("startingScreen", { screen: screenName }) : null} onBroken={source.broken} />
            ) : (
              run && <Replay key={run.id} repo={repo} run={run} />
            )}
          </div>
          <ol key={waitingForRun ? "wait" : run?.id} className={styles.rows} data-live={state === "running" ? "" : undefined} aria-label={t("steps")}>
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
