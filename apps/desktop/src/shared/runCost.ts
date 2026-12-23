import type { CostGap, RunRecord } from "@threadline/api-client";
import { agentName } from "./agentName";
import { tr, type Dict } from "./i18n";

export type CostTotal = {
  runs: number;
  retries: number;
  ms: number;
  input: number;
  output: number;
  cost: number;
  /** Finished runs with a cost; the rest add only their time. */
  priced: number;
  /** Finished runs that reported tokens. */
  counted: number;
  finished: number;
};

const EMPTY: CostTotal = { runs: 0, retries: 0, ms: 0, input: 0, output: 0, cost: 0, priced: 0, counted: 0, finished: 0 };

export function total(runs: RunRecord[]): CostTotal {
  return runs.reduce<CostTotal>((t, r) => {
    const done = r.ok !== null;
    return {
      runs: t.runs + 1,
      retries: t.retries + (r.retry ? 1 : 0),
      ms: t.ms + (r.duration_ms ?? 0),
      input: t.input + (r.input_tokens ?? 0),
      output: t.output + (r.output_tokens ?? 0),
      cost: t.cost + (r.cost_usd ?? 0),
      priced: t.priced + (done && r.cost_usd != null ? 1 : 0),
      counted: t.counted + (done && r.output_tokens != null ? 1 : 0),
      finished: t.finished + (done ? 1 : 0),
    };
  }, EMPTY);
}

export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(n < 10_000_000 ? 2 : 1)}M`;
}

/** `exact` keeps the cents on any amount, for a table cell; a summary rounds from $100 up. Thousands are grouped either way. */
export function money(usd: number, exact = false): string {
  if (usd === 0) return "$0";
  if (usd < 0.01) return "<$0.01";
  const digits = exact || usd < 100 ? 2 : 0;
  return `$${usd.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })}`;
}

const text: Dict<"under" | "h" | "m" | "s" | "running" | "no_tokens" | "ended" | "no_price" | "no_model" | "someUnpriced"> = {
  en: {
    under: "under 1s",
    h: "{h}h {m}m",
    m: "{m}m {s}s",
    s: "{s}s",
    running: "Still running.",
    no_tokens: "{agent} doesn’t report tokens, so only time is shown.",
    ended: "The run ended before {agent} reported tokens.",
    no_price: "No price for {model} in the price table.",
    no_model: "{agent} didn’t name its model, so the cost can’t be estimated.",
    someUnpriced: "{n} runs have no cost: {why}",
  },
  ko: {
    under: "1초 미만",
    h: "{h}시간 {m}분",
    m: "{m}분 {s}초",
    s: "{s}초",
    running: "아직 실행 중",
    no_tokens: "{agent}은(는) 토큰을 알려 주지 않아 시간만 표시해요.",
    ended: "{agent}이(가) 토큰을 알리기 전에 실행이 끝났어요.",
    no_price: "가격표에 {model} 가격이 없어요.",
    no_model: "{agent}이(가) 모델을 알려 주지 않아 비용을 추정할 수 없어요.",
    someUnpriced: "실행 {n}건은 비용 없음: {why}",
  },
};

/** Wall time, short: 45s, 12m 4s, 2h 5m. */
export function spent(ms: number): string {
  const t = tr(text);
  if (ms < 1000) return t("under");
  const s = Math.round(ms / 1000);
  if (s < 60) return t("s", { s });
  const m = Math.floor(s / 60);
  if (m < 60) return t("m", { m, s: s % 60 });
  return t("h", { h: Math.floor(m / 60), m: m % 60 });
}

/** Why a run shows time without tokens or a cost, in words. */
export function gapText(r: Pick<RunRecord, "agent" | "model"> & { gap: CostGap | null }): string | null {
  const t = tr(text);
  const agent = agentName(r.agent);
  switch (r.gap) {
    case null:
      return null;
    case "running":
      return t("running");
    case "no_tokens":
      return t("no_tokens", { agent });
    case "ended":
      return t("ended", { agent });
    case "no_price":
      return r.model ? t("no_price", { model: r.model }) : t("no_model", { agent });
  }
}

/** Why the finished runs without a cost have none, each reason once. */
export function gapSummary(runs: RunRecord[]): string | null {
  const missing = runs.filter((r) => r.ok !== null && r.cost_usd == null);
  if (missing.length === 0) return null;
  const why = [...new Set(missing.map(gapText).filter((w): w is string => !!w))].join(" ");
  return missing.length === 1 ? why : tr(text)("someUnpriced", { n: missing.length, why });
}

/** Monday 00:00 local time of the week `ms` falls in. */
export function weekOf(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - ((d.getDay() + 6) % 7));
  return d.getTime();
}

/** Runs by week, newest week first. */
export function byWeek(runs: RunRecord[]): { week: number; total: CostTotal }[] {
  const weeks = new Map<number, RunRecord[]>();
  for (const r of runs) {
    const w = weekOf(r.started_ms);
    weeks.set(w, [...(weeks.get(w) ?? []), r]);
  }
  return [...weeks.entries()].sort((a, b) => b[0] - a[0]).map(([week, list]) => ({ week, total: total(list) }));
}
