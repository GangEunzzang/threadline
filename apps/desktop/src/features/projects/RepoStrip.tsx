import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./RepoStrip.module.css";

const text: Dict<"label" | "home"> = {
  en: { label: "Repositories in this feature", home: "home" },
  ko: { label: "이 기능의 저장소", home: "기준" },
};

/** Which repositories the spec is about, when it's more than one. */
export function RepoStrip({ repoName, feature }: { repoName: string; feature: FeatureView }) {
  const t = useT(text);
  const others = [...feature.linked, ...feature.planned];
  if (others.length === 0) return null;
  return (
    <ul className={styles.strip} aria-label={t("label")}>
      <li className={styles.repo}>
        <Icon name="folder" size={12} />
        {repoName}
        <span className={styles.home}>{t("home")}</span>
      </li>
      {others.map((o) => (
        <li key={o.repo} className={styles.repo} title={o.repo}>
          <Icon name="folder" size={12} />
          {o.name}
        </li>
      ))}
    </ul>
  );
}
