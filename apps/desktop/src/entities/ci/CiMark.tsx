import type { PrWatch } from "@threadline/api-client";
import { tr, useT, type Dict, type T } from "../../shared/i18n";
import styles from "./Ci.module.css";
import { failingNames, holdOf, progress } from "./model";

type Key = "failed" | "failedPlain" | "running" | "ready" | "readyApproved" | "passed" | "none" | "h_changes" | "h_review" | "h_conflicts" | "h_behind" | "h_draft" | "mergeFailed";

const text: Dict<Key> = {
  en: {
    failed: "Checks failed: {names}",
    failedPlain: "Checks failed",
    running: "Checks running · {done}/{all}",
    ready: "Ready to merge",
    readyApproved: "Ready to merge · approved",
    passed: "Checks passed",
    none: "No checks",
    h_changes: "changes requested",
    h_review: "needs review",
    h_conflicts: "conflicts",
    h_behind: "behind {base}",
    h_draft: "draft",
    mergeFailed: "Couldn’t merge it automatically: {error}",
  },
  ko: {
    failed: "점검 실패: {names}",
    failedPlain: "점검 실패",
    running: "점검 중 · {done}/{all}",
    ready: "병합 가능",
    readyApproved: "병합 가능 · 승인됨",
    passed: "점검 통과",
    none: "점검 없음",
    h_changes: "변경 요청",
    h_review: "리뷰 필요",
    h_conflicts: "충돌",
    h_behind: "{base}보다 뒤처짐",
    h_draft: "초안",
    mergeFailed: "자동 병합 실패: {error}",
  },
};

function line(t: T<Key>, pr: PrWatch, names = true): string {
  switch (pr.state) {
    case "failed": {
      const failing = failingNames(pr);
      return names && failing.length > 0 ? t("failed", { names: failing.join(", ") }) : t("failedPlain");
    }
    case "running": {
      const { done, all } = progress(pr);
      return t("running", { done, all });
    }
    case "ready":
      return pr.review === "approved" ? t("readyApproved") : t("ready");
    case "passed": {
      const hold = holdOf(pr);
      return hold ? `${t("passed")} · ${t(`h_${hold}`, { base: pr.base })}` : t("passed");
    }
    default:
      return t("none");
  }
}

/** Where a pull request's checks stand, in words: "Checks failed: unit, lint", "Ready to merge · approved". */
export function ciText(pr: PrWatch): string {
  return line(tr(text), pr);
}

export function useCiText() {
  const t = useT(text);
  return (pr: PrWatch, names = true) => line(t, pr, names);
}

/** A dot in the state's colour and the state in words. Nothing when no check ran. */
export function CiMark({ pr, names = true }: { pr: PrWatch; names?: boolean }) {
  const t = useT(text);
  if (pr.state === "none") return null;
  const words = line(t, pr, names);
  const title = [`#${pr.number} ${pr.title}`, line(t, pr), pr.merge_error ? t("mergeFailed", { error: pr.merge_error }) : ""].filter(Boolean).join("\n");
  return (
    <span className={styles.mark} title={title}>
      <span className={`${styles.dot} ${styles[`dot_${pr.state}`] ?? ""}`} aria-hidden />
      <span className={styles.markText}>{words}</span>
    </span>
  );
}
