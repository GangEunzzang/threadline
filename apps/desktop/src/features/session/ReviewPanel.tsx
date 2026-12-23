import { useQueries } from "@tanstack/react-query";
import { call, type ChangeKind, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { LinePart } from "../../shared/highlight";
import { useT, type Dict } from "../../shared/i18n";
import { useCommandHandlers } from "../../shared/keymap";
import { ago } from "../../shared/time";
import { agentLabel } from "./timeline";
import { useAgentNotes, useFileKinds, useFilesSince, useMarkReviewed, useReviewPoint } from "./api";
import { ImageDiff } from "./ImageDiff";
import { useComments } from "./comments";
import { buildRows, fileModel, fileTree, nextStart, type Cell, type EditTarget, type FileState, type Row, type Side } from "./reviewModel";
import { useVirtual } from "./useVirtual";
import { useDiffPrefs, useViewed } from "./viewed";
import { Truncate } from "../../shared/ui";
import styles from "./Review.module.css";

const text: Dict<
  | "split" | "unified" | "wrap" | "hideUnchanged" | "whitespace" | "wrapLabel" | "foldLabel" | "whitespaceLabel" | "layout"
  | "filesOne" | "files" | "viewedOf" | "viewed" | "viewedLabel" | "changedFiles" | "loading" | "binary" | "noLines" | "unchanged" | "unchangedOne"
  | "showLines" | "commentLabel" | "commentPh" | "delete" | "cancel" | "addComment" | "commentOn" | "added" | "removed" | "yourComment"
  | "hideChat" | "showChat" | "collapse" | "expand" | "changesIn" | "added_kind" | "modified_kind" | "deleted_kind"
  | "which" | "allChanges" | "sinceReview" | "sinceTitle" | "sinceNone" | "sinceEmpty" | "reply" | "image"
> = {
  en: {
    split: "Split",
    unified: "Unified",
    wrap: "Wrap",
    hideUnchanged: "Hide unchanged",
    whitespace: "Hide whitespace",
    wrapLabel: "Wrap long lines",
    foldLabel: "Hide unchanged lines",
    whitespaceLabel: "Hide whitespace-only changes",
    layout: "Diff layout",
    filesOne: "{n} file",
    files: "{n} files",
    viewedOf: "{n} of {total} viewed",
    viewed: "Viewed",
    viewedLabel: "Viewed {name}",
    changedFiles: "Changed files",
    loading: "Loading the diff…",
    binary: "Binary file. There is no text diff to show.",
    noLines: "No line changes. The file may have only been renamed or had its mode changed.",
    unchanged: "{n} unchanged lines",
    unchangedOne: "{n} unchanged line",
    showLines: "Show {n} unchanged lines",
    commentLabel: "Comment for the agent",
    commentPh: "What should the agent change here?",
    delete: "Delete",
    cancel: "Cancel",
    addComment: "Add comment",
    commentOn: "Comment on line {line}",
    added: "added",
    removed: "removed",
    yourComment: "Your comment on line {line}: {text}",
    hideChat: "Wider",
    showChat: "Show chat",
    collapse: "Collapse {path}",
    expand: "Expand {path}",
    changesIn: "Changes in {count}",
    added_kind: "Added",
    modified_kind: "Changed",
    deleted_kind: "Deleted",
    which: "Which changes",
    allChanges: "All changes",
    sinceReview: "Since last review",
    sinceTitle: "Changes since you last viewed every file ({time})",
    sinceNone: "Mark every file viewed to set a review point",
    sinceEmpty: "Nothing changed since your last review.",
    reply: "Reply",
    image: "Image",
  },
  ko: {
    split: "나란히",
    unified: "한 줄로",
    wrap: "줄 바꿈",
    hideUnchanged: "안 바뀐 줄 접기",
    whitespace: "공백 무시",
    wrapLabel: "긴 줄 바꾸기",
    foldLabel: "안 바뀐 줄 접기",
    whitespaceLabel: "공백만 바뀐 줄 숨기기",
    layout: "변경 보기 방식",
    filesOne: "파일 {n}개",
    files: "파일 {n}개",
    viewedOf: "{total}개 중 {n}개 확인",
    viewed: "확인",
    viewedLabel: "{name} 확인",
    changedFiles: "바뀐 파일",
    loading: "변경 내용 불러오는 중…",
    binary: "바이너리 파일이라 텍스트 변경 없음",
    noLines: "바뀐 줄 없음. 이름이나 권한만 바뀐 파일",
    unchanged: "안 바뀐 줄 {n}개",
    unchangedOne: "안 바뀐 줄 {n}개",
    showLines: "안 바뀐 줄 {n}개 펼치기",
    commentLabel: "에이전트에게 남길 의견",
    commentPh: "여기서 에이전트가 무엇을 바꾸면 될까요?",
    delete: "삭제",
    cancel: "취소",
    addComment: "의견 추가",
    commentOn: "{line}번 줄에 의견 남기기",
    added: "추가됨",
    removed: "삭제됨",
    yourComment: "{line}번 줄에 남긴 의견: {text}",
    hideChat: "넓게 보기",
    showChat: "채팅 보기",
    collapse: "{path} 접기",
    expand: "{path} 펼치기",
    changesIn: "{count}의 변경",
    added_kind: "추가",
    modified_kind: "수정",
    deleted_kind: "삭제",
    which: "볼 변경",
    allChanges: "전체 변경",
    sinceReview: "마지막 검토 이후",
    sinceTitle: "모든 파일을 확인한 뒤 바뀐 것 ({time})",
    sinceNone: "모든 파일을 확인하면 검토 지점이 생김",
    sinceEmpty: "마지막 검토 이후 바뀐 것 없음",
    reply: "답하기",
    image: "이미지",
  },
};

const LETTER: Record<ChangeKind, string> = { added: "A", modified: "M", deleted: "D" };

const scopeClass = (scopes: string[]) =>
  scopes
    .flatMap((s) => s.split(" "))
    .map((s) => styles[`hl_${s.replace(/[^a-z_]/gi, "_")}`])
    .filter(Boolean)
    .join(" ") || undefined;

function Code({ cell }: { cell: Cell }) {
  return <code className={styles.code}>{cell.parts ? cell.parts.map((p: LinePart, i) => (p.scopes.length ? <span key={i} className={scopeClass(p.scopes)}>{p.text}</span> : p.text)) : cell.text || " "}</code>;
}

function CommentBox({ initial, onSave, onCancel, onDelete }: { initial: string; onSave: (t: string) => void; onCancel: () => void; onDelete?: () => void }) {
  const t = useT(text);
  const [value, setValue] = useState(initial);
  return (
    <div className={styles.comment}>
      <textarea
        aria-label={t("commentLabel")}
        className={styles.commentInput}
        autoFocus
        rows={2}
        value={value}
        placeholder={t("commentPh")}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && value.trim()) onSave(value);
          if (e.key === "Escape") onCancel();
        }}
      />
      <span className={styles.commentActions}>
        {onDelete && (
          <Button kind="ghost" onClick={onDelete}>
            {t("delete")}
          </Button>
        )}
        <Button kind="ghost" onClick={onCancel}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={!value.trim()} onClick={() => onSave(value)}>
          {t("addComment")}
        </Button>
      </span>
    </div>
  );
}

