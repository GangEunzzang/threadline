import type { ReactNode } from "react";
import styles from "./Badge.module.css";

export type Tone = "neutral" | "accent" | "ok" | "bad" | "you";

export function Badge({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  return (
    <span className={`${styles.badge} ${styles[tone]}`}>
      {tone !== "neutral" && <span className={styles.dot} aria-hidden="true" />}
      {children}
    </span>
  );
}
