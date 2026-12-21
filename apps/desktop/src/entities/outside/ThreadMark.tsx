import type { ThreadState } from "@threadline/api-client";
import { StatusIcon } from "@threadline/ui";
import { tr, useT, type Dict } from "../../shared/i18n";

const text: Dict<ThreadState> = {
  en: { waiting: "Waiting on you", working: "Agent working", in_review: "In review", local: "Not merged", merged: "Merged", quiet: "No changes" },
  ko: { waiting: "내 차례", working: "에이전트 작업 중", in_review: "리뷰 중", local: "병합 전", merged: "병합됨", quiet: "변경 없음" },
};

const MARK: Record<ThreadState, { state: "needs_you" | "active" | "done" | "waiting"; progress: number }> = {
  waiting: { state: "needs_you", progress: 0.5 },
  working: { state: "active", progress: 0.5 },
  in_review: { state: "active", progress: 0.8 },
  local: { state: "active", progress: 0.4 },
  merged: { state: "done", progress: 1 },
  quiet: { state: "waiting", progress: 0 },
};

export function threadStateText(state: ThreadState, t = tr(text)): string {
  return t(state);
}

export function useThreadStateText() {
  const t = useT(text);
  return (state: ThreadState) => t(state);
}

/** The same ring features use: orange when an outside session waits on you, accent while work is under way, a green check once it landed. */
export function ThreadMark({ state, size }: { state: ThreadState; size?: number }) {
  const t = useT(text);
  const mark = MARK[state];
  return <StatusIcon state={mark.state} progress={mark.progress} size={size} label={t(state)} />;
}
