import type { NotionIssue } from "@threadline/api-client";
import { Button, StateCard } from "@threadline/ui";
import { useT, type Dict } from "../i18n";

const text: Dict<
  | "offTitle" | "offBody" | "connect" | "revokedTitle" | "revokedBody" | "reconnect" | "sharedTitle" | "sharedTitleAbout" | "sharedBody" | "again"
  | "slowTitle" | "slowBody" | "slowBodyPlain" | "otherTitle" | "otherTitleAbout" | "readOnlyTitle" | "readOnlyBody"
> = {
  en: {
    offTitle: "Connect Notion first",
    offBody: "Paste an integration token or sign in. It is kept in your macOS keychain.",
    connect: "Connect Notion",
    revokedTitle: "Notion turned the saved token down",
    revokedBody: "It was revoked or replaced. Pages already read stay here; connect again to go on.",
    reconnect: "Reconnect",
    sharedTitle: "A page isn’t shared with the integration",
    sharedTitleAbout: "“{about}” isn’t shared with the integration",
    sharedBody: "In Notion open it, then ••• → Connections → add {integration}. Pages already read stay here.",
    again: "Try again",
    readOnlyTitle: "Notion lets {integration} read, but not edit",
    readOnlyBody: "Your edits are kept here and wait. In Notion open the integration’s settings → Capabilities, tick Update content and Insert content, save, then try again.",
    slowTitle: "Notion asked to slow down",
    slowBody: "Try again in {n} seconds. What was read so far is kept.",
    slowBodyPlain: "Try again in a moment. What was read so far is kept.",
    otherTitle: "Notion didn’t answer as expected",
    otherTitleAbout: "Notion didn’t answer as expected for “{about}”",
  },
  ko: {
    offTitle: "먼저 Notion 연결",
    offBody: "통합 토큰을 붙여 넣거나 로그인해 주세요. macOS 키체인에 저장돼요.",
    connect: "Notion 연결",
    revokedTitle: "Notion이 저장된 토큰을 거절했어요",
    revokedBody: "토큰이 폐기됐거나 바뀌었어요. 이미 가져온 문서는 그대로예요. 다시 연결해 주세요.",
    reconnect: "다시 연결",
    sharedTitle: "통합과 공유되지 않은 문서가 있어요",
    sharedTitleAbout: "“{about}”이(가) 통합과 공유되지 않았어요",
    sharedBody: "Notion에서 그 문서를 열고 ••• → 연결 → {integration} 추가. 이미 가져온 문서는 그대로예요.",
    again: "다시 시도",
    readOnlyTitle: "Notion이 {integration}에 읽기만 허용하고 편집은 허용하지 않아요",
    readOnlyBody: "수정한 내용은 여기에 보관돼 기다려요. Notion에서 통합 설정 → 기능을 열고 콘텐츠 업데이트와 콘텐츠 입력을 켜고 저장한 뒤 다시 시도해 주세요.",
    slowTitle: "Notion이 요청을 줄여 달라고 했어요",
    slowBody: "{n}초 뒤에 다시 시도해 주세요. 지금까지 가져온 것은 그대로예요.",
    slowBodyPlain: "잠시 뒤 다시 시도해 주세요. 지금까지 가져온 것은 그대로예요.",
    otherTitle: "Notion이 예상과 다르게 답했어요",
    otherTitleAbout: "“{about}”을(를) 읽는 중 Notion이 예상과 다르게 답했어요",
  },
};

/** What went wrong with Notion and the one thing that fixes it. */
export function NotionIssueCard({ issue, integration, busy, onConnect, onRetry }: { issue: NotionIssue; integration?: string | null; busy?: boolean; onConnect: () => void; onRetry?: () => void }) {
  const t = useT(text);
  const retry = onRetry && (
    <Button disabled={busy} onClick={onRetry}>
      {t("again")}
    </Button>
  );
  switch (issue.kind) {
    case "not_connected":
      return (
        <StateCard size="inline" icon="lock" tone="you" title={t("offTitle")} actions={<Button kind="primary" onClick={onConnect}>{t("connect")}</Button>}>
          {t("offBody")}
        </StateCard>
      );
    case "revoked":
      return (
        <StateCard size="inline" icon="lock" tone="bad" role="alert" title={t("revokedTitle")} actions={<Button kind="primary" onClick={onConnect}>{t("reconnect")}</Button>}>
          {t("revokedBody")}
        </StateCard>
      );
    case "not_shared":
      return (
        <StateCard size="inline" icon="eyes" tone="you" role="alert" title={issue.about ? t("sharedTitleAbout", { about: issue.about }) : t("sharedTitle")} actions={retry}>
          {t("sharedBody", { integration: integration || "Threadline" })}
        </StateCard>
      );
    case "read_only":
      return (
        <StateCard size="inline" icon="lock" tone="you" role="alert" title={t("readOnlyTitle", { integration: integration || "Threadline" })} actions={retry}>
          {t("readOnlyBody")}
        </StateCard>
      );
    case "rate_limited":
      return (
        <StateCard size="inline" icon="clock" tone="you" role="alert" title={t("slowTitle")} actions={retry}>
          {issue.retry_after ? t("slowBody", { n: issue.retry_after }) : t("slowBodyPlain")}
        </StateCard>
      );
    default:
      return (
        <StateCard size="inline" icon="alert" tone="bad" role="alert" title={issue.about ? t("otherTitleAbout", { about: issue.about }) : t("otherTitle")} actions={retry}>
          {issue.message}
        </StateCard>
      );
  }
}
