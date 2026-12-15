import { Icon } from "@threadline/ui";
import type { ReactNode } from "react";
import { useT, type Dict } from "./i18n";
import styles from "./Notice.module.css";

const text: Dict<"dismiss"> = {
  en: { dismiss: "Dismiss" },
  ko: { dismiss: "닫기" },
};

export function Notice({ tone = "error", children, onDismiss, action }: { tone?: "error" | "info"; children: string; onDismiss?: () => void; action?: ReactNode }) {
  const t = useT(text);
  return (
    <div role={tone === "error" ? "alert" : "status"} className={`${styles.notice} ${styles[tone]}`}>
      <span className={styles.icon}>
        <Icon name={tone === "error" ? "alert" : "info"} size={14} />
      </span>
      <span className={styles.text}>{children}</span>
      {action}
      {onDismiss && (
        <button className={styles.dismiss} aria-label={t("dismiss")} onClick={onDismiss}>
          <Icon name="x" size={12} />
        </button>
      )}
    </div>
  );
}
