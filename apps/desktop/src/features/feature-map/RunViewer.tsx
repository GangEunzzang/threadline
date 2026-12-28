import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type MapRun } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { liveRows, outcome, Shot, shotIndexes, StepViewer, type LiveRow, type RunOutcome } from "../../entities/run";
import { BlockerCards, runText } from "../../entities/blocker";
import { clampStage, clampWidth, QUICK_SIZES, quickSizeOf, STAGE_MAX, STAGE_MIN, useRunViewer } from "./runViewerStore";
import styles from "./RunViewer.module.css";
import { playDeviceVideo } from "../../shared/deviceVideo";
import { testedCode } from "./tested";
import { ScreenPhoto } from "./Photos";

const text: Dict<
  | RunOutcome | "close" | "resize" | "starting" | "startingHelp" | "pausedState" | "pausedHelp" | "noRuns" | "steps" | "progressOne" | "progress" | "elapsed" | "took" | "replay" | "pause" | "play"
  | "noVideo" | "videoCleared" | "pass" | "fail" | "skip" | "now" | "next" | "open" | "loading" | "screen" | "stay" | "follow" | "stayHint" | "followHint" | "live" | "startingScreen"
  | "size" | "s" | "m" | "l" | "fit" | "sHint" | "mHint" | "lHint" | "fitHint" | "resizeDevice" | "focus" | "unfocus" | "popOut" | "popTitle" | "closePop" | "stepOf" | "poppedNote"
  | "tested" | "testedDirty" | "photo" | "noPicture"
> = {
  en: {
    running: "Running",
    passed: "Passed",
    failed: "Failed",
    stopped: "Stopped",
    close: "Close",
    resize: "Resize the run panel",
    starting: "Running the test…",
    startingHelp: "If the test opens a screen, it shows up here. Some tests only check code and never open one.",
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
    videoCleared: "Video deleted to save space, so the step screenshots play in order.",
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
    size: "Device size",
    s: "S",
    m: "M",
    l: "L",
    fit: "Fit",
    sHint: "Small",
    mHint: "Medium",
    lHint: "Large",
    fitHint: "As tall as the panel",
    resizeDevice: "Resize the device",
    focus: "Focus on the device (F)",
    unfocus: "Show the steps (F or Esc)",
    popOut: "Pop out (O)",
    popTitle: "{screen}, large",
    closePop: "Close (Esc)",
    stepOf: "Step {n} of {total}",
    poppedNote: "Shown in the pop-out",
    tested: "Tested {code}",
    testedDirty: "Tested {code} + uncommitted changes",
    photo: "A photo of this page from {when}, not this run",
    noPicture: "This run left no picture of the screen.",
  },
  ko: {
    running: "실행 중",
    passed: "통과",
    failed: "실패",
    stopped: "중단됨",
    close: "닫기",
    resize: "실행 화면 너비 바꾸기",
    starting: "테스트를 실행하는 중…",
    startingHelp: "테스트가 화면을 열면 여기 보여요. 화면을 열지 않고 코드만 확인하는 테스트도 있어요.",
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
    videoCleared: "공간 확보로 영상 삭제됨 · 단계 스크린샷 차례로 재생",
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
    size: "기기 화면 크기",
    s: "S",
    m: "M",
    l: "L",
    fit: "맞춤",
    sHint: "작게",
    mHint: "보통",
    lHint: "크게",
    fitHint: "패널 높이에 맞춤",
    resizeDevice: "기기 화면 크기 바꾸기",
    focus: "기기 화면만 크게 (F)",
    unfocus: "단계 다시 보기 (F, Esc)",
    popOut: "따로 띄우기 (O)",
    popTitle: "{screen} 크게 보기",
    closePop: "닫기 (Esc)",
    stepOf: "{total}단계 중 {n}단계",
    poppedNote: "크게 보는 중",
    tested: "점검한 코드 {code}",
    testedDirty: "점검한 코드 {code} + 커밋 안 한 변경",
    photo: "이번 실행이 아니라 {when}에 찍은 실제 화면",
    noPicture: "이 실행은 화면 사진을 남기지 않았어요.",
  },
};

type Layer = { id: number; src: string; ready: boolean };

/**
 * The app's screen as frames: each new picture fades in over the last one once it has loaded, so nothing blanks
 * between steps or screens. With no picture yet it keeps the last one under `overlay`.
 */
const lastFrame: { src: string | null; at: number; w: number; h: number } = { src: null, at: 0, w: 0, h: 0 };
const FRAME_KEPT_MS = 10_000;

/** Sizes the device box to the picture's shape, so it fills the stage at any size without bars. */
function setAspect(el: HTMLElement | null, w: number, h: number) {
  if (!el || !w || !h) return;
  el.style.setProperty("--frame-aspect", `${w} / ${h}`);
  el.style.setProperty("--frame-ratio", String(w / h));
}

