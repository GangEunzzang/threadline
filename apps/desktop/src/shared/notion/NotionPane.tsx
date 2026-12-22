import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { useNotion, useNotionActions, useNotionAutoSync } from "./api";
import { NotionConnect } from "./NotionConnect";
import { NotionIssueCard } from "./NotionIssueCard";
import { NotionPublish } from "./NotionPublish";
import { NotionSources } from "./NotionSources";
import styles from "./Notion.module.css";

const text: Dict<"title" | "sub" | "account"> = {
  en: { title: "Notion", sub: "Read the pages your team keeps in Notion as docs here, and publish this repository’s docs to the team.", account: "Workspace" },
  ko: { title: "Notion", sub: "팀이 Notion에 둔 문서를 여기 문서로 읽고, 이 저장소의 문서를 팀에 게시해요.", account: "워크스페이스" },
};

/** Settings → Notion: the workspace, what is read from it and what goes out to it. */
export function NotionPane({ repo }: { repo: string }) {
  const t = useT(text);
  const notion = useNotion(repo);
  const actions = useNotionActions(repo);
  const [ask, setAsk] = useState(0);
  const view = notion.data;
  useNotionAutoSync(repo, view);
  const c = view?.connection;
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
          <NotionConnect ask={ask} />
        </div>
      </section>
      {view && (c?.state !== "off" || view.sources.length > 0) && <NotionSources repo={repo} view={view} />}
      {view && (c?.state !== "off" || view.published.length > 0) && <NotionPublish repo={repo} view={view} />}
    </div>
  );
}
