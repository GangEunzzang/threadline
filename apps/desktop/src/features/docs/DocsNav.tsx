import type { DocDraft, DocEntry, DocHit, DocSource, DocsReady, FeatureId, NavItem, PendingDocChange, SiteNav, WikiPageView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { areaLabel, sortAreas } from "../../shared/areaLabel";
import { CappedList } from "../../shared/ui";
import { AreaName } from "../../shared/ui/AreaName";
import { buildTree, changeKey, draftArea, isWikiPath, navPaths, wikiGroups, wikiName, type KindGroup, type PurposeGroup, type TreeNode } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "fromNotion" | "manual" | "manualLabel" | "draft" | "review" | "from" | "drafting" | "failed" | "stopped" | "nothing" | "stop" | "again" | "noResults" | "results" | "titleMatch" | "newDoc"
  | "areaDrafting" | "areaFailed" | "updating" | "updateFailed" | "readyDocs" | "readyDocsOne" | "starting" | "startFailed" | "noArea" | "notInSite" | "stale" | "collapse" | "expand" | "nothingFiltered" | "rulesLink" | "wikiStart" | "wikiAreas" | "wikiDrafting" | "wikiFailed" | "wikiNoText" | "wikiEmpty" | "partsCount"
> = {
  en: {
    manual: "Draft from a shipped feature",
    manualLabel: "Shipped feature",
    draft: "Draft doc changes",
    review: "To review",
    from: "from {id}",
    drafting: "Drafting doc changes for {id}…",
    failed: "Couldn’t draft doc changes for {id}",
    stopped: "Drafting for {id} stopped",
    nothing: "{id} needed no doc changes",
    updating: "Drafting an update of {path}…",
    areaDrafting: "Drafting docs for {area}…",
    areaFailed: "Couldn’t draft docs for {area}",
    readyDocs: "{n} docs · ready to ship",
    readyDocsOne: "1 doc · ready to ship",
    updateFailed: "Couldn’t draft an update of {path}",
    starting: "Drafting starter docs…",
    startFailed: "Couldn’t draft starter docs",
    stop: "Stop",
    again: "Draft again",
    noResults: "Nothing matches “{q}”.",
    results: "Results",
    titleMatch: "Title matches",
    newDoc: "new",
    noArea: "Other",
    notInSite: "Not in the site’s sidebar",
    stale: "May be out of date",
    partsCount: "{n} pages inside",
    fromNotion: "From Notion",
    rulesLink: "Layers, links and where they apply",
    collapse: "Collapse {name}",
    expand: "Expand {name}",
    nothingFiltered: "No docs here.",
    wikiStart: "Start here",
    wikiAreas: "Areas",
    wikiDrafting: "Drafting the text of {path}…",
    wikiFailed: "Couldn’t draft the text of {path}",
    wikiNoText: "Tables and diagrams only; no text yet",
    wikiEmpty: "The wiki is written after the code is read. It appears here in a moment.",
  },
  ko: {
    manual: "출시한 기능에서 만들기",
    manualLabel: "출시한 기능",
    draft: "문서 변경 만들기",
    review: "검토할 변경",
    from: "{id}에서",
    drafting: "{id}의 문서 변경을 만드는 중…",
    failed: "{id}의 문서 변경을 만들지 못했어요",
    stopped: "{id}의 문서 변경 만들기를 멈췄어요",
    nothing: "{id}은(는) 바꿀 문서가 없어요",
    updating: "{path} 수정안을 만드는 중…",
    areaDrafting: "{area} 문서를 만드는 중…",
    areaFailed: "{area} 문서를 만들지 못했어요",
    readyDocs: "문서 {n}개 · 출시 대기",
    readyDocsOne: "문서 1개 · 출시 대기",
    updateFailed: "{path} 수정안을 만들지 못했어요",
    starting: "시작 문서를 만드는 중…",
    startFailed: "시작 문서를 만들지 못했어요",
    stop: "멈추기",
    again: "다시 만들기",
    noResults: "“{q}”와(과) 맞는 문서가 없어요.",
    results: "검색 결과",
    titleMatch: "제목 일치",
    newDoc: "새 문서",
    noArea: "기타",
    notInSite: "사이트 사이드바에 없는 문서",
    stale: "오래됐을 수 있음",
    partsCount: "안에 문서 {n}개",
    fromNotion: "Notion에서 가져옴",
    rulesLink: "층, 연결, 적용 범위 보기",
    collapse: "{name} 접기",
    expand: "{name} 펼치기",
    nothingFiltered: "해당 문서 없음",
    wikiStart: "여기서 시작",
    wikiAreas: "영역",
    wikiDrafting: "{path} 글을 만드는 중…",
    wikiFailed: "{path} 글을 만들지 못했어요",
    wikiNoText: "표와 그림만 있고 글은 아직 없어요",
    wikiEmpty: "코드를 읽은 뒤 위키를 써요. 곧 여기에 나와요.",
  },
};

/** A group, a folder or a split page shows this many rows before "Show n more". */
const ROWS = 30;
const ROWS_MORE = 60;

export type NavMode = "type" | "purpose" | "site" | "folders" | "wiki";

const COLLAPSED = "threadline.docs.collapsed";

function useCollapsed() {
  const [closed, setClosed] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(COLLAPSED) ?? "[]") as string[]);
    } catch {
      return new Set();
    }
  });
  const toggle = (key: string) => {
    const next = new Set(closed);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    localStorage.setItem(COLLAPSED, JSON.stringify([...next]));
    setClosed(next);
  };
  return { isOpen: (key: string) => !closed.has(key), toggle };
}

