import type { NotionView } from "@threadline/api-client";
import { Button, Icon, StateCard, type IconName } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { useNotionActions, useNotionLink } from "./api";
import { NotionChooser } from "./NotionChooser";
import { NotionIssueCard } from "./NotionIssueCard";
import { notionStart } from "./start";
import styles from "./Notion.module.css";

const text: Dict<"reading" | "readingBody" | "settings" | "offer" | "offerOne" | "offerBoth" | "offerMore" | "offerBody" | "choose" | "shareTitle" | "shareBody" | "shareBodyBrowser" | "recount" | "checking" | "dismiss"> = {
  en: {
    reading: "Reading your pages from Notion…",
    readingBody: "They appear in the Notion section of the list as soon as they are read.",
    settings: "Notion settings",
    offer: "Notion is connected · {n} pages shared",
    offerOne: "Notion is connected · 1 page shared",
    offerBoth: "Notion is connected · {pages} and {databases} shared",
    offerMore: "Notion is connected · more than {n} pages shared",
    offerBody: "Nothing is read until you choose. Only the pages you tick come into Docs and are shown to agents.",
    choose: "Choose what to read",
    shareTitle: "Notion is connected, but no page is shared with it yet",
    shareBody: "In Notion open a page, then ••• → Connections → add {integration}. Sub-pages come along. Then check again.",
    shareBodyBrowser: "Sign in again and tick the pages to share on Notion’s screen, or add {integration} to a page under ••• → Connections. Then check again.",
    recount: "Check again",
    checking: "Checking…",
    dismiss: "Dismiss",
  },
  ko: {
    reading: "Notion에서 문서를 읽는 중…",
    readingBody: "읽는 대로 목록의 Notion 영역에 나타나요.",
    settings: "Notion 설정",
    offer: "Notion 연결됨 · 문서 {n}개 공유됨",
    offerOne: "Notion 연결됨 · 문서 1개 공유됨",
    offerBoth: "Notion 연결됨 · {pages}, {databases} 공유됨",
    offerMore: "Notion 연결됨 · 문서 {n}개 넘게 공유됨",
    offerBody: "고르기 전에는 아무것도 읽지 않아요. 선택한 문서만 문서 화면에 들어오고 에이전트에게 보여요.",
    choose: "읽을 문서 고르기",
    shareTitle: "Notion에 연결됐지만 아직 공유된 문서가 없어요",
    shareBody: "Notion에서 문서를 열고 ••• → 연결 → {integration} 추가. 하위 문서도 함께 공유돼요. 그다음 다시 확인해 주세요.",
    shareBodyBrowser: "다시 로그인해 Notion 화면에서 공유할 문서를 선택하거나, 문서의 ••• → 연결에서 {integration}을(를) 추가해 주세요. 그다음 다시 확인해 주세요.",
    recount: "다시 확인",
    checking: "확인하는 중…",
    dismiss: "닫기",
  },
};

const count: Dict<"pageOne" | "pages" | "dbOne" | "dbs"> = {
  en: { pageOne: "{n} page", pages: "{n} pages", dbOne: "{n} database", dbs: "{n} databases" },
  ko: { pageOne: "문서 {n}개", pages: "문서 {n}개", dbOne: "데이터베이스 {n}개", dbs: "데이터베이스 {n}개" },
};

const DISMISSED = "threadline.notion.start.dismissed";
const seen = (): Record<string, string> => {
  try {
    return JSON.parse(localStorage.getItem(DISMISSED) ?? "{}") as Record<string, string>;
  } catch {
    return {};
  }
};

/** One line across the screen: what is going on, what to do about it at the right, and a way to put it aside. */
function Bar({ icon, title, body, wraps, busy, actions, onDismiss }: { icon: IconName; title: string; body: string; /** The body is instructions, so it is never cut. */ wraps?: boolean; busy?: boolean; actions: ReactNode; onDismiss?: () => void }) {
  const t = useT(text);
  return (
    <section className={styles.bar} aria-label={title} role={busy ? "status" : undefined}>
      <span className={styles.barIcon} aria-hidden>
        <Icon name={icon} size={14} />
      </span>
      <span className={styles.barText} data-wraps={wraps || undefined}>
        <span className={styles.barTitle}>{title}</span>
        <span className={styles.barBody} title={wraps ? undefined : body}>{body}</span>
      </span>
      <span className={styles.barActions}>
        {actions}
        {onDismiss && <Button kind="ghost" className={styles.barDismiss} aria-label={t("dismiss")} title={t("dismiss")} icon={<Icon name="x" size={12} />} onClick={onDismiss} />}
      </span>
    </section>
  );
}

