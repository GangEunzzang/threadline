import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type Connection, type Service, type SignInStarted } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import styles from "./Connect.module.css";
import { accountLine, initials, primaryAction, SERVICE_LABEL } from "./connectModel";

type Key =
  | "signIn" | "signInGithub" | "use" | "setUp" | "reconnect" | "disconnect" | "paste" | "hidePaste" | "expired" | "off"
  | "viaBrowser" | "viaCli" | "viaEnv" | "viaKey" | "viaGh"
  | "waiting" | "waitingCode" | "copyCode" | "copied" | "openAgain" | "cancel"
  | "checking" | "unknown" | "retry"
  | "server" | "continue" | "regTitle" | "regOpen" | "regCallback" | "regScopes" | "copy" | "clientId" | "clientSecret" | "saveSignIn" | "regOnce"
  | `reg_${Service}`;

const text: Dict<Key> = {
  en: {
    signIn: "Sign in",
    signInGithub: "Sign in with GitHub",
    use: "Use {source}",
    setUp: "Set up sign-in",
    reconnect: "Reconnect",
    disconnect: "Disconnect",
    paste: "Paste a key instead",
    hidePaste: "Hide key form",
    expired: "Signed out",
    off: "Not connected",
    viaBrowser: "Browser sign-in",
    viaCli: "{source} sign-in",
    viaEnv: "From {source}",
    viaKey: "Pasted key",
    viaGh: "GitHub CLI",
    waiting: "Finish signing in in your browser.",
    waitingCode: "Enter this code on GitHub. It’s copied.",
    copyCode: "Copy code",
    copied: "Copied",
    openAgain: "Open the page again",
    cancel: "Cancel",
    checking: "Checking the sign-in…",
    unknown: "Couldn’t check the sign-in",
    retry: "Try again",
    server: "Server",
    continue: "Continue",
    regTitle: "Register Threadline with {service} once",
    regOpen: "Open {service}",
    regCallback: "Callback URL",
    regScopes: "Scopes",
    copy: "Copy",
    clientId: "Client ID",
    clientSecret: "Client secret",
    saveSignIn: "Save and sign in",
    regOnce: "Saved in your keychain. Every sign-in after this is one click.",
    reg_github: "",
    reg_linear: "Create an OAuth application named Threadline and add the callback URL.",
    reg_gitlab: "Add an application with the api scope and the callback URL. Turn Confidential off.",
    reg_gitea: "Add an OAuth2 application with the callback URL. Turn Confidential client off.",
    reg_bitbucket: "Pick your workspace → Settings → OAuth consumers. Add the callback URL, tick This is a private consumer, and allow account read, repositories write and pull requests write.",
    reg_azure: "New registration → Mobile and desktop applications, with the callback URL. Turn on Allow public client flows and add the Azure DevOps user_impersonation permission.",
    reg_jira: "Create an OAuth 2.0 integration. Under Permissions add Jira API with read:jira-work and read:jira-user; under Authorization add the callback URL.",
  },
  ko: {
    signIn: "로그인",
    signInGithub: "GitHub로 로그인",
    use: "{source} 사용",
    setUp: "로그인 설정",
    reconnect: "다시 연결",
    disconnect: "연결 끊기",
    paste: "키 직접 붙여넣기",
    hidePaste: "키 입력 닫기",
    expired: "로그인 만료",
    off: "연결 안 됨",
    viaBrowser: "브라우저 로그인",
    viaCli: "{source} 로그인",
    viaEnv: "{source} 사용",
    viaKey: "붙여넣은 키",
    viaGh: "GitHub CLI",
    waiting: "브라우저에서 로그인 마무리",
    waitingCode: "GitHub에 이 코드를 입력해 주세요. 복사해 뒀어요.",
    copyCode: "코드 복사",
    copied: "복사됨",
    openAgain: "페이지 다시 열기",
    cancel: "취소",
    checking: "로그인 상태 확인하는 중…",
    unknown: "로그인 상태를 확인하지 못했어요",
    retry: "다시 시도",
    server: "서버",
    continue: "계속",
    regTitle: "{service}에 Threadline 한 번 등록",
    regOpen: "{service} 열기",
    regCallback: "콜백 URL",
    regScopes: "권한 범위",
    copy: "복사",
    clientId: "클라이언트 ID",
    clientSecret: "클라이언트 시크릿",
    saveSignIn: "저장 후 로그인",
    regOnce: "키체인에 저장해요. 다음부터는 클릭 한 번으로 로그인해요.",
    reg_github: "",
    reg_linear: "Threadline이라는 이름의 OAuth 앱을 만들고 콜백 URL을 추가해 주세요.",
    reg_gitlab: "api 범위와 콜백 URL로 애플리케이션을 추가하고 Confidential은 꺼 주세요.",
    reg_gitea: "콜백 URL로 OAuth2 애플리케이션을 추가하고 Confidential client는 꺼 주세요.",
    reg_bitbucket: "워크스페이스 → Settings → OAuth consumers에서 콜백 URL을 추가하고 private consumer를 고른 뒤, 계정 읽기와 저장소·PR 쓰기 권한을 주세요.",
    reg_azure: "New registration에서 모바일·데스크톱 앱으로 콜백 URL을 추가하고, public client flows를 켠 뒤 Azure DevOps user_impersonation 권한을 추가해 주세요.",
    reg_jira: "OAuth 2.0 통합을 만들고, Permissions에 Jira API(read:jira-work, read:jira-user)를, Authorization에 콜백 URL을 넣어 주세요.",
  },
};