type Parts = { of: Map<string, DocEntry[]>; open: ReturnType<typeof useCollapsed> };

function DocRow({ doc, depth, selected, onOpen, parts }: { doc: { path: string; title: string; stale?: unknown }; depth: number; selected: string | null; onOpen: (path: string) => void; parts?: Parts }) {
  const t = useT(text);
  const mine = parts?.of.get(doc.path) ?? [];
  // Parts start folded: the key is in the remembered set once the reader unfolds them.
  const key = `parts:${doc.path}`;
  const unfolded = mine.length > 0 && (!parts?.open.isOpen(key) || mine.some((p) => p.path === selected));
  return (
    <li aria-expanded={mine.length > 0 ? unfolded : undefined}>
      <button className={`${styles.docItem} ${selected === doc.path ? styles.docOn : ""}`} data-depth={depth} title={doc.title ? `${doc.title}\n${doc.path}` : doc.path} aria-current={selected === doc.path} onClick={() => onOpen(doc.path)}>
        <Icon name="docs" size={14} />
        <span className={styles.ellipsis}>{doc.title || doc.path}</span>
        {doc.path.startsWith("threadline/notion/") && (
          <span className={styles.fromTag} title={t("fromNotion")}>
            N<span className={styles.srOnly}>{t("fromNotion")}</span>
          </span>
        )}
        {!!doc.stale && (
          <span className={styles.staleDot} title={t("stale")}>
            <span className={styles.srOnly}>{t("stale")}</span>
          </span>
        )}
      </button>
      {mine.length > 0 && (
        <button className={styles.partsToggle} aria-expanded={unfolded} aria-label={t(unfolded ? "collapse" : "expand", { name: doc.title || doc.path })} title={t("partsCount", { n: mine.length })} onClick={() => parts?.open.toggle(key)}>
          <span className={styles.navCount} data-count-of={key}>
            {mine.length}
          </span>
          <span className={styles.chev} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
        </button>
      )}
      {unfolded && (
        <CappedList
          className={styles.partsList}
          items={mine}
          limit={ROWS}
          step={ROWS_MORE}
          reveal={mine.findIndex((p) => p.path === selected)}
          countOf={key}
          render={(p) => <DocRow key={p.path} doc={{ path: p.path, title: p.title.replace(/^[^·]{1,40} · /, ""), stale: p.stale }} depth={1} selected={selected} onOpen={onOpen} />}
        />
      )}
    </li>
  );
}

function GroupHead({ id, label, area, count, open, onToggle, hint }: { id: string; label: string; area?: string; count: number; open: boolean; onToggle: () => void; hint?: string }) {
  const t = useT(text);
  return (
    <button className={styles.groupHead} title={hint} aria-expanded={open} aria-controls={id} aria-label={t(open ? "collapse" : "expand", { name: label })} onClick={onToggle}>
      <span className={styles.chev} aria-hidden>
        <Icon name="chev" size={12} />
      </span>
      <span className={styles.groupLabel}>{area ? <AreaName name={area} /> : label}</span>
      <span className={styles.navCount}>{count}</span>
    </button>
  );
}

