import type { RepoInfo } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { TrackerRows } from "../../shared/connect/Trackers";
import { ConfluenceConnect } from "../../shared/confluence";
import { NotionConnect } from "../../shared/notion";
import styles from "./Settings.module.css";

const text: Dict<"issues" | "footer" | "docs" | "docsFooter" | "openDocs" | "openConfluence"> = {
  en: {
    issues: "Issues",
    footer: "Start a feature from an issue on New feature. Its pull request links back to the issue.",
    docs: "Docs",
    docsFooter: "Pick the pages each repository reads, and where its docs are published, on Docs → Notion and Docs → Confluence.",
    openDocs: "Open Docs → Notion",
    openConfluence: "Open Docs → Confluence",
  },
  ko: {
    issues: "이슈",
    footer: "새 기능 화면에서 이슈로 기능을 시작할 수 있어요. 그 PR은 이슈와 연결돼요.",
    docs: "문서",
    docsFooter: "저장소마다 읽을 문서와 게시할 곳은 문서 → Notion에서 골라요.",
    openDocs: "문서 → Notion 열기",
    openConfluence: "문서 → Confluence 열기",
  },
};

export function Integrations({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  return (
    <>
      <section className={styles.section}>
        <h2 className={styles.sectionTitle}>{t("issues")}</h2>
        <div className={styles.card}>
          <TrackerRows repo={repo.path} />
        </div>
        <p className={styles.help}>{t("footer")}</p>
      </section>
      <section className={styles.section}>
        <h2 className={styles.sectionTitle}>{t("docs")}</h2>
        <div className={styles.card}>
          <NotionConnect />
        </div>
        <div className={styles.card}>
          <ConfluenceConnect />
        </div>
        <p className={styles.help}>
          {t("docsFooter")}{" "}
          <button className={styles.textLink} onClick={() => go({ name: "docs", view: "notion" })}>
            {t("openDocs")}
          </button>{" "}
          <button className={styles.textLink} onClick={() => go({ name: "docs", view: "confluence" })}>
            {t("openConfluence")}
          </button>
        </p>
      </section>
    </>
  );
}
