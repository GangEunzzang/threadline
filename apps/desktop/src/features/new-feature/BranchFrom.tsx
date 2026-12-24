import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useId, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import styles from "./NewFeature.module.css";

const COMMIT = "__commit";
const ON = "feature:";

/** What the create call takes for a "Branch from" pick: a branch or commit, or a feature to stack on. */
export function startParams(value: string): { from?: string; on?: FeatureId } {
  if (value.startsWith(ON)) return { on: value.slice(ON.length) as FeatureId };
  return value ? { from: value } : {};
}

function stackable(f: FeatureView): boolean {
  const s = f.shipped;
  const landed = !!s && !s.stale && (s.method === "merge" || s.merged_ms != null);
  return !!f.last_run && !landed;
}

const text: Dict<"label" | "latest" | "loading" | "local" | "remote" | "failed" | "commit" | "sha" | "shaLabel" | "features" | "onFeature" | "ofRepo"> = {
  en: {
    label: "Branch from",
    latest: "{name} · latest",
    loading: "Loading branches…",
    local: "On this Mac",
    remote: "On origin",
    failed: "Couldn’t list branches. Starts from the default branch.",
    commit: "A commit…",
    sha: "Commit SHA",
    shaLabel: "Commit to start from",
    features: "On top of a feature",
    onFeature: "{id} · {title}",
    ofRepo: "Start branch of {name}",
  },
  ko: {
    label: "시작 브랜치",
    latest: "{name} · 최신",
    loading: "브랜치 불러오는 중…",
    local: "이 Mac",
    remote: "origin",
    failed: "브랜치 목록을 못 불러와서 기본 브랜치에서 시작해요.",
    commit: "커밋 지정…",
    sha: "커밋 SHA",
    shaLabel: "시작할 커밋",
    features: "기능 위에 쌓기",
    onFeature: "{id} · {title}",
    ofRepo: "{name} 시작 브랜치",
  },
};

type Props = {
  repo: string;
  value: string;
  onChange: (v: string) => void;
  /** Names the repository instead of showing "Branch from", for a row that already belongs to it. */
  name?: string;
  disabled?: boolean;
  /** Offer to stack on another feature. */
  stack?: boolean;
};

/** The branch or commit a new feature starts from. Empty means the repository's default, fetched fresh. */
export function BranchFrom({ repo, value, onChange, name, disabled = false, stack = true }: Props) {
  const t = useT(text);
  const id = useId();
  const [commit, setCommit] = useState(false);
  const list = useQuery({ queryKey: ["branches", repo], queryFn: () => call("branches.list", { repo }), staleTime: 60_000, retry: false });
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }), enabled: stack });
  const parents = stack ? (features.data ?? []).filter(stackable) : [];
  if (list.error) return <span className={styles.branchNote}>{t("failed")}</span>;
  const d = list.data;
  const local = d?.local.filter((b) => b !== d.default) ?? [];
  const remote = d?.remote.filter((b) => b !== d.default) ?? [];
  const pick = (v: string) => {
    setCommit(v === COMMIT);
    onChange(v === COMMIT ? "" : v);
  };
  return (
    <span className={styles.branch}>
      <Icon name="branch" size={13} color="var(--tl-muted)" />
      {!name && (
        <label className={styles.branchLabel} htmlFor={id}>
          {t("label")}
        </label>
      )}
      <select id={id} aria-label={name ? t("ofRepo", { name }) : undefined} className={styles.branchSelect} value={commit ? COMMIT : value} disabled={!d || disabled} onChange={(e) => pick(e.target.value)}>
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
            {parents.length > 0 && (
              <optgroup label={t("features")}>
                {parents.map((f) => (
                  <option key={f.id} value={`${ON}${f.id}`}>
                    {t("onFeature", { id: f.id, title: f.title })}
                  </option>
                ))}
              </optgroup>
            )}
            <option value={COMMIT}>{t("commit")}</option>
          </>
        )}
      </select>
      {commit && (
        <input
          className={styles.shaInput}
          value={value}
          placeholder={t("sha")}
          aria-label={t("shaLabel")}
          disabled={disabled}
          spellCheck={false}
          autoFocus
          onChange={(e) => onChange(e.target.value.trim())}
        />
      )}
    </span>
  );
}
