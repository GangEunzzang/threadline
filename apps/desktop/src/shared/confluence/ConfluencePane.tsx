import { openUrl } from "@tauri-apps/plugin-opener";
import type { ConfluenceIssue, ConfluencePlace, ConfluenceView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import styles from "../notion/Notion.module.css";
import { relativeTime } from "../time";
import { useConfluence, useConfluenceActions, useConfluenceFind } from "./api";
import { ConfluenceConnect } from "./ConfluenceConnect";

const text: Dict<
  | "title" | "sub" | "account" | "read" | "help" | "add" | "none" | "space" | "page" | "pagesOne" | "pages" | "reading" | "openIn" | "remove" | "sync" | "syncing" | "never" | "synced" | "total" | "totalOne" | "here"
  | "pickTitle" | "pickHelp" | "search" | "spaces" | "found" | "loading" | "empty" | "noMatch" | "picked" | "cancel" | "addN" | "addOne" | "wholeSpace" | "pageBelow"
  | "offTitle" | "offBody" | "connect" | "revokedTitle" | "revokedBody" | "reconnect" | "goneTitle" | "goneBody" | "again" | "slowTitle" | "slowBody" | "slowBodyPlain" | "otherTitle"
> = {
  en: {
    title: "Confluence",
    sub: "Open your team’s Confluence pages here, laid out the way Confluence shows them, beside this repository’s docs.",
    account: "Site",
    read: "Read from Confluence",
    help: "The spaces and pages you pick join the docs here: the page tree, search, areas, the health score and what agents are briefed with.",
    add: "Add spaces or pages",
    none: "Nothing picked yet. Add the spaces or pages this repository’s team writes in.",
    space: "Space, every page",
    page: "Page and the pages below it",
    pagesOne: "{n} page read",
    pages: "{n} pages read",
    reading: "Reading…",
    openIn: "Open {title} in Confluence",
    remove: "Stop reading {title}",
    sync: "Sync now",
    syncing: "Syncing…",
    never: "Not synced yet",
    synced: "Synced {when}",
    total: "{n} pages",
    totalOne: "{n} page",
    here: "Pages are kept on this Mac only and are never committed.",
    pickTitle: "Pick spaces and pages to read",
    pickHelp: "You see what your account sees in Confluence. Type words to find a page, or CQL like space = ENG and label = runbook.",
    search: "Search spaces and pages",
    spaces: "Spaces",
    found: "Pages",
    loading: "Asking Confluence…",
    empty: "This account sees no spaces yet.",
    noMatch: "Nothing matches “{q}”.",
    picked: "Already added",
    cancel: "Cancel",
    addN: "Add {n}",
    addOne: "Add 1",
    wholeSpace: "Space · {key}",
    pageBelow: "Page in {space}",
    offTitle: "Connect Confluence first",
    offBody: "Paste an API token or sign in. It is kept in your macOS keychain.",
    connect: "Connect Confluence",
    revokedTitle: "Confluence turned the saved token down",
    revokedBody: "It was revoked or ran out. Pages already read stay here; connect again to go on.",
    reconnect: "Reconnect",
    goneTitle: "A space or page can’t be read",
    goneBody: "{message} Pages already read stay here.",
    again: "Try again",
    slowTitle: "Confluence asked to slow down",
    slowBody: "Try again in {n} seconds. What was read so far is kept.",
    slowBodyPlain: "Try again in a moment. What was read so far is kept.",
    otherTitle: "Confluence didn’t answer as expected",
  },
  ko: {
    title: "Confluence",
    sub: "팀의 Confluence 페이지를 Confluence에서 보이는 그대로, 이 저장소의 문서 옆에서 열어요.",
    account: "사이트",
    read: "Confluence에서 읽기",
    help: "고른 스페이스와 페이지가 여기 문서에 합쳐져요. 페이지 트리, 검색, 영역, 문서 상태 점수, 에이전트 브리핑에 포함돼요.",
    add: "스페이스·페이지 추가",
    none: "아직 고른 것이 없어요. 이 저장소의 팀이 쓰는 스페이스나 페이지를 추가해 주세요.",
    space: "스페이스의 모든 페이지",
    page: "페이지와 하위 페이지",
    pagesOne: "페이지 {n}개 읽음",
    pages: "페이지 {n}개 읽음",
    reading: "읽는 중…",
    openIn: "Confluence에서 {title} 열기",
    remove: "{title} 그만 읽기",
    sync: "지금 동기화",
    syncing: "동기화 중…",
    never: "아직 동기화 안 됨",
    synced: "{when} 동기화",
    total: "페이지 {n}개",
    totalOne: "페이지 {n}개",
    here: "페이지는 이 Mac에만 보관되고 커밋되지 않아요.",
    pickTitle: "읽을 스페이스와 페이지 고르기",
    pickHelp: "Confluence에서 내 계정이 보는 것이 보여요. 단어로 페이지를 찾거나 space = ENG and label = runbook 같은 CQL을 입력하세요.",
    search: "스페이스와 페이지 검색",
    spaces: "스페이스",
    found: "페이지",
    loading: "Confluence에 물어보는 중…",
    empty: "이 계정으로 볼 수 있는 스페이스가 아직 없어요.",
    noMatch: "“{q}”와 맞는 것이 없어요.",
    picked: "이미 추가됨",
    cancel: "취소",
    addN: "{n}개 추가",
    addOne: "1개 추가",
    wholeSpace: "스페이스 · {key}",
    pageBelow: "{space}의 페이지",
    offTitle: "먼저 Confluence 연결",
    offBody: "API 토큰을 붙여 넣거나 로그인해 주세요. macOS 키체인에 저장돼요.",
    connect: "Confluence 연결",
    revokedTitle: "Confluence가 저장된 토큰을 거절했어요",
    revokedBody: "토큰이 폐기됐거나 만료됐어요. 이미 가져온 페이지는 그대로예요. 다시 연결해 주세요.",
    reconnect: "다시 연결",
    goneTitle: "읽을 수 없는 스페이스나 페이지가 있어요",
    goneBody: "{message} 이미 가져온 페이지는 그대로예요.",
    again: "다시 시도",
    slowTitle: "Confluence가 요청을 줄여 달라고 했어요",
    slowBody: "{n}초 뒤에 다시 시도해 주세요. 지금까지 가져온 것은 그대로예요.",
    slowBodyPlain: "잠시 뒤 다시 시도해 주세요. 지금까지 가져온 것은 그대로예요.",
    otherTitle: "Confluence가 예상과 다르게 답했어요",
  },
};

/** What went wrong with Confluence and the one thing that fixes it. */
export function ConfluenceIssueCard({ issue, busy, onConnect, onRetry }: { issue: ConfluenceIssue; busy?: boolean; onConnect: () => void; onRetry?: () => void }) {
  const t = useT(text);
  const retry = onRetry && (
    <Button disabled={busy} onClick={onRetry}>
      {t("again")}
    </Button>
  );
  switch (issue.kind) {
    case "not_connected":
      return (
        <StateCard size="inline" icon="lock" tone="you" title={t("offTitle")} actions={<Button kind="primary" onClick={onConnect}>{t("connect")}</Button>}>
          {t("offBody")}
        </StateCard>
      );
    case "revoked":
      return (
        <StateCard size="inline" icon="lock" tone="bad" role="alert" title={t("revokedTitle")} actions={<Button kind="primary" onClick={onConnect}>{t("reconnect")}</Button>}>
          {t("revokedBody")}
        </StateCard>
      );
    case "not_found":
      return (
        <StateCard size="inline" icon="eyes" tone="you" role="alert" title={t("goneTitle")} actions={retry}>
          {t("goneBody", { message: issue.message })}
        </StateCard>
      );
    case "rate_limited":
      return (
        <StateCard size="inline" icon="clock" tone="you" role="alert" title={t("slowTitle")} actions={retry}>
          {issue.retry_after ? t("slowBody", { n: issue.retry_after }) : t("slowBodyPlain")}
        </StateCard>
      );
    default:
      return (
        <StateCard size="inline" icon="alert" tone="bad" role="alert" title={t("otherTitle")} actions={retry}>
          {issue.message}
        </StateCard>
      );
  }
}

/** Spaces and pages the account can see, with search. */
function Picker({ taken, onPick, onClose }: { taken: string[]; onPick: (places: ConfluencePlace[]) => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState("");
  const [picked, setPicked] = useState<ConfluencePlace[]>([]);
  const found = useConfluenceFind(asked, true);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => setAsked(query.trim()), 250);
    return () => window.clearTimeout(timer);
  }, [query]);
  const toggle = (p: ConfluencePlace) => setPicked(picked.some((x) => x.id === p.id) ? picked.filter((x) => x.id !== p.id) : [...picked, p]);
  const spaces = found.data?.spaces ?? [];
  const pages = found.data?.pages ?? [];
  const item = (p: ConfluencePlace, meta: string) => {
    const used = taken.includes(p.id);
    const on = picked.some((x) => x.id === p.id);
    return (
      <li key={`${p.kind}:${p.id}`}>
        <button type="button" role="checkbox" aria-checked={on || used} disabled={used} className={styles.pick} onClick={() => toggle(p)}>
          <span className={styles.box}>{(on || used) && <Icon name="check" size={12} />}</span>
          <Icon name={p.kind === "space" ? "stack" : "docs"} size={14} />
          <span className={styles.pickText}>
            <span className={styles.pickTitle}>{p.title}</span>
            <span className={styles.pickMeta}>{used ? t("picked") : meta}</span>
          </span>
        </button>
      </li>
    );
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {t("pickTitle")}
        </h2>
        <p className={styles.help}>{t("pickHelp")}</p>
      </div>
      <div className={styles.dialogBody}>
        <label className={styles.searchBox}>
          <Icon name="search" size={14} />
          <input className={styles.searchInput} type="search" autoFocus value={query} placeholder={t("search")} aria-label={t("search")} onChange={(e) => setQuery(e.target.value)} />
        </label>
        {found.isPending && <p className={styles.empty}>{t("loading")}</p>}
        {found.data?.issue && <p className={styles.empty}>{found.data.issue.message}</p>}
        {found.data && !found.data.issue && spaces.length + pages.length === 0 && <p className={styles.empty}>{asked ? t("noMatch", { q: asked }) : t("empty")}</p>}
        {spaces.length > 0 && (
          <ul className={styles.picks} role="group" aria-label={t("spaces")}>
            {spaces.map((s) => item({ id: s.id, kind: "space", title: s.name, url: s.url }, t("wholeSpace", { key: s.key })))}
          </ul>
        )}
        {pages.length > 0 && (
          <ul className={styles.picks} role="group" aria-label={t("found")}>
            {pages.map((p) => item({ id: p.id, kind: "page", title: p.title, url: p.url }, t("pageBelow", { space: p.space || "Confluence" })))}
          </ul>
        )}
      </div>
      <div className={styles.dialogFoot}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={picked.length === 0}
          onClick={() => {
            onPick(picked);
            ref.current?.close();
          }}
        >
          {t.plural(picked.length || 1, "addOne", "addN")}
        </Button>
      </div>
    </dialog>
  );
}