export const connectionsKey = ["connections"] as const;

export function useConnections() {
  return useQuery({ queryKey: connectionsKey, queryFn: () => call("connect.list"), staleTime: 15_000 });
}

/** The row's leading mark: the account's picture, its initials, or the fallback letters when there are any. */
export function ConnectMark({ connection, fallback }: { connection: Connection | undefined; fallback?: ReactNode }) {
  const [broken, setBroken] = useState(false);
  const avatar = connection?.state !== "off" ? connection?.account?.avatar : null;
  if (avatar && !broken) return <img className={styles.avatar} src={avatar} alt="" onError={() => setBroken(true)} />;
  const letters = connection?.account && connection.state !== "off" ? initials(connection.account.name) : fallback;
  if (!letters) return null;
  return (
    <span className={styles.mark} aria-hidden="true">
      {letters}
    </span>
  );
}

/** Who is signed in and how, for the row's second line; null when there's nothing to add. */
export function useConnectLine() {
  const t = useT(text);
  return (c: Connection | undefined): { text: string; bad: boolean } | null => {
    if (!c || c.state === "off") return null;
    const via = (x: Connection) =>
      x.service === "github" ? t("viaGh") : x.via === "browser" ? t("viaBrowser") : x.via === "cli" ? t("viaCli", { source: x.source ?? "" }) : x.via === "env" ? t("viaEnv", { source: x.source ?? "" }) : x.via === "key" ? t("viaKey") : "";
    const parts = accountLine(c, via);
    if (c.state === "expired") return { text: [t("expired"), ...parts].join(" · "), bad: true };
    return { text: parts.join(" · "), bad: false };
  };
}

type Props = {
  connection: Connection | undefined;
  /** An icon or two letters shown when there's no account picture; without them a signed-out row has no tile. */
  mark?: ReactNode;
  title: ReactNode;
  /** The line under the title when no account is signed in. */
  meta: string;
  /** The key form kept as a fallback; called with a function that closes it. */
  paste?: (close: () => void) => ReactNode;
  /** Queries to refresh once the account changes, such as the hosts or trackers list. */
  refresh?: readonly (readonly unknown[])[];
};

