import { Compartment, EditorSelection, EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import type { FileContent, FileWrite } from "@threadline/api-client";
import { Button, Kbd } from "@threadline/ui";
import { useEffect, useRef, useState, type MutableRefObject, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { baseExtensions } from "./editorSetup";
import { languageOf } from "./languages";
import { useFiles, type Reveal } from "./model";
import { sessions, type Hooks, type Session } from "./sessions";
import styles from "./Files.module.css";

const text: Dict<
  | "line" | "plain" | "unsaved" | "saving" | "saved" | "savedAgent" | "readOnly" | "conflict" | "useTheirs" | "keepMine" | "saveFailed"
  | "editor"
> = {
  en: {
    line: "Ln {line}, Col {col}",
    plain: "Plain text",
    unsaved: "Not saved",
    saving: "Saving…",
    saved: "Saved",
    savedAgent: "Saved · the agent sees it",
    readOnly: "Read-only",
    conflict: "The agent changed this file while you were editing it.",
    useTheirs: "Use theirs",
    keepMine: "Keep mine",
    saveFailed: "Couldn’t save: {error}",
    editor: "Editor for {path}",
  },
  ko: {
    line: "{line}행, {col}열",
    plain: "일반 텍스트",
    unsaved: "저장 안 됨",
    saving: "저장 중…",
    saved: "저장됨",
    savedAgent: "저장됨 · 에이전트에 반영",
    readOnly: "읽기 전용",
    conflict: "편집 중에 에이전트가 이 파일을 바꿨어요.",
    useTheirs: "에이전트 것 쓰기",
    keepMine: "내 것 유지",
    saveFailed: "저장 실패: {error}",
    editor: "{path} 편집기",
  },
};

const editableExt = (readOnly: boolean) => [EditorState.readOnly.of(readOnly), EditorView.editable.of(!readOnly)];
const idle: Hooks = { save: () => undefined, update: () => undefined };

const PLAIN_OVER = 512 * 1024;

export type Selection = { from: number; to: number; text: string } | null;

type Props = {
  sessionKey: string;
  file: FileContent;
  readOnly: boolean;
  reveal: Reveal | null;
  toolbar: ReactNode;
  selectionRef: MutableRefObject<() => Selection>;
  onSave: (text: string, version: string) => Promise<FileWrite>;
};

type Status = "idle" | "saving" | "saved" | { error: string };

export function CodeEditor({ sessionKey, file, readOnly, reveal, toolbar, selectionRef, onSave }: Props) {
  const t = useT(text);
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const session = useRef<Session | null>(null);
  const setDirty = useFiles((s) => s.setDirty);
  const dirty = useFiles((s) => !!s.dirty[sessionKey]);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });
  const [status, setStatus] = useState<Status>("idle");
  const [conflict, setConflict] = useState<{ version: string; body: string } | null>(null);
  const [language, setLanguage] = useState<string | null>(null);
  const saveRef = useRef<() => void>(() => undefined);
  const key = sessionKey.split("\n");
  const fileDirtyKey = sessionKey;
  const featureKeyPart = key.slice(0, 2).join("\n");
  const path = key.slice(2).join("\n");

  const markClean = (body: string, version: string) => {
    const s = session.current;
    if (!s) return;
    s.base = version;
    s.baseText = body;
    setDirty(featureKeyPart, path, false);
  };

  const replaceDoc = (body: string) => {
    const v = view.current;
    if (!v) return;
    const head = Math.min(v.state.selection.main.head, body.length);
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: body }, selection: EditorSelection.cursor(head) });
  };

  const save = async (version?: string) => {
    const v = view.current;
    const s = session.current;
    if (!v || !s || readOnly) return;
    const textNow = v.state.doc.toString();
    setStatus("saving");
    try {
      const result = await onSave(textNow, version ?? s.base);
      if (result.result === "saved") {
        markClean(textNow, result.version);
        setConflict(null);
        setStatus("saved");
      } else {
        setConflict({ version: result.version, body: result.body });
        setStatus("idle");
      }
    } catch (e) {
      setStatus({ error: e instanceof Error ? e.message : String(e) });
    }
  };
  useEffect(() => {
    saveRef.current = () => void save();
  });

  useEffect(() => {
    if (!host.current) return;
    const body = file.body ?? "";
    const kept = sessions.get(fileDirtyKey);
    const plain = body.length > PLAIN_OVER;
    const info = languageOf(path);
    let alive = true;
    let s: Session;
    if (kept && (kept.base === file.version || useFiles.getState().dirty[fileDirtyKey])) {
      s = kept;
    } else {
      const lang = new Compartment();
      const hooks: Hooks = { ...idle };
      const editable = new Compartment();
      const state = EditorState.create({
        doc: body,
        extensions: [
          Prec.highest(keymap.of([{ key: "Mod-s", preventDefault: true, run: () => (hooks.save(), true) }])),
          ...baseExtensions(plain),
          lang.of([]),
          editable.of(editableExt(readOnly)),
          EditorView.contentAttributes.of({ "aria-label": t("editor", { path }) }),
          EditorView.updateListener.of((u) => hooks.update(u)),
        ],
      });
      s = { state, base: file.version, baseText: body, editable, hooks };
      if (info && !plain) {
        void info.load().then((ext) => {
          if (view.current && session.current === s) view.current.dispatch({ effects: lang.reconfigure(ext) });
          else s.state = s.state.update({ effects: lang.reconfigure(ext) }).state;
        });
      }
    }
    session.current = s;
    s.hooks.save = () => saveRef.current();
    s.hooks.update = (u) => {
      if (!alive) return;
      if (u.selectionSet || u.docChanged) {
        const head = u.state.selection.main.head;
        const line = u.state.doc.lineAt(head);
        setCursor({ line: line.number, col: head - line.from + 1 });
      }
      if (u.docChanged) {
        const base = s.baseText;
        const changed = u.state.doc.length !== base.length || u.state.doc.toString() !== base;
        setDirty(featureKeyPart, path, changed);
        if (changed) setStatus("idle");
      }
    };
    const v = new EditorView({ state: s.state, parent: host.current });
    v.dispatch({ effects: s.editable.reconfigure(editableExt(readOnly)) });
    view.current = v;
    const head = v.state.selection.main.head;
    const at = v.state.doc.lineAt(head);
    setCursor({ line: at.number, col: head - at.from + 1 });
    selectionRef.current = () => {
      const r = v.state.selection.main;
      if (r.empty) return null;
      return { from: v.state.doc.lineAt(r.from).number, to: v.state.doc.lineAt(r.to).number, text: v.state.sliceDoc(r.from, r.to) };
    };
    setLanguage(info?.name ?? null);
    return () => {
      alive = false;
      s.state = v.state;
      s.hooks.save = idle.save;
      s.hooks.update = idle.update;
      sessions.set(fileDirtyKey, s);
      selectionRef.current = () => null;
      v.destroy();
      view.current = null;
    };
    // The editor is built once per file; later disk versions arrive through the effect below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fileDirtyKey]);

  useEffect(() => {
    const s = session.current;
    if (!s || file.version === s.base || file.body === null) return;
    if (useFiles.getState().dirty[fileDirtyKey]) {
      if (file.body !== view.current?.state.doc.toString()) setConflict({ version: file.version, body: file.body });
      else markClean(file.body, file.version);
      return;
    }
    replaceDoc(file.body);
    markClean(file.body, file.version);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [file.version, file.body, fileDirtyKey]);

  useEffect(() => {
    const v = view.current;
    if (!v || !reveal || reveal.path !== path) return;
    const line = v.state.doc.line(Math.max(1, Math.min(reveal.line, v.state.doc.lines)));
    v.dispatch({ selection: EditorSelection.cursor(line.from), effects: EditorView.scrollIntoView(line.from, { y: "center" }) });
    v.focus();
  }, [reveal, path]);

  const useTheirs = () => {
    if (!conflict) return;
    replaceDoc(conflict.body);
    markClean(conflict.body, conflict.version);
    setConflict(null);
  };

  const statusText =
    status === "saving" ? t("saving") : status === "saved" ? t("savedAgent") : typeof status === "object" ? t("saveFailed", { error: status.error }) : null;

  return (
    <div className={styles.editor}>
      {toolbar}
      {conflict && (
        <div className={styles.conflict} role="alert">
          <span className={styles.conflictText}>{t("conflict")}</span>
          <Button onClick={useTheirs}>{t("useTheirs")}</Button>
          <Button kind="primary" onClick={() => void save(conflict.version)}>
            {t("keepMine")}
          </Button>
        </div>
      )}
      <div ref={host} className={styles.cm} />
      <div className={styles.status}>
        <span>{t("line", cursor)}</span>
        <span>{language ?? t("plain")}</span>
        <span className={styles.statusGrow} />
        {readOnly ? (
          <span>{t("readOnly")}</span>
        ) : (
          <>
            <span className={typeof status === "object" ? styles.statusBad : undefined} role="status">
              {dirty && status !== "saving" ? t("unsaved") : statusText}
            </span>
            {dirty && <Kbd>⌘S</Kbd>}
          </>
        )}
      </div>
    </div>
  );
}
