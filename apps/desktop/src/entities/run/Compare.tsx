import { useQuery } from "@tanstack/react-query";
import { call, type EvidenceStep, type MapRun, type StepChange } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { Shot } from "./Runs";
import { changedPairs, sharePercent } from "./runModel";
import styles from "./Compare.module.css";

const text: Dict<
  | "loading" | "noBaseline" | "summaryOne" | "summary" | "summaryNone" | "before" | "now" | "changed" | "same" | "noShot" | "missing" | "pass" | "fail" | "skip"
  | "status" | "screen" | "screenBy" | "new" | "gone" | "rule" | "stepN" | "pairs" | "notBefore"
> = {
  en: {
    loading: "Comparing…",
    noBaseline: "No earlier run of this screen passed, so there is nothing to compare with yet.",
    summaryOne: "{n} of {total} step changed since the last pass ({when})",
    summary: "{n} of {total} steps changed since the last pass ({when})",
    summaryNone: "Nothing changed since the last pass ({when})",
    before: "Last pass",
    now: "This run",
    changed: "Changed",
    same: "Same",
    noShot: "No screenshot",
    missing: "Not in this run",
    pass: "Passed",
    fail: "Failed",
    skip: "Skipped",
    status: "Result changed",
    screen: "Screen looks different",
    screenBy: "{pct}% of the screen changed",
    new: "New step",
    gone: "Step is gone",
    rule: "A step is changed when its result differs, it is new or gone, or more than 1% of its screenshot changed.",
    stepN: "Step {n}",
    pairs: "Steps side by side",
    notBefore: "Not in the last pass",
  },
  ko: {
    loading: "비교하는 중…",
    noBaseline: "이 화면은 앞서 통과한 실행이 없어서 아직 비교할 게 없어요.",
    summaryOne: "마지막 통과({when}) 뒤로 {total}단계 중 {n}단계 바뀜",
    summary: "마지막 통과({when}) 뒤로 {total}단계 중 {n}단계 바뀜",
    summaryNone: "마지막 통과({when}) 뒤로 바뀐 단계 없음",
    before: "마지막 통과",
    now: "이번 실행",
    changed: "바뀜",
    same: "같음",
    noShot: "스크린샷 없음",
    missing: "이번 실행에 없음",
    pass: "통과",
    fail: "실패",
    skip: "건너뜀",
    status: "결과 바뀜",
    screen: "화면 바뀜",
    screenBy: "화면 {pct}% 바뀜",
    new: "새 단계",
    gone: "사라진 단계",
    rule: "결과가 다르거나, 새로 생기거나 사라졌거나, 스크린샷이 1% 넘게 바뀐 단계를 바뀜으로 표시해요.",
    stepN: "{n}단계",
    pairs: "단계 나란히 보기",
    notBefore: "마지막 통과에 없음",
  },
};

function Side({ repo, run, step, empty }: { repo: string; run: MapRun; step: EvidenceStep | undefined; empty: string }) {
  const t = useT(text);
  if (!step) return <span className={`${styles.shot} ${styles.blank}`}>{empty}</span>;
  return (
    <span className={styles.side}>
      {step.screenshot ? <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.shot} alt={step.name} /> : <span className={`${styles.shot} ${styles.blank}`}>{t("noShot")}</span>}
      <span className={`${styles.status} ${styles[step.status]}`}>{t(step.status)}</span>
    </span>
  );
}

/** A run next to the last passing run of the same screen, step by step, with a tag on each step that changed. */
export function Compare({ repo, screen, run }: { repo: string; screen: string; run: string }) {
  const t = useT(text);
  const cmp = useQuery({ queryKey: ["mapCompare", repo, screen, run], queryFn: () => call("map.compare", { repo, screen, run }), staleTime: 30_000 });
  if (cmp.error) return <Notice>{cmp.error.message}</Notice>;
  if (!cmp.data) return <p className={styles.help}>{t("loading")}</p>;
  const { run: now, baseline, pairs } = cmp.data;
  if (!baseline) return <p className={styles.help}>{t("noBaseline")}</p>;
  const changed = changedPairs(pairs);
  const when = ago(baseline.started_ms);
  const reason = (change: StepChange, share: number | null) =>
    change === "screen" && share !== null && share < 1 ? t("screenBy", { pct: sharePercent(share) }) : change === "same" ? t("same") : t(change);
  return (
    <section className={styles.compare} aria-label={t("pairs")}>
      <p className={styles.summary}>{changed > 0 ? t.plural(pairs.length, "summaryOne", "summary", { n: changed, total: pairs.length, when }) : t("summaryNone", { when })}</p>
      <p className={styles.help}>{t("rule")}</p>
      <div className={styles.heads} aria-hidden>
        <span>{t("before")}</span>
        <span>{t("now")}</span>
      </div>
      <ol className={styles.rows}>
        {pairs.map((p, i) => {
          const a = p.now !== null ? now.steps[p.now] : undefined;
          const b = p.before !== null ? baseline.steps[p.before] : undefined;
          const name = a?.name || b?.name || t("stepN", { n: i + 1 });
          return (
            <li key={i} className={styles.row}>
              <span className={styles.rowHead}>
                <span className={styles.name}>{name}</span>
                {p.change !== "same" ? <span className={styles.tag}>{t("changed")}</span> : null}
                <span className={styles.reason}>{reason(p.change, p.screen_change)}</span>
              </span>
              <span className={styles.pair}>
                <Side repo={repo} run={baseline} step={b} empty={t("notBefore")} />
                <Side repo={repo} run={now} step={a} empty={t("missing")} />
              </span>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
