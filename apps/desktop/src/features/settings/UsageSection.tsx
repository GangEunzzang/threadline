import { useQueries, useQuery } from "@tanstack/react-query";
import { call, type RepoInfo, type RunRecord } from "@threadline/api-client";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { byWeek, gapSummary, money, spent, tokens, weekOf, type CostTotal } from "../../shared/runCost";
import styles from "./Settings.module.css";
import own from "./Usage.module.css";
import { absoluteDate } from "../../shared/time";

const WEEKS = 6;

const text: Dict<
  | "title" | "week" | "runs" | "time" | "tokens" | "cost" | "thisWeek" | "lastWeek" | "none" | "loading" | "failed" | "retries" | "repo"
  | "help" | "prices" | "pricesOwn" | "pricesBad" | "allRepos" | "unpriced"
> = {
  en: {
    title: "Usage",
    week: "Week",
    runs: "Runs",
    time: "Time",
    tokens: "Tokens in · out",
    cost: "Cost",
    thisWeek: "This week",
    lastWeek: "Last week",
    none: "No agent runs in the last {n} weeks.",
    loading: "Adding up runs…",
    failed: "Couldn’t read {repo}.",
    retries: "{n} retried",
    repo: "Repository",
    allRepos: "All repositories",
    unpriced: "Some runs show time only",
    help: "Claude Code reports what each run cost. Other agents are estimated from their tokens with a price table of {n} models; agents that don’t report tokens show time only.",
    prices: "Change prices in {file}.",
    pricesOwn: "{n} of them come from {file}.",
    pricesBad: "{file} couldn’t be read, so the standard prices are used: {error}",
  },
  ko: {
    title: "사용량",
    week: "주",
    runs: "실행",
    time: "시간",
    tokens: "토큰 입력 · 출력",
    cost: "비용",
    thisWeek: "이번 주",
    lastWeek: "지난주",
    none: "최근 {n}주 동안 에이전트 실행이 없어요.",
    loading: "실행 합계 계산 중…",
    failed: "{repo}를 읽지 못했어요.",
    retries: "재시도 {n}",
    repo: "저장소",
    allRepos: "모든 저장소",
    unpriced: "일부 실행은 시간만 표시",
    help: "Claude Code는 실행마다 비용을 알려 줘요. 다른 에이전트는 토큰과 모델 {n}개의 가격표로 추정하고, 토큰을 알려 주지 않는 에이전트는 시간만 보여요.",
    prices: "가격은 {file}에서 바꿀 수 있어요.",
    pricesOwn: "그중 {n}개는 {file}에서 왔어요.",
    pricesBad: "{file}를 읽지 못해 기본 가격을 써요: {error}",
  },
};

function weekLabel(week: number, now: number, t: ReturnType<typeof useT<keyof (typeof text)["en"]>>): string {
  const current = weekOf(now);
  if (week === current) return t("thisWeek");
  if (week === weekOf(current - 86_400_000)) return t("lastWeek");
  const end = new Date(week + 6 * 86_400_000);
  const fmt = (d: Date) => absoluteDate(d.getTime());
  return `${fmt(new Date(week))} – ${fmt(end)}`;
}

function Cells({ sum }: { sum: CostTotal }) {
  const t = useT(text);
  return (
    <>
      <span className={own.num}>
        {sum.runs}
        {sum.retries > 0 && <span className={own.sub}>{t("retries", { n: sum.retries })}</span>}
      </span>
      <span className={own.num}>{spent(sum.ms)}</span>
      <span className={own.numWide}>{sum.counted > 0 ? `${tokens(sum.input)} · ${tokens(sum.output)}` : "—"}</span>
      <span className={own.cost}>{sum.priced > 0 ? money(sum.cost) : "—"}</span>
    </>
  );
}

function RepoWeeks({ repo, runs, now }: { repo: RepoInfo; runs: RunRecord[]; now: number }) {
  const t = useT(text);
  const since = weekOf(now) - (WEEKS - 1) * 7 * 86_400_000;
  const recent = runs.filter((r) => r.started_ms >= since);
  const weeks = byWeek(recent);
  const why = gapSummary(recent);
  return (
    <div className={own.group} role="rowgroup" aria-label={repo.name}>
      <div className={own.groupHead} title={repo.path}>
        <span className={own.repoName}>{repo.name}</span>
        {why && (
          <span className={own.gap} title={why}>
            {t("unpriced")}
          </span>
        )}
      </div>
      {weeks.length === 0 ? (
        <p className={own.empty}>{t("none", { n: WEEKS })}</p>
      ) : (
        weeks.map((w) => (
          <div key={w.week} className={own.row} role="row">
            <span className={own.week}>{weekLabel(w.week, now, t)}</span>
            <Cells sum={w.total} />
          </div>
        ))
      )}
    </div>
  );
}

/** Settings → Usage: agent runs, time, tokens and cost per repository and week. */
export function UsageSection() {
  const t = useT(text);
  const repos = useRoute((s) => s.repos);
  const [only, setOnly] = useState("");
  const shown = repos.filter((r) => !only || r.path === only);
  const loads = useQueries({ queries: shown.map((r) => ({ queryKey: keys.runs(r.path), queryFn: () => call("runs.list", { repo: r.path }) })) });
  const prices = useQuery({ queryKey: ["usage-prices"], queryFn: () => call("usage.prices"), staleTime: 60_000 });
  const [now] = useState(() => Date.now());
  const p = prices.data;
  return (
    <section className={styles.section} aria-label={t("title")}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("title")}</h2>
        {repos.length > 1 && (
          <select className={styles.select} aria-label={t("repo")} value={only} onChange={(e) => setOnly(e.target.value)}>
            <option value="">{t("allRepos")}</option>
            {repos.map((r) => (
              <option key={r.path} value={r.path}>
                {r.name}
              </option>
            ))}
          </select>
        )}
      </div>
      <div className={`${styles.card} ${own.card}`} role="table" aria-label={t("title")}>
        <div className={own.head} role="row">
          <span className={own.week}>{t("week")}</span>
          <span className={own.num}>{t("runs")}</span>
          <span className={own.num}>{t("time")}</span>
          <span className={own.numWide}>{t("tokens")}</span>
          <span className={own.cost}>{t("cost")}</span>
        </div>
        {shown.map((r, i) => {
          const l = loads[i];
          if (!l || l.isPending) return <p key={r.path} className={own.empty}>{t("loading")}</p>;
          if (l.error) return <p key={r.path} className={own.empty}>{t("failed", { repo: r.name })}</p>;
          return <RepoWeeks key={r.path} repo={r} runs={l.data ?? []} now={now} />;
        })}
      </div>
      {p && (
        <p className={styles.help}>
          {t("help", { n: p.prices.length })}{" "}
          {p.error ? t("pricesBad", { file: p.file, error: p.error }) : p.own > 0 ? t("pricesOwn", { n: p.own, file: p.file }) : t("prices", { file: p.file })}
        </p>
      )}
    </section>
  );
}
