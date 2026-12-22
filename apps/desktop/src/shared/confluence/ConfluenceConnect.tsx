import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type NotionSignInStarted } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import styles from "../notion/Notion.module.css";
import { useConfluenceConnection, useConfluenceLink } from "./api";

const TOKEN_URL = "https://id.atlassian.com/manage-profile/security/api-tokens";
const APPS_URL = "https://developer.atlassian.com/console/myapps/";

const text: Dict<
  | "title" | "off" | "revoked" | "viaToken" | "viaBrowser" | "connect" | "reconnect" | "disconnect" | "close" | "spacesOne" | "spaces" | "cloudOnly"
  | "step1" | "open" | "step2" | "step3" | "site" | "email" | "token" | "save" | "checking" | "keychain" | "useBrowser" | "useToken" | "why" | "openApps" | "redirect" | "copy" | "copied"
  | "clientId" | "clientSecret" | "saveSignIn" | "signIn" | "waiting" | "openAgain" | "cancel"
> = {
  en: {
    title: "Confluence",
    off: "Not connected",
    revoked: "Token turned down",
    viaToken: "API token",
    viaBrowser: "Browser sign-in",
    connect: "Connect",
    reconnect: "Reconnect",
    disconnect: "Disconnect",
    close: "Close",
    spacesOne: "{n} space",
    spaces: "{n} spaces",
    cloudOnly: "Confluence Cloud only. Data Center and Server aren’t supported yet.",
    step1: "Create an API token in your Atlassian account. A classic token (no scopes) is the simplest.",
    open: "Open Atlassian",
    step2: "Copy the token. Atlassian shows it once.",
    step3: "Enter your site, the email you sign in with, and paste the token. You see exactly what your account sees in Confluence.",
    site: "Site",
    email: "Email",
    token: "API token",
    save: "Connect",
    checking: "Checking…",
    keychain: "Checked with Confluence, then kept in your macOS keychain. Never in the repository or a log.",
    useBrowser: "Sign in with an OAuth app instead",
    useToken: "Paste an API token instead",
    why: "Atlassian’s sign-in needs a client secret, so Threadline ships none. Create an OAuth 2.0 (3LO) app of your own, add the Confluence API with the granular page, space, comment, attachment and search scopes, set the callback URL below, and paste its client ID and secret once.",
    openApps: "Open the developer console",
    redirect: "Callback URL",
    copy: "Copy",
    copied: "Copied",
    clientId: "Client ID",
    clientSecret: "Secret",
    saveSignIn: "Save and sign in",
    signIn: "Sign in with Atlassian",
    waiting: "Finish signing in in your browser, and pick the site to allow.",
    openAgain: "Open the page again",
    cancel: "Cancel",
  },
  ko: {
    title: "Confluence",
    off: "연결 안 됨",
    revoked: "토큰 거절됨",
    viaToken: "API 토큰",
    viaBrowser: "브라우저 로그인",
    connect: "연결",
    reconnect: "다시 연결",
    disconnect: "연결 끊기",
    close: "닫기",
    spacesOne: "스페이스 {n}개",
    spaces: "스페이스 {n}개",
    cloudOnly: "Confluence Cloud만 지원해요. Data Center와 Server는 아직 지원하지 않아요.",
    step1: "Atlassian 계정에서 API 토큰을 만드세요. 범위가 없는 기본 토큰이 가장 간단해요.",
    open: "Atlassian 열기",
    step2: "토큰을 복사하세요. Atlassian은 한 번만 보여 줘요.",
    step3: "사이트와 로그인 이메일을 입력하고 토큰을 붙여 넣으세요. Confluence에서 내 계정이 보는 것과 똑같이 보여요.",
    site: "사이트",
    email: "이메일",
    token: "API 토큰",
    save: "연결",
    checking: "확인하는 중…",
    keychain: "Confluence에 확인한 뒤 macOS 키체인에 저장해요. 저장소나 로그에는 남지 않아요.",
    useBrowser: "OAuth 앱으로 로그인하기",
    useToken: "API 토큰 붙여넣기",
    why: "Atlassian 로그인에는 클라이언트 시크릿이 필요해서 Threadline은 시크릿을 싣지 않아요. 직접 OAuth 2.0 (3LO) 앱을 만들고 Confluence API에 페이지·스페이스·댓글·첨부·검색 범위를 추가한 뒤, 아래 콜백 URL을 설정하고 클라이언트 ID와 시크릿을 한 번 붙여 넣어 주세요.",
    openApps: "개발자 콘솔 열기",
    redirect: "콜백 URL",
    copy: "복사",
    copied: "복사됨",
    clientId: "클라이언트 ID",
    clientSecret: "시크릿",
    saveSignIn: "저장 후 로그인",
    signIn: "Atlassian으로 로그인",
    waiting: "브라우저에서 로그인을 마치고 허용할 사이트를 골라 주세요.",
    openAgain: "페이지 다시 열기",
    cancel: "취소",
  },
};