/** Keeps a shown frame for the next Frames, so a remount between screens starts from it. */
function remember(img: HTMLImageElement) {
  if (img.naturalWidth && img.naturalHeight) Object.assign(lastFrame, { w: img.naturalWidth, h: img.naturalHeight });
  if (!img.src.startsWith("http")) lastFrame.src = img.src;
  lastFrame.at = Date.now();
}

/** Keeps the video's last picture the same way, when the panel moves on from a live run. */
function rememberCanvas(canvas: HTMLCanvasElement) {
  if (!canvas.width || !canvas.height) return;
  Object.assign(lastFrame, { w: canvas.width, h: canvas.height });
  lastFrame.src = canvas.toDataURL("image/jpeg", 0.8);
  lastFrame.at = Date.now();
}

function keptFrame(): Layer[] {
  return lastFrame.src && Date.now() - lastFrame.at < FRAME_KEPT_MS ? [{ id: 0, src: lastFrame.src, ready: true }] : [];
}

function touchFrame() {
  lastFrame.at = Date.now();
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
        setAspect(box.current, w, h);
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
    remember(img);
    setAspect(box.current, lastFrame.w, lastFrame.h);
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
        setAspect(el, lastFrame.w, lastFrame.h);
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

function PagePhoto({ repo, screen, at }: { repo: string; screen: string; at: number }) {
  const t = useT(text);
  return (
    <figure className={styles.photo}>
      <ScreenPhoto repo={repo} screen={screen} at={at} full className={styles.photoImg} alt={t("screen")} />
      <figcaption className={styles.meta}>{t("photo", { when: ago(at) })}</figcaption>
    </figure>
  );
}

/** A finished run played back: its recording, or its step screenshots one after another. */
function Replay({ repo, run }: { repo: string; run: MapRun }) {
  const t = useT(text);
  const video = useQuery({ queryKey: ["runFile", repo, run.id, run.video], queryFn: () => call("map.run_file", { repo, run: run.id, name: run.video ?? "" }), enabled: Boolean(run.video), staleTime: Infinity });
  const shots = shotIndexes(run);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  const recorded = Boolean(run.video) && !video.isError;
  useEffect(() => {
    if (recorded || !playing || shots.length < 2) return;
    const id = window.setInterval(() => setFrame((f) => (f + 1) % shots.length), 1400);
    return () => window.clearInterval(id);
  }, [recorded, playing, shots.length]);
  if (recorded) {
    if (!video.data) return <div className={styles.waiting}>{t("loading")}</div>;
    return <video className={styles.screen} src={video.data} controls autoPlay muted playsInline aria-label={t("replay")} />;
  }
  const at = shots[frame % Math.max(1, shots.length)];
  const step = at !== undefined ? run.steps[at] : undefined;
  if (!step?.screenshot) return null;
  return (
    <div className={styles.flip}>
      <span className={styles.flipShot} data-backdrop="">
        <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.screen} alt={step.name} />
      </span>
      <span className={styles.flipBar}>
        <Button kind="ghost" onClick={() => setPlaying(!playing)}>
          {playing ? t("pause") : t("play")}
        </Button>
        <span className={styles.meta}>{run.video_cleared || video.isError ? t("videoCleared") : t("noVideo")}</span>
      </span>
    </div>
  );
}

