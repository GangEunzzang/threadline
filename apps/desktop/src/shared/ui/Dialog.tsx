import { Icon } from "@threadline/ui";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import styles from "./ui.module.css";

const text: Dict<"close"> = {
  en: { close: "Close" },
  ko: { close: "닫기" },
};

function Head({ id, title, tools, onClose }: { id: string; title: string; tools?: ReactNode; onClose: () => void }) {
  const t = useT(text);
  return (
    <header className={styles.shellHead}>
      <h2 id={id} className={styles.shellTitle} title={title}>
        {title}
      </h2>
      {tools}
      <button type="button" className={styles.shellClose} aria-label={t("close")} onClick={onClose}>
        <Icon name="x" size={14} />
      </button>
    </header>
  );
}

type DialogProps = {
  title: string;
  onClose: () => void;
  width?: "default" | "wide" | "large";
  /** Actions, bottom right, primary last. */
  footer?: ReactNode;
  /** A muted line at the left of the footer. */
  note?: ReactNode;
  tools?: ReactNode;
  className?: string;
  children: ReactNode;
};

/** Every modal: a 44px head with the title and ×, a body that scrolls, actions bottom right. Esc closes. */
export function Dialog({ title, onClose, width = "default", footer, note, tools, className, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el || el.open) return;
    el.showModal();
    // Opening must not put a focus ring on whichever control happens to come first: focus rests on the body unless something asked for it.
    if (!el.querySelector("[autofocus]")) body.current?.focus();
  }, []);
  return (
    <dialog ref={ref} className={[styles.dialog, width === "wide" && styles.dialogWide, width === "large" && styles.dialogLarge, className].filter(Boolean).join(" ")} onClose={onClose} aria-labelledby={id}>
      <Head id={id} title={title} tools={tools} onClose={() => ref.current?.close()} />
      <div ref={body} className={styles.shellBody} tabIndex={-1}>
        {children}
      </div>
      {(footer || note) && (
        <footer className={styles.shellFoot}>
          {note && <span className={styles.shellFootNote}>{note}</span>}
          {footer}
        </footer>
      )}
    </dialog>
  );
}

type PanelProps = { title: string; onClose: () => void; width?: "default" | "narrow"; footer?: ReactNode; tools?: ReactNode; className?: string; children: ReactNode };

/** A panel docked at the right of a screen, with the same head as a dialog. Esc closes while focus is inside. */
export function SidePanel({ title, onClose, width = "default", footer, tools, className, children }: PanelProps) {
  const id = useId();
  return (
    <aside
      className={[styles.sidePanel, width === "narrow" && styles.sidePanelNarrow, className].filter(Boolean).join(" ")}
      aria-labelledby={id}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || e.defaultPrevented) return;
        e.stopPropagation();
        onClose();
      }}
    >
      <Head id={id} title={title} tools={tools} onClose={onClose} />
      <div className={styles.shellBody}>{children}</div>
      {footer && <footer className={styles.shellFoot}>{footer}</footer>}
    </aside>
  );
}
