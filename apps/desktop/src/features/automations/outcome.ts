import type { AutomationRun, AutomationView, RunOutcome } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";
import { resetTime } from "../../shared/time";

export type Tone = "ok" | "bad" | "you" | "run" | "quiet";

const text: Dict<
  | "busy" | "limit" | "limitAt" | "running" | "checking" | "question" | "checksFailed" | "pr" | "prNumber" | "nothing" | "files" | "filesOne"
  | "failed" | "missed" | "nearLimit" | "stillRunning" | "paused" | "never" | "afterWake" | "byHand" | "byPush" | "byPr"
> = {
  en: {
    busy: "Waiting · other agents working",
    limit: "Waiting for the plan limit",
    limitAt: "Waiting for the limit · {time}",
    running: "Running",
    checking: "Running checks",
    question: "Needs you · a question",
    checksFailed: "Needs you · checks failed",
    pr: "Opened a PR",
    prNumber: "Opened PR #{n}",
    nothing: "Done · nothing to change",
    files: "Done · {n} files",
    filesOne: "Done · {n} file",
    failed: "Failed · {reason}",
    missed: "Skipped · Mac was off or asleep",
    nearLimit: "Skipped · near the plan limit",
    stillRunning: "Skipped · last run still going",
    paused: "Paused",
    never: "Not run yet",
    afterWake: "after wake",
    byHand: "by hand",
    byPush: "push {source}",
    byPr: "PR {source}",
  },
  ko: {
    busy: "대기 · 다른 에이전트 작업 중",
    limit: "한도 초기화 대기",
    limitAt: "한도 초기화 대기 · {time}",
    running: "실행 중",
    checking: "점검 중",
    question: "내 차례 · 질문",
    checksFailed: "내 차례 · 점검 실패",
    pr: "PR 열림",
    prNumber: "PR #{n} 열림",
    nothing: "완료 · 변경 없음",
    files: "완료 · 파일 {n}개",
    filesOne: "완료 · 파일 {n}개",
    failed: "실패 · {reason}",
    missed: "건너뜀 · Mac 꺼짐 또는 잠자기",
    nearLimit: "건너뜀 · 한도 임박",
    stillRunning: "건너뜀 · 이전 실행 진행 중",
    paused: "일시정지",
    never: "실행 기록 없음",
    afterWake: "깨어난 뒤",
    byHand: "수동",
    byPush: "푸시 {source}",
    byPr: "PR {source}",
  },
};

export function prNumber(url: string): string | null {
  return /\/pull\/(\d+)/.exec(url)?.[1] ?? null;
}

/** First line of a failure, short enough for one row. */
function short(reason: string): string {
  const line = reason.split("\n").find((l) => l.trim())?.trim() ?? "";
  return line.length > 90 ? `${line.slice(0, 89)}…` : line;
}

export function outcomeText(outcome: RunOutcome, now = Date.now()): { text: string; tone: Tone } {
  const t = tr(text);
  switch (outcome.state) {
    case "waiting":
      if (outcome.reason === "busy") return { text: t("busy"), tone: "quiet" };
      return { text: outcome.until_ms ? t("limitAt", { time: resetTime(outcome.until_ms, now) }) : t("limit"), tone: "quiet" };
    case "running":
      return { text: t("running"), tone: "run" };
    case "checking":
      return { text: t("checking"), tone: "run" };
    case "needs_you":
      return { text: outcome.checks_failed ? t("checksFailed") : t("question"), tone: "you" };
    case "done": {
      if (outcome.pr) {
        const n = prNumber(outcome.pr);
        return { text: n ? t("prNumber", { n }) : t("pr"), tone: "ok" };
      }
      if (outcome.files === 0) return { text: t("nothing"), tone: "quiet" };
      return { text: t.plural(outcome.files, "filesOne", "files"), tone: "ok" };
    }
    case "failed":
      return { text: t("failed", { reason: short(outcome.reason) }), tone: "bad" };
    case "skipped":
      return { text: outcome.reason === "missed" ? t("missed") : outcome.reason === "limit" ? t("nearLimit") : t("stillRunning"), tone: "quiet" };
  }
}

export function triggerText(run: AutomationRun): string | null {
  const t = tr(text);
  const source = run.source ?? "";
  switch (run.trigger) {
    case "missed":
      return t("afterWake");
    case "manual":
      return t("byHand");
    case "push":
      return t("byPush", { source });
    case "pull_request":
      return t("byPr", { source });
    default:
      return null;
  }
}

/** What the list shows in its last-run column. */
export function lastRun(view: AutomationView, now = Date.now()): { text: string; tone: Tone } {
  const t = tr(text);
  const last = view.runs[0];
  if (last && (last.outcome.state === "running" || last.outcome.state === "checking" || last.outcome.state === "needs_you")) return outcomeText(last.outcome, now);
  if (!view.on) return { text: t("paused"), tone: "quiet" };
  return last ? outcomeText(last.outcome, now) : { text: t("never"), tone: "quiet" };
}
