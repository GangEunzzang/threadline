import type { FeatureView } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";
import { resetTime } from "../../shared/time";
import { runEndOfStage, runEndText } from "./runEnd";

export type NeedTab = "spec" | "design" | "changes" | "checks" | "ship";
/**
 * `text` says what the feature waits on, for a row or a tab; `step` says what to do about it, for the Next step card, when the two read differently.
 * `start`: the agent hasn't been asked to build yet, so the next step can send the first message for you. `approve`: the action approves the spec.
 */
export type Need = { kind: "approve" | "decide" | "failed" | "ready"; text: string; step?: string; action: string; tab: NeedTab; chat?: boolean; start?: boolean; approve?: boolean };

const text: Dict<
  | "specWaiting" | "approveSpec" | "specEmpty" | "writeSpec" | "answerOne" | "answerMany" | "answer" | "noDesigns" | "openDesign" | "designsReady" | "pickDesign" | "designOrSkip" | "decide"
  | "replyInChat" | "tellAgent" | "writeInChat" | "startBuilding" | "checksFailed" | "seeChecks" | "runChecksOn" | "runChecks"
  | "readyToShip" | "shipIt" | "seeLeft" | "limitHit" | "limitResets" | "asked" | "permission" | "computer" | "ciFailed" | "seePr" | "prClosed" | "gate"
  | "stepAnswerOne" | "stepAnswerMany" | "stepSpecEmpty" | "stepSpecWaiting" | "stepNoDesigns" | "stepDesigns" | "stepRunFailed" | "stepChecksFailed" | "stepCiFailed" | "stepPrClosed" | "stepShip" | "stepRunChecks" | "stepGoOn"
> = {
  en: {
    specWaiting: "Spec waiting for your approval",
    approveSpec: "Approve spec",
    specEmpty: "Only the request is written",
    writeSpec: "Write the spec",
    answerOne: "Answer the agent’s question",
    answerMany: "Answer the agent’s {n} questions",
    answer: "Answer",
    noDesigns: "No designs came back",
    openDesign: "Open design",
    designsReady: "Designs ready to pick",
    pickDesign: "Pick a design",
    designOrSkip: "Design it, or skip to build",
    decide: "Decide",
    replyInChat: "Reply in chat",
    tellAgent: "Tell the agent what to build",
    writeInChat: "Write in chat",
    startBuilding: "Start building",
    checksFailed: "Checks failed",
    seeChecks: "See checks",
    runChecksOn: "Run checks on the changes",
    runChecks: "Run checks",
    readyToShip: "Ready to ship",
    shipIt: "Ship it",
    seeLeft: "See what’s left",
    limitHit: "Hit the rate limit",
    limitResets: "Hit the rate limit · resets {time}",
    asked: "The agent asked: {question}",
    permission: "The agent needs permission: {what}",
    computer: "The agent wants to use {app}",
    ciFailed: "CI checks failed on the pull request",
    seePr: "See pull request",
    prClosed: "Pull request closed without merging",
    gate: "Needs your decision: {question}",
    stepAnswerOne: "Answer the agent’s question",
    stepAnswerMany: "Answer the agent’s {n} questions",
    stepSpecEmpty: "Only the request is written",
    stepSpecWaiting: "Read the spec and approve it",
    stepNoDesigns: "Ask for the designs again",
    stepDesigns: "Pick a design",
    stepRunFailed: "See why the run failed and ask again",
    stepGoOn: "Tell the agent how to go on",
    stepChecksFailed: "Fix the checks that failed",
    stepCiFailed: "Look at the CI checks that failed",
    stepPrClosed: "Reopen the pull request or open a new one",
    stepShip: "Ship it",
    stepRunChecks: "Run checks on the changes",
  },
  ko: {
    specWaiting: "스펙 승인을 기다려요",
    approveSpec: "스펙 승인",
    specEmpty: "요청만 적힌 스펙",
    writeSpec: "스펙 쓰기",
    answerOne: "에이전트 질문 1개",
    answerMany: "에이전트 질문 {n}개",
    answer: "답하기",
    noDesigns: "디자인 시안이 오지 않았어요",
    openDesign: "디자인 열기",
    designsReady: "디자인 시안을 고를 수 있어요",
    pickDesign: "시안 고르기",
    designOrSkip: "디자인하거나 빌드로 넘어가요",
    decide: "정하기",
    replyInChat: "채팅으로 답하기",
    tellAgent: "에이전트에게 만들 걸 알려 주세요",
    writeInChat: "채팅에 쓰기",
    startBuilding: "빌드 시작",
    checksFailed: "점검에 실패했어요",
    seeChecks: "점검 보기",
    runChecksOn: "변경 사항을 점검해요",
    runChecks: "점검 실행",
    readyToShip: "출시할 수 있어요",
    shipIt: "출시하기",
    seeLeft: "남은 항목 보기",
    limitHit: "사용 한도 도달",
    limitResets: "사용 한도 도달 · {time} 초기화",
    asked: "에이전트 질문: {question}",
    permission: "에이전트 권한 요청: {what}",
    computer: "에이전트 앱 사용 요청: {app}",
    ciFailed: "PR의 CI 점검에 실패했어요",
    seePr: "PR 보기",
    prClosed: "PR이 병합되지 않고 닫혔어요",
    gate: "결정 필요: {question}",
    stepAnswerOne: "에이전트 질문에 답해 주세요",
    stepAnswerMany: "에이전트 질문 {n}개에 답해 주세요",
    stepSpecEmpty: "스펙 내용을 채워 주세요",
    stepSpecWaiting: "스펙을 읽고 승인해 주세요",
    stepNoDesigns: "디자인 시안을 다시 요청해 주세요",
    stepDesigns: "디자인 시안을 골라 주세요",
    stepRunFailed: "실패한 이유를 보고 다시 요청해 주세요",
    stepGoOn: "어떻게 이어갈지 알려 주세요",
    stepChecksFailed: "실패한 점검을 고쳐 주세요",
    stepCiFailed: "PR에서 실패한 CI를 확인해 주세요",
    stepPrClosed: "PR을 다시 열거나 새로 열어 주세요",
    stepShip: "출시해 주세요",
    stepRunChecks: "변경 사항을 점검해 주세요",
  },
};

