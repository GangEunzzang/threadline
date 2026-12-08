import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { useMemo } from "react";
import { keys } from "../../shared/queryKeys";
import styles from "./Diff.module.css";
import { parseDiff } from "./parseDiff";

type Props = { repo: string; id: FeatureId; path: string; version: number };

export function DiffView({ repo, id, path, version }: Props) {
  const diff = useQuery({
    queryKey: keys.diff(repo, id, path, version),
    queryFn: () => call("feature.diff", { repo, id, path }),
    staleTime: Infinity,
  });
  const parsed = useMemo(() => (diff.data == null ? null : parseDiff(diff.data)), [diff.data]);

  if (diff.error) return <p className={styles.note}>{diff.error.message}</p>;
  if (!parsed) return <p className={styles.note}>Loading the diff…</p>;
  if (parsed.binary) return <p className={styles.note}>Binary file. There is no text diff to show.</p>;
  if (parsed.lines.length === 0) return <p className={styles.note}>No line changes. The file may have only been renamed or had its mode changed.</p>;

  return (
    <div className={styles.diff} data-selectable role="table" aria-label={`Changes in ${path}`}>
      {parsed.lines.map((l, i) =>
        l.kind === "hunk" ? (
          <div key={i} className={styles.hunk} role="row">
            {l.text}
          </div>
        ) : (
          <div key={i} className={`${styles.line} ${styles[l.kind]}`} role="row">
            <span className={styles.no} aria-hidden>{l.oldNo ?? ""}</span>
            <span className={styles.no} aria-hidden>{l.newNo ?? ""}</span>
            <span className={styles.mark} aria-label={l.kind === "add" ? "added" : l.kind === "del" ? "removed" : undefined}>
              {l.kind === "add" ? "+" : l.kind === "del" ? "−" : ""}
            </span>
            <code className={styles.code}>{l.text || " "}</code>
          </div>
        ),
      )}
    </div>
  );
}
