import type { BrowserLogEntry, DeviceCmd, DeviceFrame, DeviceInfo, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState, type FormEvent, type KeyboardEvent, type PointerEvent } from "react";
import { BlockerCards, type QuietLook } from "../../entities/blocker";
import { useT, type Dict } from "../../shared/i18n";
import { playDeviceVideo } from "../../shared/deviceVideo";
import { Notice } from "../../shared/Notice";
import { nextFrame, sendInput, useDevice, useDeviceControl, useDeviceRun } from "./api";
import { bezelRadius, bootTarget, clock, driver, gesture, keyInput, recent, toScreen, verb, type LogVerb, type Point } from "./model";
import styles from "./Device.module.css";

const text: Dict<
  | "title" | "sub" | "simulator" | "emulator" | "real" | "agentDriving" | "youDriving" | "idle" | "takeOver" | "handBack" | "youHint"
  | "pickTitle" | "attach" | "attaching" | "off" | "booted" | "devices" | "detach" | "home" | "lock" | "back" | "recents" | "volDown" | "volUp" | "rotate" | "rotateOff"
  | "screenshot" | "record" | "recording" | "openUrl" | "open" | "typeText" | "send" | "install" | "pictureLabel" | "waitingPicture" | "activity" | "noActivity"
  | "agent" | "you" | "failed" | "saved" | "buttons" | "lookOnly" | "boot" | "needInput"
> = {
  en: {
    title: "Device",
    sub: "A simulator, emulator or Android device you share with agents",
    simulator: "Simulator",
    emulator: "Emulator",
    real: "Device",
    agentDriving: "An agent is driving",
    youDriving: "You are driving",
    idle: "Agents can drive this device",
    takeOver: "Take over",
    handBack: "Hand back",
    youHint: "Agents wait while you drive. Hand back when you are done.",
    pickTitle: "Running now",
    attach: "Attach",
    attaching: "Attaching…",
    off: "Off",
    booted: "Running",
    devices: "Devices",
    detach: "Detach",
    home: "Home",
    lock: "Lock",
    back: "Back",
    recents: "Recents",
    volDown: "Volume down",
    volUp: "Volume up",
    rotate: "Rotate",
    rotateOff: "A simulator can’t be turned from here; turn it in the Simulator app",
    screenshot: "Screenshot",
    record: "Record 5 s",
    recording: "Recording…",
    openUrl: "Address or app link",
    open: "Open",
    typeText: "Text to type",
    send: "Type",
    install: "Install {name}",
    pictureLabel: "The device’s screen. Click to tap, hold to long-press, drag to swipe, and type on it",
    waitingPicture: "Waiting for the first picture…",
    activity: "Activity",
    noActivity: "Nothing yet. Taps, typing and what agents do show up here.",
    agent: "Agent",
    you: "You",
    failed: "Failed",
    saved: "Saved to {path}",
    buttons: "Device buttons",
    lookOnly: "You can look, but taps and typing need idb.",
    boot: "Boot",
    needInput: "Needs idb, which isn’t installed",
  },
  ko: {
    title: "기기",
    sub: "에이전트와 같이 쓰는 시뮬레이터, 에뮬레이터, Android 기기",
    simulator: "시뮬레이터",
    emulator: "에뮬레이터",
    real: "기기",
    agentDriving: "에이전트가 조작 중",
    youDriving: "내가 조작 중",
    idle: "에이전트가 조작할 수 있어요",
    takeOver: "넘겨받기",
    handBack: "돌려주기",
    youHint: "내가 조작하는 동안 에이전트는 기다려요. 끝나면 돌려주세요.",
    pickTitle: "지금 켜져 있음",
    attach: "연결",
    attaching: "연결하는 중…",
    off: "꺼짐",
    booted: "켜짐",
    devices: "기기",
    detach: "연결 해제",
    home: "홈",
    lock: "잠금",
    back: "뒤로",
    recents: "최근 앱",
    volDown: "볼륨 작게",
    volUp: "볼륨 크게",
    rotate: "회전",
    rotateOff: "시뮬레이터는 여기서 돌릴 수 없어요. Simulator 앱에서 돌려 주세요.",
    screenshot: "스크린샷",
    record: "5초 녹화",
    recording: "녹화 중…",
    openUrl: "주소 또는 앱 링크",
    open: "열기",
    typeText: "입력할 글자",
    send: "입력",
    install: "{name} 설치",
    pictureLabel: "기기 화면. 클릭은 탭, 길게 누르면 롱프레스, 끌면 스와이프, 키보드로 입력",
    waitingPicture: "첫 화면을 기다리는 중…",
    activity: "활동",
    noActivity: "아직 없어요. 탭, 입력, 에이전트가 한 일이 여기에 쌓여요.",
    agent: "에이전트",
    you: "나",
    failed: "실패",
    saved: "{path}에 저장",
    buttons: "기기 버튼",
    lookOnly: "화면은 볼 수 있지만, 탭과 입력은 idb를 설치해야 쓸 수 있어요.",
    boot: "켜기",
    needInput: "idb를 설치해야 쓸 수 있어요",
  },
};

