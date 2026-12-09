import type { DocDraft, DocHit, DocSource, FeatureId, PendingDocChange } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { changeKey, type TreeNode } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "manual" | "manualLabel" | "draft"
  | "review" | "from" | "drafting" | "failed" | "stopped" | "nothing" | "stop" | "again" | "docs" | "noResults" | "results" | "titleMatch" | "newDoc"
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
    stop: "Stop",
    again: "Draft again",
    docs: "Docs",
    noResults: "Nothing matches “{q}”.",
    results: "Results",
    titleMatch: "Title matches",
    newDoc: "new",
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
    nothing: "{id}는 바꿀 문서가 없어요",
    stop: "멈추기",
    again: "다시 만들기",
    docs: "문서",
    noResults: "“{q}”와 맞는 문서가 없어요.",
    results: "검색 결과",
    titleMatch: "제목 일치",
    newDoc: "새 문서",
  },
};

function Tree({ nodes, selected, onOpen, depth }: { nodes: TreeNode[]; selected: string | null; onOpen: (path: string) => void; depth: number }) {
  const [closed, setClosed] = useState<string[]>([]);
  return (
    <ul className={styles.tree} role={depth === 0 ? "tree" : "group"}>
      {nodes.map((n) =>
        n.kind === "folder" ? (
          <li key={n.path} role="treeitem" aria-expanded={!closed.includes(n.path)}>
            <button className={styles.folder} data-depth={Math.min(depth, 6)} onClick={() => setClosed((c) => (c.includes(n.path) ? c.filter((p) => p !== n.path) : [...c, n.path]))}>
              <span className={styles.chev} aria-hidden>
                <Icon name="chev" size={12} />
              </span>
              {n.name}
            </button>
            {!closed.includes(n.path) && <Tree nodes={n.children} selected={selected} onOpen={onOpen} depth={depth + 1} />}
          </li>
        ) : (
          <li key={n.doc.path} role="treeitem" aria-selected={selected === n.doc.path}>
            <button className={`${styles.docItem} ${selected === n.doc.path ? styles.docOn : ""}`} data-depth={Math.min(depth, 6)} title={n.doc.path} onClick={() => onOpen(n.doc.path)}>
              <Icon name="docs" size={14} />
              <span className={styles.ellipsis}>{n.doc.title}</span>
            </button>
          </li>
        ),
      )}
    </ul>
  );
}

type Props = {
  tree: TreeNode[];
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
};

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

export function DocsNav({ tree, selected, pending, drafts, sources, known, hits, query, busy, onOpen, onStop, onDraft }: Props) {
  const t = useT(text);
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
  return (
    <>
      {(pending.length > 0 || drafts.length > 0) && (
        <section className={styles.navSection} aria-label={t("review")}>
          <h2 className={styles.navTitle}>{t("review")}</h2>
          <ul className={styles.hits}>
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
              <span className={`${styles.draftText} ${d.state === "failed" ? styles.bad : d.state === "drafting" ? styles.working : ""}`}>
                {d.state === "drafting" ? t("drafting", { id: d.feature }) : d.state === "failed" ? t("failed", { id: d.feature }) : d.state === "stopped" ? t("stopped", { id: d.feature }) : t("nothing", { id: d.feature })}
              </span>
              {d.note && d.state === "failed" && <span className={styles.note}>{d.note}</span>}
              {d.state === "drafting" ? (
                <Button kind="ghost" disabled={busy === d.feature} onClick={() => onStop(d.feature)}>
                  {t("stop")}
                </Button>
              ) : (
                d.state !== "nothing_to_change" && (
                  <Button kind="ghost" disabled={busy === d.feature} onClick={() => onDraft(d.feature)}>
                    {t("again")}
                  </Button>
                )
              )}
            </div>
          ))}
        </section>
      )}
      <ManualDraft sources={sources} drafts={drafts} busy={busy} onDraft={onDraft} />
      {tree.length > 0 && (
        <section className={styles.navSection} aria-label={t("docs")}>
          <h2 className={styles.navTitle}>{t("docs")}</h2>
          <Tree nodes={tree} selected={selected} onOpen={(p) => onOpen(p)} depth={0} />
        </section>
      )}
    </>
  );
}
