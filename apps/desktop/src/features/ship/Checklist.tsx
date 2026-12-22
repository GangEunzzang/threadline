import type { FeatureView, PrStatus } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { doneWhenOf } from "../../entities/feature";
import { tr, useT, type Dict } from "../../shared/i18n";
import styles from "./Ship.module.css";

const text: Dict<
  | "spec" | "design" | "criteria" | "ofTotal" | "noReport" | "checks" | "lastFailed" | "notRun" | "ci" | "failing" | "running"
  | "noneSetUp" | "review" | "toLook" | "none" | "title" | "done" | "notDone" | "waiting" | "screens" | "screensFailed" | "screensStale" | "screensPassed"
> = {
  en: {
    spec: "Spec approved",
    design: "Design picked or skipped",
    criteria: "Every done-when item met",
    ofTotal: "{met} of {total}",
    noReport: "No report yet",
    checks: "Checks passed or verified",
    lastFailed: "Last run failed",
    notRun: "Not run yet",
    ci: "CI checks on the pull request",
    failing: "{n} failing",
    running: "{n} running",
    noneSetUp: "None set up",
    review: "Review comments",
    toLook: "{n} to look at",
    none: "None",
    title: "Before you merge",
    done: "Done",
    notDone: "Not done",
    waiting: "Waiting",
    screens: "Screen checks",
    screensFailed: "Failed on {names}",
    screensStale: "Code changed since",
    screensPassed: "{n} passed",
  },
  ko: {
    spec: "스펙 승인",
    design: "디자인 시안 선택 또는 건너뛰기",
    criteria: "완료 조건 모두 충족",
    ofTotal: "{total}개 중 {met}개",
    noReport: "아직 보고 없음",
    checks: "점검 통과 또는 직접 확인",
    lastFailed: "최근 실행 실패",
    notRun: "아직 실행 안 함",
    ci: "PR의 CI 점검",
    failing: "{n}개 실패",
    running: "{n}개 실행 중",
    noneSetUp: "설정 없음",
    review: "리뷰 의견",
    toLook: "{n}개 확인 필요",
    none: "없음",
    title: "병합 전 확인",
    done: "완료",
    notDone: "안 됨",
    waiting: "기다리는 중",
    screens: "화면 점검",
    screensFailed: "{names} 실패",
    screensStale: "이후 코드 바뀜",
    screensPassed: "{n}개 통과",
  },
};

type Item = { label: string; ok: boolean | null; note?: string };

/** Screens whose latest check in this feature's folder failed on the current code. They warn before ship; they never block it. */
export function failedScreens(f: FeatureView): string[] {
  return f.screen_checks.filter((c) => !c.passed && !c.stale).map((c) => c.name);
}

export function checklist(f: FeatureView, pr: PrStatus | undefined): Item[] {
  const t = tr(text);
  const status = (id: string) => f.stages.find((s) => s.id === id)?.status;
  const design = status("design");
  const items: Item[] = [
    { label: t("spec"), ok: f.spec_approved },
    { label: t("design"), ok: design === "done" || design === "skipped" },
  ];
  const doneWhen = doneWhenOf(f);
  if (doneWhen.total > 0) {
    items.push({ label: t("criteria"), ok: doneWhen.reported ? doneWhen.met >= doneWhen.total : null, note: doneWhen.reported ? t("ofTotal", { met: doneWhen.met, total: doneWhen.total }) : t("noReport") });
  }
  items.push({ label: t("checks"), ok: status("qa") === "done" ? true : f.checks?.ok === false && !f.checks.stale ? false : null, note: status("qa") === "done" ? undefined : f.checks?.ok === false ? t("lastFailed") : t("notRun") });
  if (f.screen_checks.length > 0) {
    const failed = failedScreens(f);
    const stale = f.screen_checks.some((c) => c.stale);
    items.push({
      label: t("screens"),
      ok: failed.length > 0 ? false : stale ? null : true,
      note: failed.length > 0 ? t("screensFailed", { names: failed.join(", ") }) : stale ? t("screensStale") : t("screensPassed", { n: f.screen_checks.length }),
    });
  }
  if (pr) {
    const failing = pr.checks.filter((c) => c.state === "fail").length;
    const pending = pr.checks.filter((c) => c.state === "pending").length;
    items.push({
      label: t("ci"),
      ok: failing > 0 ? false : pending > 0 ? null : true,
      note: failing > 0 ? t("failing", { n: failing }) : pending > 0 ? t("running", { n: pending }) : pr.checks.length === 0 ? t("noneSetUp") : undefined,
    });
    items.push({ label: t("review"), ok: pr.comments.length === 0 ? true : null, note: pr.comments.length > 0 ? t("toLook", { n: pr.comments.length }) : t("none") });
  }
  return items;
}

export function Checklist({ items }: { items: Item[] }) {
  const t = useT(text);
  const done = items.filter((i) => i.ok === true).length;
  return (
    <section className={styles.card} aria-label={t("title")}>
      <div className={styles.cardHead}>
        <h3 className={styles.cardTitle}>{t("title")}</h3>
        <span className={styles.count}>
          {t("ofTotal", { met: done, total: items.length })}
        </span>
      </div>
      <ul className={styles.checklist}>
        {items.map((i) => (
          <li key={i.label} className={styles.checkItem}>
            <span className={`${styles.mark} ${i.ok === true ? styles.markOk : i.ok === false ? styles.markBad : styles.markWait}`} aria-label={t(i.ok === true ? "done" : i.ok === false ? "notDone" : "waiting")}>
              {i.ok === true ? <Icon name="check" size={11} /> : i.ok === false ? <Icon name="x" size={10} /> : null}
            </span>
            <span className={styles.checkLabel}>{i.label}</span>
            {i.note && <span className={styles.checkNote}>{i.note}</span>}
          </li>
        ))}
      </ul>
    </section>
  );
}
