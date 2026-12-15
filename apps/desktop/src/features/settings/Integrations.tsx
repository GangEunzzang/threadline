import type { RepoInfo } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { TrackerRows } from "../../shared/connect/Trackers";
import styles from "./Settings.module.css";

const text: Dict<"issues" | "footer"> = {
  en: {
    issues: "Issues",
    footer: "Start a feature from an issue on New feature. Its pull request links back to the issue.",
  },
  ko: {
    issues: "이슈",
    footer: "새 기능 화면에서 이슈로 기능을 시작할 수 있어요. 그 PR은 이슈와 연결돼요.",
  },
};

export function Integrations({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("issues")}</h2>
      <div className={styles.card}>
        <TrackerRows repo={repo.path} />
      </div>
      <p className={styles.help}>{t("footer")}</p>
    </section>
  );
}
