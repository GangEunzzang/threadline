import type { RepoInfo } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { TrackerRows } from "../../shared/connect/Trackers";
import { ConfluencePane } from "../../shared/confluence";
import { NotionPane } from "../../shared/notion";
import styles from "./Settings.module.css";

const text: Dict<"issues" | "footer" | "docsFooter" | "openDocs"> = {
  en: {
    issues: "Issues",
    footer: "Start a feature from an issue on New feature. Its pull request links back to the issue.",
    docsFooter: "The pages picked here show in Docs, in the workspace’s own section at the top of the list.",
    openDocs: "Open Docs",
  },
  ko: {
    issues: "이슈",
    footer: "새 기능 화면에서 이슈로 기능을 시작할 수 있어요. 그 PR은 이슈와 연결돼요.",
    docsFooter: "여기서 고른 문서는 문서 화면 목록 맨 위의 워크스페이스 영역에 보여요.",
    openDocs: "문서 열기",
  },
};

function DocsFooter() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  return (
    <p className={styles.help}>
      {t("docsFooter")}{" "}
      <button className={styles.textLink} onClick={() => go({ name: "docs" })}>
        {t("openDocs")}
      </button>
    </p>
  );
}

export function IssueTrackers({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <TrackerRows repo={repo.path} />
      </div>
      <p className={styles.help}>{t("footer")}</p>
    </section>
  );
}

export function NotionSettings({ repo }: { repo: RepoInfo }) {
  return (
    <section className={styles.section} id="settings-notion" aria-label="Notion">
      <NotionPane repo={repo.path} />
      <DocsFooter />
    </section>
  );
}

export function ConfluenceSettings({ repo }: { repo: RepoInfo }) {
  return (
    <section className={styles.section} id="settings-confluence" aria-label="Confluence">
      <ConfluencePane repo={repo.path} />
      <DocsFooter />
    </section>
  );
}