function Sources({ repo, view }: { repo: string; view: ConfluenceView }) {
  const t = useT(text);
  const actions = useConfluenceActions(repo);
  const [picking, setPicking] = useState(false);
  const busy = view.syncing || actions.sync.isPending || actions.sources.isPending;
  const error = actions.sources.error ?? actions.sync.error;
  return (
    <section className={styles.section} aria-label={t("read")}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("read")}</h2>
        {view.sources.length > 0 && (
          <Button icon={<Icon name="reload" size={14} />} disabled={busy} onClick={() => actions.sync.mutate()}>
            {busy ? t("syncing") : t("sync")}
          </Button>
        )}
        <Button kind={view.sources.length === 0 ? "primary" : "secondary"} icon={<Icon name="plus" size={14} />} onClick={() => setPicking(true)}>
          {t("add")}
        </Button>
      </div>
      <p className={styles.help}>{t("help")}</p>
      {error && (
        <Notice
          onDismiss={() => {
            actions.sources.reset();
            actions.sync.reset();
          }}
        >
          {error.message}
        </Notice>
      )}
      <div className={styles.card}>
        {view.sources.length === 0 && <p className={styles.empty}>{t("none")}</p>}
        {view.sources.map((s) => {
          const read = view.docs.filter((d) => d.source === s.id).length;
          return (
            <div key={s.id} className={styles.row} data-source={s.title}>
              <span className={styles.mark} aria-hidden="true">
                <Icon name={s.kind === "space" ? "stack" : "docs"} size={14} />
              </span>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{s.title}</span>
                <span className={styles.rowMeta}>
                  {s.kind === "space" ? t("space") : t("page")} · {read === 0 && view.syncing ? t("reading") : t.plural(read, "pagesOne", "pages")}
                </span>
              </span>
              <span className={styles.actions}>
                {s.url && (
                  <button className={styles.iconButton} aria-label={t("openIn", { title: s.title })} title={t("openIn", { title: s.title })} onClick={() => void openUrl(s.url).catch(() => undefined)}>
                    <Icon name="globe" size={14} />
                  </button>
                )}
                <button className={styles.iconButton} aria-label={t("remove", { title: s.title })} title={t("remove", { title: s.title })} disabled={busy} onClick={() => actions.sources.mutate(view.sources.filter((x) => x.id !== s.id))}>
                  <Icon name="x" size={14} />
                </button>
              </span>
            </div>
          );
        })}
      </div>
      {view.sources.length > 0 && (
        <p className={styles.help} role="status">
          {t.plural(view.docs.length, "totalOne", "total")} · {view.syncing ? t("syncing") : view.synced_ms ? t("synced", { when: relativeTime(view.synced_ms) }) : t("never")} · {t("here")}
        </p>
      )}
      {picking && <Picker taken={view.sources.map((s) => s.id)} onClose={() => setPicking(false)} onPick={(places) => actions.sources.mutate([...view.sources, ...places])} />}
    </section>
  );
}

