import { call, type LinearIssue } from "@threadline/api-client";
import { Suspense, useEffect, useState, type ComponentType } from "react";
import { useT } from "../../shared/i18n";
import styles from "./Issues.module.css";
import { text } from "./text";

/** The editor the app hands in: the docs block editor over a piece of Markdown. */
export type EditorProps = { repo: string; source: string; label: string; onChange: (markdown: string) => void; onEscape?: () => void };

type Status = { state: "idle" | "saved" | "unsaved" | "saving" } | { state: "failed"; message: string };

const SAVE_AFTER_MS = 800;
const draftKey = (id: string) => `threadline.linear.description.${id}`;

/** Sends the latest text to Linear shortly after it stops changing, one request at a time, and keeps a draft on this Mac until Linear has it. */
function saver(id: string, saved: string, first: string, tell: (s: Status) => void, onSaved: (text: string) => void) {
  const s = { saved, latest: first, timer: 0, busy: false, gone: false };
  const say = (status: Status) => {
    if (!s.gone) tell(status);
  };
  const save = async (): Promise<void> => {
    window.clearTimeout(s.timer);
    if (s.busy || s.latest === s.saved) return;
    s.busy = true;
    const sending = s.latest;
    say({ state: "saving" });
    try {
      await call("linear.update", { id, patch: { description: sending } });
      s.busy = false;
      s.saved = sending;
      if (s.latest === sending) localStorage.removeItem(draftKey(id));
      onSaved(sending);
      if (s.latest !== sending) return save();
      say({ state: "saved" });
    } catch (e) {
      s.busy = false;
      say({ state: "failed", message: e instanceof Error ? e.message : String(e) });
    }
  };
  return {
    save,
    changed: (next: string) => {
      if (next === s.latest) return;
      s.latest = next;
      window.clearTimeout(s.timer);
      if (next === s.saved) {
        localStorage.removeItem(draftKey(id));
        return say({ state: "saved" });
      }
      localStorage.setItem(draftKey(id), next);
      say({ state: "unsaved" });
      s.timer = window.setTimeout(() => void save(), SAVE_AFTER_MS);
    },
    start: () => {
      s.gone = false;
      if (s.latest !== s.saved) s.timer = window.setTimeout(() => void save(), 0);
    },
    stop: () => {
      s.gone = true;
      void save();
    },
  };
}

/** An issue's description, edited in place like a Linear document and written to Linear as you type. */
export function IssueDescription({ repo, issue, source, Editor, onSaved }: { repo: string; issue: LinearIssue; source: string; Editor: ComponentType<EditorProps>; onSaved: (text: string) => void }) {
  const t = useT(text);
  const [first] = useState(() => localStorage.getItem(draftKey(issue.id)) ?? source);
  const [status, setStatus] = useState<Status>({ state: first !== source ? "unsaved" : "idle" });
  const [file] = useState(() => saver(issue.id, source, first, setStatus, onSaved));
  useEffect(() => {
    file.start();
    return () => file.stop();
  }, [file]);
  return (
    <section className={styles.description} aria-label={t("description")}>
      <Suspense fallback={<span className={styles.bone} />}>
        <Editor repo={repo} source={first} label={t("editDescription", { key: issue.key })} onChange={file.changed} />
      </Suspense>
      {status.state !== "idle" && (
        <p className={styles.saveLine} role="status" data-state={status.state}>
          <span className={styles.saveDot} aria-hidden />
          {status.state === "failed" ? t("notSaved", { message: status.message }) : t(status.state)}
          {status.state === "failed" && (
            <button type="button" className={styles.linkButton} onClick={() => void file.save()}>
              {t("retry")}
            </button>
          )}
        </p>
      )}
    </section>
  );
}
