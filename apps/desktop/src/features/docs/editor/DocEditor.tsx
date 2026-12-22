import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { DocMarkdown, docClass, type DocContext } from "../DocMarkdown";
import { BlockEditor, type PageRef } from "./BlockEditor";
import { clearDraft, contentHash, latest, relativeLink, writeDraft } from "./drafts";
import { parseMarkdown, serializeMarkdown, snapshot } from "./markdown";
import styles from "./Editor.module.css";

const text: Dict<"editing" | "saved" | "edited" | "saving" | "failed" | "conflict" | "conflictBody" | "theirs" | "mine" | "retry" | "done" | "hint" | "cant" | "cantBody"> = {
  en: {
    editing: "Editing {title}", saved: "Saved", edited: "Edited", saving: "Saving…", failed: "Couldn’t save: {error}", conflict: "The file changed on disk",
    conflictBody: "{path} was changed outside Threadline while you were editing. Nothing was overwritten.", theirs: "Use the file’s version", mine: "Keep mine", retry: "Try again", done: "Done", hint: "“/” for blocks · Esc when done",
    cant: "This file can’t be edited here", cantBody: "Its line endings or layout can’t be kept exactly, so Threadline leaves it as it is. Edit it in your editor.",
  },
  ko: {
    editing: "{title} 편집", saved: "저장됨", edited: "수정됨", saving: "저장 중…", failed: "저장하지 못했어요: {error}", conflict: "디스크의 파일이 바뀌었어요",
    conflictBody: "편집하는 동안 {path} 파일이 Threadline 밖에서 바뀌었어요. 아무것도 덮어쓰지 않았어요.", theirs: "파일의 내용 쓰기", mine: "내 내용 유지", retry: "다시 시도", done: "완료", hint: "“/”로 블록 넣기 · 끝나면 Esc",
    cant: "이 파일은 여기서 편집할 수 없어요", cantBody: "줄바꿈이나 배치를 그대로 지킬 수 없어서 그대로 둬요. 편집기에서 수정해 주세요.",
  },
};

const SAVE_AFTER_MS = 700;

type Status = { state: "saved" | "edited" | "saving" } | { state: "failed"; error: string } | { state: "conflict"; theirs: string };

export type DocEditorProps = {
  repo: string;
  path: string;
  title: string;
  /** The file as it is on disk. */
  source: string;
  /** Unsaved text from an earlier visit to open with instead; it is saved over `source` right away. */
  restore?: string;
  /** The doc's title when the text has no heading of its own, shown above it. */
  titleAbove?: string;
  ctx: DocContext;
  pages: PageRef[];
  at: { x: number; y: number } | null;
  onSaved: (text: string) => void;
  /** Leaves the editor; `reload` when the file's own version should be read again. */
  onDone: (reload?: boolean) => void;
};

type Saver = { changed: (next: string) => void; save: () => Promise<void>; keepMine: (theirs: string) => void; forget: () => void; start: () => void; stop: () => void };

