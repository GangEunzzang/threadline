import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView, type RunRecord } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { gapSummary, gapText, money, spent, tokens, total } from "../../shared/runCost";
import styles from "./RunCost.module.css";

const text: Dict<"usage" | "whole" | "runsOne" | "runs" | "retryOne" | "retries" | "inOut" | "estimated" | "reported" | "details" | "hide" | "run" | "retry" | "running" | "noTokens" | "noCost" | "loading" | "allRuns" | "fewerRuns"> = {
  en: {
    usage: "Usage",
    whole: "Every run of this feature: spec, design, build and checks",
    runsOne: "1 run",
    runs: "{n} runs",
    retryOne: "1 retry",
    retries: "{n} retries",
    inOut: "{in} in · {out} out",
    estimated: "Estimated from the price table",
    reported: "As reported by the agent",
    details: "Details",
    hide: "Hide",
    run: "Run {n}",
    retry: "Retry",
    running: "Running",
    noTokens: "No token data",
    noCost: "No cost",
    loading: "Adding up runs…",
    allRuns: "Show all {n} runs",
    fewerRuns: "Show fewer runs",
  },
  ko: {
    usage: "사용량",
    whole: "스펙, 디자인, 빌드, 점검까지 이 기능의 모든 실행을 합친 값이에요",
    runsOne: "실행 1건",
    runs: "실행 {n}건",
    retryOne: "재시도 1건",
    retries: "재시도 {n}건",
    inOut: "입력 {in} · 출력 {out}",
    estimated: "가격표로 추정",
    reported: "에이전트가 알려 준 값",
    details: "자세히",
    hide: "접기",
    run: "{n}번째 실행",
    retry: "재시도",
    running: "실행 중",
    noTokens: "토큰 정보 없음",
    noCost: "비용 없음",
    loading: "실행 합계 계산 중…",
    allRuns: "실행 {n}건 모두 보기",
    fewerRuns: "줄여서 보기",
  },
};

const RECENT = 5;

export function useFeatureRuns(repo: string, feature: string) {
  return useQuery({ queryKey: keys.runs(repo, feature), queryFn: () => call("runs.list", { repo, feature }) });
}

function RunLine({ r, n }: { r: RunRecord; n: number }) {
  const t = useT(text);
  const why = gapText(r);
  return (
    <li className={styles.run}>
      <span className={styles.runName}>{t("run", { n })}</span>
      <span className={styles.runWho} title={r.model ?? undefined}>
        <span className={styles.agent}>{agentName(r.agent)}</span>
        {r.model && <span className={styles.model}>{r.model}</span>}
        {r.retry && <span className={styles.tag}>{t("retry")}</span>}
      </span>
      <span className={styles.runTokens} title={why ?? undefined}>
        {r.output_tokens != null ? t("inOut", { in: tokens(r.input_tokens ?? 0), out: tokens(r.output_tokens) }) : t("noTokens")}
      </span>
      <span className={styles.runTime}>{r.ok === null ? t("running") : spent(r.duration_ms ?? 0)}</span>
      <span className={styles.runCost} title={r.cost_usd != null ? t(r.cost_source === "table" ? "estimated" : "reported") : (why ?? t("noCost"))}>
        {r.cost_usd != null ? `${r.cost_source === "table" ? "~" : ""}${money(r.cost_usd, true)}` : <span aria-label={t("noCost")}>—</span>}
      </span>
    </li>
  );
}

/** Runs, time, tokens and cost of the whole feature so far: one line under the Build tab that opens into the runs. */
export function RunCostFooter({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const runs = useFeatureRuns(repo, feature.id);
  const [open, setOpen] = useState(false);
  const [all, setAll] = useState(false);
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    if (open) ref.current?.scrollIntoView({ block: "nearest" });
  }, [open, all]);
  const list = runs.data ?? [];
  if (runs.isPending) return <footer className={styles.footer}><span className={styles.meta}>{t("loading")}</span></footer>;
  if (list.length === 0) return null;
  const sum = total(list);
  const why = gapSummary(list);
  const estimated = list.some((r) => r.cost_source === "table");
  const oldest = [...list].reverse();
  return (
    <footer ref={ref} className={styles.footer} aria-label={t("usage")}>
      <div className={styles.line}>
        <span className={styles.label} title={t("whole")}>
          <Icon name="clock" size={12} />
          {t("usage")}
        </span>
        <span className={styles.meta}>
          <span>{t.plural(sum.runs, "runsOne", "runs")}</span>
          {sum.retries > 0 && <span>{t.plural(sum.retries, "retryOne", "retries")}</span>}
          <span>{spent(sum.ms)}</span>
          {sum.counted > 0 && <span>{t("inOut", { in: tokens(sum.input), out: tokens(sum.output) })}</span>}
          {sum.priced > 0 && (
            <span className={styles.cost} title={t(estimated ? "estimated" : "reported")}>
              {estimated ? "~" : ""}
              {money(sum.cost)}
            </span>
          )}
        </span>
        <button className={styles.toggle} aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t("hide") : t("details")}
          <Icon name={open ? "up" : "down"} size={12} />
        </button>
      </div>
      {open && why && (
        <p className={styles.why}>
          <Icon name="info" size={12} />
          {why}
        </p>
      )}
      {open && (
        <ol className={styles.runs}>
          {oldest
            .map((r, i) => <RunLine key={`${r.started_ms}-${i}`} r={r} n={i + 1} />)
            .reverse()
            .slice(0, all || oldest.length <= RECENT + 2 ? undefined : RECENT)}
        </ol>
      )}
      {open && oldest.length > RECENT + 2 && (
        <button className={styles.more} aria-expanded={all} onClick={() => setAll(!all)}>
          <Icon name={all ? "up" : "down"} size={12} />
          {all ? t("fewerRuns") : t("allRuns", { n: oldest.length })}
        </button>
      )}
    </footer>
  );
}