/** Confluence's row: the site it is connected to and as whom, with the token form and the sign-in kept below. */
export function ConfluenceConnect({ ask = 0 }: { /** Goes up each time something else asks for the token form. */ ask?: number }) {
  const t = useT(text);
  const connection = useConfluenceConnection();
  const link = useConfluenceLink();
  const c = connection.data;
  const host = c?.site?.replace(/^https?:\/\//, "") ?? null;
  const [panel, setPanel] = useState<"none" | "token" | "browser">("none");
  const [form, setForm] = useState({ site: "", email: "", token: "" });
  const [asked, setAsked] = useState(0);
  if (ask !== asked) {
    setAsked(ask);
    setForm({ site: host ?? "", email: c?.email ?? "", token: "" });
    setPanel("token");
  }
  const [reg, setReg] = useState({ id: "", secret: "" });
  const [started, setStarted] = useState<NotionSignInStarted | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (ask > 0) row.current?.scrollIntoView({ block: "nearest" });
  }, [ask]);
  const watching = useRef<string | null>(null);
  useEffect(() => () => void (watching.current = null), []);
  const watch = async (id: string) => {
    watching.current = id;
    while (watching.current === id) {
      await new Promise((r) => setTimeout(r, 1000));
      if (watching.current !== id) return;
      const s = await call("confluence.signin_status", { id }).catch((e: Error) => ({ state: "failed" as const, message: e.message }));
      if (watching.current !== id || s.state === "waiting") continue;
      watching.current = null;
      setStarted(null);
      if (s.state === "done") {
        setPanel("none");
        link.put(await call("confluence.connection"));
      } else setError(s.message);
    }
  };
  const signIn = async () => {
    setError(null);
    try {
      const s = await call("confluence.signin");
      setStarted(s);
      void watch(s.id);
      void openUrl(s.url).catch(() => undefined);
    } catch (e) {
      setError((e as Error).message);
    }
  };
  const cancel = () => {
    if (started) void call("confluence.signin_cancel", { id: started.id }).catch(() => undefined);
    watching.current = null;
    setStarted(null);
  };
  const on = c?.state === "connected";
  const meta = !c || c.state === "off" ? t("off") : [c.state === "revoked" ? t("revoked") : null, host, c.user, on ? t.plural(c.spaces, "spacesOne", "spaces") : null, c.via === "browser" ? t("viaBrowser") : t("viaToken")].filter(Boolean).join(" · ");
  const failed = error ?? link.connect.error?.message ?? link.register.error?.message ?? link.disconnect.error?.message ?? null;
  const clear = () => {
    setError(null);
    link.connect.reset();
    link.register.reset();
    link.disconnect.reset();
  };
  const field = (key: "site" | "email" | "token", placeholder: string, type = "text") => (
    <label className={styles.field}>
      <span>{t(key)}</span>
      <input className={styles.input} type={type} autoComplete="off" spellCheck={false} value={form[key]} placeholder={placeholder} onChange={(e) => setForm({ ...form, [key]: e.target.value })} />
    </label>
  );
  return (
    <div data-service="confluence">
      <div className={styles.row} ref={row}>
        <span className={styles.mark} aria-hidden="true">
          Co
        </span>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("title")}</span>
          <span className={`${styles.rowMeta} ${c?.state === "revoked" ? styles.bad : ""}`}>{meta}</span>
        </span>
        <span className={styles.actions}>
          {panel !== "none" ? (
            <Button kind="ghost" onClick={() => setPanel("none")}>
              {t("close")}
            </Button>
          ) : (
            <>
              {c && c.state !== "off" && (
                <Button kind="ghost" disabled={link.disconnect.isPending} onClick={() => link.disconnect.mutate()}>
                  {t("disconnect")}
                </Button>
              )}
              {!on && (
                <Button
                  kind="primary"
                  onClick={() => {
                    setForm({ site: host ?? "", email: c?.email ?? "", token: "" });
                    setPanel("token");
                  }}
                >
                  {c?.state === "revoked" ? t("reconnect") : t("connect")}
                </Button>
              )}
            </>
          )}
        </span>
      </div>
      {failed && panel === "none" && (
        <div className={styles.below}>
          <Notice onDismiss={clear}>{failed}</Notice>
        </div>
      )}
      {panel === "token" && (
        <form
          className={`${styles.below} ${styles.form}`}
          onSubmit={(e) => {
            e.preventDefault();
            clear();
            link.connect.mutate(form, {
              onSuccess: () => {
                setForm({ site: "", email: "", token: "" });
                setPanel("none");
              },
            });
          }}
        >
          <ol className={styles.steps}>
            <li>
              {t("step1")}
              <button type="button" className={`${styles.textLink} ${styles.stepAction}`} onClick={() => void openUrl(TOKEN_URL).catch(() => undefined)}>
                {t("open")}
              </button>
            </li>
            <li>{t("step2")}</li>
            <li>{t("step3")}</li>
          </ol>
          {field("site", "acme.atlassian.net")}
          {field("email", "you@acme.com", "email")}
          {field("token", "ATATT…", "password")}
          {failed && <Notice onDismiss={clear}>{failed}</Notice>}
          <span className={styles.formFoot}>
            <span className={styles.help}>
              {t("keychain")} {t("cloudOnly")}
            </span>
            <Button type="submit" kind="primary" disabled={link.connect.isPending || !form.site.trim() || !form.email.trim() || !form.token.trim()}>
              {link.connect.isPending ? t("checking") : t("save")}
            </Button>
          </span>
          <button type="button" className={styles.textLink} onClick={() => setPanel("browser")}>
            {t("useBrowser")}
          </button>
        </form>
      )}
      {panel === "browser" && (
        <form
          className={`${styles.below} ${styles.form}`}
          onSubmit={(e) => {
            e.preventDefault();
            clear();
            if (c?.browser_ready && !reg.id && !reg.secret) return void signIn();
            link.register.mutate(reg, {
              onSuccess: () => {
                setReg({ id: "", secret: "" });
                void signIn();
              },
            });
          }}
        >
          <p className={styles.help}>
            {t("why")}{" "}
            <button type="button" className={styles.textLink} onClick={() => void openUrl(APPS_URL).catch(() => undefined)}>
              {t("openApps")}
            </button>
          </p>
          <span className={styles.kv}>
            <span>{t("redirect")}</span>
            <code className={styles.value}>{c?.redirect}</code>
            <button type="button" className={styles.textLink} onClick={() => void navigator.clipboard?.writeText(c?.redirect ?? "").then(() => setCopied(true), () => undefined)}>
              {copied ? t("copied") : t("copy")}
            </button>
          </span>
          {started ? (
            <div className={styles.waiting} role="status">
              <span className={styles.grow}>{t("waiting")}</span>
              <button type="button" className={styles.textLink} onClick={() => void openUrl(started.url).catch(() => undefined)}>
                {t("openAgain")}
              </button>
              <Button kind="ghost" onClick={cancel}>
                {t("cancel")}
              </Button>
            </div>
          ) : (
            <>
              <label className={styles.field}>
                <span>{t("clientId")}</span>
                <input className={styles.input} autoComplete="off" spellCheck={false} value={reg.id} onChange={(e) => setReg({ ...reg, id: e.target.value })} />
              </label>
              <label className={styles.field}>
                <span>{t("clientSecret")}</span>
                <input className={styles.input} type="password" autoComplete="off" spellCheck={false} value={reg.secret} onChange={(e) => setReg({ ...reg, secret: e.target.value })} />
              </label>
              {failed && <Notice onDismiss={clear}>{failed}</Notice>}
              <span className={styles.formFoot}>
                <span className={styles.help}>{t("keychain")}</span>
                <Button type="submit" kind="primary" disabled={link.register.isPending || (!c?.browser_ready && (!reg.id.trim() || !reg.secret.trim()))}>
                  {c?.browser_ready && !reg.id && !reg.secret ? t("signIn") : t("saveSignIn")}
                </Button>
              </span>
            </>
          )}
          <button type="button" className={styles.textLink} onClick={() => setPanel("token")}>
            {t("useToken")}
          </button>
        </form>
      )}
    </div>
  );
}
