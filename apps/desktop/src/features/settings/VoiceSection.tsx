import { useQuery } from "@tanstack/react-query";
import { Button } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useT, type Dict } from "../../shared/i18n";
import { PRIVACY_MIC, useVoicePrefs, voice, type VoiceLang } from "../../shared/voice";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "lang" | "langMeta" | "auto" | "en" | "ko" | "send" | "sendMeta" | "how" | "howMeta" | "mic" | "micOk" | "micAsk" | "micDenied"
  | "unavailable" | "checking" | "openSettings"
> = {
  en: {
    title: "Voice",
    lang: "Dictation language",
    langMeta: "Auto follows the app language. Words are turned into text on this Mac; nothing is uploaded.",
    auto: "Auto",
    en: "English",
    ko: "한국어",
    send: "Send when I let go",
    sendMeta: "After holding ⌥Space or the microphone button, the message goes out as soon as the words are in.",
    how: "Dictate in the chat",
    howMeta: "Hold ⌥Space or the microphone button and talk; let go to stop. A quick tap starts it, another tap stops it. Esc cancels.",
    mic: "Microphone",
    micOk: "Allowed",
    micAsk: "macOS asks the first time you dictate.",
    micDenied: "Not allowed. Turn it on in System Settings → Privacy & Security → Microphone.",
    unavailable: "Dictation isn't available in this build of Threadline.",
    checking: "Checking…",
    openSettings: "Open System Settings",
  },
  ko: {
    title: "음성",
    lang: "받아쓰기 언어",
    langMeta: "자동은 앱 언어를 따라요. 이 Mac에서 글로 옮기고 어디에도 올리지 않아요.",
    auto: "자동",
    en: "English",
    ko: "한국어",
    send: "손을 떼면 바로 보내기",
    sendMeta: "누른 채 말한 뒤 떼면 글이 들어가자마자 보내요.",
    how: "채팅에서 받아쓰기",
    howMeta: "⌥Space나 마이크 버튼을 누른 채 말하고 떼면 끝나요. 짧게 누르면 시작하고 한 번 더 누르면 끝나며, Esc로 취소해요.",
    mic: "마이크",
    micOk: "허용됨",
    micAsk: "처음 받아쓸 때 macOS가 허용할지 물어봐요.",
    micDenied: "허용되지 않았어요. 시스템 설정의 개인정보 보호 및 보안 → 마이크에서 켜 주세요.",
    unavailable: "이 빌드에는 받아쓰기가 없어요.",
    checking: "확인 중…",
    openSettings: "시스템 설정 열기",
  },
};

export function VoiceSection() {
  const t = useT(text);
  const prefs = useVoicePrefs();
  const status = useQuery({ queryKey: ["voice-status"], queryFn: voice.status, staleTime: 30_000, retry: false });
  const available = status.data?.available ?? true;
  const mic = status.data?.mic;
  const micText = status.isPending ? t("checking") : mic === "authorized" ? t("micOk") : mic === "denied" || mic === "restricted" ? t("micDenied") : t("micAsk");

  return (
    <section className={styles.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("how")}</span>
            <span className={styles.rowMetaWrap}>{status.isError || !available ? t("unavailable") : t("howMeta")}</span>
          </span>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("lang")}</span>
            <span className={styles.rowMetaWrap}>{t("langMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("lang")}>
            {(["auto", "en", "ko"] as VoiceLang[]).map((l) => (
              <button key={l} role="radio" aria-checked={prefs.lang === l} className={prefs.lang === l ? styles.segOn : styles.seg} onClick={() => prefs.set({ lang: l })}>
                {t(l)}
              </button>
            ))}
          </span>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("send")}</span>
            <span className={styles.rowMetaWrap}>{t("sendMeta")}</span>
          </span>
          <button role="switch" aria-checked={prefs.sendOnRelease} aria-label={t("send")} className={prefs.sendOnRelease ? styles.switchOn : styles.switch} onClick={() => prefs.set({ sendOnRelease: !prefs.sendOnRelease })} />
        </div>
        {available && !status.isError && (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("mic")}</span>
              <span className={styles.rowMetaWrap}>{micText}</span>
            </span>
            {(mic === "denied" || mic === "restricted") && (
              <Button kind="ghost" onClick={() => void openUrl(PRIVACY_MIC)}>
                {t("openSettings")}
              </Button>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