function Row({ row, rail, onOpen }: { row: LiveRow; rail: boolean; onOpen: (i: number) => void }) {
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
        <button className={`${styles.row} ${styles.rowButton}`} onClick={() => onOpen(i)} aria-label={t("open", { name })} title={rail ? name : undefined}>
          {body}
        </button>
      </li>
    );
  }
  return (
    <li ref={ref} className={styles.row} aria-current={row.state === "now" ? "step" : undefined} title={rail ? name : undefined}>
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

/** Drags the line under the device to make it taller or shorter; ↑ and ↓ step it. */
function StageHandle({ repo, device }: { repo: string; device: RefObject<HTMLDivElement | null> }) {
  const t = useT(text);
  const size = useRunViewer((s) => s.sizes[repo] ?? "m");
  const setSize = useRunViewer((s) => s.setSize);
  const start = useRef<{ y: number; h: number; max: number } | null>(null);
  const height = () => device.current?.getBoundingClientRect().height ?? QUICK_SIZES.m;
  const most = () => {
    const panel = device.current?.closest("aside");
    return panel ? Math.max(STAGE_MIN, panel.clientHeight - 96) : STAGE_MAX;
  };
  const now = typeof size === "number" ? size : size === "fit" ? undefined : QUICK_SIZES[size];
  return (
    <div
      role="separator"
      aria-orientation="horizontal"
      aria-label={t("resizeDevice")}
      aria-valuenow={now}
      aria-valuemin={STAGE_MIN}
      tabIndex={0}
      className={styles.stageHandle}
      onPointerDown={(e) => {
        start.current = { y: e.clientY, h: height(), max: most() };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const from = start.current;
        if (from) setSize(repo, clampStage(Math.min(from.max, from.h + e.clientY - from.y)));
      }}
      onPointerUp={() => (start.current = null)}
      onKeyDown={(e) => {
        if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
        e.preventDefault();
        setSize(repo, clampStage(Math.min(most(), height() + (e.key === "ArrowDown" ? 24 : -24))));
      }}
    />
  );
}

const SIZE_KEYS = ["s", "m", "l", "fit"] as const;

/** Quick sizes, focus and pop-out, under the device. */
function DeviceBar({ repo, popButton }: { repo: string; popButton: RefObject<HTMLButtonElement | null> }) {
  const t = useT(text);
  const size = useRunViewer((s) => s.sizes[repo] ?? "m");
  const setSize = useRunViewer((s) => s.setSize);
  const focus = useRunViewer((s) => s.focus);
  const setFocus = useRunViewer((s) => s.setFocus);
  const setPopped = useRunViewer((s) => s.setPopped);
  const picked = quickSizeOf(size);
  return (
    <div className={styles.bar}>
      {!focus && (
        <span role="radiogroup" aria-label={t("size")} className={styles.segment}>
          {SIZE_KEYS.map((k) => (
            <button key={k} type="button" role="radio" aria-checked={picked === k} title={t(`${k}Hint`)} className={picked === k ? styles.segOn : styles.seg} onClick={() => setSize(repo, k)}>
              {t(k)}
            </button>
          ))}
        </span>
      )}
      <span className={styles.barActions}>
        <Button kind="ghost" aria-pressed={focus} aria-label={focus ? t("unfocus") : t("focus")} title={focus ? t("unfocus") : t("focus")} onClick={() => setFocus(!focus)}>
          <Icon name={focus ? "collapse" : "expand"} size={14} />
        </Button>
        <Button ref={popButton} kind="ghost" aria-label={t("popOut")} title={t("popOut")} onClick={() => setPopped(true)}>
          <Icon name="popOut" size={14} />
        </Button>
      </span>
    </div>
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
  photo = null,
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
  /** When the screen was last photographed in the running app. */
  photo?: number | null;
}) {
  const t = useT(text);
  const screen = useRunViewer((s) => s.screen);
  const chosen = useRunViewer((s) => s.run);
  const width = useRunViewer((s) => s.width);
  const follow = useRunViewer((s) => s.follow);
  const setFollow = useRunViewer((s) => s.setFollow);
  const close = useRunViewer((s) => s.close);
  const size = useRunViewer((s) => s.sizes[repo] ?? "m");
  const focus = useRunViewer((s) => s.focus);
  const setFocus = useRunViewer((s) => s.setFocus);
  const popped = useRunViewer((s) => s.popped);
  const setPopped = useRunViewer((s) => s.setPopped);
  const device = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const popButton = useRef<HTMLButtonElement>(null);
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
  const stageHeight = typeof size === "number" ? size : size === "fit" ? null : QUICK_SIZES[size];
  useEffect(() => {
    if (stageHeight !== null) device.current?.style.setProperty("--stage-h", `${stageHeight}px`);
  });
  const wasPopped = useRef(false);
  useEffect(() => {
    if (popped) stage.current?.querySelector<HTMLElement>("[data-pop-close]")?.focus();
    else if (wasPopped.current) popButton.current?.focus();
    wasPopped.current = popped;
  }, [popped]);
  const data = runs.data?.[0]?.screen === screen || !runs.isPlaceholderData ? runs.data : undefined;
  const newest = data?.[0];
  const run = data?.find((r) => r.id === chosen) ?? newest;
  const waitingForRun = expectRun && chosen === null && (!newest || newest.finished_ms !== null);
  const state = run && !waitingForRun ? outcome(run) : null;
  const running = waitingForRun || state === "running";
  const source = useLiveSource(repo, running ? run : undefined, state === "running");
  const opened = openedAt && openedAt.run === run?.id ? openedAt.step : null;
  const setOpened = (step: number | null) => setOpenedAt(step === null || !run ? null : { run: run.id, step });

  const shown = Boolean(screen && (run || expectRun));
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || typing(e.target) || opened !== null || document.querySelector("dialog[open]")) return;
      if (e.key === "Escape" && (popped || focus)) {
        e.preventDefault();
        if (popped) setPopped(false);
        else setFocus(false);
        return;
      }
      if (e.code === "KeyP" && followable) {
        e.preventDefault();
        setFollow(!follow);
      }
      if (e.code === "KeyF" && shown && !popped) {
        e.preventDefault();
        setFocus(!focus);
      }
      if (e.code === "KeyO" && shown) {
        e.preventDefault();
        setPopped(!popped);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [followable, follow, setFollow, opened, shown, focus, setFocus, popped, setPopped]);

  if (!screen) return null;
  const rows = run && !waitingForRun ? liveRows(run) : [];
  const done = run?.steps.length ?? 0;
  const currentAt = rows.findIndex((r) => r.state === "now");
  const shownAt = currentAt >= 0 ? currentAt : rows.length - 1;
  const current = shownAt >= 0 && rows[shownAt] ? { n: shownAt + 1, name: rows[shownAt].step.name || rows[shownAt].step.id } : null;
  return (
    <aside
      ref={panel}
      className={styles.panel}
      aria-label={screenName}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || opened !== null || e.defaultPrevented) return;
        e.preventDefault();
        if (popped) setPopped(false);
        else if (focus) setFocus(false);
        else close(followKey ?? null);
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
          {run?.tested && !waitingForRun && (
            <span className={`${styles.meta} ${styles.tested}`} title={run.tested.commit}>
              {t(run.tested.dirty ? "testedDirty" : "tested", { code: testedCode(run.tested) })}
            </span>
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
          <div className={styles.body} data-fit={stageHeight === null ? "" : undefined} data-focus={focus ? "" : undefined}>
            <div ref={device} className={styles.device}>
              {popped && <span className={styles.poppedNote}>{t("poppedNote")}</span>}
              <div
                ref={stage}
                className={styles.stage}
                data-pop={popped ? "" : undefined}
                role={popped ? "dialog" : undefined}
                aria-modal={popped || undefined}
                aria-label={popped ? t("popTitle", { screen: screenName }) : undefined}
                onClick={(e) => {
                  if (popped && (e.target === e.currentTarget || (e.target as HTMLElement).dataset.backdrop !== undefined)) setPopped(false);
                }}
                onKeyDown={(e) => {
                  if (!popped || e.key !== "Tab") return;
                  const all = [...e.currentTarget.querySelectorAll<HTMLElement>("button, video, [tabindex]")];
                  const at = all.indexOf(document.activeElement as HTMLElement);
                  const to = all[(at + (e.shiftKey ? -1 : 1) + all.length) % all.length];
                  if (!to) return;
                  e.preventDefault();
                  to.focus();
                }}
              >
                <div className={styles.screenBox} data-backdrop="">
                  {paused && !(state === "running") ? (
                    <Frames src={null} video={null} overlay={t("pausedState")} help={t("pausedHelp")} />
                  ) : running ? (
                    photo !== null && !source.src && !source.video && !waitingForRun ? (
                      <PagePhoto repo={repo} screen={screen} at={photo} />
                    ) : (
                    <Frames src={source.src} video={source.video} overlay={waitingForRun ? t("startingScreen", { screen: screenName }) : null} onBroken={source.broken} />
                    )
                  ) : (
                    run &&
                    (run.video || shotIndexes(run).length > 0 ? (
                      <Replay key={run.id} repo={repo} run={run} />
                    ) : photo !== null ? (
                      <PagePhoto repo={repo} screen={screen} at={photo} />
                    ) : (
                      <p className={styles.waiting}>{t("noPicture")}</p>
                    ))
                  )}
                </div>
                {popped && (
                  <div className={styles.caption}>
                    <span className={styles.captionText} role="status">
                      <span className={styles.name}>{screenName}</span>
                      <span className={styles.meta}>
                        {paused ? (
                          <span className={`${styles.status} ${styles.paused}`}>{t("pausedState")}</span>
                        ) : (
                          <span className={`${styles.status} ${styles[state ?? "running"]}`}>{t(state ?? "running")}</span>
                        )}
                        {current && ` · ${t("stepOf", { n: current.n, total: rows.length })} · ${current.name}`}
                      </span>
                    </span>
                    <Button kind="ghost" data-pop-close="" aria-label={t("closePop")} title={t("closePop")} onClick={() => setPopped(false)}>
                      <Icon name="x" />
                    </Button>
                  </div>
                )}
              </div>
            </div>
            <DeviceBar repo={repo} popButton={popButton} />
            {!focus && <StageHandle repo={repo} device={device} />}
            <ol key={waitingForRun ? "wait" : run?.id} className={styles.rows} data-rail={focus ? "" : undefined} data-live={state === "running" ? "" : undefined} aria-label={t("steps")}>
              {rows.map((r, i) => (
                <Row key={`${r.step.journey}/${r.step.id}/${i}`} row={r} rail={focus} onOpen={setOpened} />
              ))}
            </ol>
          </div>
        </>
      )}
      {run && opened !== null && <StepViewer repo={repo} run={run} start={opened} onClose={() => setOpened(null)} onSent={onSent} />}
    </aside>
  );
}
