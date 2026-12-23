import type { NotionSkipped } from "@threadline/api-client";
import { useT, type Dict } from "../i18n";

const text: Dict<"left_out" | "not_shared" | "too_deep" | "limit" | "trashed" | "unreadable"> = {
  en: {
    left_out: "Left out when you chose what to read. Tick it under Choose pages to read it.",
    not_shared: "Notion says it isn’t shared with {integration}. In Notion open it, then ••• → Connections → add {integration}.",
    too_deep: "It sits more levels below a picked page than a sync follows. Tick it on its own under Choose pages.",
    limit: "The sync had read as many pages as it reads at once. Pick fewer pages, or this one on its own.",
    trashed: "It is in Notion’s trash.",
    unreadable: "Notion won’t hand it to an integration; a linked view of a database is like that. Open it in Notion.",
  },
  ko: {
    left_out: "읽을 문서를 고를 때 뺀 문서예요. 읽으려면 문서 고르기에서 선택해 주세요.",
    not_shared: "Notion이 {integration}와(과) 공유되지 않았다고 해요. Notion에서 문서를 열고 ••• → 연결 → {integration} 추가.",
    too_deep: "고른 문서에서 동기화가 따라가는 단계보다 더 아래에 있어요. 문서 고르기에서 이 문서를 따로 선택해 주세요.",
    limit: "한 번에 읽는 문서 수를 다 채웠어요. 문서를 줄이거나 이 문서를 따로 골라 주세요.",
    trashed: "Notion 휴지통에 있어요.",
    unreadable: "Notion이 통합에 내주지 않는 항목이에요. 데이터베이스의 링크된 보기가 그래요. Notion에서 열어 주세요.",
  },
};

/** Why a page found below a picked one wasn't read, with what to do about it. */
export function useSkipReason(integration?: string | null) {
  const t = useT(text);
  return (s: Pick<NotionSkipped, "reason">) => t(s.reason, { integration: integration || "Threadline" });
}
