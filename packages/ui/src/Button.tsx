import type { ButtonHTMLAttributes, ReactNode } from "react";
import styles from "./Button.module.css";

type Props = ButtonHTMLAttributes<HTMLButtonElement> & {
  kind?: "primary" | "secondary" | "ghost" | "danger";
  size?: "default" | "large";
  icon?: ReactNode;
};

export function Button({ kind = "secondary", size = "default", icon, className, children, type = "button", ...rest }: Props) {
  const classes = [styles.button, kind !== "secondary" && styles[kind], size === "large" && styles.large, className]
    .filter(Boolean)
    .join(" ");
  return (
    <button type={type} className={classes} {...rest}>
      {icon}
      {children}
    </button>
  );
}
