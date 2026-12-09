import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./NewFeature.module.css";

const text: Dict<"label" | "latest" | "loading" | "local" | "remote" | "failed"> = {
  en: {
    label: "Branch from",
    latest: "{name} · latest",
    loading: "Loading branches…",
    local: "On this Mac",
    remote: "On origin",
    failed: "Couldn’t list branches. Starts from the default branch.",
  },
  ko: {
    label: "시작 브랜치",
    latest: "{name} · 최신",
    loading: "브랜치 불러오는 중…",
    local: "이 Mac",
    remote: "origin",
    failed: "브랜치 목록을 못 불러와서 기본 브랜치에서 시작해요.",
  },
};

/** The branch a new feature starts from. Empty means the repository's default, fetched fresh. */
export function BranchFrom({ repo, value, onChange }: { repo: string; value: string; onChange: (v: string) => void }) {
  const t = useT(text);
  const list = useQuery({ queryKey: ["branches", repo], queryFn: () => call("branches.list", { repo }), staleTime: 60_000, retry: false });
  if (list.error) return <span className={styles.branchNote}>{t("failed")}</span>;
  const d = list.data;
  const local = d?.local.filter((b) => b !== d.default) ?? [];
  const remote = d?.remote.filter((b) => b !== d.default) ?? [];
  return (
    <label className={styles.branch}>
      <Icon name="branch" size={13} color="var(--tl-muted)" />
      <span className={styles.branchLabel}>{t("label")}</span>
      <select className={styles.branchSelect} value={value} disabled={!d} onChange={(e) => onChange(e.target.value)}>
        {!d ? (
          <option value="">{t("loading")}</option>
        ) : (
          <>
            <option value="">{t("latest", { name: d.default })}</option>
            {local.length > 0 && (
              <optgroup label={t("local")}>
                {local.map((b) => (
                  <option key={b} value={b}>
                    {b}
                  </option>
                ))}
              </optgroup>
            )}
            {remote.length > 0 && (
              <optgroup label={t("remote")}>
                {remote.map((b) => (
                  <option key={b} value={b}>
                    {b}
                  </option>
                ))}
              </optgroup>
            )}
          </>
        )}
      </select>
    </label>
  );
}
