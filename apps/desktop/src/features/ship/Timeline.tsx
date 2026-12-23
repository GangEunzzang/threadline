import { useQuery } from "@tanstack/react-query";
import { call, type Event, type FeatureId, type RunRecord } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";
import { money, total } from "../../shared/runCost";
import { ago } from "../../shared/time";
import { tr, useT, type Dict } from "../../shared/i18n";
import { useThreadEvents } from "./api";
import styles from "./Ship.module.css";

const text: Dict<
  | "created" | "questionsOne" | "questions" | "specApproved" | "drafted" | "designApproved" | "designSkipped" | "checksPassed"
  | "checksFailed" | "verified" | "specChecked" | "merged" | "pr" | "released" | "runsOne" | "runs" | "label" | "title" | "screenPassed" | "screenFailed" | "docApplied"
  | "ciFailed" | "ciPassed" | "prMerged" | "prClosed" | "updated" | "times"
> = {
  en: {
    created: "Feature created",
    questionsOne: "Agent asked {n} question about the spec",
    questions: "Agent asked {n} questions about the spec",
    specApproved: "Spec approved",
    drafted: "{n} designs drafted (round {round})",
    designApproved: "Design {key} approved",
    designSkipped: "Design skipped",
    checksPassed: "Checks passed",
    checksFailed: "Checks failed",
    verified: "Verified by hand",
    specChecked: "Agent checked the spec: {met} of {total} met",
    merged: "Merged into {target}",
    pr: "Pull request opened or updated",
    released: "Released to {env} (release {n})",
    runsOne: "Agent worked on it in {n} run",
    runs: "Agent worked on it over {n} runs",
    docApplied: "Doc change to {path} added from {source}",
    label: "How this feature got here",
    title: "How it got here",
    screenPassed: "Screen check passed on {name}",
    screenFailed: "Screen check failed on {name}",
    ciFailed: "CI checks failed",
    ciPassed: "CI checks passed",
    prMerged: "Pull request merged",
    prClosed: "Pull request closed",
    updated: "Brought in the latest {from}",
    times: "{n} times",
  },
  ko: {
    created: "기능을 만들었어요",
    questionsOne: "에이전트가 스펙에 대해 질문 {n}개를 남겼어요",
    questions: "에이전트가 스펙에 대해 질문 {n}개를 남겼어요",
    specApproved: "스펙을 승인했어요",
    drafted: "디자인 시안 {n}개가 나왔어요 ({round}회차)",
    designApproved: "디자인 시안 {key} 승인했어요",
    designSkipped: "디자인을 건너뛰었어요",
    checksPassed: "점검을 통과했어요",
    checksFailed: "점검에 실패했어요",
    verified: "직접 확인했어요",
    specChecked: "에이전트가 스펙을 점검했어요: {total}개 중 {met}개 충족",
    merged: "{target}에 병합했어요",
    pr: "PR을 열거나 갱신했어요",
    released: "{env}에 배포했어요 (릴리스 {n})",
    runsOne: "에이전트가 {n}번 작업해서 만들었어요",
    runs: "에이전트가 {n}번 작업해서 만들었어요",
    docApplied: "{source}의 {path} 문서 변경을 넣었어요",
    label: "이 기능이 여기까지 온 과정",
    title: "지나온 과정",
    screenPassed: "{name} 화면 점검 통과",
    screenFailed: "{name} 화면 점검 실패",
    ciFailed: "CI 점검 실패",
    ciPassed: "CI 점검 통과",
    prMerged: "PR 병합됨",
    prClosed: "PR이 닫혔어요",
    updated: "{from}의 최신 변경을 가져왔어요",
    times: "{n}번",
  },
};

type Step = { key: string; at: number; text: string };

