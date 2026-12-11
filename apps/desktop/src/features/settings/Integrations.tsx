import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type IssueSource, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ConnectBlock, useConnections } from "../../shared/connect/Connect";
import styles from "./Settings.module.css";

type Key =
  | "issues" | "connected" | "keychain" | "checking" | "save" | "footer"
  | "apiKey" | "site" | "email" | "token" | "tokenPlaceholder";

const text: Dict<Key> = {
  en: {
    issues: "Issues",
    connected: "Connected · ",
    keychain: "Saved in your macOS keychain, never in the repository. Threadline checks it right away.",
    checking: "Checking…",
    save: "Save",
    footer: "Start a feature from an issue on New feature. Its pull request links back to the issue.",
    apiKey: "Personal API key",
    site: "Site",
    email: "Email",
    token: "API token",
    tokenPlaceholder: "From id.atlassian.com → Security",
  },
  ko: {
    issues: "이슈",
    connected: "연결됨 · ",
    keychain: "저장소가 아니라 macOS 키체인에 저장해요. Threadline이 바로 확인해요.",
    checking: "확인하는 중…",
    save: "저장",
    footer: "새 기능 화면에서 이슈로 기능을 시작할 수 있어요. 그 PR은 이슈와 연결돼요.",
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

export function Integrations({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = ["trackers", repo.path];
  const trackers = useQuery({ queryKey: key, queryFn: () => call("issues.trackers", { repo: repo.path }) });
  const connections = useConnections();
  const [values, setValues] = useState<Record<string, string>>({});
  const connect = useMutation({
    mutationFn: ({ source, fields }: { source: IssueSource; fields: Record<string, string> }) => call("issues.connect", { repo: repo.path, source, fields }),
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
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("issues")}</h2>
      <div className={styles.card}>
        {(trackers.data ?? []).map((tk) => (
          <ConnectBlock
            key={tk.source}
            connection={connections.data?.find((c) => c.service === tk.source)}
            mark={NAME[tk.source].slice(0, 2)}
            title={NAME[tk.source]}
            meta={`${tk.connected ? t("connected") : ""}${tk.detail}`}
            paste={tk.source === "github" ? undefined : pasteForm(tk.source)}
            refresh={[key]}
          />
        ))}
      </div>
      <p className={styles.help}>{t("footer")}</p>
    </section>
  );
}
