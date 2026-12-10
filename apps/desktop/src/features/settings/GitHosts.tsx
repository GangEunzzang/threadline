import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type GitHost, type HostStatus, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { HOST_LABEL } from "../../shared/hosts";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";

type Key =
  | "title" | "sub" | "pushesTo" | "mergeRequests" | "loading" | "failed" | "connected" | "notSetUp" | "thisRepo" | "unverified"
  | "connect" | "manage" | "disconnect" | "cancel" | "save" | "checking" | "keychain" | "cli"
  | "url" | "token" | "email" | "organization" | `how_${GitHost}`;

const text: Dict<Key> = {
  en: {
    title: "Git hosts",
    sub: "Pull requests, checks and comments",
    pushesTo: "{repo} pushes to {host}.",
    mergeRequests: "Pull requests show as merge requests there.",
    loading: "Checking hosts…",
    failed: "Couldn’t check the hosts.",
    connected: "Connected",
    notSetUp: "Not set up",
    thisRepo: "This repository",
    unverified: "Not yet tried against a live server",
    connect: "Connect",
    manage: "Manage",
    disconnect: "Disconnect",
    cancel: "Cancel",
    save: "Save",
    checking: "Checking…",
    keychain: "Saved in your macOS keychain, never in the repository. Threadline checks it right away.",
    cli: "Uses the GitHub CLI sign-in. Run gh auth login in a terminal to change it.",
    url: "Server",
    token: "Access token",
    email: "Atlassian account email",
    organization: "Organization",
    how_github: "",
    how_gitlab: "gitlab.com or your own server. A personal access token with the api scope.",
    how_bitbucket: "Bitbucket Cloud. An Atlassian API token with pull request and repository read and write.",
    how_azure: "Azure DevOps Services. A personal access token with Code read and write.",
    how_gitea: "Gitea or Forgejo on your own server. An access token with repository and issue read and write.",
  },
  ko: {
    title: "Git 호스트",
    sub: "PR, 점검, 의견",
    pushesTo: "{repo} → {host} 푸시",
    mergeRequests: "PR은 머지 리퀘스트로 표시",
    loading: "호스트 확인 중…",
    failed: "호스트를 확인하지 못했어요.",
    connected: "연결됨",
    notSetUp: "설정 안 됨",
    thisRepo: "이 저장소",
    unverified: "실제 서버에서 아직 확인 안 됨",
    connect: "연결",
    manage: "관리",
    disconnect: "연결 끊기",
    cancel: "취소",
    save: "저장",
    checking: "확인하는 중…",
    keychain: "저장소가 아니라 macOS 키체인에 저장해요. Threadline이 바로 확인해요.",
    cli: "GitHub CLI 로그인 사용. 바꾸려면 터미널에서 gh auth login 실행",
    url: "서버",
    token: "액세스 토큰",
    email: "Atlassian 계정 이메일",
    organization: "조직",
    how_github: "",
    how_gitlab: "gitlab.com 또는 자체 서버 · api 권한의 개인 액세스 토큰",
    how_bitbucket: "Bitbucket Cloud · PR과 저장소 읽기·쓰기 권한의 Atlassian API 토큰",
    how_azure: "Azure DevOps Services · 코드 읽기·쓰기 권한의 개인 액세스 토큰",
    how_gitea: "자체 서버의 Gitea 또는 Forgejo · 저장소와 이슈 읽기·쓰기 권한의 액세스 토큰",
  },
};

const LABEL: Record<string, Key> = { url: "url", token: "token", email: "email", organization: "organization" };

function Mark({ host }: { host: GitHost }) {
  return (
    <span className={styles.hostMark} aria-hidden="true">
      {HOST_LABEL[host].slice(0, 2)}
    </span>
  );
}

export function GitHosts({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = ["hosts", repo.path];
  const hosts = useQuery({ queryKey: key, queryFn: () => call("hosts.list", { repo: repo.path }) });
  const [editing, setEditing] = useState<GitHost | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const connect = useMutation({
    mutationFn: ({ host, fields }: { host: GitHost; fields: Record<string, string> }) => call("hosts.connect", { repo: repo.path, host, fields }),
    onSuccess: (list) => {
      client.setQueryData(key, list);
      setEditing(null);
      setValues({});
    },
  });
  const current = hosts.data?.find((h) => h.current);
  const label = (k: string) => {
    const known = LABEL[k];
    return known ? t(known) : k;
  };
  const open = (h: HostStatus) => {
    connect.reset();
    setValues({});
    setEditing(editing === h.host ? null : h.host);
  };
  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("title")}</h2>
      {current && (
        <p className={styles.help}>
          {t("pushesTo", { repo: repo.name, host: HOST_LABEL[current.host] })}
          {current.host === "gitlab" ? ` ${t("mergeRequests")}` : ""}
        </p>
      )}
      <div className={styles.card}>
        {hosts.isPending && <p className={styles.help}>{t("loading")}</p>}
        {hosts.error && <Notice>{t("failed")}</Notice>}
        {(hosts.data ?? []).map((h) => (
          <div key={h.host} className={styles.block}>
            <div className={styles.row}>
              <Mark host={h.host} />
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>
                  {HOST_LABEL[h.host]}
                  {h.current && <span className={styles.hostHere}>{t("thisRepo")}</span>}
                </span>
                <span className={styles.rowMeta}>
                  {h.connected ? `${t("connected")} · ${h.detail}` : h.host === "github" ? h.detail : t("notSetUp")}
                  {!h.verified ? ` · ${t("unverified")}` : ""}
                </span>
              </span>
              {h.host !== "github" && (
                <Button kind={h.connected ? "ghost" : "secondary"} onClick={() => open(h)}>
                  {editing === h.host ? t("cancel") : h.connected ? t("manage") : t("connect")}
                </Button>
              )}
            </div>
            {editing === h.host && (
              <form
                className={styles.form}
                onSubmit={(e) => {
                  e.preventDefault();
                  connect.mutate({ host: h.host, fields: values });
                }}
              >
                <p className={styles.help}>{t(`how_${h.host}`)}</p>
                {h.fields.map((f) => (
                  <label key={f.key} className={styles.field}>
                    <span>{label(f.key)}</span>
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
                  <span className={styles.help}>{t("keychain")}</span>
                  {h.connected && (
                    <Button kind="ghost" disabled={connect.isPending} onClick={() => connect.mutate({ host: h.host, fields: {} })}>
                      {t("disconnect")}
                    </Button>
                  )}
                  <Button type="submit" kind="primary" disabled={connect.isPending || h.fields.some((f) => f.secret && !values[f.key]?.trim())}>
                    {connect.isPending ? t("checking") : t("save")}
                  </Button>
                </span>
                {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
              </form>
            )}
            {h.host === "github" && h.connected && h.current && <p className={styles.help}>{t("cli")}</p>}
          </div>
        ))}
      </div>
    </section>
  );
}
