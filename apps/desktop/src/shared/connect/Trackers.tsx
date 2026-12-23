import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type IssueSource } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { ConnectBlock, useConnections } from "./Connect";
import styles from "./Connect.module.css";

type Key =
  | "connected" | "keychain" | "checking" | "save"
  | "apiKey" | "site" | "email" | "token" | "tokenPlaceholder";

const text: Dict<Key> = {
  en: {
    connected: "Connected · ",
    keychain: "Saved in your macOS keychain, never in the repository. Threadline checks it right away.",
    checking: "Checking…",
    save: "Save",
    apiKey: "Personal API key",
    site: "Site",
    email: "Email",
    token: "API token",
    tokenPlaceholder: "From id.atlassian.com → Security",
  },
  ko: {
    connected: "연결됨 · ",
    keychain: "저장소가 아니라 macOS 키체인에 저장해요. Threadline이 바로 확인해요.",
    checking: "확인하는 중…",
    save: "저장",
    apiKey: "개인 API 키",
    site: "사이트",
    email: "이메일",
    token: "API 토큰",
    tokenPlaceholder: "id.atlassian.com → 보안에서 발급",
  },
};

const FIELDS: Record<IssueSource, { key: string; label: Key; placeholder: string | { t: Key }; secret?: boolean }[]> = {
  github: [],
  linear: [{ key: "key", label: "apiKey", placeholder: "lin_api_…", secret: true }],
  jira: [
    { key: "site", label: "site", placeholder: "your-team.atlassian.net" },
    { key: "email", label: "email", placeholder: "you@company.com" },
    { key: "token", label: "token", placeholder: { t: "tokenPlaceholder" }, secret: true },
  ],
};
const NAME: Record<IssueSource, string> = { github: "GitHub", linear: "Linear", jira: "Jira" };

/** Sign-in rows for GitHub, Linear and Jira issues, with the pasted key kept as a fallback. */
export function TrackerRows({ repo }: { repo: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = ["trackers", repo];
  const trackers = useQuery({ queryKey: key, queryFn: () => call("issues.trackers", { repo }) });
  const connections = useConnections();
  const [values, setValues] = useState<Record<string, string>>({});
  const connect = useMutation({
    mutationFn: ({ source, fields }: { source: IssueSource; fields: Record<string, string> }) => call("issues.connect", { repo: repo, source, fields }),
    onSuccess: (list) => {
      client.setQueryData(key, list);
      setValues({});
    },
  });
  const pasteForm = (source: IssueSource) => (close: () => void) => (
    <form
      className={styles.form}
      onSubmit={(e) => {
        e.preventDefault();
        connect.mutate({ source, fields: values }, { onSuccess: close });
      }}
    >
      {FIELDS[source].map((f) => (
        <label key={f.key} className={styles.field}>
          <span>{t(f.label)}</span>
          <input
            className={styles.input}
            type={f.secret ? "password" : "text"}
            autoComplete="off"
            spellCheck={false}
            value={values[f.key] ?? ""}
            placeholder={typeof f.placeholder === "string" ? f.placeholder : t(f.placeholder.t)}
            onChange={(e) => setValues({ ...values, [f.key]: e.target.value })}
          />
        </label>
      ))}
      <span className={styles.formFoot}>
        <span className={styles.help}>{t("keychain")}</span>
        <Button type="submit" kind="primary" disabled={connect.isPending || FIELDS[source].some((f) => !values[f.key]?.trim())}>
          {connect.isPending ? t("checking") : t("save")}
        </Button>
      </span>
      {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
    </form>
  );
  return (
    <>
        {trackers.isPending && <div className={styles.skeleton} aria-hidden />}
        {trackers.error && <Notice>{trackers.error.message}</Notice>}
        {(trackers.data ?? []).map((tk) => (
          <ConnectBlock
            key={tk.source}
            connection={connections.data?.find((c) => c.service === tk.source)}
            title={NAME[tk.source]}
            meta={`${tk.connected ? t("connected") : ""}${tk.detail}`}
            paste={tk.source === "github" ? undefined : pasteForm(tk.source)}
            refresh={[key]}
          />
        ))}
    </>
  );
}
