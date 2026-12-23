import { Fragment } from "react";
import type { ReactNode } from "react";
import { useT, type Dict } from "./i18n";
import { useRoute, type View } from "./route";
import styles from "./Screen.module.css";

const text: Dict<"breadcrumb"> = {
  en: { breadcrumb: "Breadcrumb" },
  ko: { breadcrumb: "경로" },
};

type Crumb = { label: string; to?: View };

type Props = {
  crumbs: Crumb[];
  /** Ghost tools, chips and segmented controls, left to right. */
  tools?: ReactNode;
  /** The screen's one primary button. */
  primary?: ReactNode;
  /** The ⋯ overflow menu. Always last. */
  more?: ReactNode;
  /** Older screens pass everything here; new code uses `tools`, `primary` and `more`. */
  right?: ReactNode;
};

/** Every screen's 44px header: crumbs, then tools, the one primary, and ⋯ last. */
export function ScreenHeader({ crumbs, tools, primary, more, right }: Props) {
  const go = useRoute((s) => s.go);
  const t = useT(text);
  return (
    <header className={styles.header} data-tauri-drag-region>
      <nav className={styles.crumbs} aria-label={t("breadcrumb")}>
        {crumbs.map((c, i) => (
          <Fragment key={i}>
            {i > 0 && <span className={styles.sep}>/</span>}
            {c.to ? (
              <button className={styles.crumb} onClick={() => c.to && go(c.to)}>
                {c.label}
              </button>
            ) : (
              <span className={styles.crumbCurrent} title={c.label}>
                {c.label}
              </span>
            )}
          </Fragment>
        ))}
      </nav>
      <span className={styles.grow} data-tauri-drag-region />
      {right}
      {tools}
      {primary}
      {more}
    </header>
  );
}

export { styles as screenStyles };
