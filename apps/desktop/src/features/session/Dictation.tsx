import { Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useCallback, useEffect, useRef, useState } from "react";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { afterRelease, dictationLang, PRIVACY_MIC, PRIVACY_SPEECH, useVoicePrefs, voice, type VoiceEvent } from "../../shared/voice";
import styles from "./Dictation.module.css";
import chat from "./Chat.module.css";

const text: Dict<
  | "dictate" | "dictateTitle" | "stopDictate" | "listening" | "starting" | "preparing" | "finishing" | "release" | "tapStop" | "local" | "cancel"
  | "micDenied" | "speechDenied" | "unsupported" | "noMic" | "model" | "unavailable" | "failed" | "openSettings" | "en" | "ko"
> = {
  en: {
    dictate: "Dictate",
    dictateTitle: "Dictate (hold ⌥Space to talk, or tap to start and stop)",
    stopDictate: "Stop dictating",
    listening: "Listening",
    starting: "Starting the microphone…",
    preparing: "Getting the {lang} speech model. First time only.",
    finishing: "Writing it down…",
    release: "Let go to stop · Esc to cancel",
    tapStop: "⌥Space or click to stop · Esc to cancel",
    local: "On this Mac · nothing is uploaded",
    cancel: "Cancel",
    micDenied: "Threadline can't use the microphone. Allow it in System Settings → Privacy & Security → Microphone.",
    speechDenied: "Speech recognition is turned off for Threadline. Allow it in System Settings → Privacy & Security → Speech Recognition.",
    unsupported: "{lang} dictation isn't available on this Mac.",
    noMic: "No microphone found.",
    model: "Couldn't get the speech model. Check the connection and try again.",
    unavailable: "Dictation isn't available in this build of Threadline.",
    failed: "Dictation stopped. {message}",
    openSettings: "Open System Settings",
    en: "English",
    ko: "Korean",
  },
  ko: {
    dictate: "받아쓰기",
    dictateTitle: "받아쓰기 (⌥Space 누른 채 말하기, 짧게 누르면 시작·끝)",
    stopDictate: "받아쓰기 끝내기",
    listening: "듣는 중",
    starting: "마이크 켜는 중…",
    preparing: "{lang} 음성 모델 받는 중 · 처음 한 번만",
    finishing: "글로 옮기는 중…",
    release: "손을 떼면 끝 · Esc 취소",
    tapStop: "⌥Space 또는 클릭으로 끝 · Esc 취소",
    local: "이 Mac에서만 처리 · 업로드 없음",
    cancel: "취소",
    micDenied: "마이크 사용 권한 없음 · 시스템 설정 → 개인정보 보호 및 보안 → 마이크에서 허용",
    speechDenied: "음성 인식 권한 없음 · 시스템 설정 → 개인정보 보호 및 보안 → 음성 인식에서 허용",
    unsupported: "이 Mac에서 {lang} 받아쓰기 불가",
    noMic: "마이크 없음",
    model: "음성 모델을 받지 못함 · 연결 확인 후 다시 시도",
    unavailable: "이 빌드에는 받아쓰기 없음",
    failed: "받아쓰기 중단 · {message}",
    openSettings: "시스템 설정 열기",
    en: "영어",
    ko: "한국어",
  },
};

/** The helper is starting and its session number isn't known yet. */
const STARTING = -1;

type Phase = "idle" | "starting" | "preparing" | "listening" | "finishing";
type Failure = { code: string; message: string };

