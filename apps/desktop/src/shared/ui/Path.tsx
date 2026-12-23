import { Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../i18n";
import { homeRelative } from "../pathText";
import { Truncate } from "./Truncate";
import styles from "./ui.module.css";

const text: Dict<"copy" | "copied"> = {
  en: { copy: "Copy path: {path}", copied: "Copied" },
  ko: { copy: "경로 복사: {path}", copied: "복사했어요" },
};

/**
 * A folder or file path: home-relative, cut in the middle, whole on hover, copied on click. Never print a path in a sentence.
 * `label` stands in for a path that holds an id or a hash nobody reads ("Copy the folder's path"): the path is still the tooltip and what is copied.
 */
export function Path({ value, copy = true, className, label }: { value: string; copy?: boolean; className?: string; label?: string }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const id = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(id);
  }, [copied]);
  const shown = homeRelative(value);
  const body = label ? (
    <span title={shown}>{label}</span>
  ) : (
    <Truncate middle title={value}>
      {shown}
    </Truncate>
  );
  if (!copy) return <span className={[styles.path, className].filter(Boolean).join(" ")}>{body}</span>;
  return (
    <button
      type="button"
      className={[styles.path, label && styles.pathLabel, copied && styles.pathCopied, className].filter(Boolean).join(" ")}
      aria-label={copied ? t("copied") : t("copy", { path: shown })}
      onClick={() => void navigator.clipboard.writeText(value).then(() => setCopied(true))}
    >
      {body}
      <span className={styles.pathIcon} aria-hidden>
        <Icon name={copied ? "check" : "copy"} size={12} />
      </span>
    </button>
  );
}