const verbs: Dict<LogVerb> = {
  en: {
    attach: "Attached",
    detach: "Detached",
    tap: "Tapped",
    long_press: "Pressed and held",
    swipe: "Swiped",
    pinch: "Pinched",
    type: "Typed",
    button: "Pressed",
    rotate: "Turned to",
    open_url: "Opened",
    install: "Installed",
    launch: "Started",
    screenshot: "Took a screenshot",
    record: "Recorded",
    wait: "Waited for",
    take_over: "Took over",
    hand_back: "Handed back to agents",
    other: "Did",
  },
  ko: {
    attach: "연결",
    detach: "연결 해제",
    tap: "탭",
    long_press: "길게 누름",
    swipe: "스와이프",
    pinch: "핀치",
    type: "입력",
    button: "버튼",
    rotate: "회전",
    open_url: "열기",
    install: "설치",
    launch: "실행",
    screenshot: "스크린샷",
    record: "녹화",
    wait: "기다림",
    take_over: "넘겨받음",
    hand_back: "에이전트에게 돌려줌",
    other: "실행",
  },
};

function useFrames(repo: string, id: string, device: string | null) {
  const [frame, setFrame] = useState<{ device: string; frame: DeviceFrame } | null>(null);
  useEffect(() => {
    if (!device) return;
    let stop = false;
    let seq = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = async () => {
      try {
        const f = await nextFrame(repo, id, seq);
        if (stop) return;
        if (f) {
          seq = f.seq;
          setFrame({ device, frame: f });
        }
      } catch {
        // The device went away between polls; the state query shows that.
      }
      if (!stop) timer = setTimeout(() => void tick(), 200);
    };
    void tick();
    return () => {
      stop = true;
      if (timer) clearTimeout(timer);
    };
  }, [repo, id, device]);
  return device && frame?.device === device ? frame.frame : null;
}

function LogRow({ e }: { e: BrowserLogEntry }) {
  const t = useT(text);
  const v = useT(verbs);
  return (
    <li className={styles.row}>
      <span className={styles.time}>{clock(e.at_ms)}</span>
      <span className={styles.by}>{e.by === "agent" ? t("agent") : t("you")}</span>
      <span className={styles.what}>
        {v(verb(e))}
        {e.target && <span className={styles.target}> {e.target}</span>}
        {e.detail && <span className={styles.detail}> · {e.detail}</span>}
      </span>
      {!e.ok && (
        <span className={styles.failed} title={t("failed")} aria-label={t("failed")}>
          <Icon name="x" size={12} />
        </span>
      )}
    </li>
  );
}

