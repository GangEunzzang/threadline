import { Icon } from "@threadline/ui";
import { useT } from "../../shared/i18n";
import { useEdits } from "./api";
import styles from "./Issues.module.css";
import { text } from "./text";

/** A change Linear refused, said once at the bottom, with a way to send it again. */
export function EditFailure() {
  const t = useT(text);
  const failure = useEdits((s) => s.failure);
  const dismiss = useEdits((s) => s.dismiss);
  if (!failure) return null;
  return (
    <div className={styles.toast} role="alert">
      <Icon name="alert" size={14} />
      <span className={styles.toastText}>{failure.kind === "save" ? t("saveFailed", { key: failure.key, message: failure.message }) : t("createFailed", { message: failure.message })}</span>
      <button
        type="button"
        className={styles.toastAction}
        onClick={() => {
          dismiss();
          failure.retry();
        }}
      >
        {t("retry")}
      </button>
      <button type="button" className={styles.iconButton} aria-label={t("dismiss")} onClick={dismiss}>
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}
