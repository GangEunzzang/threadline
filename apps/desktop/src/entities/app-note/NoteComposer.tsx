import type { NoteAnchor } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { anchorLabel, composerPlace, type Place } from "./model";
import { Placed } from "./Placed";
import styles from "./AppNotes.module.css";

const text: Dict<"label" | "placeholder" | "add" | "adding" | "cancel" | "hint"> = {
  en: {
    label: "Note for {element}",
    placeholder: "What should change here?",
    add: "Add note",
    adding: "Adding…",
    cancel: "Cancel",
    hint: "↵ to add · Esc to cancel",
  },
  ko: {
    label: "{element}에 남기는 메모",
    placeholder: "여기서 무엇을 바꿀까요?",
    add: "메모 추가",
    adding: "추가하는 중…",
    cancel: "취소",
    hint: "↵ 추가 · Esc 취소",
  },
};

/** The box that opens beside a clicked element to write its note. */
export function NoteComposer({ anchor, at, busy, onAdd, onCancel }: { anchor: NoteAnchor; at: Place; busy: boolean; onAdd: (text: string) => void; onCancel: () => void }) {
  const t = useT(text);
  const [draft, setDraft] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => field.current?.focus(), [anchor.selector]);
  const place = composerPlace(at);
  const submit = (e?: FormEvent) => {
    e?.preventDefault();
    if (draft.trim() && !busy) onAdd(draft.trim());
  };
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onCancel();
    } else if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) submit(e);
  };
  const label = anchorLabel(anchor);
  return (
    <Placed className={styles.composer} vars={{ left: `${place.left}%`, top: place.top === null ? "auto" : `${place.top}%`, bottom: place.bottom === null ? "auto" : `${place.bottom}%` }}>
      <form onSubmit={submit} className={styles.composerForm} aria-label={t("label", { element: label })}>
        <div className={styles.composerTarget}>
          <span className={styles.selector}>{label}</span>
          {anchor.component && <span className={styles.component}>{anchor.component}</span>}
        </div>
        <textarea ref={field} className={styles.field} rows={3} value={draft} placeholder={t("placeholder")} aria-label={t("label", { element: label })} onChange={(e) => setDraft(e.target.value)} onKeyDown={onKey} />
        <div className={styles.composerFoot}>
          <span className={styles.hint}>{t("hint")}</span>
          <Button kind="ghost" onClick={onCancel}>
            {t("cancel")}
          </Button>
          <Button kind="primary" type="submit" disabled={!draft.trim() || busy}>
            {busy ? t("adding") : t("add")}
          </Button>
        </div>
      </form>
    </Placed>
  );
}
