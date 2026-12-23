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
import { SectionTitle } from "./SectionTitle";
import { Path } from "../../shared/ui";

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
    failed: "Couldn’t read this repository’s runs.",
    retries: "{n} retried",
    repo: "Repository",
    allRepos: "All repositories",
    unpriced: "Some runs show time only",
    help: "Claude Code reports what each run cost. Other agents are estimated from their tokens with a price table of {n} models; agents that don’t report tokens show time only.",
    prices: "Change prices in this file:",
    pricesOwn: "{n} of them come from this file:",
    pricesBad: "Your price file couldn’t be read, so the standard prices are used: {error}",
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
    failed: "이 저장소의 실행 기록을 읽지 못했어요.",
    retries: "재시도 {n}",
    repo: "저장소",
    allRepos: "모든 저장소",
    unpriced: "일부 실행은 시간만 표시",
    help: "Claude Code는 실행마다 비용을 알려 줘요. 다른 에이전트는 토큰과 모델 {n}개의 가격표로 추정하고, 토큰을 알려 주지 않는 에이전트는 시간만 보여요.",
    prices: "가격은 이 파일에서 바꿀 수 있어요.",
    pricesOwn: "그중 {n}개는 이 파일에서 왔어요.",
    pricesBad: "가격 파일을 읽지 못해 기본 가격을 써요: {error}",
  },
};

function WeekLabel({ week, now }: { week: number; now: number }) {
  const t = useT(text);
  const current = weekOf(now);
  const name = week === current ? t("thisWeek") : week === weekOf(current - 86_400_000) ? t("lastWeek") : null;
  return (
    <span className={own.week}>
      {absoluteDate(week)} – {absoluteDate(week + 6 * 86_400_000)}
      {name && <span className={own.sub}>{name}</span>}
    </span>
  );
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
            <WeekLabel week={w.week} now={now} />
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
      <SectionTitle
        aside={
          repos.length > 1 && (
          <select className={styles.select} aria-label={t("repo")} value={only} onChange={(e) => setOnly(e.target.value)}>
            <option value="">{t("allRepos")}</option>
            {repos.map((r) => (
              <option key={r.path} value={r.path}>
                {r.name}
              </option>
            ))}
          </select>
          )
        }
      >
        {t("title")}
      </SectionTitle>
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
          if (l.error)
            return (
              <div key={r.path} className={own.group} role="rowgroup" aria-label={r.name}>
                <div className={own.groupHead}>
                  <span className={own.repoName}>{r.name}</span>
                </div>
                <p className={own.empty}>{t("failed")}</p>
              </div>
            );
          return <RepoWeeks key={r.path} repo={r} runs={l.data ?? []} now={now} />;
        })}
      </div>
      {p && (
        <p className={styles.help}>
          {t("help", { n: p.prices.length })}{" "}
          {p.error ? t("pricesBad", { error: p.error }) : p.own > 0 ? t("pricesOwn", { n: p.own }) : t("prices")}
        </p>
      )}
      {p && (
        <p className={styles.where}>
          <Path value={p.file} />
        </p>
      )}
    </section>
  );
}
