import type { QueuedMessage } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import styles from "./Composer.module.css";

const text: Dict<
  | "list" | "count" | "countOne" | "waits" | "notSent" | "sendNow" | "steerTitle" | "stopTitle" | "sendTitle" | "edit" | "editing" | "save" | "cancel"
  | "remove" | "up" | "down" | "option" | "files" | "filesOne" | "reorderHint"
> = {
  en: {
    list: "Queued messages",
    count: "{n} queued",
    countOne: "1 queued",
    waits: "Goes out when {agent} finishes",
    notSent: "Not sent yet",
    sendNow: "Send now",
    steerTitle: "Sends to {agent} now, while it works",
    stopTitle: "Stops {agent} and sends these as the next turn",
    sendTitle: "Sends these to {agent} now",
    edit: "Edit",
    editing: "Edit queued message",
    save: "Save",
    cancel: "Cancel",
    remove: "Remove",
    up: "Move up",
    down: "Move down",
    option: "Option {key}",
    files: "{n} files",
    filesOne: "1 file",
    reorderHint: "⌥↑ or ⌥↓ moves it",
  },
  ko: {
    list: "대기 중인 메시지",
    count: "{n}개 대기 중",
    countOne: "1개 대기 중",
    waits: "{agent} 작업 후 전송",
    notSent: "보내지 않음",
    sendNow: "지금 보내기",
    steerTitle: "{agent} 작업 중에 바로 전송",
    stopTitle: "{agent} 중지 후 다음 차례로 전송",
    sendTitle: "{agent}에게 지금 전송",
    edit: "편집",
    editing: "대기 중인 메시지 편집",
    save: "저장",
    cancel: "취소",
    remove: "삭제",
    up: "위로",
    down: "아래로",
    option: "시안 {key}",
    files: "파일 {n}개",
    filesOne: "파일 1개",
    reorderHint: "⌥↑, ⌥↓로 순서 바꾸기",
  },
};

export type QueueActions = {
  edit: (seq: number, text: string) => Promise<unknown>;
  remove: (seq: number) => void;
  reorder: (seqs: number[]) => void;
  sendNow: () => void;
  busy: boolean;
};

function Row({ q, index, total, onMove, actions }: { q: QueuedMessage; index: number; total: number; onMove: (from: number, to: number) => void; actions: QueueActions }) {
  const t = useT(text);
  const [draft, setDraft] = useState<string | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const editing = draft !== null;
  useEffect(() => {
    if (editing) input.current?.focus();
  }, [editing]);

  const save = () => {
    const next = draft?.trim();
    if (!next) return;
    if (next === q.text) return setDraft(null);
    void actions.edit(q.seq, next).then(() => setDraft(null)).catch(() => undefined);
  };
  const onRowKey = (e: KeyboardEvent<HTMLLIElement>) => {
    if (!e.altKey || draft !== null) return;
    if (e.key === "ArrowUp" && index > 0) {
      e.preventDefault();
      onMove(index, index - 1);
    } else if (e.key === "ArrowDown" && index < total - 1) {
      e.preventDefault();
      onMove(index, index + 1);
    }
  };

  return (
    <li className={styles.queueRow} tabIndex={-1} onKeyDown={onRowKey} title={draft === null ? t("reorderHint") : undefined}>
      {draft === null ? (
        <>
          <span className={styles.queueText} title={q.text}>
            {q.text}
          </span>
          <span className={styles.queueTags}>
            {q.target && <span className={styles.tag}>{t("option", { key: q.target.key })}</span>}
            {q.attachments.length > 0 && <span className={styles.tag}>{t.plural(q.attachments.length, "filesOne", "files")}</span>}
          </span>
          <span className={styles.queueButtons}>
            <button type="button" className={styles.iconButton} aria-label={t("up")} title={t("up")} disabled={index === 0 || actions.busy} onClick={() => onMove(index, index - 1)}>
              <span className={styles.flip}>
                <Icon name="down" size={12} />
              </span>
            </button>
            <button type="button" className={styles.iconButton} aria-label={t("down")} title={t("down")} disabled={index === total - 1 || actions.busy} onClick={() => onMove(index, index + 1)}>
              <Icon name="down" size={12} />
            </button>
            <button type="button" className={styles.iconButton} aria-label={t("edit")} title={t("edit")} onClick={() => setDraft(q.text)}>
              <Icon name="edit" size={12} />
            </button>
            <button type="button" className={styles.iconButton} aria-label={t("remove")} title={t("remove")} disabled={actions.busy} onClick={() => actions.remove(q.seq)}>
              <Icon name="x" size={12} />
            </button>
          </span>
        </>
      ) : (
        <div className={styles.queueEdit}>
          <textarea
            ref={input}
            className={styles.queueInput}
            aria-label={t("editing")}
            rows={2}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (isSendKey(e)) {
                e.preventDefault();
                save();
              } else if (e.key === "Escape" && !e.nativeEvent.isComposing) {
                e.preventDefault();
                e.stopPropagation();
                setDraft(null);
              }
            }}
          />
          <span className={styles.queueButtons}>
            <button type="button" className={styles.textButton} onClick={() => setDraft(null)}>
              {t("cancel")}
            </button>
            <button type="button" className={styles.textButtonStrong} onClick={save} disabled={!draft.trim() || actions.busy}>
              {t("save")}
            </button>
          </span>
        </div>
      )}
    </li>
  );
}

export function QueuePanel({ queued, running, live, agent, actions }: { queued: QueuedMessage[]; running: boolean; live: boolean; agent: string; actions: QueueActions }) {
  const t = useT(text);
  const list = useRef<HTMLUListElement>(null);
  if (queued.length === 0) return null;
  const plain = queued.every((q) => q.attachments.length === 0 && !q.target);
  const title = !running ? t("sendTitle", { agent }) : live && plain ? t("steerTitle", { agent }) : t("stopTitle", { agent });
  const move = (from: number, to: number) => {
    const seqs = queued.map((q) => q.seq);
    const [moved] = seqs.splice(from, 1);
    if (moved === undefined) return;
    seqs.splice(to, 0, moved);
    actions.reorder(seqs);
    requestAnimationFrame(() => (list.current?.children[to] as HTMLElement | undefined)?.focus());
  };
  return (
    <section className={styles.queue} aria-label={t("list")}>
      <header className={styles.queueHead}>
        <span className={styles.queueCount}>{t.plural(queued.length, "countOne", "count")}</span>
        <span className={styles.queueWhen}>{running ? t("waits", { agent }) : t("notSent")}</span>
        <button type="button" className={styles.textButtonStrong} title={title} onClick={actions.sendNow} disabled={actions.busy}>
          {t("sendNow")}
        </button>
      </header>
      <ul ref={list} className={styles.queueList}>
        {queued.map((q, i) => (
          <Row key={q.seq} q={q} index={i} total={queued.length} onMove={move} actions={actions} />
        ))}
      </ul>
    </section>
  );
}
