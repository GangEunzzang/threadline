import type { FeatureView, Say } from "@threadline/api-client";
import { lang as phoneLang, tr, type Dict, type Lang } from "./i18n";

type Code =
  | "spec_approved" | "spec_reviewing" | "spec_answering" | "spec_question" | "spec_questions" | "spec_draft" | "waiting" | "design_approved"
  | "design_revising" | "design_drafting" | "design_skipped" | "design_pick" | "design_none" | "design_draft_or_skip" | "build_waiting_design"
  | "limit_resumes" | "limit_hit" | "build_asked" | "build_gate" | "build_permission" | "build_computer" | "build_working" | "build_ready" | "build_failed" | "build_stopped" | "build_interrupted" | "build_ended" | "file_changed"
  | "files_changed" | "build_no_changes" | "checks_running" | "qa_checking" | "qa_meets_all" | "qa_verified" | "checks_passed" | "checks_failed"
  | "qa_run_checks" | "ship_merged" | "ship_merged_github" | "ship_pr_closed" | "ship_ci_failed" | "ship_pr_open" | "ship_ready" | "ship_unmet"
  | "not_from_phone" | "unknown_repo" | "error";

const text: Dict<Code> = {
  en: {
    spec_approved: "Approved",
    spec_reviewing: "{agent} reviewing the spec",
    spec_answering: "{agent} answering about the spec",
    spec_question: "Answer {n} question",
    spec_questions: "Answer {n} questions",
    spec_draft: "Draft · approve to build",
    waiting: "Waiting",
    design_approved: "Design {key} approved",
    design_revising: "{agent} revising option {key}",
    design_drafting: "{agent} drafting designs",
    design_skipped: "Skipped",
    design_pick: "Pick a design",
    design_none: "No designs came back",
    design_draft_or_skip: "Draft designs, or skip to build",
    build_waiting_design: "Waiting for design",
    limit_resumes: "Hit the rate limit · goes on after the reset",
    limit_hit: "Hit the rate limit",
    build_asked: "The agent asked you something",
    build_gate: "Needs your decision",
    build_permission: "The agent needs permission",
    build_computer: "The agent wants to use an app",
    build_working: "{agent} working",
    build_ready: "Ready · message the agent",
    build_failed: "Last run failed",
    build_stopped: "You stopped the last run",
    build_interrupted: "Threadline stopped the last run",
    build_ended: "Last run ended early",
    file_changed: "{n} file changed",
    files_changed: "{n} files changed",
    build_no_changes: "No changes yet",
    checks_running: "Running checks",
    qa_checking: "{agent} checking the spec",
    qa_meets_all: "Meets every done-when item",
    qa_verified: "Verified by you",
    checks_passed: "Checks passed",
    checks_failed: "Checks failed",
    qa_run_checks: "Run checks",
    ship_merged: "Merged into {target}",
    ship_merged_github: "Merged on GitHub",
    ship_pr_closed: "Pull request closed",
    ship_ci_failed: "CI checks failed",
    ship_pr_open: "Pull request open",
    ship_ready: "Ready to ship",
    ship_unmet: "{met} of {total} done-when items met",
    not_from_phone: "This can only be done on the Mac.",
    unknown_repo: "This repository isn’t open on the Mac.",
    error: "Something went wrong.",
  },
  ko: {
    spec_approved: "승인됨",
    spec_reviewing: "{agent} 스펙 검토 중",
    spec_answering: "{agent} 스펙 질문 답변 중",
    spec_question: "질문 {n}개 답변 필요",
    spec_questions: "질문 {n}개 답변 필요",
    spec_draft: "초안 · 승인하면 빌드",
    waiting: "대기",
    design_approved: "시안 {key} 승인됨",
    design_revising: "{agent} 시안 {key} 수정 중",
    design_drafting: "{agent} 디자인 시안 작성 중",
    design_skipped: "건너뜀",
    design_pick: "시안 선택 필요",
    design_none: "디자인 시안 없음",
    design_draft_or_skip: "시안 만들기 또는 건너뛰고 빌드",
    build_waiting_design: "디자인 대기",
    limit_resumes: "사용 한도 도달 · 초기화 후 재개",
    limit_hit: "사용 한도 도달",
    build_asked: "에이전트 질문 있음",
    build_gate: "결정 필요",
    build_permission: "에이전트 권한 필요",
    build_computer: "에이전트 앱 사용 요청",
    build_working: "{agent} 작업 중",
    build_ready: "준비됨 · 에이전트에게 메시지",
    build_failed: "마지막 실행이 실패했어요",
    build_stopped: "마지막 실행을 멈췄어요",
    build_interrupted: "Threadline이 마지막 실행을 멈췄어요",
    build_ended: "마지막 실행이 중간에 끝났어요",
    file_changed: "파일 {n}개 변경",
    files_changed: "파일 {n}개 변경",
    build_no_changes: "변경 없음",
    checks_running: "점검 중",
    qa_checking: "{agent} 스펙 확인 중",
    qa_meets_all: "완료 조건 모두 충족",
    qa_verified: "직접 확인함",
    checks_passed: "점검 통과",
    checks_failed: "점검 실패",
    qa_run_checks: "점검 실행 필요",
    ship_merged: "{target}에 병합",
    ship_merged_github: "GitHub에서 병합",
    ship_pr_closed: "PR 닫힘",
    ship_ci_failed: "CI 점검 실패",
    ship_pr_open: "PR 열림",
    ship_ready: "출시 준비됨",
    ship_unmet: "완료 조건 {total}개 중 {met}개 충족",
    not_from_phone: "Mac에서만 할 수 있어요.",
    unknown_repo: "Mac에서 열지 않은 저장소예요.",
    error: "문제가 생겼어요.",
  },
};

function known(code: string): code is Code {
  return code in text.en;
}

/** Writes a sentence the daemon sent as a code, in the phone's language. */
export function sayText(say: Say, l: Lang = phoneLang): string {
  const t = tr(text, l);
  const n = Number(say.vars.n ?? NaN);
  if (say.code === "files_changed") return t.plural(n, "file_changed", "files_changed", say.vars);
  if (say.code === "spec_questions") return t.plural(n, "spec_question", "spec_questions", say.vars);
  return known(say.code) ? t(say.code, say.vars) : "";
}

/** The note of the first stage still to do, like the Mac's status line. */
export function statusSay(f: FeatureView): Say | null {
  return f.stages.find((s) => s.status !== "done" && s.status !== "skipped")?.say ?? null;
}

export function statusText(f: FeatureView, l: Lang = phoneLang): string {
  const say = statusSay(f);
  return say ? sayText(say, l) : "";
}

/** Error codes the phone server answers with; anything else is the daemon's text, already in the phone's language. */
export function errorText(message: string, l: Lang = phoneLang): string {
  return message === "not_from_phone" || message === "unknown_repo" || message === "error" ? tr(text, l)(message) : message;
}
