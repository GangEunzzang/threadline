import type { DocKind } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";

type Key = DocKind | "unsorted" | "obsolete";

const text: Dict<`${Key}One` | `${Key}Many`> = {
  en: {
    guideOne: "Guide",
    guideMany: "Guides",
    referenceOne: "Reference",
    referenceMany: "Reference",
    specOne: "Spec",
    specMany: "Specs",
    decisionOne: "Decision",
    decisionMany: "Decisions",
    runbookOne: "Runbook",
    runbookMany: "Runbooks",
    changelogOne: "Changelog",
    changelogMany: "Changelogs",
    agentOne: "Agent instructions",
    agentMany: "Agent instructions",
    metaOne: "Repo meta",
    metaMany: "Repo meta",
    unsortedOne: "Unsorted",
    unsortedMany: "Unsorted",
    obsoleteOne: "Obsolete",
    obsoleteMany: "Obsolete",
  },
  ko: {
    guideOne: "가이드",
    guideMany: "가이드",
    referenceOne: "레퍼런스",
    referenceMany: "레퍼런스",
    specOne: "명세",
    specMany: "명세",
    decisionOne: "결정 기록",
    decisionMany: "결정 기록",
    runbookOne: "운영 절차",
    runbookMany: "운영 절차",
    changelogOne: "변경 기록",
    changelogMany: "변경 기록",
    agentOne: "에이전트 지침",
    agentMany: "에이전트 지침",
    metaOne: "저장소 메타",
    metaMany: "저장소 메타",
    unsortedOne: "미분류",
    unsortedMany: "미분류",
    obsoleteOne: "더 이상 맞지 않음",
    obsoleteMany: "더 이상 맞지 않음",
  },
};

/** A doc kind's name: one doc's type (`n` = 1) or a group's heading. */
export function useKindLabel() {
  const t = useT(text);
  return (k: Key, n = 2) => t(`${k}${n === 1 ? "One" : "Many"}`);
}
