import { Icon } from "@threadline/ui";
import styles from "./Notice.module.css";

export function Notice({ tone = "error", children, onDismiss }: { tone?: "error" | "info"; children: string; onDismiss?: () => void }) {
  return (
    <div role={tone === "error" ? "alert" : "status"} className={`${styles.notice} ${styles[tone]}`}>
      <span className={styles.text}>{children}</span>
      {onDismiss && (
        <button className={styles.dismiss} aria-label="Dismiss" onClick={onDismiss}>
          <Icon name="x" size={14} />
        </button>
      )}
    </div>
  );
}
