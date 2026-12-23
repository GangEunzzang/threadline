import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { useRoute } from "../route";
import { useNotion, useNotionActions, useNotionAutoSync } from "./api";
import { NotionChooser } from "./NotionChooser";
import { NotionConnect } from "./NotionConnect";
import { NotionIssueCard } from "./NotionIssueCard";
import { NotionPublish } from "./NotionPublish";
import { NotionSources } from "./NotionSources";
import { notionStart } from "./start";
import styles from "./Notion.module.css";

const text: Dict<"title" | "sub" | "account" | "inDocs" | "inDocsOne" | "inDocsHelp" | "readingTitle" | "readingHelp" | "unread" | "unreadHelp" | "openDocs" | "choose"> = {
  en: {
    title: "Notion",
    sub: "Read the pages your team keeps in Notion as docs here, and publish this repository’s docs to the team.",
    account: "Workspace",
    inDocs: "{n} pages are in Docs",
    inDocsOne: "1 page is in Docs",
    inDocsHelp: "They sit in the Notion section at the top of the list in Docs, beside this repository’s docs.",
    readingTitle: "Reading the pages you chose into Docs…",
    readingHelp: "They appear in Docs as soon as they are read.",
    unread: "Nothing is read into Docs yet",
    unreadHelp: "Nothing is read until you choose. Only the pages you tick come into Docs and are shown to agents.",
    openDocs: "Open Docs",
    choose: "Choose what to read",
  },
  ko: {
    title: "Notion",
    sub: "팀이 Notion에 둔 문서를 여기 문서로 읽고, 이 저장소의 문서를 팀에 게시해요.",
    account: "워크스페이스",
    inDocs: "문서 {n}개가 문서 화면에 있어요",
    inDocsOne: "문서 1개가 문서 화면에 있어요",
    inDocsHelp: "문서 화면 목록 맨 위 Notion 영역에, 이 저장소의 문서와 나란히 보여요.",
    readingTitle: "고른 문서를 문서 화면으로 읽는 중…",
    readingHelp: "읽는 대로 문서 화면에 나타나요.",
    unread: "아직 문서 화면으로 읽어 온 것이 없어요",
    unreadHelp: "고르기 전에는 아무것도 읽지 않아요. 선택한 문서만 문서 화면에 들어오고 에이전트에게 보여요.",
    openDocs: "문서 열기",
    choose: "읽을 문서 고르기",
  },
};

/** Settings → Notion: the workspace, what is read from it and what goes out to it. */
export function NotionPane({ repo }: { repo: string }) {
  const t = useT(text);
  const notion = useNotion(repo);
  const actions = useNotionActions(repo);
  const [ask, setAsk] = useState(0);
  const view = notion.data;
  useNotionAutoSync(repo, view);
  const go = useRoute((s) => s.go);
  const [choosing, setChoosing] = useState(false);
  const c = view?.connection;
  const start = notionStart(view);
  const reading = !!view && view.syncing && view.docs.length === 0 && view.sources.length > 0;
  // Once connected the card says where the pages are, or that none is read until some are chosen.
  const after = view && c?.state === "connected" && start !== "share" && (
    <div className={styles.row} data-notion-after={reading ? "reading" : view.sources.length > 0 ? "read" : "unread"}>
      <span className={styles.rowText}>
        <span className={styles.rowTitle} role="status">
          {reading ? t("readingTitle") : view.sources.length > 0 ? t.plural(view.docs.length, "inDocsOne", "inDocs") : t("unread")}
        </span>
        <span className={styles.rowMetaWrap}>{reading ? t("readingHelp") : view.sources.length > 0 ? t("inDocsHelp") : t("unreadHelp")}</span>
      </span>
      <span className={styles.actions}>
        {view.sources.length === 0 ? (
          <Button kind="primary" onClick={() => setChoosing(true)}>
            {t("choose")}
          </Button>
        ) : (
          <Button kind="primary" onClick={() => go({ name: "docs" })}>
            {t("openDocs")}
          </Button>
        )}
      </span>
    </div>
  );
  const issue = c?.issue ?? view?.issue ?? (c && c.state === "off" && (view?.sources.length ?? 0) > 0 ? { kind: "not_connected" as const, message: "", retry_after: null, about: null } : null);
  return (
    <div className={styles.pane}>
      <header className={styles.paneHead}>
        <h1 className={styles.paneTitle}>{t("title")}</h1>
        <p className={styles.help}>{t("sub")}</p>
      </header>
      {issue && view && <NotionIssueCard issue={issue} integration={c?.integration} busy={view.syncing || actions.sync.isPending} onConnect={() => setAsk((n) => n + 1)} onRetry={view.sources.length > 0 ? () => actions.sync.mutate() : undefined} />}
      <section className={styles.section} aria-label={t("account")}>
        <h2 className={styles.sectionTitle}>{t("account")}</h2>
        <div className={styles.card}>
          <NotionConnect ask={ask} after={after} />
        </div>
        {choosing && <NotionChooser repo={repo} onClose={() => setChoosing(false)} />}
      </section>
      {view && (c?.state !== "off" || view.sources.length > 0) && <NotionSources repo={repo} view={view} />}
      {view && (c?.state !== "off" || view.published.length > 0) && <NotionPublish repo={repo} view={view} />}
    </div>
  );
}