/** Docs → Confluence: the site, and the spaces and pages read from it. */
export function ConfluencePane({ repo }: { repo: string }) {
  const t = useT(text);
  const confluence = useConfluence(repo);
  const actions = useConfluenceActions(repo);
  const [ask, setAsk] = useState(0);
  const view = confluence.data;
  const c = view?.connection;
  const issue = c?.issue ?? view?.issue ?? (c && c.state === "off" && (view?.sources.length ?? 0) > 0 ? { kind: "not_connected" as const, message: "", retry_after: null, about: null } : null);
  return (
    <div className={styles.pane}>
      <header className={styles.paneHead}>
        <h1 className={styles.paneTitle}>{t("title")}</h1>
        <p className={styles.help}>{t("sub")}</p>
      </header>
      {issue && view && <ConfluenceIssueCard issue={issue} busy={view.syncing || actions.sync.isPending} onConnect={() => setAsk((n) => n + 1)} onRetry={view.sources.length > 0 ? () => actions.sync.mutate() : undefined} />}
      <section className={styles.section} aria-label={t("account")}>
        <h2 className={styles.sectionTitle}>{t("account")}</h2>
        <div className={styles.card}>
          <ConfluenceConnect ask={ask} />
        </div>
      </section>
      {view && (c?.state !== "off" || view.sources.length > 0) && <Sources repo={repo} view={view} />}
    </div>
  );
}