/** The feature's milestones in order. The run count and cost come from the run ledger, the same rows the usage line and Agents add up. */
export function steps(events: Event[], runs: RunRecord[] = []): Step[] {
  const t = tr(text);
  const out: Step[] = [];
  for (const e of events) {
    const k = e.kind;
    const push = (text: string) => out.push({ key: `${e.seq}`, at: e.at_ms, text });
    switch (k.type) {
      case "feature_created":
        push(t("created"));
        break;
      case "spec_questions":
        if (k.questions.length > 0) push(t.plural(k.questions.length, "questionsOne", "questions"));
        break;
      case "spec_approved":
        push(t("specApproved"));
        break;
      case "design_round_finished":
        if (k.variants.length > 0) push(t("drafted", { n: k.variants.length, round: k.round }));
        break;
      case "design_approved":
        push(t("designApproved", { key: k.key }));
        break;
      case "design_skipped":
        push(t("designSkipped"));
        break;
      case "checks_finished":
        push(t(k.ok ? "checksPassed" : "checksFailed"));
        break;
      case "qa_verified":
        if (out[out.length - 1]?.text !== t("verified")) push(t("verified"));
        break;
      case "screen_run_finished": {
        const at = out.findIndex((s) => s.key === `screen-${k.screen}`);
        if (at >= 0) out.splice(at, 1);
        out.push({ key: `screen-${k.screen}`, at: e.at_ms, text: t(k.passed ? "screenPassed" : "screenFailed", { name: k.name }) });
        break;
      }
      case "criteria_report": {
        const met = k.items.filter((i) => i.status === "done").length;
        if (k.purpose === "verify") push(t("specChecked", { met, total: k.items.length }));
        break;
      }
      case "docs_applied":
        push(t("docApplied", { path: k.path, source: k.source }));
        break;
      case "shipped":
        push(k.method === "merge" ? t("merged", { target: k.target }) : t("pr"));
        break;
      case "released":
        push(t("released", { env: k.environment, n: k.release }));
        break;
      case "pr_checks":
        push(t(k.failing.length > 0 ? "ciFailed" : "ciPassed"));
        break;
      case "pr_merged":
        push(t("prMerged"));
        break;
      case "pr_closed":
        push(t("prClosed"));
        break;
      case "branch_updated":
        push(t("updated", { from: k.from }));
        break;
      default:
        break;
    }
  }
  if (runs.length > 0) {
    const sum = total(runs);
    const estimated = runs.some((r) => r.cost_source === "table");
    const cost = sum.priced > 0 ? ` · ${estimated ? "~" : ""}${money(sum.cost)}` : "";
    out.push({ key: "runs", at: Math.min(...runs.map((r) => r.started_ms)), text: `${t.plural(sum.runs, "runsOne", "runs")}${cost}` });
    out.sort((a, b) => a.at - b.at);
  }
  return out;
}

export function Timeline({ repo, id }: { repo: string; id: FeatureId }) {
  const t = useT(text);
  const thread = useThreadEvents(repo, id);
  const runs = useQuery({ queryKey: keys.runs(repo, id), queryFn: () => call("runs.list", { repo, feature: id }) });
  const list = steps(thread.data ?? [], runs.data ?? []);
  if (list.length === 0) return null;
  const merged: { key: string; text: string; times: number; when: string }[] = [];
  let shown = "";
  for (const s of list) {
    const when = ago(s.at);
    const last = merged[merged.length - 1];
    if (last && last.text === s.text) last.times += 1;
    else {
      merged.push({ key: s.key, text: s.text, times: 1, when: when === shown ? "" : when });
      shown = when;
    }
  }
  return (
    <section className={styles.card} aria-label={t("label")}>
      <h3 className={styles.cardTitle}>{t("title")}</h3>
      <ol className={styles.timeline}>
        {merged.map((s) => (
          <li key={s.key} className={styles.tlItem}>
            <span className={styles.tlDot} aria-hidden />
            <span className={styles.tlText}>
              {s.text}
              {s.times > 1 && <span className={styles.tlTimes}> · {t("times", { n: s.times })}</span>}
            </span>
            <span className={styles.tlWhen}>{s.when}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
