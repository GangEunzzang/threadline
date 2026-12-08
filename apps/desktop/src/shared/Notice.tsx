import { Icon } from "@threadline/ui";
import { useT, type Dict } from "./i18n";
import styles from "./Notice.module.css";

const text: Dict<"dismiss"> = {
  en: { dismiss: "Dismiss" },
  ko: { dismiss: "닫기" },
};

export function Notice({ tone = "error", children, onDismiss }: { tone?: "error" | "info"; children: string; onDismiss?: () => void }) {
  const t = useT(text);
  return (
    <div role={tone === "error" ? "alert" : "status"} className={`${styles.notice} ${styles[tone]}`}>
      <span className={styles.text}>{children}</span>
      {onDismiss && (
        <button className={styles.dismiss} aria-label={t("dismiss")} onClick={onDismiss}>
          <Icon name="x" size={14} />
        </button>
      )}
    </div>
  );
}
