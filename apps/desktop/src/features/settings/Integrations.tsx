import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type IssueSource, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";

type Key =
  | "issues" | "connected" | "disconnect" | "cancel" | "connect" | "keychain" | "checking" | "save" | "footer"
  | "apiKey" | "site" | "email" | "token" | "tokenPlaceholder";

const text: Dict<Key> = {
  en: {
    issues: "Issues",
    connected: "Connected · ",
    disconnect: "Disconnect",
    cancel: "Cancel",
    connect: "Connect",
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
    disconnect: "연결 끊기",
    cancel: "취소",
    connect: "연결",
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
  const [editing, setEditing] = useState<IssueSource | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const connect = useMutation({
    mutationFn: ({ source, fields }: { source: IssueSource; fields: Record<string, string> }) => call("issues.connect", { repo: repo.path, source, fields }),
    onSuccess: (list) => {
      client.setQueryData(key, list);
      setEditing(null);
      setValues({});
    },
  });
  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("issues")}</h2>
      <div className={styles.card}>
        {(trackers.data ?? []).map((tk) => (
          <div key={tk.source} className={styles.block}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{NAME[tk.source]}</span>
                <span className={styles.rowMeta}>
                  {tk.connected ? t("connected") : ""}
                  {tk.detail}
                </span>
              </span>
              {tk.source !== "github" &&
                (tk.connected ? (
                  <Button kind="ghost" onClick={() => connect.mutate({ source: tk.source, fields: {} })}>
                    {t("disconnect")}
                  </Button>
                ) : (
                  <Button onClick={() => setEditing(editing === tk.source ? null : tk.source)}>{editing === tk.source ? t("cancel") : t("connect")}</Button>
                ))}
            </div>
            {editing === tk.source && (
              <form
                className={styles.form}
                onSubmit={(e) => {
                  e.preventDefault();
                  connect.mutate({ source: tk.source, fields: values });
                }}
              >
                {FIELDS[tk.source].map((f) => (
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
                  <Button type="submit" kind="primary" disabled={connect.isPending || FIELDS[tk.source].some((f) => !values[f.key]?.trim())}>
                    {connect.isPending ? t("checking") : t("save")}
                  </Button>
                </span>
              </form>
            )}
          </div>
        ))}
      </div>
      {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
      <p className={styles.help}>{t("footer")}</p>
    </section>
  );
}
