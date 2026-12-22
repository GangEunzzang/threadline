import type { EndpointCaller } from "@threadline/api-client";
import { useT } from "../../shared/i18n";
import styles from "./ApiLinks.module.css";
import { linkText } from "./text";

/** Screens and modules of connected repositories that call an endpoint: name, repository, file and line. */
export function CallerRows({ callers, limit }: { callers: EndpointCaller[]; limit?: number }) {
  const t = useT(linkText);
  const shown = limit ? callers.slice(0, limit) : callers;
  return (
    <ul className={styles.rows}>
      {shown.map((c) => (
        <li key={`${c.repo_path}-${c.screen ?? ""}-${c.file}-${c.line}`} className={styles.row}>
          <span className={styles.name} title={c.name}>
            {c.name}
          </span>
          <span className={styles.kind}>{c.screen ? t("screen") : t("module")}</span>
          <code className={styles.where} title={`${c.repo} · ${c.file}:${c.line}`}>
            {c.repo} · {c.file}:{c.line}
          </code>
        </li>
      ))}
      {limit && callers.length > limit && (
        <li className={styles.row}>
          <span className={styles.muted}>{t("more", { n: callers.length - limit })}</span>
        </li>
      )}
    </ul>
  );
}