type ScreenProps = {
  frame: DeviceFrame | null;
  /** The device's screen as video; pictures show until it plays, and again when it can't. */
  video: string | null;
  ios: boolean;
  who: string;
  canInput: boolean;
  label: string;
  waiting: string;
  onInput: (i: ReturnType<typeof gesture>) => void;
};

function Screen({ frame, video, ios, who, canInput, label, waiting, onInput }: ScreenProps) {
  const body = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const down = useRef<{ at: Point; t: number } | null>(null);
  const [broken, setBroken] = useState<string | null>(null);
  const [playing, setPlaying] = useState<{ url: string; w: number; h: number } | null>(null);
  const url = video && broken !== video ? video : null;
  useEffect(() => {
    const el = canvas.current;
    if (!url || !el) return;
    const playback = playDeviceVideo(url, el, {
      frame: (w, h) => setPlaying((now) => (now?.url === url && now.w === w && now.h === h ? now : { url, w, h })),
      broken: () => setBroken(url),
    });
    return () => playback.stop();
  }, [url]);
  const live = url && playing?.url === url ? playing : null;
  const [w, h] = live ? [live.w, live.h] : [frame?.width ?? 0, frame?.height ?? 0];
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || !w || !h) return;
    el.style.setProperty("--ratio", String(w / h));
    el.style.setProperty("--round", String(bezelRadius(w, h, ios)));
  }, [w, h, ios]);
  const press = (e: PointerEvent<HTMLElement>) => {
    const p = toScreen(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect());
    if (!p || !canInput) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.focus();
    down.current = { at: p, t: performance.now() };
  };
  const release = (e: PointerEvent<HTMLElement>) => {
    const from = down.current;
    down.current = null;
    if (!from) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const clamp = (n: number) => Math.min(1, Math.max(0, n));
    const to = { x: clamp((e.clientX - rect.left) / rect.width), y: clamp((e.clientY - rect.top) / rect.height) };
    onInput(gesture(from.at, to, performance.now() - from.t));
  };
  const key = (e: KeyboardEvent<HTMLElement>) => {
    if (e.nativeEvent.isComposing || !canInput) return;
    const k = keyInput(e);
    if (!k) return;
    e.preventDefault();
    onInput(k);
  };
  const hands = { tabIndex: 0, onPointerDown: press, onPointerUp: release, onPointerCancel: () => (down.current = null), onKeyDown: key };
  const look = canInput ? styles.picture : styles.pictureLook;
  return (
    <div className={styles.stage}>
      {frame || url ? (
        <div ref={body} className={`${styles.body} ${who === "agent" ? styles.bodyAgent : who === "you" ? styles.bodyYou : ""}`} data-landscape={w > h ? "" : undefined} data-video={live ? "" : undefined}>
          {url && <canvas ref={canvas} className={live ? look : styles.hidden} {...(live ? { role: "img", "aria-label": label, title: label, ...hands } : { "aria-hidden": true })} />}
          {!live && frame && <img className={look} src={`data:${frame.mime};base64,${frame.base64}`} alt={label} title={label} draggable={false} data-seq={frame.seq} {...hands} />}
        </div>
      ) : (
        <p className={styles.waiting} role="status">
          {waiting}
        </p>
      )}
    </div>
  );
}

