import { Button } from "@threadline/ui";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { useT, type Dict } from "./i18n";
import styles from "./ConfirmDialog.module.css";

const text: Dict<"cancel"> = {
  en: { cancel: "Cancel" },
  ko: { cancel: "취소" },
};

/** For actions that can't be undone: a merge, a deploy to production, a permanent delete. */
export function ConfirmDialog({
  title,
  children,
  action,
  danger,
  busy,
  wide,
  other,
  onConfirm,
  onClose,
}: {
  title: string;
  children: ReactNode;
  action: string;
  danger?: boolean;
  busy?: boolean;
  wide?: boolean;
  /** A second way to go on, next to the main one. */
  other?: { label: string; onClick: () => void };
  onConfirm: () => void;
  onClose: () => void;
}) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  return (
    <dialog ref={ref} className={wide ? `${styles.dialog} ${styles.wide}` : styles.dialog} onClose={onClose} aria-labelledby={id}>
      <h2 id={id} className={styles.dialogTitle}>
        {title}
      </h2>
      <div className={styles.dialogBody}>{children}</div>
      <div className={styles.dialogActions}>
        <Button kind="ghost" onClick={() => ref.current?.close()} autoFocus>
          {t("cancel")}
        </Button>
        {other && (
          <Button disabled={busy} onClick={other.onClick}>
            {other.label}
          </Button>
        )}
        <Button kind={danger ? "danger" : "primary"} disabled={busy} onClick={onConfirm}>
          {action}
        </Button>
      </div>
    </dialog>
  );
}
