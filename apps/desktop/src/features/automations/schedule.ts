import { tr, type Dict } from "../../shared/i18n";

export type Preset = "hourly" | "daily" | "weekdays" | "weekly" | "monthly" | "custom";

export type Schedule = { preset: Preset; hour: number; minute: number; weekday: number; cron: string };

const text: Dict<
  | "hourly" | "daily" | "weekdays" | "weekly" | "monthly" | "custom" | "everyMinute" | "everyN" | "push" | "pushTo" | "pr" | "prInto" | "w0" | "w1" | "w2" | "w3" | "w4" | "w5" | "w6"
> = {
  en: {
    hourly: "Every hour at :{mm}",
    daily: "Every day {time}",
    weekdays: "Weekdays {time}",
    weekly: "{day}s {time}",
    monthly: "First of the month {time}",
    custom: "{cron}",
    everyMinute: "Every minute",
    everyN: "Every {n} minutes",
    push: "On push",
    pushTo: "On push to {branch}",
    pr: "On pull request opened",
    prInto: "On pull request into {branch}",
    w0: "Sunday",
    w1: "Monday",
    w2: "Tuesday",
    w3: "Wednesday",
    w4: "Thursday",
    w5: "Friday",
    w6: "Saturday",
  },
  ko: {
    hourly: "매시 {mm}분",
    daily: "매일 {time}",
    weekdays: "평일 {time}",
    weekly: "매주 {day} {time}",
    monthly: "매월 1일 {time}",
    custom: "{cron}",
    everyMinute: "매분",
    everyN: "{n}분마다",
    push: "푸시될 때",
    pushTo: "{branch}에 푸시될 때",
    pr: "PR이 열릴 때",
    prInto: "{branch} 대상 PR이 열릴 때",
    w0: "일요일",
    w1: "월요일",
    w2: "화요일",
    w3: "수요일",
    w4: "목요일",
    w5: "금요일",
    w6: "토요일",
  },
};

const num = (s: string, max: number): number | null => (/^\d+$/.test(s) && Number(s) <= max ? Number(s) : null);

/** Reads a five-field cron back into the preset it was made from, or `custom`. */
export function parseSchedule(cron: string): Schedule {
  const fields = cron.trim().split(/\s+/);
  const base: Schedule = { preset: "custom", hour: 9, minute: 0, weekday: 1, cron: cron.trim() };
  if (fields.length !== 5) return base;
  const [m, h, dom, mon, dow] = fields as [string, string, string, string, string];
  const minute = num(m, 59);
  const hour = num(h, 23);
  if (minute === null || mon !== "*") return base;
  if (h === "*" && dom === "*" && dow === "*") return { ...base, preset: "hourly", minute };
  if (hour === null) return base;
  const at = { ...base, hour, minute };
  if (dom === "*" && dow === "*") return { ...at, preset: "daily" };
  if (dom === "*" && dow === "1-5") return { ...at, preset: "weekdays" };
  if (dom === "1" && dow === "*") return { ...at, preset: "monthly" };
  const day = num(dow, 7);
  if (dom === "*" && day !== null) return { ...at, preset: "weekly", weekday: day % 7 };
  return base;
}

export function toCron(s: Schedule): string {
  const { minute: m, hour: h } = s;
  switch (s.preset) {
    case "hourly":
      return `${m} * * * *`;
    case "daily":
      return `${m} ${h} * * *`;
    case "weekdays":
      return `${m} ${h} * * 1-5`;
    case "weekly":
      return `${m} ${h} * * ${s.weekday}`;
    case "monthly":
      return `${m} ${h} 1 * *`;
    case "custom":
      return s.cron.trim();
  }
}

export const pad = (n: number) => String(n).padStart(2, "0");

export function weekdayName(day: number): string {
  return tr(text)(`w${day % 7}` as "w0");
}

/** "Every day 02:00", "Mondays 08:00", or the cron itself when it isn't a preset. */
export function describe(cron: string): string {
  const t = tr(text);
  const s = parseSchedule(cron);
  const time = `${pad(s.hour)}:${pad(s.minute)}`;
  if (s.preset === "custom") {
    const every = /^(\*|\*\/(\d+)) \* \* \* \*$/.exec(s.cron);
    if (every) return every[2] && every[2] !== "1" ? t("everyN", { n: Number(every[2]) }) : t("everyMinute");
    return t("custom", { cron: s.cron });
  }
  if (s.preset === "hourly") return t("hourly", { mm: pad(s.minute) });
  if (s.preset === "weekly") return t("weekly", { day: weekdayName(s.weekday), time });
  return t(s.preset, { time });
}

/** What sets the automation off, in words. */
export function describeWhen(a: { when: string; schedule: string; branch?: string | null }): string {
  const t = tr(text);
  if (a.when === "push") return a.branch ? t("pushTo", { branch: a.branch }) : t("push");
  if (a.when === "pull_request") return a.branch ? t("prInto", { branch: a.branch }) : t("pr");
  return describe(a.schedule);
}
