import type { FeatureView, PendingDocChange, RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useSetupDialog } from "../../shared/setupDialog";
import { useDoc, useDocActions, useDocs, useDocSearch } from "./api";
import { ChangeReview } from "./ChangeReview";
import { DocMarkdown, type DocContext } from "./DocMarkdown";
import { DocsNav } from "./DocsNav";
import { changeKey, openChanges } from "./model";
import { EmptyPlace, FileHere, FileUnder, FilterBar, iaText, KINDS, NO_FILTERS, passes, ScreenTree, useFileUnder, useIa, useNothingText, type Filters, type IaDoc, type Place } from "../../entities/ia";
import type { DocGroup } from "./DocsNav";
import styles from "./Docs.module.css";

const text: Dict<
  | "docs" | "search" | "searchLabel" | "clear" | "emptyTitle" | "emptyHelp" | "setup" | "reload" | "loadFailed" | "pick" | "missing"
  | "accepted" | "open" | "dismissed" | "undo" | "otherChanges" | "change" | "noScreenDocs" | "noUnsorted" | "showAll" | "fileHere"
> = {
  en: {
    docs: "Docs",
    search: "Search docs",
    searchLabel: "Search titles and text",
    clear: "Clear search",
    emptyTitle: "No docs yet",
    emptyHelp: "Docs shows README files and Markdown under docs/ in this repository. Paths left out in repository setup don’t show here.",
    setup: "Repository setup",
    reload: "Reload",
    loadFailed: "Couldn’t read the docs: {error}",
    pick: "Pick a doc on the left.",
    missing: "{path} isn’t in the repository yet.",
    accepted: "Added to {id} · {title}. Ship it from there.",
    open: "Open {id}",
    dismissed: "Dismissed the change to {path}.",
    undo: "Undo",
    otherChanges: "Other changes to this doc",
    change: "From {id}",
    noScreenDocs: "No docs for this screen yet",
    noUnsorted: "Every doc is filed",
    showAll: "Show all docs",
    fileHere: "File a doc here…",
  },
  ko: {
    docs: "문서",
    search: "문서 검색",
    searchLabel: "제목과 내용 검색",
    clear: "검색 지우기",
    emptyTitle: "아직 문서가 없어요",
    emptyHelp: "이 저장소의 README 파일과 docs/ 아래 마크다운을 보여 줘요. 저장소 설정에서 뺀 경로는 나오지 않아요.",
    setup: "저장소 설정",
    reload: "다시 불러오기",
    loadFailed: "문서를 읽지 못했어요: {error}",
    pick: "왼쪽에서 문서를 골라 주세요.",
    missing: "{path} 문서는 아직 저장소에 없어요.",
    accepted: "{id} · {title}에 넣었어요. 거기서 출시해 주세요.",
    open: "{id} 열기",
    dismissed: "{path} 변경을 닫았어요.",
    undo: "되돌리기",
    otherChanges: "이 문서의 다른 변경",
    change: "{id}에서",
    noScreenDocs: "이 화면의 문서 없음",
    noUnsorted: "미분류 문서 없음",
    showAll: "문서 모두 보기",
    fileHere: "여기로 문서 옮기기…",
  },
};

const UNDO_MS = 10_000;

function useDebounced(value: string, ms: number) {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = window.setTimeout(() => setV(value), ms);
    return () => window.clearTimeout(id);
  }, [value, ms]);
  return v;
}

/** Scrolls only the doc pane; scrollIntoView would also shift the app's fixed panels. */
function reveal(pane: HTMLElement | null, el: Element | null | undefined, center = false) {
  if (!pane || !el) return;
  const top = el.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop;
  pane.scrollTo({ top: Math.max(0, center ? top - pane.clientHeight / 3 : top - 16) });
}

function highlight(pane: HTMLElement | null, root: HTMLElement | null, query: string) {
  const registry = (globalThis.CSS as { highlights?: Map<string, unknown> } | undefined)?.highlights;
  if (!registry) return;
  registry.delete("doc-search");
  const q = query.trim().toLowerCase();
  if (!root || !q || typeof Highlight === "undefined") return;
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node && ranges.length < 200; node = walker.nextNode()) {
    const value = (node.textContent ?? "").toLowerCase();
    for (let at = value.indexOf(q); at >= 0; at = value.indexOf(q, at + q.length)) {
      const r = new Range();
      r.setStart(node, at);
      r.setEnd(node, at + q.length);
      ranges.push(r);
    }
  }
  if (ranges.length === 0) return;
  registry.set("doc-search", new Highlight(...ranges));
  reveal(pane, ranges[0]?.startContainer.parentElement, true);
}

