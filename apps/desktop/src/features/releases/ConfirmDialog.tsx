import { Button } from "@threadline/ui";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Releases.module.css";

const text: Dict<"cancel"> = {
  en: { cancel: "Cancel" },
  ko: { cancel: "취소" },
};

/** For deploys to production only: they can't be undone from here. */
export function ConfirmDialog({ title, children, action, danger, busy, onConfirm, onClose }: { title: string; children: ReactNode; action: string; danger?: boolean; busy?: boolean; onConfirm: () => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby={id}>
      <h2 id={id} className={styles.dialogTitle}>
        {title}
      </h2>
      <div className={styles.dialogBody}>{children}</div>
      <div className={styles.dialogActions}>
        <Button kind="ghost" onClick={() => ref.current?.close()} autoFocus>
          {t("cancel")}
        </Button>
        <Button kind={danger ? "danger" : "primary"} disabled={busy} onClick={onConfirm}>
          {action}
        </Button>
      </div>
    </dialog>
  );
}