function SiteItems({ items, depth, byPath, selected, onOpen, open }: { items: NavItem[]; depth: number; byPath: Map<string, DocEntry>; selected: string | null; onOpen: (path: string) => void; open: ReturnType<typeof useCollapsed> }) {
  return (
    <>
      {items.map((i, n) => {
        if (i.items.length === 0 && i.path) {
          const d = byPath.get(i.path);
          return <DocRow key={`${i.path}-${n}`} doc={{ path: i.path, title: i.label || d?.title || i.path, stale: d?.stale }} depth={depth} selected={selected} onOpen={onOpen} />;
        }
        const key = `site:${depth}:${i.label}:${i.path ?? ""}`;
        const isOpen = open.isOpen(key);
        return (
          <li key={key} aria-expanded={isOpen}>
            <button
              className={`${styles.folder} ${i.path && selected === i.path ? styles.docOn : ""}`}
              data-depth={depth}
              title={i.label}
              onClick={() => {
                if (i.path && selected !== i.path) {
                  onOpen(i.path);
                  if (!isOpen) open.toggle(key);
                } else open.toggle(key);
              }}
            >
              <span className={styles.chev} aria-hidden>
                <Icon name="chev" size={12} />
              </span>
              <span className={styles.ellipsis}>{i.label}</span>
            </button>
            {isOpen && (
              <ul>
                <SiteItems items={i.items} depth={depth + 1} byPath={byPath} selected={selected} onOpen={onOpen} open={open} />
              </ul>
            )}
          </li>
        );
      })}
    </>
  );
}

const holds = (n: TreeNode, path: string | null): boolean => (n.kind === "doc" ? n.doc.path === path : n.children.some((c) => holds(c, path)));

function FolderItems({ nodes, depth, selected, onOpen, open, className }: { nodes: TreeNode[]; depth: number; selected: string | null; onOpen: (path: string) => void; open: ReturnType<typeof useCollapsed>; className?: string }) {
  return (
    <CappedList
      className={className}
      items={nodes}
      limit={ROWS}
      step={ROWS_MORE}
      reveal={nodes.findIndex((n) => holds(n, selected))}
      render={(n) => {
        if (n.kind === "doc") return <DocRow key={n.doc.path} doc={n.doc} depth={depth} selected={selected} onOpen={onOpen} />;
        const key = `folder:${n.path}`;
        const isOpen = open.isOpen(key);
        return (
          <li key={key} aria-expanded={isOpen}>
            <button className={styles.folder} data-depth={depth} title={n.path} onClick={() => open.toggle(key)}>
              <span className={styles.chev} aria-hidden>
                <Icon name="chev" size={12} />
              </span>
              <Icon name="folder" size={14} />
              <span className={styles.ellipsis}>{n.name}</span>
            </button>
            {isOpen && <FolderItems nodes={n.children} depth={depth + 1} selected={selected} onOpen={onOpen} open={open} />}
          </li>
        );
      }}
    />
  );
}