export function DevicePanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const state = useDevice(repo, feature.id);
  const run = useDeviceRun(repo, feature.id);
  const control = useDeviceControl(repo, feature.id);
  const s = state.data;
  const frame = useFrames(repo, feature.id, s?.attached?.id ?? null);
  const [url, setUrl] = useState("");
  const [typed, setTyped] = useState("");
  const [inputError, setInputError] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);

  if (!s) return <div className={styles.panel} />;
  const who = driver(s);
  const busy = run.isPending;
  const kind = (d: DeviceInfo) => (d.platform === "ios" ? t("simulator") : d.simulated ? t("emulator") : t("real"));
  const send = (cmd: DeviceCmd) => run.mutate(cmd);
  const input = (i: Parameters<typeof sendInput>[2]) => {
    sendInput(repo, feature.id, i).then(
      () => setInputError(null),
      (e: unknown) => setInputError(e instanceof Error ? e.message : String(e)),
    );
  };
  const keep = (cmd: DeviceCmd) =>
    run.mutate(cmd, {
      onSuccess: (reply) => {
        const path = (reply.data as { path?: string } | null)?.path;
        if (path) setSaved(path);
      },
    });
  const openUrl = (e: FormEvent) => {
    e.preventDefault();
    if (url.trim()) run.mutate({ cmd: "open_url", url: url.trim() }, { onSuccess: () => setUrl("") });
  };
  const typeText = (e: FormEvent) => {
    e.preventDefault();
    if (typed) run.mutate({ cmd: "type", text: typed }, { onSuccess: () => setTyped("") });
  };

  const d = s.attached;
  const header = (
    <div className={styles.head}>
      <div className={styles.headText}>
        <h2 className={styles.title}>{t("title")}</h2>
        <span className={styles.sub}>{d ? [d.name, d.os, kind(d)].filter(Boolean).join(" · ") : t("sub")}</span>
      </div>
      {d && (
        <div className={styles.control} role="status" aria-live="polite">
          <span className={who === "agent" ? styles.dotAgent : who === "you" ? styles.dotYou : styles.dotIdle} aria-hidden />
          <span className={who === "idle" ? styles.whoIdle : styles.who}>{who === "agent" ? t("agentDriving") : who === "you" ? t("youDriving") : t("idle")}</span>
          {who === "you" ? (
            <Button kind="ghost" onClick={() => control.mutate(false)} disabled={control.isPending}>
              {t("handBack")}
            </Button>
          ) : (
            <Button kind={who === "agent" ? "secondary" : "ghost"} onClick={() => control.mutate(true)} disabled={control.isPending}>
              {t("takeOver")}
            </Button>
          )}
        </div>
      )}
    </div>
  );

  const activity = (
    <section className={styles.activity} aria-label={t("activity")}>
      <h3 className={styles.sectionTitle}>{t("activity")}</h3>
      {s.log.length === 0 ? (
        <p className={styles.empty}>{t("noActivity")}</p>
      ) : (
        <ol className={styles.rows}>
          {recent(s.log).map((e, i) => (
            <LogRow key={`${e.at_ms}-${i}`} e={e} />
          ))}
        </ol>
      )}
    </section>
  );

  const look: QuietLook = {
    icon: "phone",
    tone: (b) => (b.id === "device-none-booted" ? "neutral" : "you"),
    choice: (f) => {
      const target = f.action.kind === "command" ? bootTarget(f.action.command, s.devices) : null;
      return target && { name: target.name, meta: [target.os, target.emulator ? t("emulator") : t("simulator")].filter(Boolean).join(" · "), action: t("boot") };
    },
  };
  const cards = s.needs.length > 0 && (
    <div className={styles.cards}>
      <BlockerCards repo={repo} needs={s.needs} onRetry={() => void state.refetch()} quiet={look} />
    </div>
  );
  const errors = (
    <>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {inputError && <Notice onDismiss={() => setInputError(null)}>{inputError}</Notice>}
    </>
  );

  if (!d) {
    const running = s.devices.filter((x) => x.booted);
    return (
      <div className={styles.panel}>
        {header}
        {cards}
        {running.length > 0 && (
          <section className={styles.pick} aria-label={t("pickTitle")}>
            <h3 className={styles.sectionTitle}>{t("pickTitle")}</h3>
            <ul className={styles.devices}>
              {running.map((x) => (
                <li key={x.id} className={styles.device}>
                  <Icon name="phone" size={14} />
                  <span className={styles.deviceName} title={x.name}>
                    {x.name}
                  </span>
                  <span className={styles.deviceMeta}>{[x.os, kind(x)].filter(Boolean).join(" · ")}</span>
                  <Button kind={running.length === 1 && s.needs.length === 0 ? "primary" : "secondary"} disabled={busy} aria-label={`${t("attach")}: ${x.name}`} onClick={() => send({ cmd: "attach", device: x.id })}>
                    {busy ? t("attaching") : t("attach")}
                  </Button>
                </li>
              ))}
            </ul>
          </section>
        )}
        {errors}
        {activity}
      </div>
    );
  }

  const android = d.platform === "android";
  const press = (name: string, label: string, short = label) => (
    <button key={name} type="button" className={styles.tool} disabled={busy || !s.can.input} aria-label={label} title={!s.can.input ? t("needInput") : short === label ? undefined : label} onClick={() => send({ cmd: "button", name })}>
      {short}
    </button>
  );
  return (
    <div className={styles.panel}>
      {header}
      <div className={styles.toolbar}>
        <span className={styles.group} role="group" aria-label={t("buttons")}>
          {press("home", t("home"))}
          {press("lock", t("lock"))}
          {s.can.back && press("back", t("back"))}
          {s.can.back && press("recents", t("recents"))}
          {s.can.volume && press("volume_down", t("volDown"), "Vol −")}
          {s.can.volume && press("volume_up", t("volUp"), "Vol +")}
        </span>
        <span className={styles.sep} aria-hidden />
        <button type="button" className={styles.tool} disabled={busy || !s.can.rotate} title={s.can.rotate ? undefined : t("rotateOff")} onClick={() => send({ cmd: "rotate", to: null })}>
          <Icon name="rotate" size={13} />
          {t("rotate")}
        </button>
        <button type="button" className={styles.tool} disabled={busy} onClick={() => keep({ cmd: "screenshot", path: null })}>
          <Icon name="image" size={13} />
          {t("screenshot")}
        </button>
        <button type="button" className={styles.tool} disabled={busy} onClick={() => keep({ cmd: "record", path: null, seconds: 5 })}>
          <Icon name="play" size={13} />
          {busy && run.variables?.cmd === "record" ? t("recording") : t("record")}
        </button>
        <span className={styles.grow} />
        <button type="button" className={styles.tool} disabled={busy} onClick={() => send({ cmd: "detach" })}>
          {t("detach")}
        </button>
      </div>
      <div className={styles.fields}>
        <form className={styles.field} onSubmit={openUrl}>
          <input className={styles.input} value={url} placeholder="https://… · myapp://path" aria-label={t("openUrl")} spellCheck={false} onChange={(e) => setUrl(e.target.value)} />
          <Button type="submit" disabled={busy || !url.trim()}>
            {t("open")}
          </Button>
        </form>
        <form className={styles.field} onSubmit={typeText}>
          <input className={styles.input} value={typed} placeholder={t("typeText")} aria-label={t("typeText")} spellCheck={false} disabled={!s.can.input} title={s.can.input ? undefined : t("needInput")} onChange={(e) => setTyped(e.target.value)} />
          <Button type="submit" disabled={busy || !typed || !s.can.input}>
            {t("send")}
          </Button>
        </form>
        {s.builds.slice(0, 2).map((b) => (
          <Button key={b.path} title={b.path} disabled={busy} icon={<Icon name="box" size={13} />} onClick={() => send({ cmd: "install", path: b.path })}>
            {t("install", { name: b.name })}
          </Button>
        ))}
      </div>
      {cards}
      {!s.can.input && !android && <p className={styles.hint}>{t("lookOnly")}</p>}
      {who === "you" && <p className={styles.hint}>{t("youHint")}</p>}
      {saved && (
        <Notice tone="info" onDismiss={() => setSaved(null)}>
          {t("saved", { path: saved })}
        </Notice>
      )}
      {errors}
      <Screen frame={frame} video={s.stream?.kind === "h264" ? s.stream.url : null} ios={!android} who={who} canInput={s.can.input} label={t("pictureLabel")} waiting={t("waitingPicture")} onInput={input} />
      {activity}
    </div>
  );
}