/** Saves the latest text shortly after it stops changing, one request at a time, and keeps a draft until the file has it. */
function saver(repo: string, path: string, source: string, first: string, tell: (s: Status) => void, onSaved: (text: string) => void): Saver {
  const s = { saved: source, base: contentHash(source), latest: first, timer: 0, gone: false, conflict: false };
  const say = (status: Status) => {
    s.conflict = status.state === "conflict";
    if (!s.gone) tell(status);
  };
  let running: Promise<void> | null = null;
  /** Sends until the file has the latest text. Whoever asks while a send is on its way waits for that same run, so "saved" means saved. */
  const save = (): Promise<void> => {
    window.clearTimeout(s.timer);
    running ??= (async () => {
      try {
        while (s.latest !== s.saved) {
          const sending = s.latest;
          say({ state: "saving" });
          const done = await call("docs.save", { repo, path, text: sending, base: s.base });
          if (!done.saved) return say({ state: "conflict", theirs: done.theirs ?? "" });
          s.saved = sending;
          s.base = done.hash;
          if (s.latest === sending) clearDraft(repo, path);
          onSaved(sending);
        }
        if (!s.conflict) say({ state: "saved" });
      } catch (e) {
        say({ state: "failed", error: e instanceof Error ? e.message : String(e) });
      }
    })().finally(() => {
      running = null;
    });
    return running;
  };
  return {
    save,
    start: () => {
      s.gone = false;
      if (s.latest !== s.saved) s.timer = window.setTimeout(() => void save(), 0);
    },
    changed: (next) => {
      if (next === s.latest) return;
      s.latest = next;
      window.clearTimeout(s.timer);
      if (next === s.saved) {
        clearDraft(repo, path);
        if (!s.conflict) say({ state: "saved" });
        return;
      }
      writeDraft(repo, path, next);
      if (s.conflict) return;
      say({ state: "edited" });
      s.timer = window.setTimeout(() => void save(), SAVE_AFTER_MS);
    },
    keepMine: (theirs) => {
      s.base = contentHash(theirs);
      say({ state: "edited" });
      void save();
    },
    forget: () => {
      s.latest = s.saved;
      clearDraft(repo, path);
    },
    stop: () => {
      s.gone = true;
      void save();
    },
  };
}

/** A repository doc in the block editor. Every change is saved to its Markdown file shortly after it is made; untouched blocks keep their bytes. */
export default function DocEditor({ repo, path, title, source, restore, titleAbove, ctx, pages, at, onSaved, onDone }: DocEditorProps) {
  const t = useT(text);
  const [parsed] = useState(() => parseMarkdown(restore ?? source));
  const [status, setStatus] = useState<Status>({ state: restore !== undefined && restore !== source ? "edited" : "saved" });
  const [live] = useState(() => latest(onSaved));
  useEffect(() => live.set(onSaved));
  const [file] = useState(() => saver(repo, path, source, restore ?? source, setStatus, (textNow) => live.get()(textNow)));
  useEffect(() => {
    file.start();
    return () => file.stop();
  }, [file]);

  const done = () => {
    void file.save().then(() => onDone());
  };

  if (!parsed) {
    return (
      <Notice tone="info" action={<Button kind="ghost" onClick={() => onDone()}>{t("done")}</Button>}>
        {`${t("cant")}. ${t("cantBody")}`}
      </Notice>
    );
  }
  const label = status.state === "failed" ? t("failed", { error: status.error }) : t(status.state);
  return (
    <div>
      <div className={styles.status}>
        <span className={styles.statusText} role="status">
          <span className={styles.statusDot} data-state={status.state} aria-hidden />
          {label}
        </span>
        {status.state === "failed" && (
          <Button kind="ghost" onClick={() => void file.save()}>
            {t("retry")}
          </Button>
        )}
        <span className={styles.statusSpacer} />
        <span className={styles.statusHint}>{t("hint")}</span>
        <Button kind="ghost" onClick={done}>
          {t("done")}
        </Button>
      </div>
      {status.state === "conflict" && (
        <Notice
          tone="info"
          action={
            <>
              <Button
                kind="ghost"
                onClick={() => {
                  file.forget();
                  onDone(true);
                }}
              >
                {t("theirs")}
              </Button>
              <Button kind="primary" onClick={() => file.keepMine(status.theirs)}>
                {t("mine")}
              </Button>
            </>
          }
        >
          {`${t("conflict")}. ${t("conflictBody", { path })}`}
        </Notice>
      )}
      {titleAbove && (
        <div className={docClass("page")}>
          <h1>{titleAbove}</h1>
        </div>
      )}
      <BlockEditor
        doc={parsed.doc}
        label={t("editing", { title })}
        renderRaw={(raw) => <DocMarkdown source={raw} ctx={ctx} variant="page" />}
        pages={pages}
        linkTo={(p) => relativeLink(path, p.path)}
        at={at}
        onReady={(doc) => snapshot(parsed, doc)}
        onChange={(doc) => file.changed(serializeMarkdown(doc, parsed))}
        onEscape={done}
      />
    </div>
  );
}