const status = (f: FeatureView, id: string) => f.stages.find((s) => s.id === id);

/** Only the request is written; every section is still empty. */
export function isThin(spec: string): boolean {
  const lines = spec.split("\n");
  const at = lines.findIndex((l) => l.trimStart().startsWith("## "));
  return at < 0 || lines.slice(at).every((l) => !l.trim() || l.trim().startsWith("## ") || l.trim() === "-" || l.trim() === "*");
}

/** What a feature is waiting on from you right now, if anything. */
export function needOf(f: FeatureView): Need | null {
  const t = tr(text);
  const spec = status(f, "spec");
  const design = status(f, "design");
  const build = status(f, "build");
  const qa = status(f, "qa");
  const ship = status(f, "ship");
  if (spec?.status === "needs_you") {
    const open = f.questions.filter((q) => !q.answer).length;
    if (open > 0) return { kind: "approve", text: open === 1 ? t("answerOne") : t("answerMany", { n: open }), step: open === 1 ? t("stepAnswerOne") : t("stepAnswerMany", { n: open }), action: t("answer"), tab: "spec" };
    if (isThin(f.spec)) return { kind: "approve", text: t("specEmpty"), step: t("stepSpecEmpty"), action: t("writeSpec"), tab: "spec" };
    if (f.reviewing) return { kind: "approve", text: t("specWaiting"), step: t("stepSpecWaiting"), action: t("approveSpec"), tab: "spec" };
    return { kind: "approve", text: t("specWaiting"), step: t("stepSpecWaiting"), action: t("approveSpec"), tab: "spec", approve: true };
  }
  if (f.gate) return { kind: "decide", text: t("gate", { question: f.gate.question }), action: t("decide"), tab: "changes", chat: true };
  if (f.asked) {
    const text =
      f.asked.kind === "question" ? t("asked", { question: f.asked.text }) : f.asked.kind === "computer" ? t("computer", { app: f.asked.text }) : t("permission", { what: f.asked.text });
    return { kind: "decide", text, action: t("replyInChat"), tab: "changes", chat: true };
  }
  if (design?.status === "failed") return { kind: "failed", text: t("noDesigns"), step: t("stepNoDesigns"), action: t("openDesign"), tab: "design" };
  if (design?.status === "needs_you") {
    return f.design ? { kind: "decide", text: t("designsReady"), step: t("stepDesigns"), action: t("pickDesign"), tab: "design" } : { kind: "decide", text: t("designOrSkip"), action: t("decide"), tab: "design" };
  }
  if (f.paused && (build?.say?.code === "limit_hit" || build?.status === "failed")) {
    const text = f.paused.resets_ms != null ? t("limitResets", { time: resetTime(f.paused.resets_ms) }) : t("limitHit");
    return { kind: "decide", text, action: t("replyInChat"), tab: "changes", chat: true };
  }
  if (build?.status === "failed") return { kind: "failed", text: runEndText("failed", "state"), step: t("stepRunFailed"), action: t("replyInChat"), tab: "changes", chat: true };
  const ended = build?.status === "needs_you" ? runEndOfStage(build.say?.code) : null;
  if (ended) return { kind: "decide", text: runEndText(ended, "state"), step: t("stepGoOn"), action: t("replyInChat"), tab: "changes", chat: true };
  if (build?.status === "needs_you") {
    return f.build_started
      ? { kind: "decide", text: build.note, action: t("writeInChat"), tab: "changes", chat: true }
      : { kind: "decide", text: t("tellAgent"), action: t("startBuilding"), tab: "changes", chat: true, start: true };
  }
  const landed = !!f.shipped && !f.shipped.stale && (f.shipped.method === "merge" || f.shipped.merged_ms != null);
  if (landed && ship?.status !== "failed") return null;
  if (qa?.status === "failed") return { kind: "failed", text: t("checksFailed"), step: t("stepChecksFailed"), action: t("seeChecks"), tab: "checks" };
  if (qa?.status === "needs_you") return { kind: "decide", text: t("runChecksOn"), step: t("stepRunChecks"), action: t("runChecks"), tab: "checks" };
  if (ship?.status === "failed") return { kind: "failed", text: t("ciFailed"), step: t("stepCiFailed"), action: t("seePr"), tab: "ship" };
  if (ship?.status === "needs_you" && f.shipped?.closed && !f.shipped.stale) return { kind: "decide", text: t("prClosed"), step: t("stepPrClosed"), action: t("seePr"), tab: "ship" };
  if (ship?.status === "needs_you" && ship.say?.code === "ship_unmet") return { kind: "decide", text: ship.note, action: t("seeLeft"), tab: "ship" };
  if (ship?.status === "needs_you") return { kind: "ready", text: t("readyToShip"), step: t("stepShip"), action: t("shipIt"), tab: "ship" };
  return null;
}
