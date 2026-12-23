import { useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DesignRound, type DesignVariant, type EditView, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";
import { useT, type Dict } from "../../../shared/i18n";
import { chordOf, COMMANDS, showKeys, type CommandId } from "../../../shared/keymap";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { useAllowCommands } from "../../../shared/useAllowCommands";
import { useDesignTimeline } from "../api";
import { AssemblyLayers } from "../assembly/AssemblyStatus";
import { Replay } from "../assembly/replay";
import { ReplayBar } from "../assembly/ReplayBar";
import { statesOf } from "../assembly/timeline";
import { EditTrail } from "../assembly/trail";
import { looksOf, lookKey, pairsOf, useDesignSets, useMapToken, useSetViews } from "../sets/api";
import { setFrameCss } from "../sets/frameSheet";
import { ownVars, remap, themed, underSet, usedVars, type Look } from "../sets/remap";
import { CompareSets, MatchPanel, SetList, ShownAs, type Compared } from "../sets/SetViews";
import { useSendEdits, useSystemTokens } from "./api";
import styles from "./DesignEditor.module.css";
import { Editor } from "./editor";
import { LayersPanel } from "./LayersPanel";
import { el, plainText } from "./model/source";
import { PropertiesPanel } from "./PropertiesPanel";
import { Saver, type Saved } from "./saver";
import { EditsPanel, HistoryPanel } from "./SidePanels";
import { Stage, type StageHandle } from "./Stage";

const text: Dict<
  | "editor" | "back" | "versions" | "version" | "versionYou" | "versionAgent" | "editing" | "undo" | "redo" | "zoomIn" | "zoomOut" | "fit" | "zoom" | "saved" | "saving" | "unsaved"
  | "saveFailed" | "retry" | "properties" | "edits" | "history" | "panel" | "send" | "sendOne" | "notInCode" | "viewing" | "restore" | "backToEdit" | "loading" | "stale"
  | "reload" | "normalised" | "sentRevising" | "duplicate" | "delete" | "group" | "tools" | "original" | "hint" | "replay" | "replayTitle" | "replaying" | "layers" | "compare" | "compareTitle" | "match"
> = {
  en: {
    editor: "Design editor",
    back: "All options",
    versions: "Versions of this option",
    version: "v{n}",
    versionYou: "v{n} · your edits",
    versionAgent: "v{n} · agent",
    editing: "editing",
    undo: "Undo",
    redo: "Redo",
    zoomIn: "Zoom in",
    zoomOut: "Zoom out",
    fit: "Fit",
    zoom: "Zoom {n}%",
    saved: "Saved as v{n}",
    saving: "Saving…",
    unsaved: "No changes yet",
    saveFailed: "Couldn’t save your last change. It is still here.",
    retry: "Try again",
    properties: "Properties",
    edits: "Edits",
    history: "History",
    panel: "Editor panel",
    send: "Send {n} edits to the agent",
    sendOne: "Send {n} edit to the agent",
    notInCode: "Not in code yet",
    viewing: "Showing v{n}. Your edits are kept.",
    restore: "Restore this version",
    backToEdit: "Back to my edits",
    loading: "Loading the design…",
    stale: "The agent made a newer version of this option while the editor was open.",
    reload: "Open the new version",
    normalised: "This design’s HTML was tidied into standard form so it can be edited safely. Nothing on screen changed.",
    sentRevising: "Sent. The agent is drawing the next version with your edits.",
    duplicate: "Duplicate",
    delete: "Delete",
    group: "Group",
    tools: "Editing tools",
    original: "Original",
    hint: "Click to select · double-click text to edit · drag a selected layer to move it",
    replay: "Replay",
    replayTitle: "Watch this design come together again, then every hand edit",
    replaying: "Replay of {title}",
    layers: "Layers",
    compare: "Compare",
    compareTitle: "See this design under two or three design sets side by side",
    match: "Set",
  },
  ko: {
    editor: "디자인 편집기",
    back: "전체 시안",
    versions: "이 시안의 버전",
    version: "v{n}",
    versionYou: "v{n} · 내 수정",
    versionAgent: "v{n} · 에이전트",
    editing: "편집 중",
    undo: "실행 취소",
    redo: "다시 실행",
    zoomIn: "확대",
    zoomOut: "축소",
    fit: "맞춤",
    zoom: "배율 {n}%",
    saved: "v{n}(으)로 저장됨",
    saving: "저장 중…",
    unsaved: "아직 변경 없음",
    saveFailed: "마지막 변경을 저장하지 못했어요. 내용은 그대로 있어요.",
    retry: "다시 시도",
    properties: "속성",
    edits: "수정",
    history: "기록",
    panel: "편집기 패널",
    send: "수정 {n}개 에이전트에 보내기",
    sendOne: "수정 {n}개 에이전트에 보내기",
    notInCode: "코드에 아직 없음",
    viewing: "v{n}을(를) 보는 중. 내 수정은 그대로 있어요.",
    restore: "이 버전으로 복원",
    backToEdit: "내 수정으로 돌아가기",
    loading: "디자인 불러오는 중…",
    stale: "편집기를 연 동안 에이전트가 이 시안의 새 버전을 만들었어요.",
    reload: "새 버전 열기",
    normalised: "안전하게 편집할 수 있게 이 디자인의 HTML을 표준 형식으로 정리했어요. 화면은 그대로예요.",
    sentRevising: "보냈어요. 에이전트가 수정을 반영해 다음 버전을 그리고 있어요.",
    duplicate: "복제",
    delete: "삭제",
    group: "묶기",
    tools: "편집 도구",
    original: "원본",
    hint: "눌러서 선택 · 글자는 두 번 눌러 수정 · 선택한 레이어를 끌어 이동",
    replay: "다시 보기",
    replayTitle: "이 디자인이 조립되는 과정과 직접 고친 내용을 다시 보기",
    replaying: "{title} 다시 보기",
    layers: "레이어",
    compare: "비교",
    compareTitle: "이 디자인을 디자인 세트 두세 개로 나란히 보기",
    match: "세트",
  },
};

type Tab = "properties" | "edits" | "history" | "match";

const idle = createStore(() => ({ ready: false }));

function ReplayCount({ replay }: { replay: Replay }) {
  const shown = useStore(replay.store, (r) => r.shown);
  return <span className={styles.asideCount}>{shown}</span>;
}
type Target = { round: DesignRound; variant: DesignVariant };

const typing = (target: EventTarget | null) => target instanceof HTMLElement && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));