function Switch({ on, label, onChange, children }: { on: boolean; label: string; onChange: (v: boolean) => void; children: ReactNode }) {
  return (
    <label className={styles.switchLabel}>
      <button role="switch" aria-checked={on} aria-label={label} className={on ? styles.switchOn : styles.switch} onClick={() => onChange(!on)} />
      {children}
    </label>
  );
}

/** `focus`: the file to open on, when the person came here from a file's row. */
type Props = { repo: string; feature: FeatureView; wide: boolean; onWide: (wide: boolean) => void; focus?: string };

export function ReviewPanel({ repo, feature, wide, onWide, focus }: Props) {
  const t = useT(text);
  const [prefs, setPrefs] = useDiffPrefs();
  const kinds = useFileKinds(repo, feature);
  const point = useReviewPoint(repo, feature);
  const markReviewed = useMarkReviewed(repo, feature);
  const [sinceMode, setSinceMode] = useState(false);
  const since = sinceMode ? (point.data?.commit ?? null) : null;
  const sinceFiles = useFilesSince(repo, feature, since);
  const files = useMemo(() => (since ? (sinceFiles.data ?? []) : feature.files), [since, sinceFiles.data, feature.files]);
  const notes = useAgentNotes(repo, feature.id);
  const tree = useMemo(() => fileTree(files.map((f) => f.path)), [files]);
  const order = useMemo(() => tree.flatMap((g) => g.files.map((f) => f.path)), [tree]);
  const stats = useMemo(() => new Map(files.map((f) => [f.path, f])), [files]);
  const { viewed, set: setViewed } = useViewed(repo, since ? `${feature.id}:since:${since}` : feature.id, files);
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const collapsed = useMemo(() => new Set(order.filter((p) => closed.has(p) || (viewed.has(p) && !opened.has(p)))), [order, closed, viewed, opened]);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [editing, setEditing] = useState<EditTarget | null>(null);
  const [cursor, setCursor] = useState<number | null>(null);
  const [wanted, setWanted] = useState<Set<string>>(() => new Set(focus ? [focus, ...order.slice(0, 4)] : order.slice(0, 4)));
  const comments = useComments((s) => s.byFeature[feature.id]);
  const agentName = agentLabel(feature.last_run?.agent ?? "claude_code");
  const addComment = useComments((s) => s.add);
  const removeComment = useComments((s) => s.remove);

  const wantedList = useMemo(() => order.filter((p) => wanted.has(p) && !collapsed.has(p)), [order, wanted, collapsed]);
  const diffs = useQueries({
    queries: wantedList.map((path) => ({
      queryKey: ["diff-model", repo, feature.id, path, feature.updated_ms, prefs.whitespace, since],
      queryFn: async () => fileModel(await call("feature.diff", { repo, id: feature.id, path, ignore_whitespace: prefs.whitespace, full: true, since: since ?? undefined }), path),
      staleTime: Infinity,
      retry: false,
    })),
  });
  const states = new Map<string, FileState>();
  wantedList.forEach((path, i) => {
    const q = diffs[i];
    if (!q) return;
    states.set(path, q.error ? { error: q.error.message } : (q.data ?? { loading: true }));
  });
  const statesKey = wantedList.map((p, i) => `${p}:${diffs[i]?.dataUpdatedAt ?? 0}:${diffs[i]?.status}`).join("|");

  const { rows, fileStarts, changeStarts } = useMemo(
    () => buildRows({ files: order, states, split: prefs.split, fold: prefs.fold, expanded, collapsed, comments: comments ?? [], editing, notes }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `states` is rebuilt each render; statesKey says when it changed
    [order, statesKey, prefs.split, prefs.fold, expanded, collapsed, comments, editing, notes],
  );

  const keyOf = useCallback((i: number) => rows[i]?.key ?? String(i), [rows]);
  const estimate = useCallback((i: number) => {
    const r = rows[i];
    return r?.type === "file" ? 37 : r?.type === "comment" ? 96 : r?.type === "fold" || r?.type === "note" ? 28 : 20;
  }, [rows]);
  const { measure, scrollRef, ...v } = useVirtual({ count: rows.length, keyOf, estimate });
  const visible = rows.slice(v.start, v.end);

  const visiblePaths = [...new Set(visible.map((r) => r.path))].join("\n");
  useEffect(() => {
    const paths = visiblePaths ? visiblePaths.split("\n") : [];
    // eslint-disable-next-line react-hooks/set-state-in-effect -- which files are on screen is known only after the rows are laid out
    setWanted((prev) => (paths.every((p) => prev.has(p)) ? prev : new Set([...prev, ...paths])));
  }, [visiblePaths]);

  const lastStart = (from: number) => {
    let at = 0;
    for (const s of fileStarts) if (s <= from) at = s;
    return at;
  };
  const activePath = rows[cursor ?? v.topIndex]?.path ?? order[0];
  const focused = useRef<string | undefined>(undefined);
  const { scrollTo } = v;
  useEffect(() => {
    if (!focus || focused.current === focus) return;
    const at = rows.findIndex((r) => r.type === "file" && r.path === focus);
    if (at < 0) return;
    focused.current = focus;
    scrollTo(at);
  }, [focus, rows, scrollTo]);

  const goFile = (step: 1 | -1) => {
    const from = cursor !== null && cursor >= v.start && cursor < v.end ? cursor : v.topIndex;
    const here = lastStart(from);
    const target = step === 1 ? nextStart(fileStarts, from, 1) : here < from ? here : nextStart(fileStarts, here, -1);
    if (target === null) return;
    setCursor(target);
    v.scrollTo(target);
  };
  const goChange = (step: 1 | -1) => {
    const from = cursor !== null && cursor >= v.start && cursor < v.end ? cursor : step === 1 ? v.topIndex - 1 : v.topIndex + 1;
    const target = nextStart(changeStarts, from, step);
    if (target === null) return;
    setCursor(target);
    v.scrollTo(target, "third");
  };
  const toggleViewed = (path: string, on: boolean) => {
    setViewed(path, on);
    if (on && !since && order.every((p) => p === path || viewed.has(p))) markReviewed.mutate();
    setOpened((s) => {
      const n = new Set(s);
      n.delete(path);
      return n;
    });
  };
  useCommandHandlers({
    nextFile: () => goFile(1),
    prevFile: () => goFile(-1),
    nextChange: () => goChange(1),
    prevChange: () => goChange(-1),
    markViewed: () => {
      if (!activePath) return;
      const on = !viewed.has(activePath);
      toggleViewed(activePath, on);
      if (on) {
        const next = order.indexOf(activePath) + 1;
        const at = fileStarts[next];
        if (at === undefined) return;
        const target = collapsed.has(activePath) ? at : at - rows.filter((r) => r.path === activePath && r.type !== "file").length;
        setCursor(target);
        requestAnimationFrame(() => v.scrollTo(target));
      }
    },
  });

  const spacerBefore = useRef<HTMLDivElement>(null);
  const spacerAfter = useRef<HTMLDivElement>(null);
  useEffect(() => {
    spacerBefore.current?.style.setProperty("--h", `${v.before}px`);
    spacerAfter.current?.style.setProperty("--h", `${v.after}px`);
  });

  const toggleFile = (path: string) => {
    const isCollapsed = collapsed.has(path);
    if (isCollapsed) {
      setClosed((s) => new Set([...s].filter((p) => p !== path)));
      if (viewed.has(path)) setOpened((s) => new Set([...s, path]));
    } else {
      setClosed((s) => new Set([...s, path]));
    }
  };

  const added = files.reduce((n, f) => n + f.added, 0);
  const removed = files.reduce((n, f) => n + f.removed, 0);

  const startComment = (path: string, side: Side, line: number) => setEditing({ path, side, line });

  const lineButton = (path: string, side: Side, shown: number | null, line: number, cls: string) =>
    shown === null ? (
      <span className={cls} aria-hidden />
    ) : (
      <button className={cls} onClick={() => startComment(path, side, line)} title={t("commentOn", { line })} aria-label={t("commentOn", { line })} tabIndex={-1}>
        {shown}
      </button>
    );

  const mark = (kind: Cell["kind"]) => (
    <span className={styles.mark} aria-label={kind === "add" ? t("added") : kind === "del" ? t("removed") : undefined}>
      {kind === "add" ? "+" : kind === "del" ? "−" : ""}
    </span>
  );

  const renderRow = (r: Row, index: number) => {
    const current = index === cursor ? styles.current : "";
    switch (r.type) {
      case "file": {
        const s = stats.get(r.path);
        const kind = kinds.data?.[r.path];
        const open = !collapsed.has(r.path);
        const at = r.path.lastIndexOf("/");
        return (
          <div className={`${styles.fileRow} ${current}`}>
            <button className={styles.fileToggle} aria-expanded={open} aria-label={open ? t("collapse", { path: r.path }) : t("expand", { path: r.path })} onClick={() => toggleFile(r.path)}>
              <span className={styles.chev} aria-hidden>
                <Icon name="chev" size={12} />
              </span>
              {kind && <span className={`${styles.kind} ${styles[`kind_${kind}`]}`} title={t(`${kind}_kind`)}>{LETTER[kind]}</span>}
              <span className={styles.filePath} title={r.path}>
                {at >= 0 && <span className={styles.dir}>{r.path.slice(0, at + 1)}</span>}
                <span className={styles.fileName}>{r.path.slice(at + 1)}</span>
              </span>
              {s && (
                <span className={styles.stat}>
                  <span className={styles.plus}>+{s.added}</span> <span className={styles.minus}>−{s.removed}</span>
                </span>
              )}
            </button>
            <label className={styles.viewedBox}>
              <input type="checkbox" checked={viewed.has(r.path)} onChange={(e) => toggleViewed(r.path, e.target.checked)} />
              {t("viewed")}
            </label>
          </div>
        );
      }
      case "note":
        return <p className={styles.note}>{r.note === "error" ? r.message : t(r.note)}</p>;
      case "image":
        return <ImageDiff repo={repo} id={feature.id} path={r.path} since={since} version={feature.updated_ms} />;
      case "agentNote":
        return (
          <div className={styles.agentNote}>
            <span className={styles.agentWho}>{agentName}</span>
            <span className={styles.agentText}>{r.text}</span>
            <Button kind="ghost" onClick={() => setEditing({ path: r.path, side: "new", line: r.line })}>
              {t("reply")}
            </Button>
          </div>
        );
      case "fold":
        return r.count > 0 ? (
          <button className={styles.fold} onClick={() => setExpanded((s) => new Set([...s, r.id]))} aria-label={t("showLines", { n: r.count })}>
            <Icon name="down" size={12} />
            {t.plural(r.count, "unchangedOne", "unchanged")}
          </button>
        ) : (
          <div className={styles.hunk}>{r.text}</div>
        );
      case "line":
        return (
          <div className={`${styles.line} ${styles[r.cell.kind]} ${current}`}>
            {lineButton(r.path, r.side, r.oldNo, r.cell.no, styles.no!)}
            {lineButton(r.path, r.side, r.newNo, r.cell.no, styles.no!)}
            {mark(r.cell.kind)}
            <Code cell={r.cell} />
            <button className={styles.addComment} onClick={() => startComment(r.path, r.side, r.cell.no)} aria-label={t("commentOn", { line: r.cell.no })}>
              +
            </button>
          </div>
        );
      case "pair":
        return (
          <div className={`${styles.pair} ${current}`}>
            {(["left", "right"] as const).map((half) => {
              const cell = r[half];
              if (!cell) return <span key={half} className={`${styles.half} ${styles.empty}`} />;
              const side: Side = half === "left" && cell.kind !== "same" ? "old" : "new";
              const no = half === "right" || cell.kind === "del" ? cell.no : null;
              return (
                <span key={half} className={`${styles.half} ${styles[cell.kind]}`}>
                  {no === null ? <span className={styles.no}>{cell.no}</span> : lineButton(r.path, side, no, no, styles.no!)}
                  {mark(cell.kind)}
                  <Code cell={cell} />
                  {no !== null && (
                    <button className={styles.addComment} onClick={() => startComment(r.path, side, no)} aria-label={t("commentOn", { line: no })}>
                      +
                    </button>
                  )}
                </span>
              );
            })}
          </div>
        );
      case "comment": {
        const saved = (comments ?? []).find((c) => c.path === r.path && c.line === r.line && (c.side ?? "new") === r.side);
        const isEditing = editing?.path === r.path && editing.side === r.side && editing.line === r.line;
        return isEditing ? (
          <CommentBox
            initial={saved?.text ?? ""}
            onCancel={() => setEditing(null)}
            onDelete={saved ? () => (removeComment(feature.id, r.path, r.line, r.side), setEditing(null)) : undefined}
            onSave={(body) => {
              addComment(feature.id, { path: r.path, line: r.line, code: r.code, text: body, side: r.side });
              setEditing(null);
            }}
          />
        ) : saved ? (
          <button className={styles.savedComment} onClick={() => setEditing({ path: r.path, side: r.side, line: r.line })} aria-label={t("yourComment", { line: r.line, text: saved.text })}>
            {saved.text}
          </button>
        ) : null;
      }
    }
  };

  return (
    <div className={styles.review}>
      <div className={styles.toolbar}>
        <span className={styles.segment} role="radiogroup" aria-label={t("which")}>
          <button role="radio" aria-checked={!sinceMode} className={!sinceMode ? styles.segOn : styles.seg} onClick={() => setSinceMode(false)}>
            {t("allChanges")}
          </button>
          <button
            role="radio"
            aria-checked={sinceMode}
            disabled={!point.data}
            title={point.data ? t("sinceTitle", { time: ago(point.data.at_ms) }) : t("sinceNone")}
            className={sinceMode ? styles.segOn : styles.seg}
            onClick={() => setSinceMode(true)}
          >
            {t("sinceReview")}
          </button>
        </span>
        <span className={styles.segment} role="radiogroup" aria-label={t("layout")}>
          <button role="radio" aria-checked={prefs.split} className={prefs.split ? styles.segOn : styles.seg} onClick={() => setPrefs({ split: true })}>
            {t("split")}
          </button>
          <button role="radio" aria-checked={!prefs.split} className={!prefs.split ? styles.segOn : styles.seg} onClick={() => setPrefs({ split: false })}>
            {t("unified")}
          </button>
        </span>
        <Switch on={prefs.wrap} label={t("wrapLabel")} onChange={(wrap) => setPrefs({ wrap })}>
          {t("wrap")}
        </Switch>
        <Switch on={prefs.fold} label={t("foldLabel")} onChange={(fold) => setPrefs({ fold })}>
          {t("hideUnchanged")}
        </Switch>
        <Switch on={prefs.whitespace} label={t("whitespaceLabel")} onChange={(whitespace) => setPrefs({ whitespace })}>
          {t("whitespace")}
        </Switch>
        <span className={styles.end}>
          <span className={styles.totals}>
            {t.plural(files.length, "filesOne", "files")} · <span className={styles.plus}>+{added}</span> <span className={styles.minus}>−{removed}</span>
          </span>
          <Button kind="ghost" aria-pressed={wide} icon={<Icon name={wide ? "comment" : "splitRight"} size={14} />} onClick={() => onWide(!wide)}>
            {wide ? t("showChat") : t("hideChat")}
          </Button>
        </span>
      </div>
      {since && sinceFiles.data?.length === 0 && <p className={styles.sinceEmpty}>{t("sinceEmpty")}</p>}
      {sinceFiles.error && <p className={styles.sinceEmpty}>{sinceFiles.error.message}</p>}
      <div className={styles.body}>
        <nav className={styles.tree} aria-label={t("changedFiles")}>
          <div className={styles.progress}>
            <span>{t("viewedOf", { n: viewed.size, total: order.length })}</span>
            <progress className={styles.bar} max={Math.max(order.length, 1)} value={viewed.size} />
          </div>
          {tree.map((g) => (
            <div key={g.dir} className={styles.group}>
              {g.dir && (
                <div className={styles.dirRow} title={g.dir}>
                  <Icon name="folder" size={13} color="var(--tl-muted)" />
                  <Truncate middle className={styles.dirName}>{g.dir}</Truncate>
                </div>
              )}
              {g.files.map((f) => {
                const kind = kinds.data?.[f.path];
                return (
                  <div key={f.path} className={`${styles.treeFile} ${g.dir ? styles.nested : ""} ${f.path === activePath ? styles.treeOn : ""} ${viewed.has(f.path) ? styles.treeViewed : ""}`}>
                    <input type="checkbox" aria-label={t("viewedLabel", { name: f.name })} checked={viewed.has(f.path)} onChange={(e) => toggleViewed(f.path, e.target.checked)} />
                    <button
                      className={styles.treeName}
                      title={f.path}
                      onClick={() => {
                        const at = fileStarts[order.indexOf(f.path)];
                        if (at === undefined) return;
                        setCursor(at);
                        v.scrollTo(at);
                      }}
                    >
                      {f.name}
                    </button>
                    {kind && <span className={`${styles.kind} ${styles[`kind_${kind}`]}`}>{LETTER[kind]}</span>}
                  </div>
                );
              })}
            </div>
          ))}
        </nav>
        <div ref={scrollRef} className={`${styles.list} ${prefs.wrap ? styles.wrap : ""} ${prefs.split ? styles.splitView : ""}`} data-selectable role="table" aria-label={t("changesIn", { count: t.plural(order.length, "filesOne", "files") })}>
          <div className={styles.inner}>
            <div ref={spacerBefore} className={styles.spacer} aria-hidden />
            {visible.map((r, i) => (
              <div key={r.key} ref={measure} data-vkey={r.key} data-vindex={v.start + i} role="row">
                {renderRow(r, v.start + i)}
              </div>
            ))}
            <div ref={spacerAfter} className={styles.spacer} aria-hidden />
          </div>
        </div>
      </div>
    </div>
  );
}
