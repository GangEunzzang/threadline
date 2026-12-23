import type { ReactNode } from "react";
import styles from "./ui.module.css";

/** The one content column of a screen: `list` for lists and dashboards, `narrow` for settings and forms, `fill` for library screens. */
export function Page({ width = "list", className, children }: { width?: "list" | "narrow" | "fill"; className?: string; children: ReactNode }) {
  return <div className={[styles.page, width === "narrow" && styles.pageNarrow, width === "fill" && styles.pageFill, className].filter(Boolean).join(" ")}>{children}</div>;
}

/** A screen's headline with at most one muted line under it. */
export function PageTitle({ title, sub, aside }: { title: string; sub?: ReactNode; aside?: ReactNode }) {
  return (
    <div className={styles.pageTitle}>
      <div className={styles.pageTitleRow}>
        <h1>{title}</h1>
        {aside && <div className={styles.pageAside}>{aside}</div>}
      </div>
      {sub && <p className={styles.pageSub}>{sub}</p>}
    </div>
  );
}
