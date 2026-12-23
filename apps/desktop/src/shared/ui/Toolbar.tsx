import type { ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import styles from "./ui.module.css";

const text: Dict<"move" | "moveSelect"> = {
  en: { move: "↑↓ move · Enter open", moveSelect: "↑↓ move · Enter open · X select" },
  ko: { move: "↑↓ 이동 · Enter 열기", moveSelect: "↑↓ 이동 · Enter 열기 · X 선택" },
};

/** The keyboard hint of a list screen. It sits in one place on every screen: the right end of the page title. */
export function KeysHint({ select }: { select?: boolean }) {
  const t = useT(text);
  return <span className={styles.keysHint}>{t(select ? "moveSelect" : "move")}</span>;
}

/** The row of filters above a list: what narrows it on the left, what changes how it shows on the right. */
export function Toolbar({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div className={styles.toolbar}>
      <div className={styles.toolbarSide}>{children}</div>
      {right && <div className={styles.toolbarSide}>{right}</div>}
    </div>
  );
}