/** One-click sign-in for a git host or issue tracker: an existing sign-in, the browser, or a one-time app registration. */
export function ConnectBlock({ connection: c, mark, title, meta, paste, refresh = [] }: Props) {
  const t = useT(text);
  const line = useConnectLine()(c);
  const client = useQueryClient();
  const [started, setStarted] = useState<SignInStarted | null>(null);
  const [panel, setPanel] = useState<"none" | "server" | "register" | "paste">("none");
  const [server, setServer] = useState("");
  const [reg, setReg] = useState({ id: "", secret: "" });
  const [copied, setCopied] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const settle = (next?: Connection) => {
    if (next) client.setQueryData<Connection[]>(connectionsKey, (all) => all?.map((x) => (x.service === next.service ? next : x)));
    void client.invalidateQueries({ queryKey: connectionsKey });
    for (const k of refresh) void client.invalidateQueries({ queryKey: k });
  };

  const watching = useRef<string | null>(null);
  useEffect(() => () => void (watching.current = null), []);
  const watch = async (id: string) => {
    watching.current = id;
    while (watching.current === id) {
      await new Promise((r) => setTimeout(r, 1000));
      if (watching.current !== id) return;
      const s = await call("connect.status", { id }).catch((e: Error) => ({ state: "failed" as const, message: e.message }));
      if (watching.current !== id || s.state === "waiting") continue;
      watching.current = null;
      setStarted(null);
      if (s.state === "done") {
        setPanel("none");
        settle(s.connection);
      } else setError(s.message);
    }
  };

  const start = useMutation({
    mutationFn: (srv?: string) => call("connect.start", { service: c!.service, server: srv || undefined }),
    onMutate: () => setError(null),
    onSuccess: (s) => {
      setStarted(s);
      void watch(s.id);
      if (s.code) {
        void navigator.clipboard?.writeText(s.code).then(() => setCopied("code"), () => undefined);
      }
      void openUrl(s.url).catch(() => undefined);
    },
    onError: (e) => setError(e.message),
  });
  const use = useMutation({
    mutationFn: (id: string) => call("connect.use", { service: c!.service, id }),
    onMutate: () => setError(null),
    onSuccess: (next) => settle(next),
    onError: (e) => setError(e.message),
  });
  const register = useMutation({
    mutationFn: () => call("connect.register", { service: c!.service, client_id: reg.id, client_secret: reg.secret || undefined, server: server || undefined }),
    onMutate: () => setError(null),
    onSuccess: (next) => {
      settle(next);
      start.mutate(server || undefined);
    },
    onError: (e) => setError(e.message),
  });
  const disconnect = useMutation({
    mutationFn: () => call("connect.disconnect", { service: c!.service }),
    onSuccess: (next) => settle(next),
    onError: (e) => setError(e.message),
  });

  if (!c)
    return (
      <div className={styles.row}>
        {mark && <span className={styles.mark} aria-hidden="true">{mark}</span>}
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{title}</span>
          <span className={styles.rowMeta}>{meta}</span>
        </span>
      </div>
    );
  const name = SERVICE_LABEL[c.service];
  const primary = primaryAction(c);
  const busy = start.isPending || use.isPending || register.isPending || !!started;
  const copy = (value: string, what: string) => void navigator.clipboard?.writeText(value).then(() => setCopied(what), () => undefined);
  const signIn = () => {
    if (c.needs_server && !server.trim()) setPanel("server");
    else start.mutate(server || undefined);
  };
  const toggle = (p: typeof panel) => setPanel(panel === p ? "none" : p);

  const buttons: ReactNode[] = [];
  if (c.state === "connected") {
    if (c.service !== "github")
      buttons.push(
        <Button key="off" kind="ghost" disabled={disconnect.isPending} onClick={() => disconnect.mutate()}>
          {t("disconnect")}
        </Button>,
      );
  } else if (primary?.kind === "use") {
    buttons.push(
      <Button key="use" disabled={busy} onClick={() => use.mutate(primary.id)}>
        {t("use", { source: primary.source })}
      </Button>,
    );
    if (c.way === "browser") buttons.push(<Button key="in" disabled={busy} onClick={signIn}>{t("signIn")}</Button>);
  } else if (primary?.kind === "code") {
    buttons.push(<Button key="gh" disabled={busy} onClick={() => start.mutate(undefined)}>{t("signInGithub")}</Button>);
  } else if (primary?.kind === "register") {
    buttons.push(<Button key="reg" kind={c.state === "expired" ? "primary" : "secondary"} disabled={busy} onClick={() => toggle("register")}>{c.state === "expired" ? t("reconnect") : t("setUp")}</Button>);
  } else if (primary) {
    buttons.push(<Button key="in" disabled={busy} onClick={signIn}>{c.state === "expired" ? t("reconnect") : t("signIn")}</Button>);
  }

  return (
    <div className={styles.block} data-service={c.service}>
      <div className={styles.row}>
        <ConnectMark connection={c} fallback={mark} />
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{title}</span>
          <span className={line?.bad ? `${styles.rowMeta} ${styles.rowBad}` : styles.rowMeta}>{line?.text ?? meta}</span>
        </span>
        <span className={styles.actions}>{buttons}</span>
      </div>
      <div className={styles.below}>
        {started && (
          <div className={styles.waiting} role="status">
            {started.code ? (
              <>
                <span className={styles.help}>{t("waitingCode")}</span>
                <code className={styles.code} aria-label="One-time code">{started.code}</code>
                <Button onClick={() => copy(started.code!, "code")}>{copied === "code" ? t("copied") : t("copyCode")}</Button>
              </>
            ) : (
              <span className={styles.help}>{t("waiting")}</span>
            )}
            <span className={styles.grow} />
            <button className={styles.textLink} onClick={() => void openUrl(started.url).catch(() => undefined)}>{t("openAgain")}</button>
            <Button kind="ghost" onClick={() => {
              void call("connect.cancel", { id: started.id });
              watching.current = null;
              setStarted(null);
            }}>{t("cancel")}</Button>
          </div>
        )}
        {panel === "server" && !started && (
          <form className={styles.form} onSubmit={(e) => {
            e.preventDefault();
            start.mutate(server);
          }}>
            <label className={styles.field}>
              <span>{t("server")}</span>
              <input className={styles.input} autoComplete="off" spellCheck={false} placeholder="https://git.example.com" value={server} onChange={(e) => setServer(e.target.value)} />
            </label>
            <span className={styles.formFoot}>
              <span className={styles.help} />
              <Button type="submit" kind="primary" disabled={!server.trim() || busy}>{t("continue")}</Button>
            </span>
          </form>
        )}
        {panel === "register" && !started && c.register && (
          <form className={styles.form} onSubmit={(e) => {
            e.preventDefault();
            register.mutate();
          }}>
            <p className={styles.regTitle}>{t("regTitle", { service: name })}</p>
            <ol className={styles.steps}>
              <li>
                <span>{t(`reg_${c.service}`)}</span>
                <Button onClick={() => void openUrl(c.register!.url).catch(() => undefined)}>{t("regOpen", { service: name })}</Button>
              </li>
              <li>
                <span className={styles.kv}>
                  <span>{t("regCallback")}</span>
                  <code className={styles.value}>{c.register.redirect}</code>
                </span>
                <Button onClick={() => copy(c.register!.redirect, "redirect")}>{copied === "redirect" ? t("copied") : t("copy")}</Button>
              </li>
              {c.register.scopes && (
                <li>
                  <span className={styles.kv}>
                    <span>{t("regScopes")}</span>
                    <code className={styles.value}>{c.register.scopes}</code>
                  </span>
                </li>
              )}
            </ol>
            {(c.needs_server || c.service === "gitlab") && (
              <label className={styles.field}>
                <span>{t("server")}</span>
                <input className={styles.input} autoComplete="off" spellCheck={false} placeholder={c.service === "gitlab" ? "https://gitlab.com" : "https://git.example.com"} value={server} onChange={(e) => setServer(e.target.value)} />
              </label>
            )}
            <label className={styles.field}>
              <span>{t("clientId")}</span>
              <input className={styles.input} autoComplete="off" spellCheck={false} value={reg.id} onChange={(e) => setReg({ ...reg, id: e.target.value })} />
            </label>
            {c.register.secret && (
              <label className={styles.field}>
                <span>{t("clientSecret")}</span>
                <input className={styles.input} type="password" autoComplete="off" spellCheck={false} value={reg.secret} onChange={(e) => setReg({ ...reg, secret: e.target.value })} />
              </label>
            )}
            <span className={styles.formFoot}>
              <span className={styles.help}>{t("regOnce")}</span>
              <Button type="submit" kind="primary" disabled={!reg.id.trim() || (c.register.secret && !reg.secret.trim()) || (c.needs_server && !server.trim()) || busy}>
                {t("saveSignIn")}
              </Button>
            </span>
          </form>
        )}
        {paste && c.state !== "connected" && !started && (
          <>
            <button className={`${styles.textLink} ${styles.pasteLink}`} aria-expanded={panel === "paste"} onClick={() => toggle("paste")}>
              {panel === "paste" ? t("hidePaste") : t("paste")}
            </button>
            {panel === "paste" && paste(() => {
              setPanel("none");
              settle();
            })}
          </>
        )}
        {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      </div>
    </div>
  );
}

/** A service's sign-in row on its own, for screens outside Settings such as Bots. Nothing when the service has no sign-in. */
export function ServiceConnect({ service, title, paste, refresh }: { service: Service; title?: ReactNode; paste?: Props["paste"]; refresh?: Props["refresh"] }) {
  const t = useT(text);
  const connections = useConnections();
  const shown = title ?? SERVICE_LABEL[service];
  const connection = connections.data?.find((c) => c.service === service);
  if (connection) return <ConnectBlock connection={connection} title={shown} meta={t("off")} paste={paste} refresh={refresh} />;
  if (connections.data) return null;
  return (
    <div className={styles.row} data-service={service}>
      <span className={styles.rowText}>
        <span className={styles.rowTitle}>{shown}</span>
        <span className={styles.rowMeta} role="status">{connections.isError ? t("unknown") : t("checking")}</span>
      </span>
      {connections.isError && (
        <span className={styles.actions}>
          <Button disabled={connections.isFetching} onClick={() => void connections.refetch()}>{t("retry")}</Button>
        </span>
      )}
    </div>
  );
}