function WikiNav({ wiki, byPath, selected, onOpen, open }: { wiki: WikiPageView[]; byPath: Map<string, DocEntry>; selected: string | null; onOpen: (path: string) => void; open: ReturnType<typeof useCollapsed> }) {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  if (wiki.length === 0) return <p className={styles.muted}>{t("wikiEmpty")}</p>;
  const row = (p: WikiPageView) => (
    <li key={p.path}>
      <button className={`${styles.docItem} ${selected === p.path ? styles.docOn : ""}`} data-depth={0} title={p.has_prose ? p.path : t("wikiNoText")} aria-current={selected === p.path} onClick={() => onOpen(p.path)}>
        <Icon name={p.kind === "tour" ? "play" : p.kind === "overview" ? "stack" : "docs"} size={14} />
        <span className={styles.ellipsis}>{p.title}</span>
        {(byPath.get(p.path)?.stale_pins ?? 0) > 0 && (
          <span className={styles.staleDot} title={t("stale")}>
            <span className={styles.srOnly}>{t("stale")}</span>
          </span>
        )}
      </button>
    </li>
  );
  const { start, groups } = wikiGroups(wiki);
  return (
    <>
      <section className={styles.navSection} aria-label={t("wikiStart")}>
        <h2 className={styles.navTitle}>{t("wikiStart")}</h2>
        <ul className={styles.tree}>{start.map(row)}</ul>
      </section>
      {sortAreas(groups, (g) => g.name, lang).map((g) => {
        const label = g.name ? areaLabel(g.name, lang) : t("wikiAreas");
        const key = `wiki:${g.name}`;
        const id = `docs-wiki-${g.name || "areas"}`;
        return (
          <section key={g.name} className={styles.navSection} aria-label={label}>
            <GroupHead id={id} label={label} area={g.name || undefined} count={g.pages.length} open={open.isOpen(key)} onToggle={() => open.toggle(key)} />
            {open.isOpen(key) && (
              <ul className={styles.tree} id={id}>
                {g.pages.map(row)}
              </ul>
            )}
          </section>
        );
      })}
    </>
  );
}

function ManualDraft({ sources, drafts, busy, onDraft }: { sources: DocSource[]; drafts: DocDraft[]; busy: FeatureId | null; onDraft: (id: FeatureId) => void }) {
  const t = useT(text);
  const [picked, setPicked] = useState<FeatureId | null>(null);
  const id = picked && sources.some((s) => s.feature === picked) ? picked : (sources[0]?.feature ?? null);
  const drafting = drafts.some((d) => d.feature === id && d.state === "drafting");
  if (!id) return null;
  return (
    <section className={styles.navSection} aria-label={t("manual")}>
      <h2 className={styles.navTitle}>{t("manual")}</h2>
      <div className={styles.manual}>
        <select className={styles.select} value={id} aria-label={t("manualLabel")} onChange={(e) => setPicked(e.target.value)}>
          {sources.map((s) => (
            <option key={s.feature} value={s.feature}>
              {s.feature} · {s.title}
            </option>
          ))}
        </select>
        <Button disabled={drafting || busy === id} onClick={() => onDraft(id)}>
          {t("draft")}
        </Button>
      </div>
    </section>
  );
}

type Props = {
  mode: NavMode;
  groups: KindGroup[];
  purposes: PurposeGroup[];
  purposeLabel: (k: PurposeGroup["key"]) => string;
  purposeHelp: (k: PurposeGroup["key"]) => string;
  site: SiteNav | null;
  wiki: WikiPageView[];
  docs: DocEntry[];
  /** Parts of split reference pages, by the page they belong to. */
  parts?: Map<string, DocEntry[]>;
  kindLabel: (k: KindGroup["key"]) => string;
  selected: string | null;
  pending: PendingDocChange[];
  drafts: DocDraft[];
  sources: DocSource[];
  known: Set<string>;
  hits: DocHit[] | null;
  query: string;
  busy: FeatureId | null;
  onOpen: (path: string, highlight?: string) => void;
  onStop: (id: FeatureId) => void;
  onDraft: (id: FeatureId) => void;
  onRetry: (d: DocDraft) => void;
  ready: DocsReady[];
  onReady: (id: FeatureId) => void;
  onRules: () => void;
};