function useDesignHtml(repo: string, feature: FeatureView, path: string | null, nonce: number) {
  return useQuery({
    queryKey: ["design-editor-file", repo, feature.id, path, nonce],
    queryFn: () => call("design.file", { repo, id: feature.id, path: path! }),
    enabled: path != null,
    staleTime: Infinity,
    gcTime: 0,
  });
}

/** Edit mode for one design option: layers on the left, the canvas in the middle, properties and the list of edits on the right. */
export function DesignEditor({ repo, feature, round, variant, replay, onClose }: Target & { repo: string; feature: FeatureView; replay?: boolean; onClose: () => void }) {
  const t = useT(text);
  const [nonce, setNonce] = useState(() => Date.now());
  const [opened, setOpened] = useState(() => openedFrom(feature, round, variant));
  const html = useDesignHtml(repo, feature, opened.path, nonce);
  if (html.error) {
    return (
      <div className={styles.editor}>
        <div className={styles.bar}>
          <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={onClose}>
            {t("back")}
          </Button>
        </div>
        <Notice>{html.error.message}</Notice>
      </div>
    );
  }
  if (html.data == null) {
    return (
      <div className={styles.editor}>
        <p className={styles.loading}>{t("loading")}</p>
      </div>
    );
  }
  return (
    <Session
      key={nonce}
      repo={repo}
      feature={feature}
      round={round}
      variant={variant}
      html={html.data}
      opened={opened}
      replay={replay}
      onClose={onClose}
      onReload={() => {
        setOpened(openedFrom(feature, round, variant));
        setNonce(Date.now());
      }}
    />
  );
}

type Opened = { path: string; revision: number | null; base: EditView[] };

