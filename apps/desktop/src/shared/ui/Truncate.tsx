import type { ReactNode } from "react";
import styles from "./ui.module.css";

type Props = {
  children: ReactNode;
  /** The full text for the hover; defaults to `children` when that is a string. */
  title?: string;
  /** Keeps both ends and cuts the middle: branches, slugs, file names. Needs a string child. */
  middle?: boolean;
  as?: "span" | "div";
  className?: string;
};

const TAIL = 10;

/** One line that ends in an ellipsis, with the whole text on hover. */
export function Truncate({ children, title, middle, as: Tag = "span", className }: Props) {
  const full = title ?? (typeof children === "string" ? children : undefined);
  if (middle && typeof children === "string" && children.length > TAIL * 2) {
    return (
      <Tag className={[styles.middle, className].filter(Boolean).join(" ")} title={full}>
        <span className={styles.middleHead}>{children.slice(0, -TAIL)}</span>
        <span className={styles.middleTail}>{children.slice(-TAIL)}</span>
      </Tag>
    );
  }
  return (
    <Tag className={[styles.truncate, Tag === "span" && styles.truncateBlock, className].filter(Boolean).join(" ")} title={full}>
      {children}
    </Tag>
  );
}
