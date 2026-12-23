import { useState, type ReactNode } from "react";
import styles from "./ui.module.css";

type Props = {
  /** Who wrote it, in the app's language: "Agent’s evidence", "Original". */
  label: string;
  children: ReactNode;
  /** The whole text for the hover while the quote is one line. */
  title?: string;
  /** `line` (default) is one line that opens on a click; `block` shows everything. */
  as?: "line" | "block";
  className?: string;
};

/** Words an agent or a machine wrote, shown as a quote: never as Threadline's own copy. A neutral block with its label. */
export function Quote({ label, children, title, as = "line", className }: Props) {
  const [open, setOpen] = useState(false);
  if (as === "block") {
    return (
      <div role="group" aria-label={label} className={[styles.quote, styles.quoteBlock, className].filter(Boolean).join(" ")} data-quoted>
        <span className={styles.quoteLabel}>{label}</span>
        <div className={styles.quoteBody}>{children}</div>
      </div>
    );
  }
  return (
    <button type="button" className={[styles.quote, styles.quoteLine, className].filter(Boolean).join(" ")} aria-expanded={open} title={open ? undefined : title} data-quoted onClick={() => setOpen(!open)}>
      <span className={styles.quoteLabel}>{label}</span>
      <span className={open ? styles.quoteBody : styles.quoteClamp}>{children}</span>
    </button>
  );
}