export function DocsNav({ mode, groups, purposes, purposeLabel, purposeHelp, site, wiki, docs, parts: partsOf, kindLabel, selected, pending, drafts, sources, known, hits, query, busy, onOpen, onStop, onDraft, onRetry, ready, onReady, onRules }: Props) {
  const t = useT(text);
  const open = useCollapsed();
  const lang = useLang((s) => s.lang);
  const parts: Parts | undefined = partsOf && partsOf.size > 0 ? { of: partsOf, open } : undefined;
  const draftLine = (d: DocDraft) => {
    const other = d.state === "stopped" ? t("stopped", { id: d.feature }) : t("nothing", { id: d.feature });
    if (d.doc === "") return d.state === "drafting" ? t("starting") : d.state === "failed" ? t("startFailed") : other;
    const area = draftArea(d.doc);
    if (area) return d.state === "drafting" ? t("areaDrafting", { area }) : d.state === "failed" ? t("areaFailed", { area }) : other;
    if (d.doc && isWikiPath(d.doc)) return d.state === "drafting" ? t("wikiDrafting", { path: wikiName(d.doc) }) : d.state === "failed" ? t("wikiFailed", { path: wikiName(d.doc) }) : other;
    if (d.doc) return d.state === "drafting" ? t("updating", { path: d.doc }) : d.state === "failed" ? t("updateFailed", { path: d.doc }) : other;
    return d.state === "drafting" ? t("drafting", { id: d.feature }) : d.state === "failed" ? t("failed", { id: d.feature }) : other;
  };
  if (hits) {
    return (
      <section className={styles.navSection} aria-label={t("results")}>
        {hits.length === 0 && <p className={styles.muted}>{t("noResults", { q: query.trim() })}</p>}
        <ul className={styles.hits}>
          {hits.map((h, i) => (
            <li key={`${h.path}:${h.line}:${i}`}>
              <button className={styles.hit} onClick={() => onOpen(h.path, query.trim())}>
                <span className={styles.hitTitle}>{h.title}</span>
                <span className={styles.hitPath}>
                  {h.path}
                  {h.line > 0 ? `:${h.line}` : ""}
                </span>
                <span className={styles.hitText}>{h.line > 0 ? h.snippet : t("titleMatch")}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>
    );
  }
  const byPath = new Map(docs.map((d) => [d.path, d]));
  const listed = site ? navPaths(site.items) : new Set<string>();
  const outside = site ? docs.filter((d) => !listed.has(d.path)).sort((a, b) => a.title.localeCompare(b.title)) : [];
  return (
    <>
      {(pending.length > 0 || drafts.length > 0 || ready.length > 0) && (
        <section className={styles.navSection} aria-label={t("review")}>
          <h2 className={styles.navTitle}>{t("review")}</h2>
          <ul className={styles.hits}>
            {ready.map((r) => (
              <li key={r.feature}>
                <button className={styles.readyItem} title={r.paths.join("\n")} onClick={() => onReady(r.feature)}>
                  <span className={styles.youDot} aria-hidden />
                  <span className={styles.readyText}>
                    <span className={styles.ellipsis}>{r.title}</span>
                    <span className={styles.readyMeta}>
                      {r.feature} · {t.plural(r.paths.length, "readyDocsOne", "readyDocs")}
                    </span>
                  </span>
                </button>
              </li>
            ))}
            {pending.map((p) => (
              <li key={changeKey(p)}>
                <button className={`${styles.pendingItem} ${selected === p.change.path ? styles.docOn : ""}`} title={p.change.reason} onClick={() => onOpen(p.change.path)}>
                  <span className={styles.dot} aria-hidden />
                  <span className={styles.ellipsis}>{p.change.path}</span>
                  {!known.has(p.change.path) && <span className={styles.tag}>{t("newDoc")}</span>}
                  <span className={styles.from}>{t("from", { id: p.feature })}</span>
                </button>
              </li>
            ))}
          </ul>
          {drafts.slice(0, 4).map((d) => (
            <div key={`${d.feature}:${d.at_ms}`} className={styles.draft} role={d.state === "failed" ? "alert" : "status"}>
              <span className={`${styles.draftText} ${d.state === "drafting" ? styles.working : ""}`}>
                {d.state === "failed" && <Icon name="alert" size={12} />}
                {draftLine(d)}
              </span>
              {d.note && d.state === "failed" && <span className={styles.note}>{d.note}</span>}
              {d.state === "drafting" ? (
                <Button kind="ghost" disabled={busy === d.feature} onClick={() => onStop(d.feature)}>
                  {t("stop")}
                </Button>
              ) : (
                d.state !== "nothing_to_change" && (
                  <Button kind="ghost" disabled={busy === d.feature} onClick={() => (d.doc != null ? onRetry(d) : onDraft(d.feature))}>
                    {t("again")}
                  </Button>
                )
              )}
            </div>
          ))}
        </section>
      )}
      <ManualDraft sources={sources} drafts={drafts} busy={busy} onDraft={onDraft} />
      {docs.length === 0 && mode !== "wiki" && <p className={styles.muted}>{t("nothingFiltered")}</p>}
      {mode === "wiki" && <WikiNav wiki={wiki} byPath={byPath} selected={selected} onOpen={(p) => onOpen(p)} open={open} />}
      {mode === "type" &&
        groups.map((g) => {
          const key = `kind:${g.key}`;
          const isOpen = open.isOpen(key);
          const id = `docs-group-${g.key}`;
          return (
            <section key={g.key} className={styles.navSection} aria-label={kindLabel(g.key)}>
              <GroupHead id={id} label={kindLabel(g.key)} count={g.docs.length} open={isOpen} onToggle={() => open.toggle(key)} />
              {isOpen && (
                <div id={id}>
                  {g.key === "agent" && (
                    <button className={styles.rulesLink} onClick={onRules}>
                      <Icon name="rules" size={12} />
                      {t("rulesLink")}
                    </button>
                  )}
                  {g.blocks.map((b) => (
                    <div key={b.area ?? ""} role="group" aria-label={b.area ? areaLabel(b.area, lang) : t("noArea")}>
                      {(g.blocks.length > 1 || b.area) && <div className={styles.areaHead}>{b.area ? areaLabel(b.area, lang) : t("noArea")}</div>}
                      <CappedList className={styles.tree} items={b.docs} limit={ROWS} step={ROWS_MORE} reveal={b.docs.findIndex((d) => d.path === selected || partsOf?.get(d.path)?.some((p) => p.path === selected))} render={(d) => <DocRow key={d.path} doc={d} depth={0} selected={selected} onOpen={(p) => onOpen(p)} parts={parts} />} />
                    </div>
                  ))}
                </div>
              )}
            </section>
          );
        })}
      {mode === "purpose" &&
        purposes.map((g) => {
          const key = `purpose:${g.key}`;
          const isOpen = open.isOpen(key);
          const id = `docs-purpose-${g.key}`;
          return (
            <section key={g.key} className={styles.navSection} aria-label={purposeLabel(g.key)}>
              <GroupHead id={id} label={purposeLabel(g.key)} count={g.docs.length} open={isOpen} onToggle={() => open.toggle(key)} hint={purposeHelp(g.key)} />
              {isOpen && (
                <div id={id}>
                  {g.blocks.map((b) => (
                    <div key={b.area ?? ""} role="group" aria-label={b.area ? areaLabel(b.area, lang) : t("noArea")}>
                      {(g.blocks.length > 1 || b.area) && <div className={styles.areaHead}>{b.area ? areaLabel(b.area, lang) : t("noArea")}</div>}
                      <CappedList className={styles.tree} items={b.docs} limit={ROWS} step={ROWS_MORE} reveal={b.docs.findIndex((d) => d.path === selected || partsOf?.get(d.path)?.some((p) => p.path === selected))} render={(d) => <DocRow key={d.path} doc={d} depth={0} selected={selected} onOpen={(p) => onOpen(p)} parts={parts} />} />
                    </div>
                  ))}
                </div>
              )}
            </section>
          );
        })}
      {mode === "site" && site && (
        <>
          <section className={styles.navSection} aria-label={site.tool}>
            <ul className={styles.tree}>
              <SiteItems items={site.items} depth={0} byPath={byPath} selected={selected} onOpen={(p) => onOpen(p)} open={open} />
            </ul>
          </section>
          {outside.length > 0 && (
            <section className={styles.navSection} aria-label={t("notInSite")}>
              <GroupHead id="docs-outside" label={t("notInSite")} count={outside.length} open={open.isOpen("site:outside")} onToggle={() => open.toggle("site:outside")} />
              {open.isOpen("site:outside") && (
                <ul className={styles.tree} id="docs-outside">
                  {outside.map((d) => (
                    <DocRow key={d.path} doc={d} depth={0} selected={selected} onOpen={(p) => onOpen(p)} parts={parts} />
                  ))}
                </ul>
              )}
            </section>
          )}
        </>
      )}
      {mode === "folders" && (
        <section className={styles.navSection}>
          <FolderItems className={styles.tree} nodes={buildTree(partsOf ? [...docs, ...[...partsOf.values()].flat()] : docs)} depth={0} selected={selected} onOpen={(p) => onOpen(p)} open={open} />
        </section>
      )}
    </>
  );
}