/** A hand revision whose edits the agent hasn't seen is edited further; anything else gets a new revision on the first change. */
function openedFrom(feature: FeatureView, round: DesignRound, variant: DesignVariant): Opened {
  const versions = round.versions.filter((v) => v.key === variant.key);
  const latest = versions[versions.length - 1];
  const edits = (feature.design?.edits ?? []).filter((e) => e.round === round.round && e.key === variant.key);
  const own = latest?.by === "person" ? edits.filter((e) => e.revision === latest.revision) : [];
  const reuse = latest?.by === "person" && own.every((e) => !e.sent);
  return { path: variant.path, revision: reuse ? latest.revision : null, base: reuse ? own : [] };
}

function Session({ repo, feature, round, variant, html, opened, replay: startReplaying, onClose, onReload }: Target & { repo: string; feature: FeatureView; html: string; opened: Opened; replay?: boolean; onClose: () => void; onReload: () => void }) {
  const t = useT(text);
  const [editor] = useState(() => new Editor(html, opened.base));
  const stage = useRef<StageHandle>(null);
  const root = useRef<HTMLDivElement>(null);
  const [tab, setTab] = useState<Tab>("properties");
  const [zoom, setZoom] = useState(0.5);
  const history = useStore(editor.store, (s) => s.history);
  const selection = useStore(editor.store, (s) => s.selection);
  const ready = useStore(editor.store, (s) => s.ready);
  const doc = useStore(editor.store, (s) => s.doc);
  const go = useRoute((s) => s.go);
  const sets = useDesignSets(repo, feature.id);
  const drawn = round.set ?? sets.data?.for_feature ?? sets.data?.default ?? null;
  const system = useSystemTokens(repo, drawn);
  const [allowCommands] = useAllowCommands();
  useEffect(() => editor.setSystem(system.data ?? []), [editor, system.data]);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the design's own variables are read when its page is ready
  const tokens = useMemo(() => [...(system.data ?? []), ...editor.own.filter((o) => !(system.data ?? []).some((x) => x.name === o.name))], [editor, system.data, ready]);

  const send = useSendEdits(repo, feature.id);
  const client = useQueryClient();
  const [saved, setSaved] = useState<Saved>(() => ({ state: opened.revision != null ? "saved" : "idle", revision: opened.revision, path: opened.path, error: null }));
  const [saver] = useState(() => new Saver(editor, { repo, id: feature.id, round: round.round, key: variant.key }, client, { html, revision: opened.revision, path: opened.path }, setSaved));
  const [sent, setSent] = useState(false);
  useEffect(() => {
    saver.open();
    return () => saver.close();
  }, [saver]);

  // Where this design's hand edits started, and what was saved of them before this session.
  const own = useDesignTimeline(repo, feature.id, opened.path, 0);
  const basePath = own.data?.by === "person" ? own.data.base : null;
  const baseHtml = useDesignHtml(repo, feature, basePath, 0);
  const baseTimeline = useDesignTimeline(repo, feature.id, basePath, 0);
  const trail = useMemo(() => {
    if (own.isPending) return null;
    if (basePath) {
      if (baseHtml.isPending || baseTimeline.isPending) return null;
      const stored = baseHtml.data != null ? statesOf(baseHtml.data, own.data?.steps ?? []) : null;
      if (stored && baseHtml.data != null && (stored[stored.length - 1]?.html ?? baseHtml.data) === html) {
        return new EditTrail({ path: basePath, html: baseHtml.data, timeline: baseTimeline.data?.by === "agent" ? baseTimeline.data : null }, stored);
      }
    }
    return new EditTrail({ path: opened.path, html, timeline: own.data?.by === "agent" ? own.data : null }, []);
  }, [own.isPending, own.data, basePath, baseHtml.isPending, baseHtml.data, baseTimeline.isPending, baseTimeline.data, html, opened.path]);
  useEffect(() => {
    saver.follow(trail ? () => trail.timeline(editor.state.history) : null);
  }, [saver, trail, editor]);

  const [replay, setReplay] = useState<Replay | null>(null);
  const wanted = useRef(!!startReplaying);
  const startReplay = () => {
    if (!trail) return;
    editor.endText(true);
    const next = new Replay(trail.origin.html, trail.origin.timeline, trail.states(editor.state.history));
    setReplay(next);
  };
  const stopReplay = () => {
    replay?.dispose();
    setReplay(null);
    requestAnimationFrame(() => stage.current?.focus());
  };
  useEffect(() => {
    if (wanted.current && trail && !replay) {
      wanted.current = false;
      startReplay();
    }
  });
  useEffect(() => () => replay?.dispose(), [replay]);
  const replayReady = useStore(replay?.store ?? idle, (r) => r.ready);
  useEffect(() => {
    if (!replay || !replayReady) return;
    const timer = window.setTimeout(replay.play, 250);
    return () => window.clearTimeout(timer);
  }, [replay, replayReady]);
  useEffect(() => replay?.scale(zoom), [replay, zoom, replayReady]);

  useEffect(() => {
    stage.current?.focus();
  }, []);

  // Showing the design under another design set: its variables get that set's values, the design itself is untouched.
  const [look, setLook] = useState<Look | null>(null);
  const [comparing, setComparing] = useState<{ looks: Look[]; focus: string; height: number } | null>(null);
  const looks = useMemo(() => looksOf(sets.data), [sets.data]);
  const views = useSetViews(repo, [...(look ? [look.set] : []), ...(comparing?.looks.map((l) => l.set) ?? [])]);
  const mapToken = useMapToken(repo);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the HTML follows the document
  const htmlNow = useMemo(() => editor.html(), [editor, doc]);
  const reads = useMemo(() => ({ used: usedVars(htmlNow), own: ownVars(htmlNow) }), [htmlNow]);
  const isDrawn = (l: Look) => l.set === drawn && l.theme == null;
  const under = (l: Look) => {
    const view = views[l.set];
    return view ? remap(reads.used, reads.own, themed(view, l.theme), pairsOf(sets.data, drawn, l.set)) : null;
  };
  const labelOf = (l: Look) => looks.find((x) => lookKey(x) === lookKey(l))?.label ?? l.set;
  const drawnName = sets.data?.sets.find((x) => x.id === drawn)?.name ?? "";
  const lookResult = look ? under(look) : null;
  const lookCss = lookResult?.css ?? "";
  const onStage = replay?.player ?? editor;
  const stageReady = useStore(onStage.store, (st) => st.ready);
  useEffect(() => {
    setFrameCss(onStage.mirror?.page, "set", lookCss);
    onStage.repaint();
  }, [onStage, stageReady, lookCss]);
  const pick = (next: Look | null) => {
    setLook(next);
    if (next) setTab("match");
    else if (tab === "match") setTab("properties");
  };
  const startCompare = () => {
    if (looks.length < 2) return;
    editor.endText(true);
    const first = looks.find(isDrawn) ?? looks[0]!;
    // One look per set before any second theme of the same set.
    const others = looks.filter((l) => lookKey(l) !== lookKey(first) && (!look || lookKey(l) !== lookKey(look)));
    const rest = [...(look && !isDrawn(look) ? [look] : []), ...others.filter((l) => l.theme == null), ...others.filter((l) => l.theme != null)].slice(0, 2);
    const page = editor.mirror?.page;
    setComparing({ looks: [first, ...rest], focus: lookKey(rest[0] ?? first), height: Math.max(800, page?.documentElement.scrollHeight ?? 0) });
  };
  const compared: Compared[] = (comparing?.looks ?? []).map((l) => {
    const result = isDrawn(l) ? null : under(l);
    return { look: l, label: labelOf(l), result, html: isDrawn(l) ? htmlNow : result ? underSet(htmlNow, result.css) : null };
  });
  const matching = comparing ? (comparing.looks.find((l) => lookKey(l) === comparing.focus && !isDrawn(l)) ?? comparing.looks.find((l) => !isDrawn(l)) ?? null) : look;
  const matchResult = matching ? under(matching) : null;
  const pair = async (pairs: { token: string; target: string | null }[]) => {
    if (!matching) return;
    for (const p of pairs) await mapToken.mutateAsync({ from: drawn ?? "", to: matching.set, token: p.token, target: p.target }).catch(() => undefined);
  };
  const cycle = () => {
    if (looks.length < 2) return;
    const at = look ? looks.findIndex((l) => lookKey(l) === lookKey(look)) : looks.findIndex(isDrawn);
    const next = looks[(at + 1) % looks.length]!;
    pick(isDrawn(next) ? null : next);
  };

  const design = feature.design;
  const all = (design?.edits ?? []).filter((e) => e.round === round.round && e.key === variant.key);
  const earlier = all.filter((e) => !e.sent && e.revision !== saved.revision);
  const sentEdits = all.filter((e) => e.sent);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the list follows the history and the document
  const current = useMemo(() => editor.edits(), [editor, history, doc]);
  const pending = current.length + earlier.length;
  const built = feature.build_started && design?.approved?.key === variant.key && design.approved.path === saved.path;
  const running = !!feature.last_run?.running;
  const designOpen = !design?.approved && !design?.skipped && !feature.build_started;
  const stale = variant.path !== saved.path && saved.state !== "saving";

  const sendEdits = async () => {
    await saver.flush();
    send.mutate(
      { round: round.round, key: variant.key, allowCommands },
      {
        onSuccess: () => {
          setSent(true);
          trail?.carry(editor.state.history);
          editor.sent();
          saver.startOver();
        },
      },
    );
  };

  const versions = round.versions.filter((v) => v.key === variant.key);
  const latest = versions.length ? versions[versions.length - 1]!.revision : 1;
  const [viewing, setViewing] = useState<number | null>(null);
  const shownVersion = viewing != null ? versions.find((v) => v.revision === viewing) : undefined;
  const old = useDesignHtml(repo, feature, shownVersion?.variant.path ?? null, shownVersion?.at_ms ?? 0);
  const preview = useMemo(() => (old.data != null ? new Editor(old.data) : null), [old.data]);

  const run: Partial<Record<CommandId, () => void>> = {
    designUndo: editor.undo,
    designRedo: editor.redo,
    designParent: editor.selectParent,
    designChild: () => {
      const only = selection.length === 1 ? el(editor.doc, selection[0]!) : undefined;
      if (only && plainText(only) != null && plainText(only)!.trim() !== "") editor.startText(only.id);
      else editor.selectChild();
    },
    designNext: () => editor.selectSibling(1),
    designPrev: () => editor.selectSibling(-1),
    designSelectAll: editor.selectAll,
    designDuplicate: () => editor.duplicate(),
    designDelete: () => editor.remove(),
    designCopy: () => {
      const copied = editor.copy();
      if (copied) void navigator.clipboard?.writeText(copied).catch(() => undefined);
    },
    designCut: () => {
      const copied = editor.copy();
      if (copied) void navigator.clipboard?.writeText(copied).catch(() => undefined);
      editor.remove();
    },
    designPaste: () => editor.paste(),
    designGroup: () => editor.group(),
    designUngroup: () => editor.ungroup(),
    designHide: () => selection.forEach((id) => editor.toggleHidden(id)),
    designLock: () => selection.forEach((id) => editor.toggleLocked(id)),
    designZoomIn: () => stage.current?.zoomBy(1.25),
    designZoomOut: () => stage.current?.zoomBy(0.8),
    designFit: () => stage.current?.fit(),
    designActual: () => stage.current?.actual(),
    designReplay: startReplay,
    designCompare: startCompare,
    designNextSet: cycle,
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.nativeEvent.isComposing || typing(e.target) || viewing != null) return;
    const chord = chordOf(e.nativeEvent);
    if (!chord) return;
    if (comparing) {
      if (chord !== "Escape" && chord !== COMMANDS.find((c) => c.id === "designCompare")?.keys) return;
      e.preventDefault();
      e.stopPropagation();
      setComparing(null);
      return;
    }
    if (replay) {
      const playing: Partial<Record<CommandId, () => void>> = { replayToggle: replay.toggle, replayNext: () => replay.step(1), replayPrev: () => replay.step(-1), replayExit: stopReplay, designReplay: stopReplay };
      const hit = COMMANDS.find((c) => (c.scope === "replay" || c.id === "designReplay") && c.keys === chord);
      const act = hit && playing[hit.id];
      if (!act || (hit.id === "replayToggle" && (e.target as HTMLElement).closest("button"))) return;
      e.preventDefault();
      e.stopPropagation();
      act();
      return;
    }
    const arrow = /(^|\+)Arrow(Up|Down|Left|Right)$/.exec(chord);
    const inStage = !!(e.target as HTMLElement).closest("[data-design-stage]");
    if (arrow && inStage && !/Mod|Alt|Ctrl/.test(chord)) {
      const step = e.shiftKey ? 10 : 1;
      editor.nudge(arrow[2] === "Left" ? -step : arrow[2] === "Right" ? step : 0, arrow[2] === "Up" ? -step : arrow[2] === "Down" ? step : 0);
      e.preventDefault();
      return;
    }
    const key = chord === "Delete" ? "Backspace" : chord;
    const command = COMMANDS.find((c) => c.scope === "design" && c.keys === key);
    const fn = command && run[command.id];
    if (!fn) return;
    // Keys that walk or delete the selection act from the canvas (and Delete and Esc from the layers list), so Enter and Tab keep working on buttons.
    const inTree = !!(e.target as HTMLElement).closest("[role=tree]");
    const walks = ["designParent", "designChild", "designNext", "designPrev", "designDelete", "designSelectAll"].includes(command.id);
    if (walks && !inStage && !(inTree && ["designDelete", "designParent", "designSelectAll"].includes(command.id))) return;
    // With nothing selected, Tab and Esc are left alone so the keyboard can leave the canvas.
    if (!selection.length && ["designNext", "designPrev", "designParent"].includes(command.id)) return;
    e.preventDefault();
    e.stopPropagation();
    fn();
  };

  const pct = Math.round(zoom * 100);
  const title = variant.title;
  return (
    <div ref={root} className={styles.editor} role="region" aria-label={t("editor")} onKeyDown={onKeyDown}>
      <div className={styles.bar}>
        <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={onClose}>
          {t("back")}
        </Button>
        <span className={styles.name} title={title}>
          {title}
        </span>
        <select className={styles.versions} aria-label={t("versions")} disabled={!!replay} value={viewing ?? "now"} onChange={(e) => setViewing(e.target.value === "now" ? null : Number(e.target.value))}>
          <option value="now">
            {saved.revision != null ? t("versionYou", { n: saved.revision }) : t("version", { n: latest })} · {t("editing")}
          </option>
          {[...versions]
            .reverse()
            .filter((v) => v.revision !== saved.revision)
            .map((v) => (
              <option key={v.revision} value={v.revision}>
                {v.by === "person" ? t("versionYou", { n: v.revision }) : t("versionAgent", { n: v.revision })}
              </option>
            ))}
        </select>
        <span className={styles.rule} />
        <span className={styles.group} role="toolbar" aria-label={t("tools")}>
          <button className={styles.tool} aria-label={t("undo")} title={`${t("undo")} ${showKeys("Mod+Z")}`} disabled={history.index === 0 || viewing != null || !!replay || !!comparing} onClick={editor.undo}>
            <Icon name="undo" size={14} />
          </button>
          <button className={styles.tool} aria-label={t("redo")} title={`${t("redo")} ${showKeys("Mod+Shift+Z")}`} disabled={history.index >= history.entries.length - 1 || viewing != null || !!replay || !!comparing} onClick={editor.redo}>
            <Icon name="redo" size={14} />
          </button>
          <span className={styles.rule} />
          <button className={styles.tool} aria-label={t("duplicate")} title={`${t("duplicate")} ${showKeys("Mod+D")}`} disabled={!selection.length || viewing != null || !!replay || !!comparing} onClick={() => editor.duplicate()}>
            <Icon name="copy" size={14} />
          </button>
          <button className={styles.tool} aria-label={t("group")} title={`${t("group")} ${showKeys("Mod+G")}`} disabled={!selection.length || viewing != null || !!replay || !!comparing} onClick={() => editor.group()}>
            <Icon name="group" size={14} />
          </button>
          <button className={styles.tool} aria-label={t("delete")} title={`${t("delete")} ${showKeys("Backspace")}`} disabled={!selection.length || viewing != null || !!replay || !!comparing} onClick={() => editor.remove()}>
            <Icon name="trash" size={14} />
          </button>
        </span>
        <span className={styles.rule} />
        <span className={styles.group} role="group" aria-label={t("zoom", { n: pct })}>
          <button className={styles.tool} aria-label={t("zoomOut")} title={`${t("zoomOut")} ${showKeys("Mod+-")}`} onClick={() => stage.current?.zoomBy(0.8)}>
            <Icon name="minus" size={14} />
          </button>
          <span className={styles.zoom} aria-live="polite">
            {pct}%
          </span>
          <button className={styles.tool} aria-label={t("zoomIn")} title={`${t("zoomIn")} ${showKeys("Mod+=")}`} onClick={() => stage.current?.zoomBy(1.25)}>
            <Icon name="plus" size={14} />
          </button>
          <button className={styles.toolText} title={showKeys("Shift+1")} onClick={() => stage.current?.fit()}>
            {t("fit")}
          </button>
        </span>
        <span className={styles.rule} />
        <button className={`${styles.toolText} ${styles.toggle}`} aria-pressed={!!replay} title={`${t("replayTitle")} ${showKeys("Shift+R")}`} disabled={!trail || viewing != null || !!comparing} onClick={() => (replay ? stopReplay() : startReplay())}>
          <Icon name="play" size={13} />
          {t("replay")}
        </button>
        {looks.length > 1 && (
          <button className={`${styles.toolText} ${styles.toggle}`} aria-pressed={!!comparing} title={`${t("compareTitle")} ${showKeys("Shift+C")}`} disabled={viewing != null || !!replay} onClick={() => (comparing ? setComparing(null) : startCompare())}>
            <Icon name="splitRight" size={13} />
            {t("compare")}
          </button>
        )}
        <span className={styles.spacer} />
        <span className={styles.status} role="status">
          {saved.state === "saving" && t("saving")}
          {saved.state === "saved" && saved.revision != null && (
            <>
              <Icon name="check" size={12} />
              {t("saved", { n: saved.revision })}
            </>
          )}
          {saved.state === "idle" && !sent && t("unsaved")}
        </span>
        {built && pending > 0 && (
          <button className={styles.flag} onClick={() => setTab("edits")}>
            <span className={styles.youDot} aria-hidden />
            {t("notInCode")}
            <span className={styles.flagCount}>{pending}</span>
          </button>
        )}
        <Button kind={pending > 0 ? "primary" : "secondary"} icon={<Icon name="send" size={13} />} disabled={pending === 0 || send.isPending || viewing != null || !!replay || !!comparing} onClick={() => void sendEdits()}>
          {t.plural(pending, "sendOne", "send", { n: pending })}
        </Button>
      </div>
      {saved.state === "error" && (
        <Notice action={<Button onClick={() => void saver.flush()}>{t("retry")}</Button>}>{saved.error ? `${t("saveFailed")} ${saved.error}` : t("saveFailed")}</Notice>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      {stale && !sent && (
        <Notice tone="info" action={<Button onClick={onReload}>{t("reload")}</Button>}>
          {t("stale")}
        </Notice>
      )}
      {sent && designOpen && (
        <Notice tone="info" action={<Button onClick={onClose}>{t("back")}</Button>}>
          {t("sentRevising")}
        </Notice>
      )}
      {doc.normalised && history.index === 0 && <Notice tone="info">{t("normalised")}</Notice>}
      {look && !comparing && <ShownAs name={labelOf(look)} drawnName={drawnName} result={lookResult} onBack={() => pick(null)} onMap={() => setTab("match")} />}
      {viewing != null && (
        <div className={styles.viewing} role="status">
          <span>{t("viewing", { n: viewing })}</span>
          <span className={styles.spacer} />
          <Button
            disabled={!old.data || !shownVersion}
            onClick={() => {
              if (old.data == null || !shownVersion) return;
              const lastAgent = versions.filter((v) => v.by === "agent").pop();
              editor.restore(old.data, viewing, saved.path, shownVersion.variant.path, shownVersion.revision === lastAgent?.revision);
              setViewing(null);
            }}
          >
            {t("restore")}
          </Button>
          <Button kind="ghost" onClick={() => setViewing(null)}>
            {t("backToEdit")}
          </Button>
        </div>
      )}
      <div className={styles.body}>
        <aside className={`${styles.left} ${comparing ? styles.resting : ""}`} inert={!!comparing}>
          {replay ? (
            <>
              <header className={styles.asideHead}>
                <h3 className={styles.asideTitle}>{t("layers")}</h3>
                <ReplayCount replay={replay} />
              </header>
              <AssemblyLayers progress={replay.progress} fill />
            </>
          ) : (
            <>
              <LayersPanel editor={editor} />
              {sets.data && looks.length > 1 && <SetList sets={sets.data} drawn={drawn} look={look} missing={lookResult?.missing.length ?? 0} onLook={pick} onNew={() => go({ name: "system-start" })} />}
            </>
          )}
        </aside>
        <div className={styles.center}>
          {comparing && sets.data ? (
            <CompareSets
              title={title}
              sets={sets.data}
              drawn={drawn}
              picked={comparing.looks}
              shown={compared}
              height={comparing.height}
              focus={comparing.focus}
              onPick={(next) => setComparing({ ...comparing, looks: next, focus: next.some((l) => lookKey(l) === comparing.focus) ? comparing.focus : lookKey(next.find((l) => !isDrawn(l)) ?? next[0]!) })}
              onFocus={(key) => setComparing({ ...comparing, focus: key })}
            />
          ) : replay ? (
            <>
              <Stage key="replay" ref={stage} editor={replay.player} title={t("replaying", { title })} readOnly veiled={!replayReady} onZoom={setZoom} />
              <ReplayBar replay={replay} />
            </>
          ) : viewing != null && preview ? (
            <Stage key={`v${viewing}`} editor={preview} title={`${title} · v${viewing}`} readOnly onZoom={setZoom} />
          ) : (
            <Stage ref={stage} editor={editor} title={title} onZoom={setZoom} />
          )}
          {!replay && !comparing && viewing == null && selection.length === 0 && ready && <p className={styles.hint}>{t("hint")}</p>}
        </div>
        <aside className={`${styles.right} ${replay ? styles.resting : ""}`} inert={!!replay}>
          {!comparing && (
            <div className={styles.tabs} role="tablist" aria-label={t("panel")}>
              {((look ? ["properties", "edits", "history", "match"] : ["properties", "edits", "history"]) as Tab[]).map((id) => (
                <button key={id} role="tab" id={`design-tab-${id}`} aria-selected={tab === id} aria-controls="design-tabpanel" className={styles.tab} onClick={() => setTab(id)}>
                  {t(id)}
                  {id === "edits" && pending > 0 && <span className={styles.tabCount}>{pending}</span>}
                </button>
              ))}
            </div>
          )}
          <div id="design-tabpanel" className={styles.tabBody} role={comparing ? undefined : "tabpanel"} aria-labelledby={comparing ? undefined : `design-tab-${tab}`}>
            {(comparing || tab === "match") && matching && (
              <MatchPanel name={labelOf(matching)} result={matchResult} target={views[matching.set] ? themed(views[matching.set]!, matching.theme) : []} busy={mapToken.isPending} onPair={(pairs) => void pair(pairs)} />
            )}
            {!comparing && tab === "properties" && <PropertiesPanel editor={editor} tokens={tokens} onSetUp={() => go({ name: "system" })} />}
            {!comparing && tab === "edits" && <EditsPanel current={current} earlier={earlier} sent={sentEdits} built={built} state={{ pending: send.isPending, done: sent, error: null, running, saving: saved.state === "saving" }} onSend={() => void sendEdits()} />}
            {!comparing && tab === "history" && <HistoryPanel editor={editor} />}
          </div>
        </aside>
      </div>
    </div>
  );
}