/** Push-to-talk or tap-to-toggle dictation; the words go to `onWords`, with `send` when a hold ends and the person asked to send on release. */
export function useDictation(onWords: (words: string, send: boolean) => void) {
  const appLang = useLang((s) => s.lang);
  const pref = useVoicePrefs();
  const lang = dictationLang(pref.lang, appLang);
  const [phase, setPhase] = useState<Phase>("idle");
  const [words, setWords] = useState("");
  const [level, setLevel] = useState(0);
  const [error, setError] = useState<Failure | null>(null);
  const [held, setHeld] = useState(false);
  const [seconds, setSeconds] = useState(0);
  const session = useRef<number | null>(null);
  const last = useRef(0);
  const downAt = useRef(0);
  const holding = useRef(false);
  const sendAfter = useRef(false);
  const deliver = useRef(onWords);
  useEffect(() => {
    deliver.current = onWords;
  });

  useEffect(() => {
    let off: (() => void) | null = null;
    let gone = false;
    void voice
      .listen((e: VoiceEvent) => {
        if (session.current === STARTING && e.session > last.current) session.current = e.session;
        if (e.session !== session.current) return;
        last.current = Math.max(last.current, e.session);
        if (e.event === "ready") setPhase((p) => (p === "finishing" ? p : "listening"));
        else if (e.event === "preparing") setPhase("preparing");
        else if (e.event === "level") setLevel(e.value);
        else if (e.event === "partial") setWords(e.text);
        else if (e.event === "final" || e.event === "cancelled" || e.event === "error") {
          session.current = null;
          setPhase("idle");
          setLevel(0);
          setWords("");
          if (e.event === "final") deliver.current(e.text, sendAfter.current);
          if (e.event === "error") setError({ code: e.code, message: e.message ?? "" });
        }
      })
      .then((u) => (gone ? u() : (off = u)))
      .catch(() => undefined);
    return () => {
      gone = true;
      off?.();
      if (session.current !== null) void voice.cancel();
    };
  }, []);

  const live = phase !== "idle";
  useEffect(() => {
    if (!live) return;
    const started = Date.now();
    const tick = setInterval(() => setSeconds(Math.floor((Date.now() - started) / 1000)), 500);
    return () => {
      clearInterval(tick);
      setSeconds(0);
    };
  }, [live]);

  const stop = useCallback((fromHold: boolean) => {
    sendAfter.current = fromHold && useVoicePrefs.getState().sendOnRelease;
    setPhase("finishing");
    void voice.stop();
  }, []);

  const press = useCallback(() => {
    if (session.current !== null) {
      if (!holding.current) stop(false);
      return;
    }
    setError(null);
    setWords("");
    setPhase("starting");
    downAt.current = Date.now();
    holding.current = true;
    setHeld(true);
    session.current = STARTING;
    voice
      .start(lang)
      .then((id) => {
        last.current = Math.max(last.current, id);
        if (session.current === STARTING) session.current = id;
      })
      .catch((e: unknown) => {
        session.current = null;
        setPhase("idle");
        setError({ code: String(e) === "unavailable" ? "unavailable" : "failed", message: String(e) });
      });
  }, [lang, stop]);

  const release = useCallback(() => {
    if (!holding.current) return;
    holding.current = false;
    if (afterRelease(Date.now() - downAt.current) === "keep") {
      setHeld(false);
      return;
    }
    if (session.current !== null) stop(true);
  }, [stop]);

  const cancel = useCallback(() => {
    if (session.current === null) return;
    session.current = null;
    holding.current = false;
    setPhase("idle");
    setWords("");
    void voice.cancel();
  }, []);

  return { phase, words, level, error, held, seconds, lang, press, release, cancel, clearError: () => setError(null), active: live };
}

export type Dictation = ReturnType<typeof useDictation>;

export function VoiceButton({ d }: { d: Dictation }) {
  const t = useT(text);
  return (
    <button
      type="button"
      className={`${chat.attach} ${d.active ? styles.micOn : ""}`}
      aria-label={d.active ? t("stopDictate") : t("dictate")}
      aria-pressed={d.active}
      title={t("dictateTitle")}
      onPointerDown={(e) => {
        e.preventDefault();
        d.press();
      }}
      onPointerUp={() => d.release()}
      onPointerLeave={() => d.release()}
      onKeyDown={(e) => {
        if ((e.key === "Enter" || e.key === " ") && !e.repeat) {
          e.preventDefault();
          d.press();
        }
      }}
      onKeyUp={(e) => {
        if (e.key === "Enter" || e.key === " ") d.release();
      }}
    >
      <Icon name="mic" size={13} />
    </button>
  );
}

const minsecs = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

export function DictationBar({ d }: { d: Dictation }) {
  const t = useT(text);
  const langName = t(d.lang);
  if (d.error && !d.active) {
    const key = ({ mic_denied: "micDenied", speech_denied: "speechDenied", unsupported: "unsupported", no_mic: "noMic", model: "model", unavailable: "unavailable" } as const)[d.error.code as "mic_denied"] ?? "failed";
    const settings = d.error.code === "mic_denied" ? PRIVACY_MIC : d.error.code === "speech_denied" ? PRIVACY_SPEECH : null;
    return (
      <div className={`${styles.bar} ${styles.barError}`} role="alert">
        <Icon name="mic" size={13} />
        <span className={styles.words}>{t(key, { lang: langName, message: d.error.message })}</span>
        {settings && (
          <Button kind="ghost" onClick={() => void openUrl(settings)}>
            {t("openSettings")}
          </Button>
        )}
        <button type="button" className={styles.close} aria-label={t("cancel")} onClick={d.clearError}>
          <Icon name="x" size={12} />
        </button>
      </div>
    );
  }
  if (!d.active) return null;
  const status = d.phase === "starting" ? t("starting") : d.phase === "preparing" ? t("preparing", { lang: langName }) : d.phase === "finishing" ? t("finishing") : null;
  return (
    <div className={styles.live} role="status" aria-live="polite">
      <div className={styles.liveTop}>
        <span className={styles.dot} data-level={Math.min(4, Math.round(d.level * 4))} aria-hidden />
        <span className={styles.time}>{minsecs(d.seconds)}</span>
        <span className={styles.meta}>{d.phase === "finishing" ? t("local") : d.held ? t("release") : t("tapStop")}</span>
        <span className={styles.lang}>{langName}</span>
      </div>
      <p className={d.words ? styles.heard : styles.heardMuted}>{d.words || status || t("listening")}</p>
    </div>
  );
}
