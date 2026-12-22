import type { RepoInfo } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { TrackerRows } from "../../shared/connect/Trackers";
import { useEffect, useRef } from "react";
import { ConfluencePane } from "../../shared/confluence";
import { NotionPane } from "../../shared/notion";
import styles from "./Settings.module.css";

const text: Dict<"issues" | "footer" | "docsFooter" | "openDocs"> = {
  en: {
    issues: "Issues",
    footer: "Start a feature from an issue on New feature. Its pull request links back to the issue.",
    docsFooter: "The pages picked here show in Docs, in the workspace’s tree under the repository’s own docs.",
    openDocs: "Open Docs",
  },
  ko: {
    issues: "이슈",
    footer: "새 기능 화면에서 이슈로 기능을 시작할 수 있어요. 그 PR은 이슈와 연결돼요.",
    docsFooter: "여기서 고른 문서는 문서 화면에서 저장소 문서 아래 워크스페이스 트리에 보여요.",
    openDocs: "문서 열기",
  },
};

export function Integrations({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const at = useRoute((s) => (s.view.name === "settings" ? s.view.at : undefined));
  const notion = useRef<HTMLElement>(null);
  const confluence = useRef<HTMLElement>(null);
  // Arriving for Notion or Confluence scrolls its section into view inside the settings page, without moving the app's own panels.
  useEffect(() => {
    const el = at === "notion" ? notion.current : at === "confluence" ? confluence.current : null;
    if (!el) return;
    for (let up = el.parentElement; up; up = up.parentElement) {
      if (up.scrollHeight > up.clientHeight + 1 && /(auto|scroll)/.test(getComputedStyle(up).overflowY)) {
        up.scrollTo({ top: el.getBoundingClientRect().top - up.getBoundingClientRect().top + up.scrollTop - 16 });
        break;
      }
    }
  }, [at]);
  return (
    <>
      <section className={styles.section}>
        <h2 className={styles.sectionTitle}>{t("issues")}</h2>
        <div className={styles.card}>
          <TrackerRows repo={repo.path} />
        </div>
        <p className={styles.help}>{t("footer")}</p>
      </section>
      <section className={styles.section} ref={notion} id="settings-notion" aria-label="Notion">
        <NotionPane repo={repo.path} />
        <p className={styles.help}>
          {t("docsFooter")}{" "}
          <button className={styles.textLink} onClick={() => go({ name: "docs" })}>
            {t("openDocs")}
          </button>
        </p>
      </section>
      <section className={styles.section} ref={confluence} id="settings-confluence" aria-label="Confluence">
        <ConfluencePane repo={repo.path} />
        <p className={styles.help}>
          {t("docsFooter")}{" "}
          <button className={styles.textLink} onClick={() => go({ name: "docs" })}>
            {t("openDocs")}
          </button>
        </p>
      </section>
    </>
  );
}
