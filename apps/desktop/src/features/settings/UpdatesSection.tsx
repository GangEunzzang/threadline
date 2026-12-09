import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { relativeTime } from "../../shared/time";
import { useUpdate, type UpdateChannel, type UpdateMode } from "../../shared/update";
import styles from "./Settings.module.css";

const text: Dict<
  | "updates" | "current" | "checkNow" | "checking" | "upToDate" | "available" | "checked" | "neverChecked"
  | "when" | "whenMeta" | "auto" | "ask" | "off" | "channel" | "channelMeta" | "stable" | "beta" | "source" | "sourceMeta"
> = {
  en: {
    updates: "Updates",
    current: "Threadline {version}",
    checkNow: "Check now",
    checking: "Checking…",
    upToDate: "Up to date",
    available: "{version} is ready",
    checked: "checked {when}",
    neverChecked: "not checked yet",
    when: "Install updates",
    whenMeta: "Updates never start while an agent or a journey run is working; they wait for it to finish.",
    auto: "Automatically",
    ask: "Ask first",
    off: "Off",
    channel: "Channel",
    channelMeta: "Beta gets new versions first, before they reach Stable.",
    stable: "Stable",
    beta: "Beta",
    source: "Built from source",
    sourceMeta: "Updates come from new commits on main in {path}. Update rebuilds there and restarts.",
  },
  ko: {
    updates: "업데이트",
    current: "Threadline {version}",
    checkNow: "지금 확인",
    checking: "확인하는 중…",
    upToDate: "최신 버전이에요",
    available: "{version} 이 나왔어요",
    checked: "{when} 확인",
    neverChecked: "아직 확인 안 함",
    when: "업데이트 설치",
    whenMeta: "에이전트나 사용 흐름 실행이 돌고 있으면 끝날 때까지 기다렸다가 업데이트해요.",
    auto: "자동",
    ask: "먼저 묻기",
    off: "끄기",
    channel: "채널",
    channelMeta: "베타는 새 버전을 안정판보다 먼저 받아요.",
    stable: "안정판",
    beta: "베타",
    source: "소스에서 빌드됨",
    sourceMeta: "{path} 의 main 에 새 커밋이 생기면 거기서 다시 빌드하고 재시작해요.",
  },
};

export function UpdatesSection() {
  const t = useT(text);
  const { version, source, prefs, phase, info, checkedAt, setPrefs, check } = useUpdate();
  const status = phase === "checking" ? t("checking") : info?.available ? t("available", { version: info.version }) : checkedAt ? t("upToDate") : t("neverChecked");

  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("updates")}</h2>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("current", { version: version || "—" })}</span>
            <span className={styles.rowMeta}>
              {status}
              {checkedAt ? ` · ${t("checked", { when: relativeTime(checkedAt) })}` : ""}
            </span>
          </span>
          <Button onClick={() => void check(true)} disabled={phase === "checking" || phase === "installing"}>
            {t("checkNow")}
          </Button>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("when")}</span>
            <span className={styles.rowMeta}>{t("whenMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("when")}>
            {(["auto", "ask", "off"] as UpdateMode[]).map((m) => (
              <button key={m} role="radio" aria-checked={prefs.mode === m} className={prefs.mode === m ? styles.segOn : styles.seg} onClick={() => void setPrefs({ mode: m })}>
                {t(m)}
              </button>
            ))}
          </span>
        </div>
        {source ? (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("source")}</span>
              <span className={styles.rowMeta}>{t("sourceMeta", { path: source })}</span>
            </span>
          </div>
        ) : (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("channel")}</span>
              <span className={styles.rowMeta}>{t("channelMeta")}</span>
            </span>
            <span className={styles.segment} role="radiogroup" aria-label={t("channel")}>
              {(["stable", "beta"] as UpdateChannel[]).map((c) => (
                <button key={c} role="radio" aria-checked={prefs.channel === c} className={prefs.channel === c ? styles.segOn : styles.seg} onClick={() => void setPrefs({ channel: c })}>
                  {t(c)}
                </button>
              ))}
            </span>
          </div>
        )}
      </div>
    </section>
  );
}
