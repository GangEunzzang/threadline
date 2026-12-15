import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView, type RunRecord } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useState } from "react";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { gapSummary, gapText, money, spent, tokens, total } from "../../shared/runCost";
import styles from "./RunCost.module.css";

const text: Dict<"usage" | "runsOne" | "runs" | "retryOne" | "retries" | "inOut" | "estimated" | "reported" | "details" | "hide" | "run" | "retry" | "running" | "noTokens" | "loading"> = {
  en: {
    usage: "Usage",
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
    noTokens: "Time only",
    loading: "Adding up runs…",
  },
  ko: {
    usage: "사용량",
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
    noTokens: "시간만",
    loading: "실행 합계 계산 중…",
  },
};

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
        {agentName(r.agent)}
        {r.model && <span className={styles.model}>{r.model}</span>}
      </span>
      {r.retry ? <span className={styles.tag}>{t("retry")}</span> : <span className={styles.tagSlot} />}
      <span className={styles.num}>{r.ok === null ? t("running") : spent(r.duration_ms ?? 0)}</span>
      <span className={styles.numWide} title={why ?? undefined}>
        {r.output_tokens != null ? t("inOut", { in: tokens(r.input_tokens ?? 0), out: tokens(r.output_tokens) }) : t("noTokens")}
      </span>
      <span className={styles.num} title={r.cost_usd != null ? t(r.cost_source === "table" ? "estimated" : "reported") : (why ?? undefined)}>
        {r.cost_usd != null ? `${r.cost_source === "table" ? "~" : ""}${money(r.cost_usd)}` : "—"}
      </span>
    </li>
  );
}

/** Runs, time, tokens and cost of the feature so far, under the Build tab. */
export function RunCostFooter({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const runs = useFeatureRuns(repo, feature.id);
  const [open, setOpen] = useState(false);
  const list = runs.data ?? [];
  if (runs.isPending) return <footer className={styles.footer}><span className={styles.meta}>{t("loading")}</span></footer>;
  if (list.length === 0) return null;
  const sum = total(list);
  const why = gapSummary(list);
  const estimated = list.some((r) => r.cost_source === "table");
  const oldest = [...list].reverse();
  return (
    <footer className={styles.footer} aria-label={t("usage")}>
      <div className={styles.line}>
        <Icon name="clock" size={12} />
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
      {why && (
        <p className={styles.why}>
          <Icon name="info" size={12} />
          {why}
        </p>
      )}
      {open && (
        <ol className={styles.runs}>
          {oldest.map((r, i) => (
            <RunLine key={`${r.started_ms}-${i}`} r={r} n={i + 1} />
          )).reverse()}
        </ol>
      )}
    </footer>
  );
}
