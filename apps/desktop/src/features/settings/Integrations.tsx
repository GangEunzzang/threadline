import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type IssueSource, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";

const FIELDS: Record<IssueSource, { key: string; label: string; placeholder: string; secret?: boolean }[]> = {
  github: [],
  linear: [{ key: "key", label: "Personal API key", placeholder: "lin_api_…", secret: true }],
  jira: [
    { key: "site", label: "Site", placeholder: "your-team.atlassian.net" },
    { key: "email", label: "Email", placeholder: "you@company.com" },
    { key: "token", label: "API token", placeholder: "From id.atlassian.com → Security", secret: true },
  ],
};
const NAME: Record<IssueSource, string> = { github: "GitHub", linear: "Linear", jira: "Jira" };

export function Integrations({ repo }: { repo: RepoInfo }) {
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
      <h2 className={styles.sectionTitle}>Issues</h2>
      <div className={styles.card}>
        {(trackers.data ?? []).map((t) => (
          <div key={t.source} className={styles.block}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{NAME[t.source]}</span>
                <span className={styles.rowMeta}>
                  {t.connected ? "Connected · " : ""}
                  {t.detail}
                </span>
              </span>
              {t.source !== "github" &&
                (t.connected ? (
                  <Button kind="ghost" onClick={() => connect.mutate({ source: t.source, fields: {} })}>
                    Disconnect
                  </Button>
                ) : (
                  <Button onClick={() => setEditing(editing === t.source ? null : t.source)}>{editing === t.source ? "Cancel" : "Connect"}</Button>
                ))}
            </div>
            {editing === t.source && (
              <form
                className={styles.form}
                onSubmit={(e) => {
                  e.preventDefault();
                  connect.mutate({ source: t.source, fields: values });
                }}
              >
                {FIELDS[t.source].map((f) => (
                  <label key={f.key} className={styles.field}>
                    <span>{f.label}</span>
                    <input
                      className={styles.input}
                      type={f.secret ? "password" : "text"}
                      autoComplete="off"
                      spellCheck={false}
                      value={values[f.key] ?? ""}
                      placeholder={f.placeholder}
                      onChange={(e) => setValues({ ...values, [f.key]: e.target.value })}
                    />
                  </label>
                ))}
                <span className={styles.formFoot}>
                  <span className={styles.help}>Saved in your macOS keychain, never in the repository. Threadline checks it right away.</span>
                  <Button type="submit" kind="primary" disabled={connect.isPending || FIELDS[t.source].some((f) => !values[f.key]?.trim())}>
                    {connect.isPending ? "Checking…" : "Save"}
                  </Button>
                </span>
              </form>
            )}
          </div>
        ))}
      </div>
      {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
      <p className={styles.help}>Start a feature from an issue on New feature. Its pull request links back to the issue.</p>
    </section>
  );
}