export function DocsScreen({ repo, path: routePath }: { repo: RepoInfo; path?: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const docs = useDocs(repo.path);
  const { draft, stop, dismiss, restore } = useDocActions(repo.path);
  const [query, setQuery] = useState("");
  const debounced = useDebounced(query, 180);
  const search = useDocSearch(repo.path, debounced);
  const [mark, setMark] = useState<{ path: string; query: string } | null>(null);
  const [anchor, setAnchor] = useState<string | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const [accepted, setAccepted] = useState<FeatureView | null>(null);
  const [undo, setUndo] = useState<PendingDocChange | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const articleRef = useRef<HTMLElement>(null);
  const paneRef = useRef<HTMLDivElement>(null);

  const list = useMemo(() => docs.data?.docs ?? [], [docs.data]);
  const pending = useMemo(() => openChanges(docs.data?.pending ?? []), [docs.data]);
  const known = useMemo(() => new Set(list.map((d) => d.path)), [list]);
  const it = useT(iaText);
  const { ia, map, features } = useIa(repo.path);
  const file = useFileUnder(repo.path);
  const [place, setPlace] = useState<Place>({ kind: "all" });
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const dated = (d: IaDoc) => passes(filters, { features: d.feature ? [d.feature] : [], shipped: null, at: Math.max(d.changed_ms ?? 0, d.feature ? (features.find((f) => f.id === d.feature)?.updated_ms ?? 0) : 0) || null });
  const inPlace = (d: IaDoc) => (place.kind === "all" ? true : place.kind === "screen" ? d.screen === place.id : !d.kind);
  const here = ia.docs.filter(inPlace);
  const shown = here.filter(dated);
  const nothing = useNothingText();
  const groups: DocGroup[] = [
    ...KINDS.map((k) => ({ key: k, label: it(k), docs: shown.filter((d) => d.kind === k) })),
    { key: "unsorted", label: it("unsorted"), docs: shown.filter((d) => !d.kind) },
  ].filter((g) => g.docs.length > 0);
  const countDocs = (id: string | null) => ia.docs.filter((d) => dated(d) && (id === null || d.screen === id)).length;
  const fallback = list.find((d) => /^readme\./i.test(d.path))?.path ?? list[0]?.path ?? pending[0]?.change.path ?? null;
  const chosen = routePath && (known.has(routePath) || pending.some((p) => p.change.path === routePath)) ? routePath : routePath && docs.isLoading ? routePath : fallback;
  const narrowed = !query.trim() && shown.length < ia.docs.length;
  const hidden = narrowed && !!chosen && !shown.some((d) => d.path === chosen) && !pending.some((p) => p.change.path === chosen);
  const path = hidden ? (groups[0]?.docs[0]?.path ?? null) : chosen;
  const nothingHere = !query.trim() && groups.length === 0;
  const changes = path ? openChanges(pending, path) : [];
  const change = changes.find((c) => changeKey(c) === picked) ?? changes[0] ?? null;
  const exists = path ? known.has(path) : false;
  const doc = useDoc(repo.path, exists ? path : null);
  const current = exists ? (doc.isSuccess ? doc.data : undefined) : null;
  const title = list.find((d) => d.path === path)?.title ?? path ?? "";

  const open = useCallback(
    (next: string, needle?: string) => {
      setMark(needle ? { path: next, query: needle } : null);
      setAnchor(null);
      setPicked(null);
      if (next !== path) go({ name: "docs", path: next });
    },
    [go, path],
  );

  const scrollTo = useCallback((id: string) => {
    const root = articleRef.current;
    const el = root?.querySelector(`[id="${CSS.escape(id)}"]`) ?? root?.querySelector(`[id="${CSS.escape(id.toLowerCase())}"]`);
    reveal(paneRef.current, el);
  }, []);

  const ctx: DocContext = useMemo(
    () => ({
      repo: repo.path,
      path: path ?? "",
      openDoc: (p, a) => {
        if (p === path) {
          if (a) scrollTo(a);
          return;
        }
        open(p);
        setAnchor(a);
      },
      scrollTo,
    }),
    [repo.path, path, open, scrollTo],
  );

  useEffect(() => {
    if (!undo) return;
    const id = window.setTimeout(() => setUndo(null), UNDO_MS);
    return () => window.clearTimeout(id);
  }, [undo]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const ready = current !== undefined || !!change;
  useEffect(() => {
    if (!ready) return;
    const frame = window.requestAnimationFrame(() => {
      if (anchor) scrollTo(anchor);
      highlight(paneRef.current, articleRef.current, mark && mark.path === path ? mark.query : "");
    });
    return () => window.cancelAnimationFrame(frame);
  }, [ready, anchor, mark, path, scrollTo, current, change]);

  const onDismissed = (p: PendingDocChange) => {
    dismiss.mutate({ id: p.feature, path: p.change.path }, { onSuccess: () => setUndo(p) });
  };

  const header = <ScreenHeader crumbs={path && list.length + pending.length > 0 ? [{ label: t("docs"), to: { name: "docs" } }, { label: title }] : [{ label: t("docs") }]} />;

  if (docs.isLoading) {
    return (
      <>
        {header}
        <div className={styles.layout} aria-busy="true">
          <aside className={styles.side}>
            {[0, 1, 2, 3, 4, 5].map((i) => (
              <span key={i} className={styles.skeletonBar} />
            ))}
          </aside>
          <div className={styles.main}>
            <div className={styles.article}>
              <span className={styles.skeletonTitle} />
              {[0, 1, 2, 3].map((i) => (
                <span key={i} className={styles.skeletonLine} />
              ))}
            </div>
          </div>
        </div>
      </>
    );
  }

  if (docs.isError) {
    return (
      <>
        {header}
        <div className={styles.center}>
          <div className={styles.empty}>
            <Notice>{t("loadFailed", { error: docs.error.message })}</Notice>
            <Button onClick={() => void docs.refetch()}>{t("reload")}</Button>
          </div>
        </div>
      </>
    );
  }

  if (list.length === 0 && pending.length === 0 && (docs.data?.drafts.length ?? 0) === 0) {
    return (
      <>
        {header}
        <div className={styles.center}>
          <div className={styles.empty}>
            <span className={styles.emptyIcon} aria-hidden>
              <Icon name="docs" size={20} />
            </span>
            <h1 className={styles.emptyTitle}>{t("emptyTitle")}</h1>
            <p className={styles.muted}>{t("emptyHelp")}</p>
            <span className={styles.emptyActions}>
              <Button kind="primary" onClick={() => openSetup(true)}>
                {t("setup")}
              </Button>
              <Button kind="ghost" onClick={() => void docs.refetch()}>
                {t("reload")}
              </Button>
            </span>
          </div>
        </div>
      </>
    );
  }

  return (
    <>
      {header}
      <div className={styles.layout}>
        <ScreenTree ia={ia} map={map} at={place} onPick={setPlace} count={countDocs} unsorted={ia.unsorted.docs.length} />
        <aside className={nothingHere && !path ? `${styles.side} ${styles.sideWide}` : styles.side}>
          <FilterBar value={filters} onChange={setFilters} features={features} scope={false} />
          <div className={styles.searchBox}>
            <Icon name="search" size={14} />
            <input
              ref={searchRef}
              className={styles.searchInput}
              type="search"
              value={query}
              placeholder={t("search")}
              aria-label={t("searchLabel")}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape" && query) {
                  e.stopPropagation();
                  setQuery("");
                  setMark(null);
                }
              }}
            />
            {query && (
              <button className={styles.clear} aria-label={t("clear")} onClick={() => {
                  setQuery("");
                  setMark(null);
                }}>
                <Icon name="x" size={12} />
              </button>
            )}
          </div>
          <DocsNav
            groups={groups}
            fileUnder={(p) => <FileUnder ia={ia} kinds disabled={file.isPending} onFile={(place) => file.mutate({ key: `doc:${p}`, place })} />}
            selected={path}
            pending={pending}
            drafts={docs.data?.drafts ?? []}
            sources={docs.data?.sources ?? []}
            known={known}
            hits={query.trim() ? (search.data ?? null) : null}
            query={query}
            busy={draft.isPending ? (draft.variables ?? null) : stop.isPending ? (stop.variables ?? null) : null}
            onOpen={open}
            onStop={(id) => stop.mutate(id)}
            onDraft={(id) => draft.mutate(id)}
          />
          {nothingHere && (
            <EmptyPlace
              title={here.length > 0 ? nothing(filters) : place.kind === "screen" ? t("noScreenDocs") : place.kind === "unsorted" ? t("noUnsorted") : t("emptyTitle")}
              actions={
                <>
                  {here.length > 0 ? (
                    <Button onClick={() => setFilters(NO_FILTERS)}>{it("clearFilters")}</Button>
                  ) : (
                    place.kind !== "all" && <Button onClick={() => setPlace({ kind: "all" })}>{t("showAll")}</Button>
                  )}
                  {here.length === 0 && place.kind === "screen" && ia.docs.some((d) => !d.screen) && (
                    <FileHere
                      label={t("fileHere")}
                      disabled={file.isPending}
                      items={ia.docs.filter((d) => !d.screen).map((d) => ({ key: d.path, label: d.title || d.path }))}
                      onPick={(p) => file.mutate({ key: `doc:${p}`, place: `screen:${place.id}` })}
                    />
                  )}
                </>
              }
            />
          )}
          {(draft.error || stop.error || search.error || file.error) && (
            <Notice
              onDismiss={() => {
                draft.reset();
                stop.reset();
                file.reset();
              }}
            >
              {(draft.error ?? stop.error ?? search.error ?? file.error)?.message ?? ""}
            </Notice>
          )}
        </aside>
        {(path || !nothingHere) && (
          <div ref={paneRef} className={styles.main}>
            <article ref={articleRef} className={styles.article} aria-label={title}>
              {accepted && (
                <div className={styles.banner} role="status">
                  <span className={styles.bannerText}>{t("accepted", { id: accepted.id, title: accepted.title })}</span>
                  <Button onClick={() => go({ name: "feature", id: accepted.id })}>{t("open", { id: accepted.id })}</Button>
                  <button className={styles.clear} aria-label={t("clear")} onClick={() => setAccepted(null)}>
                    <Icon name="x" size={12} />
                  </button>
                </div>
              )}
              {(dismiss.error || restore.error) && (
                <Notice
                  onDismiss={() => {
                    dismiss.reset();
                    restore.reset();
                  }}
                >
                  {(dismiss.error ?? restore.error)?.message ?? ""}
                </Notice>
              )}
              {path && (
                <code className={styles.docPath}>{path}</code>
              )}
              {changes.length > 1 && (
                <div className={styles.switcher} role="tablist" aria-label={t("otherChanges")}>
                  {changes.map((c) => (
                    <button key={changeKey(c)} role="tab" aria-selected={change ? changeKey(c) === changeKey(change) : false} className={styles.tab} title={c.change.reason} onClick={() => setPicked(changeKey(c))}>
                      {t("change", { id: c.feature })}
                    </button>
                  ))}
                </div>
              )}
              {!path && <p className={styles.muted}>{t("pick")}</p>}
              {path && exists && doc.isError && !change && <Notice>{doc.error.message}</Notice>}
              {path && !exists && !change && !docs.isLoading && <Notice tone="info">{t("missing", { path })}</Notice>}
              {change ? (
                <ChangeReview
                  key={changeKey(change)}
                  repo={repo.path}
                  change={change}
                  current={current}
                  ctx={ctx}
                  onAccepted={(f) => {
                    setAccepted(f);
                    setUndo(null);
                  }}
                  onDismissed={onDismissed}
                />
              ) : current !== undefined && current !== null ? (
                <DocMarkdown source={current} ctx={ctx} />
              ) : (
                exists &&
                doc.isLoading && (
                  <div aria-busy="true">
                    {[0, 1, 2, 3].map((i) => (
                      <span key={i} className={styles.skeletonLine} />
                    ))}
                  </div>
                )
              )}
            </article>
          </div>
        )}
      </div>
      {undo && (
        <div className={styles.undo} role="status">
          <span>{t("dismissed", { path: undo.change.path })}</span>
          <Button
            kind="ghost"
            disabled={restore.isPending}
            onClick={() => restore.mutate({ id: undo.feature, path: undo.change.path }, { onSuccess: () => setUndo(null) })}
          >
            {t("undo")}
          </Button>
        </div>
      )}
    </>
  );
}
