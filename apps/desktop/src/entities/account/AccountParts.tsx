import type { AccountView, LimitWindow } from "@threadline/api-client";
import { useT, type Dict, type T } from "../../shared/i18n";
import { resetTime } from "../../shared/time";
import { level } from "../usage";
import { accountState, binding } from "./accounts";
import styles from "./Account.module.css";

const text: Dict<
  | "fiveHour" | "weekly" | "resets" | "resumes" | "notStarted" | "signedOut" | "waiting" | "used" | "limit" | "signIn" | "noReading" | "meter"
> = {
  en: {
    fiveHour: "5h",
    weekly: "Weekly",
    resets: "{window} · resets {time}",
    resumes: "resumes {time}",
    notStarted: "{window} · not started",
    signedOut: "Signed out",
    waiting: "Waiting for sign-in",
    used: "{window} {percent}% used",
    limit: "limit reached",
    signIn: "Sign in again",
    noReading: "No limits to show",
    meter: "{window} used {percent}%",
  },
  ko: {
    fiveHour: "5시간",
    weekly: "주간",
    resets: "{window} · {time} 초기화",
    resumes: "{time} 재개",
    notStarted: "{window} · 시작 전",
    signedOut: "로그아웃됨",
    waiting: "로그인 대기",
    used: "{window} {percent}% 사용",
    limit: "한도 도달",
    signIn: "다시 로그인",
    noReading: "표시할 한도 없음",
    meter: "{window} {percent}% 사용",
  },
};

function windowLabel(t: T<keyof (typeof text)["en"]>, w: LimitWindow | undefined): string {
  return w?.kind === "weekly" ? t("weekly") : t("fiveHour");
}

/** The bar, percent and reset time of the limit that would stop the account first. */
export function AccountMeter({ account }: { account: AccountView }) {
  const t = useT(text);
  const state = accountState(account);
  const w = binding(account);
  const used = state === "signed_out" || state === "pending" ? 0 : Math.round(w?.used_percent ?? 0);
  const tone = state === "limit" ? "full" : level(used);
  const name = windowLabel(t, w);
  const when =
    state === "pending"
      ? t("waiting")
      : state === "signed_out"
        ? t("signedOut")
        : account.blocked_until != null
          ? t("resumes", { time: resetTime(account.blocked_until) })
          : w?.resets_ms != null
            ? t("resets", { window: name, time: resetTime(w.resets_ms) })
            : w
              ? t("notStarted", { window: name })
              : t("noReading");
  return (
    <span className={styles.meter}>
      <progress
        className={`${styles.bar} ${tone === "full" ? styles.barFull : tone === "high" ? styles.barHigh : ""}`}
        max={100}
        value={used}
        aria-label={t("meter", { window: name, percent: used })}
      />
      <span className={styles.pct}>{used}%</span>
      <span className={state === "limit" ? styles.whenFull : styles.when}>{when}</span>
    </span>
  );
}

/** One short line under an account's name: its plan and how much is left. */
export function accountLine(t: (key: "used" | "limit" | "signIn" | "waiting", vars?: Record<string, string | number>) => string, account: AccountView, windowName: (w: LimitWindow | undefined) => string): string {
  const state = accountState(account);
  if (state === "pending") return t("waiting");
  if (state === "signed_out") return t("signIn");
  const plan = account.plan ? `${account.plan} · ` : "";
  if (state === "limit") return `${plan}${t("limit")}`;
  const w = binding(account);
  return w ? `${plan}${t("used", { percent: Math.round(w.used_percent), window: windowName(w) })}` : account.plan ?? "";
}

/** The plan line for menus, in the current language. */
export function useAccountLine() {
  const t = useT(text);
  return (account: AccountView) => accountLine(t, account, (w) => windowLabel(t, w));
}
