import type { FeatureView } from "@threadline/api-client";
import type { Dict } from "../../shared/i18n";

export type StepKey = "describe" | "approve" | "design" | "build" | "check" | "ship";
export type GuideStep = { key: StepKey; tab?: "spec" | "design" | "changes" | "checks" | "ship" };
export type StepState = "done" | "current" | "todo";

export const STEPS: GuideStep[] = [
  { key: "describe" },
  { key: "approve", tab: "spec" },
  { key: "design", tab: "design" },
  { key: "build", tab: "changes" },
  { key: "check", tab: "checks" },
  { key: "ship", tab: "ship" },
];

export const stepText: Dict<`${StepKey}Title` | `${StepKey}Body`> = {
  en: {
    describeTitle: "Describe a feature",
    describeBody: "Write it like you’d tell a teammate. The first line becomes the title.",
    approveTitle: "Approve the spec",
    approveBody: "Check what will be built on the Spec tab. Nothing starts until you approve it.",
    designTitle: "See it first (optional)",
    designBody: "The agent drafts 3 designs from your design system. Pick one, ask for changes, or skip.",
    buildTitle: "Let the agent build it",
    buildBody: "Tell it what to build in the chat. It works on its own branch, so your main checkout stays untouched.",
    checkTitle: "Check it",
    checkBody: "Run your tests on the Checks tab. If something fails, send it back to the agent in one click.",
    shipTitle: "Ship it",
    shipBody: "Merge it on this machine or open a pull request on the Ship tab.",
  },
  ko: {
    describeTitle: "기능 설명하기",
    describeBody: "동료에게 말하듯 적어 주세요. 첫 줄이 제목이 돼요.",
    approveTitle: "스펙 승인하기",
    approveBody: "스펙 탭에서 무엇을 만들지 확인하세요. 승인하기 전에는 아무것도 시작하지 않아요.",
    designTitle: "먼저 보기 (선택)",
    designBody: "에이전트가 디자인 시스템으로 디자인 시안 3개를 그려요. 하나를 고르거나, 수정을 요청하거나, 건너뛰세요.",
    buildTitle: "에이전트에게 빌드 맡기기",
    buildBody: "채팅으로 만들 걸 알려 주세요. 에이전트는 자기 브랜치에서 작업해서 원래 작업 폴더는 그대로예요.",
    checkTitle: "점검하기",
    checkBody: "점검 탭에서 테스트를 실행하세요. 실패하면 한 번 눌러 에이전트에게 돌려보낼 수 있어요.",
    shipTitle: "출시하기",
    shipBody: "출시 탭에서 이 컴퓨터에 병합하거나 PR을 열어요.",
  },
};

export function stepStates(feature: FeatureView | null): StepState[] {
  const status = (id: string) => feature?.stages.find((s) => s.id === id)?.status;
  const done = [
    !!feature,
    !!feature?.spec_approved,
    status("design") === "done" || status("design") === "skipped",
    status("build") === "done",
    status("qa") === "done",
    status("ship") === "done",
  ];
  const current = done.findIndex((d) => !d);
  return done.map((d, i) => (d ? "done" : i === current ? "current" : "todo"));
}

/** The feature that got furthest, so the guide shows what's been done in this repository. */
export function furthest(features: FeatureView[]): FeatureView | null {
  let best: FeatureView | null = null;
  let most = -1;
  for (const f of features) {
    const n = stepStates(f).filter((s) => s === "done").length;
    if (n > most) {
      best = f;
      most = n;
    }
  }
  return best;
}
