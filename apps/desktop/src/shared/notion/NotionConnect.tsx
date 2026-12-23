import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type NotionSignInStarted } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { useNotionConnection, useNotionLink, useNotionSearch } from "./api";
import { WorkspaceMark } from "./WorkspaceMark";
import styles from "./Notion.module.css";

const CREATE_URL = "https://www.notion.so/profile/integrations";

const text: Dict<
  | "title" | "off" | "revoked" | "viaToken" | "viaBrowser" | "connect" | "reconnect" | "disconnect" | "close" | "sees" | "seesNone" | "show" | "hide" | "recount" | "more"
  | "page" | "database" | "step1" | "open" | "step2" | "step3" | "step4" | "token" | "save" | "checking" | "keychain" | "useBrowser" | "useToken" | "why" | "redirect" | "copy" | "copied"
  | "clientId" | "clientSecret" | "saveSignIn" | "signIn" | "waiting" | "openAgain" | "cancel" | "nothingShared" | "choose" | "tokenWhen" | "browserWhen"
> = {
  en: {
    title: "Notion",
    off: "Not connected",
    revoked: "Token turned down",
    viaToken: "Integration token",
    viaBrowser: "Browser sign-in",
    connect: "Connect",
    reconnect: "Reconnect",
    disconnect: "Disconnect",
    close: "Close",
    sees: "It can see {pages} and {databases}.",
    seesNone: "Nothing is shared with it yet.",
    show: "Show",
    hide: "Hide",
    recount: "Check again",
    more: "and more",
    page: "Page",
    database: "Database",
    step1: "Create an internal integration in Notion and pick your workspace.",
    open: "Open Notion",
    step2: "Under Capabilities tick <b>Read content</b>, <b>Update content</b> and <b>Insert content</b>. Read comments is optional.",
    step3: "Copy its Internal Integration Secret and paste it below.",
    step4: "On each page or database to use: <b>•••</b> → <b>Connections</b> → add the integration. Sub-pages come along.",
    token: "Integration token",
    save: "Save",
    checking: "Checking…",
    keychain: "Checked with Notion, then kept in your macOS keychain. Never in the repository or a log.",
    choose: "How to connect",
    useToken: "Paste an integration token",
    tokenWhen: "Quickest when you can create an internal integration in the workspace. Only workspace owners can.",
    useBrowser: "Sign in in the browser",
    browserWhen: "For workspaces where you can’t create internal integrations. Uses your own OAuth client, and you tick the pages to share on Notion’s screen.",
    why: "Notion’s sign-in needs a client secret, so Threadline ships none. Create a public integration of your own, add the redirect URL below, and paste its OAuth client ID and secret once.",
    redirect: "Redirect URL",
    copy: "Copy",
    copied: "Copied",
    clientId: "OAuth client ID",
    clientSecret: "OAuth client secret",
    saveSignIn: "Save and sign in",
    signIn: "Sign in with Notion",
    waiting: "Finish signing in in your browser, and pick the pages to share.",
    openAgain: "Open the page again",
    cancel: "Cancel",
    nothingShared: "Share a page with the integration in Notion, then check again.",
  },
  ko: {
    title: "Notion",
    off: "연결 안 됨",
    revoked: "토큰 거절됨",
    viaToken: "통합 토큰",
    viaBrowser: "브라우저 로그인",
    connect: "연결",
    reconnect: "다시 연결",
    disconnect: "연결 끊기",
    close: "닫기",
    sees: "{pages}, {databases}에 접근할 수 있어요.",
    seesNone: "아직 공유된 문서가 없어요.",
    show: "보기",
    hide: "숨기기",
    recount: "다시 확인",
    more: "외 더 있음",
    page: "문서",
    database: "데이터베이스",
    step1: "Notion에서 내부 통합을 만들고 워크스페이스를 고르세요.",
    open: "Notion 열기",
    step2: "기능에서 <b>콘텐츠 읽기</b>, <b>콘텐츠 업데이트</b>, <b>콘텐츠 삽입</b>을 켜세요. 댓글 읽기는 선택이에요.",
    step3: "내부 통합 시크릿을 복사해 아래에 붙여 넣으세요.",
    step4: "사용할 문서나 데이터베이스마다 <b>•••</b> → <b>연결</b> → 통합 추가. 하위 문서도 함께 공유돼요.",
    token: "통합 토큰",
    save: "저장",
    checking: "확인하는 중…",
    keychain: "Notion에 확인한 뒤 macOS 키체인에 저장해요. 저장소나 로그에는 남지 않아요.",
    choose: "연결 방법",
    useToken: "통합 토큰 붙여넣기",
    tokenWhen: "워크스페이스에 내부 통합을 만들 수 있으면 가장 빨라요. 워크스페이스 소유자만 만들 수 있어요.",
    useBrowser: "브라우저에서 로그인",
    browserWhen: "내부 통합을 만들 수 없는 워크스페이스라면 이쪽이에요. 직접 만든 OAuth 클라이언트로 로그인하고, 공유할 문서는 Notion 화면에서 골라요.",
    why: "Notion 로그인에는 클라이언트 시크릿이 필요해서 Threadline은 시크릿을 싣지 않아요. 직접 공개 통합을 만들고 아래 리디렉션 URL을 추가한 뒤, OAuth 클라이언트 ID와 시크릿을 한 번 붙여 넣어 주세요.",
    redirect: "리디렉션 URL",
    copy: "복사",
    copied: "복사됨",
    clientId: "OAuth 클라이언트 ID",
    clientSecret: "OAuth 클라이언트 시크릿",
    saveSignIn: "저장 후 로그인",
    signIn: "Notion으로 로그인",
    waiting: "브라우저에서 로그인을 마치고 공유할 문서를 골라 주세요.",
    openAgain: "페이지 다시 열기",
    cancel: "취소",
    nothingShared: "Notion에서 통합과 문서를 공유한 뒤 다시 확인해 주세요.",
  },
};

