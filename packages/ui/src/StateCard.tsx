import type { ReactNode } from "react";
import { Icon, type IconName } from "./Icon";
import styles from "./StateCard.module.css";

type Props = {
  icon: IconName;
  /** Colors the icon only; words carry the state. */
  tone?: "neutral" | "bad" | "you" | "ok";
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
  /** `inline` sits inside a list or a group; `page` stands for a whole screen's content. */
  size?: "page" | "inline";
  role?: "alert" | "status";
};

/** One quiet card for empty, error and gone states: a small icon, what happened in a line, and what to do. */
export function StateCard({ icon, tone = "neutral", title, children, actions, size = "page", role }: Props) {
  return (
    <section className={`${styles.card} ${styles[size]}`} role={role} aria-label={title}>
      <span className={`${styles.tile} ${styles[tone]}`}>
        <Icon name={icon} size={size === "page" ? 18 : 16} />
      </span>
      <div className={styles.text}>
        <h2 className={styles.title}>{title}</h2>
        {children && <div className={styles.body}>{children}</div>}
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
    </section>
  );
}
