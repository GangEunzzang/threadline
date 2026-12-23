import type { LimitWindow, UsageReport } from "@threadline/api-client";
import { useT, type Dict, type T } from "../../shared/i18n";
import { ago, resetTime } from "../../shared/time";
import styles from "./Usage.module.css";
import { headline, level, notStarted, percent } from "./usage";

const text: Dict<
  | "fiveHour" | "weekly" | "weeklyOf" | "other" | "resets" | "notStarted" | "apiKey" | "signedOutClaude" | "signedOutCodex" | "expiredClaude" | "expiredCodex"
  | "denied" | "unavailable" | "unavailableWhy" | "fromRun" | "checked" | "stale" | "limit" | "popTitle" | "chipLabel" | "full"
> = {
  en: {
    fiveHour: "5-hour",
    weekly: "Weekly",
    weeklyOf: "Weekly · {model}",
    other: "{days}-day",
    resets: "resets {time}",
    notStarted: "No use in this window yet",
    apiKey: "Limits aren’t available for API-key sign-in.",
    signedOutClaude: "Not signed in.",
    signedOutCodex: "Not signed in.",
    expiredClaude: "Sign-in expired.",
    expiredCodex: "Sign-in expired.",
    denied: "macOS didn’t allow reading the sign-in from the keychain. Allow it, then refresh.",
    unavailable: "Couldn’t reach the account.",
    unavailableWhy: "Couldn’t reach the account · {why}",
    fromRun: "From the last run · {when}",
    checked: "Checked {when}",
    stale: "Couldn’t refresh · {why}",
    limit: "limit",
    popTitle: "{agent} plan limits",
    chipLabel: "{agent} limits: {list}",
    full: "Limit reached",
  },
  ko: {
    fiveHour: "5시간",
    weekly: "주간",
    weeklyOf: "주간 · {model}",
    other: "{days}일",
    resets: "{time} 초기화",
    notStarted: "이번 구간에는 아직 안 썼어요",
    apiKey: "API 키 로그인은 한도 확인 불가",
    signedOutClaude: "로그인 안 됨",
    signedOutCodex: "로그인 안 됨",
    expiredClaude: "로그인 만료",
    expiredCodex: "로그인 만료",
    denied: "키체인 접근 거부 · 허용 후 새로고침",
    unavailable: "계정 연결 실패",
    unavailableWhy: "계정 연결 실패 · {why}",
    fromRun: "마지막 실행 기준 · {when}",
    checked: "{when} 확인",
    stale: "새로고침 실패 · {why}",
    limit: "한도",
    popTitle: "{agent} 사용 한도",
    chipLabel: "{agent} 한도: {list}",
    full: "한도 도달",
  },
};

type Text = T<keyof (typeof text)["en"]>;

function windowName(t: Text, w: LimitWindow): string {
  if (w.kind === "five_hour") return t("fiveHour");
  if (w.kind === "weekly") return w.scope ? t("weeklyOf", { model: w.scope }) : t("weekly");
  return t("other", { days: Math.round(w.minutes / 1440) });
}

function Bar({ w, t }: { w: LimitWindow; t: Text }) {
  const name = windowName(t, w);
  const idle = w.kind === "five_hour" && notStarted(w);
  const tone = level(w.used_percent);
  const when = w.resets_ms != null ? t("resets", { time: resetTime(w.resets_ms) }) : idle ? t("notStarted") : "";
  return (
    <div className={styles.window}>
      <div className={styles.windowHead}>
        <span className={styles.windowName}>{name}</span>
        <span className={tone === "full" ? styles.pctFull : tone === "high" ? styles.pctHigh : styles.pct}>{percent(w.used_percent)}</span>
      </div>
      <progress className={`${styles.bar} ${tone === "full" ? styles.barFull : tone === "high" ? styles.barHigh : ""}`} max={100} value={w.used_percent} aria-label={`${name} ${percent(w.used_percent)}`} />
      <span className={styles.resets}>{when}</span>
    </div>
  );
}

/** One agent's plan limits, or what keeps them from showing. */
export function AgentLimits({ agent, report, loading }: { agent: string; report: UsageReport | undefined; loading: boolean }) {
  const t = useT(text);
  if (!report) {
    if (!loading) return null;
    return (
      <div className={styles.windows} aria-hidden>
        <div className={styles.skeleton} />
        <div className={styles.skeleton} />
      </div>
    );
  }
  const codex = agent === "codex";
  const problem =
    report.status === "api_key"
      ? t("apiKey")
      : report.status === "signed_out"
        ? t(codex ? "signedOutCodex" : "signedOutClaude")
        : report.status === "expired"
          ? t(codex ? "expiredCodex" : "expiredClaude")
          : report.status === "keychain_denied"
            ? t("denied")
            : report.status === "unavailable"
              ? report.detail
                ? t("unavailableWhy", { why: report.detail })
                : t("unavailable")
              : null;
  if (problem) return <p className={report.status === "api_key" ? styles.note : styles.problem}>{problem}</p>;
  return (
    <>
      <div className={styles.windows}>
        {report.windows.map((w) => (
          <Bar key={`${w.kind}-${w.scope ?? ""}-${w.minutes}`} w={w} t={t} />
        ))}
      </div>
      <span className={styles.meta}>
        {report.detail ? t("stale", { why: report.detail }) : report.source === "last_run" ? t("fromRun", { when: ago(report.checked_ms) }) : t("checked", { when: ago(report.checked_ms) })}
      </span>
    </>
  );
}

/**
 * The agent's plan limits beside Send: each percent with the name of its window, never a bare number, and the bars with
 * their reset times on hover and focus. Nothing when there is no reading.
 */
export function LimitsChip({ agent, label, report }: { agent: string; label: string; report: UsageReport | undefined }) {
  const t = useT(text);
  const windows = headline(report).filter((w) => !(w.kind === "five_hour" && notStarted(w)));
  if (windows.length === 0) return null;
  const worst = Math.max(...windows.map((w) => w.used_percent));
  const tone = level(worst);
  const describe = (w: LimitWindow) => `${windowName(t, w)} ${percent(w.used_percent)}${w.resets_ms != null ? ` · ${t("resets", { time: resetTime(w.resets_ms) })}` : ""}`;
  const full = tone === "full" ? `${t("full")} · ` : "";
  const at = windows.findIndex((x) => x.used_percent === worst);
  return (
    <span className={styles.chipWrap}>
      <button type="button" className={`${styles.chip} ${tone === "full" ? styles.chipFull : tone === "high" ? styles.chipHigh : ""}`} aria-label={t("chipLabel", { agent: label, list: windows.map(describe).join(", ") })} data-agent={agent}>
        {full}
        {windows.map((w, i) => (
          <span key={`${w.kind}-${w.minutes}`} className={i === at ? undefined : styles.chipRest}>
            {i > at && " · "}
            {windowName(t, w)} {i === at && <span className={styles.chipWord}>{t("limit")} </span>}
            {percent(w.used_percent)}
            {i < at && " · "}
          </span>
        ))}
      </button>
      <span className={styles.chipPop} role="tooltip">
        <span className={styles.chipPopTitle}>{t("popTitle", { agent: label })}</span>
        <AgentLimits agent={agent} report={report} loading={false} />
      </span>
    </span>
  );
}