const count: Dict<"pageOne" | "pages" | "dbOne" | "dbs"> = {
  en: { pageOne: "{n} page", pages: "{n} pages", dbOne: "{n} database", dbs: "{n} databases" },
  ko: { pageOne: "문서 {n}개", pages: "문서 {n}개", dbOne: "데이터베이스 {n}개", dbs: "데이터베이스 {n}개" },
};

/** Text with `<b>` kept as bold, for step lines. */
function Rich({ children }: { children: string }) {
  return <>{children.split(/<b>(.*?)<\/b>/g).map((part, i) => (i % 2 ? <b key={i}>{part}</b> : part))}</>;
}

/** Notion's row: the workspace it is connected to and what the integration can see, with the two ways to connect below. */
export function NotionConnect({ ask = 0, after }: { /** Goes up each time something else asks to connect again. */ ask?: number; /** Shown once connected: where the pages went. */ after?: ReactNode }) {
  const t = useT(text);
  const n = useT(count);
  const connection = useNotionConnection();
  const link = useNotionLink();
  const c = connection.data;
  const [panel, setPanel] = useState<"none" | "choose" | "token" | "browser">("none");
  const [asked, setAsked] = useState(0);
  // Connecting again goes back to the way used before; a first connect starts at the choice.
  const again = c?.state === "revoked" ? (c.via === "browser" ? "browser" : "token") : "choose";
  if (ask !== asked) {
    setAsked(ask);
    setPanel(again);
  }
  const [token, setToken] = useState("");
  const [reg, setReg] = useState({ id: "", secret: "" });
  const [started, setStarted] = useState<NotionSignInStarted | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [showSeen, setShowSeen] = useState(false);
  const seen = useNotionSearch("", showSeen && c?.state === "connected");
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
      const s = await call("notion.signin_status", { id }).catch((e: Error) => ({ state: "failed" as const, message: e.message }));
      if (watching.current !== id || s.state === "waiting") continue;
      watching.current = null;
      setStarted(null);
      if (s.state === "done") {
        setPanel("none");
        link.put(await call("notion.connection"));
      } else setError(s.message);
    }
  };
  const signIn = async () => {
    setError(null);
    try {
      const s = await call("notion.signin");
      setStarted(s);
      void watch(s.id);
      void openUrl(s.url).catch(() => undefined);
    } catch (e) {
      setError((e as Error).message);
    }
  };
  const cancel = () => {
    if (started) void call("notion.signin_cancel", { id: started.id }).catch(() => undefined);
    watching.current = null;
    setStarted(null);
  };

  const on = c?.state === "connected";
  const meta = !c || c.state === "off" ? t("off") : [c.state === "revoked" ? t("revoked") : null, c.workspace, c.integration, c.via === "browser" ? t("viaBrowser") : t("viaToken")].filter(Boolean).join(" · ");
  const failed = error ?? link.connect.error?.message ?? link.register.error?.message ?? link.disconnect.error?.message ?? null;
  const clear = () => {
    setError(null);
    link.connect.reset();
    link.register.reset();
    link.disconnect.reset();
  };
  const sees = c && on ? (c.pages + c.databases === 0 ? t("seesNone") : `${t("sees", { pages: n.plural(c.pages, "pageOne", "pages"), databases: n.plural(c.databases, "dbOne", "dbs") })}${c.more ? ` ${t("more")}` : ""}`) : null;

  return (
    <div data-service="notion">
      <div className={styles.row} ref={row}>
        <WorkspaceMark name={on ? c?.workspace : null} icon={on ? c?.icon : null} />
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("title")}</span>
          <span className={`${styles.rowMeta} ${c?.state === "revoked" ? styles.bad : ""}`}>{meta}</span>
        </span>
        <span className={styles.actions}>
          {panel !== "none" ? (
            <Button key="close" kind="ghost" onClick={() => setPanel("none")}>
              {t("close")}
            </Button>
          ) : on ? (
            <Button key="disconnect" kind="ghost" disabled={link.disconnect.isPending} onClick={() => link.disconnect.mutate()}>
              {t("disconnect")}
            </Button>
          ) : (
            <>
              {c?.state === "revoked" && (
                <Button kind="ghost" disabled={link.disconnect.isPending} onClick={() => link.disconnect.mutate()}>
                  {t("disconnect")}
                </Button>
              )}
              <Button key="connect" onClick={() => setPanel(again)}>
                {c?.state === "revoked" ? t("reconnect") : t("connect")}
              </Button>
            </>
          )}
        </span>
      </div>
      {failed && panel === "none" && (
        <div className={styles.below}>
          <Notice onDismiss={clear}>{failed}</Notice>
        </div>
      )}
      {on && panel === "none" && sees && (
        <div className={styles.below}>
          <span className={styles.kv}>
            <span>{sees}</span>
            {c.pages + c.databases > 0 && (
              <button className={styles.textLink} aria-expanded={showSeen} onClick={() => setShowSeen(!showSeen)}>
                {showSeen ? t("hide") : t("show")}
              </button>
            )}
            <button className={styles.textLink} disabled={link.recount.isPending} onClick={() => link.recount.mutate()}>
              {t("recount")}
            </button>
          </span>
          {c.pages + c.databases === 0 && <p className={styles.help}>{t("nothingShared")}</p>}
          {showSeen && (
            <ul className={styles.seen} aria-label={t("sees", { pages: "", databases: "" })}>
              {(seen.data?.items ?? []).slice(0, 12).map((i) => (
                <li key={i.id} className={styles.seenItem}>
                  <Icon name={i.kind === "database" ? "stack" : "docs"} size={14} />
                  <span className={styles.seenTitle}>{i.title}</span>
                  <span className={styles.kindTag}>{i.kind === "database" ? t("database") : t("page")}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      {on && panel === "none" && after}
      {panel !== "none" && (
        <div className={`${styles.below} ${styles.choices}`} role="radiogroup" aria-label={t("choose")}>
          {(["token", "browser"] as const).map((way) => (
            <button key={way} type="button" role="radio" aria-checked={panel === way} className={styles.choice} onClick={() => (clear(), setPanel(way))}>
              <span className={styles.choiceTitle}>{t(way === "token" ? "useToken" : "useBrowser")}</span>
              <span className={styles.choiceMeta}>{t(way === "token" ? "tokenWhen" : "browserWhen")}</span>
            </button>
          ))}
        </div>
      )}
      {panel === "token" && (
        <form
          className={`${styles.below} ${styles.form}`}
          onSubmit={(e) => {
            e.preventDefault();
            clear();
            link.connect.mutate(token, {
              onSuccess: () => {
                setToken("");
                setPanel("none");
              },
            });
          }}
        >
          <ol className={styles.steps}>
            <li>
              {t("step1")}
              <button type="button" className={`${styles.textLink} ${styles.stepAction}`} onClick={() => void openUrl(CREATE_URL).catch(() => undefined)}>
                {t("open")}
              </button>
            </li>
            <li>
              <Rich>{t("step2")}</Rich>
            </li>
            <li>{t("step3")}</li>
            <li>
              <Rich>{t("step4")}</Rich>
            </li>
          </ol>
          <label className={styles.field}>
            <span>{t("token")}</span>
            <input className={styles.input} type="password" autoComplete="off" spellCheck={false} value={token} placeholder="ntn_…" onChange={(e) => setToken(e.target.value)} />
          </label>
          {failed && <Notice onDismiss={clear}>{failed}</Notice>}
          <span className={styles.formFoot}>
            <span className={styles.help}>{t("keychain")}</span>
            <Button type="submit" kind="primary" disabled={link.connect.isPending || !token.trim()}>
              {link.connect.isPending ? t("checking") : t("save")}
            </Button>
          </span>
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
            {t("why")}
            <button type="button" className={`${styles.textLink} ${styles.stepAction}`} onClick={() => void openUrl(CREATE_URL).catch(() => undefined)}>
              {t("open")}
            </button>
          </p>
          <span className={styles.kv}>
            <span>{t("redirect")}</span>
            <code className={styles.value}>{c?.redirect}</code>
            <button
              type="button"
              className={styles.textLink}
              onClick={() => {
                void navigator.clipboard?.writeText(c?.redirect ?? "").then(() => setCopied(true), () => undefined);
              }}
            >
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
        </form>
      )}
    </div>
  );
}
