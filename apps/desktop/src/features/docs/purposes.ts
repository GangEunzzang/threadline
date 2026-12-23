import type { Purpose } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";

type Key = Purpose | "other";

const text: Dict<`${Key}One` | `${Key}Many` | `${Key}Help`> = {
  en: {
    tutorialOne: "Tutorial",
    tutorialMany: "Tutorials",
    tutorialHelp: "Learning by doing",
    how_toOne: "How-to",
    how_toMany: "How-to guides",
    how_toHelp: "Steps for one task",
    referenceOne: "Look-up",
    referenceMany: "Look-up",
    referenceHelp: "Facts to look up",
    explanationOne: "Explanation",
    explanationMany: "Explanation",
    explanationHelp: "Why and how it fits",
    otherOne: "Not for readers",
    otherMany: "Changelogs, agents and meta",
    otherHelp: "Changelogs, agent instructions and repo meta",
  },
  ko: {
    tutorialOne: "튜토리얼",
    tutorialMany: "튜토리얼",
    tutorialHelp: "따라 하며 배우기",
    how_toOne: "방법 안내",
    how_toMany: "방법 안내",
    how_toHelp: "한 작업의 단계",
    referenceOne: "찾아보기",
    referenceMany: "찾아보기",
    referenceHelp: "필요할 때 찾아보는 사실",
    explanationOne: "설명",
    explanationMany: "설명",
    explanationHelp: "이유와 맞물림",
    otherOne: "독자용 아님",
    otherMany: "변경 기록·에이전트·메타",
    otherHelp: "변경 기록, 에이전트 지침, 저장소 메타",
  },
};

/** A purpose's name: one doc's (`n` = 1) or a group's heading; `help` says what it is for. */
export function usePurposeLabel() {
  const t = useT(text);
  return Object.assign((k: Key, n = 2) => t(`${k}${n === 1 ? "One" : "Many"}`), { help: (k: Key) => t(`${k}Help`) });
}