/** Docs with Notion connected and nothing read from it yet: the choice of what to read (one click, here), the first read as it runs, or what to share first. Nothing otherwise. Beside docs it is one line under the strip (`bar`); on an empty Docs screen it is a card. */
export function NotionStart({ repo, view, bar, onSettings }: { repo: string; view: NotionView | undefined; bar?: boolean; onSettings: () => void }) {
  const t = useT(text);
  const n = useT(count);
  const actions = useNotionActions(repo);
  const link = useNotionLink();
  const [choosing, setChoosing] = useState(false);
  const [aside, setAside] = useState(() => seen()[repo]);
  const dismiss = (what: string) => {
    localStorage.setItem(DISMISSED, JSON.stringify({ ...seen(), [repo]: what }));
    setAside(what);
  };
  if (!view || view.connection.state === "off") return null;
  const c = view.connection;
  const issue = c.issue ?? view.issue;
  // A read that went wrong is said here, where the pages are expected, with the way on.
  if (issue) {
    return (
      <div className={`${styles.start} ${bar ? styles.startInset : ""}`} data-notion-start="issue">
        <NotionIssueCard issue={issue} integration={c.integration} busy={view.syncing || actions.sync.isPending} onConnect={onSettings} onRetry={view.sources.length > 0 ? () => actions.sync.mutate() : undefined} />
      </div>
    );
  }
  if (c.state !== "connected") return null;
  const start = notionStart(view);
  const settings = (
    <Button kind="ghost" onClick={onSettings}>
      {t("settings")}
    </Button>
  );
  if (view.syncing && view.docs.length === 0 && view.sources.length > 0) {
    return (
      <div className={styles.start} data-notion-start="reading">
        {bar ? (
          <Bar busy icon="reload" title={t("reading")} body={t("readingBody")} actions={settings} />
        ) : (
          <StateCard size="inline" icon="reload" role="status" title={t("reading")} actions={settings}>
            {t("readingBody")}
          </StateCard>
        )}
      </div>
    );
  }
  if (start === "none") return null;
  if (start === "share") {
    const body = t(c.via === "browser" ? "shareBodyBrowser" : "shareBody", { integration: c.integration || "Threadline" });
    const again = (
      <Button kind={bar ? "secondary" : "primary"} disabled={link.recount.isPending} onClick={() => link.recount.mutate()}>
        {link.recount.isPending ? t("checking") : t("recount")}
      </Button>
    );
    if (bar && aside === "share") return null;
    return (
      <div className={styles.start} data-notion-start="share">
        {bar ? (
          <Bar wraps icon="eyes" title={t("shareTitle")} body={body} actions={<>{settings}{again}</>} onDismiss={() => dismiss("share")} />
        ) : (
          <StateCard size="inline" icon="eyes" tone="you" title={t("shareTitle")} actions={<>{again}{settings}</>}>
            {body}
          </StateCard>
        )}
        {link.recount.error && <Notice>{link.recount.error.message}</Notice>}
      </div>
    );
  }
  const title = c.more
    ? t("offerMore", { n: c.pages })
    : c.pages > 0 && c.databases > 0
      ? t("offerBoth", { pages: n.plural(c.pages, "pageOne", "pages"), databases: n.plural(c.databases, "dbOne", "dbs") })
      : c.pages > 0
        ? t.plural(c.pages, "offerOne", "offer")
        : t("offerBoth", { pages: n.plural(0, "pageOne", "pages"), databases: n.plural(c.databases, "dbOne", "dbs") });
  const choose = (
    <Button kind={bar ? "secondary" : "primary"} onClick={() => setChoosing(true)}>
      {t("choose")}
    </Button>
  );
  if (bar && aside === "choose") return null;
  return (
    <div className={styles.start} data-notion-start="choose">
      {bar ? (
        <Bar icon="docs" title={title} body={t("offerBody")} actions={<>{settings}{choose}</>} onDismiss={() => dismiss("choose")} />
      ) : (
        <StateCard size="inline" icon="docs" tone="you" title={title} actions={<>{choose}{settings}</>}>
          {t("offerBody")}
        </StateCard>
      )}
      {choosing && <NotionChooser repo={repo} onClose={() => setChoosing(false)} />}
    </div>
  );
}
