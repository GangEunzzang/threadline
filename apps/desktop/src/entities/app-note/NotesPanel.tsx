import type { AppNote, FeatureId } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { BlockerCards } from "../blocker";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useAppNotes, useNoteAction, useNoteShot } from "./api";
import { anchorLabel, groupNotes } from "./model";
import styles from "./AppNotes.module.css";

const text: Dict<
  | "title" | "emptyOn" | "emptyOff" | "send" | "sendOne" | "sending" | "sentHead" | "resolvedHead" | "showResolved" | "hideResolved"
  | "resolve" | "reopen" | "remove" | "sendAgain" | "shotAlt" | "noteLabel" | "otherPage" | "sentNote" | "count"
> = {
  en: {
    title: "Notes",
    emptyOn: "Click any element of the app to pin a note to it.",
    emptyOff: "Turn on Annotate, click an element of your app and write what should change. Notes go to the agent together.",
    send: "Send {n} notes to the agent",
    sendOne: "Send 1 note to the agent",
    sending: "Sending…",
    sentHead: "Sent to the agent",
    resolvedHead: "Resolved",
    showResolved: "Show {n} resolved",
    hideResolved: "Hide resolved",
    resolve: "Resolve note {n}",
    reopen: "Reopen note {n}",
    remove: "Delete note {n}",
    sendAgain: "Send note {n} again",
    shotAlt: "The element note {n} is about",
    noteLabel: "Note {n}",
    otherPage: "On {page}",
    sentNote: "Sent {n} to the agent. It marks each one resolved as it finishes.",
    count: "{n} waiting",
  },
  ko: {
    title: "메모",
    emptyOn: "앱에서 아무 요소나 눌러 메모를 남기세요.",
    emptyOff: "메모 모드를 켜고 앱의 요소를 누른 뒤 바꿀 내용을 적으세요. 메모는 한 번에 에이전트에게 전달돼요.",
    send: "메모 {n}개 에이전트에게 보내기",
    sendOne: "메모 1개 에이전트에게 보내기",
    sending: "보내는 중…",
    sentHead: "에이전트에게 보냄",
    resolvedHead: "해결됨",
    showResolved: "해결된 {n}개 보기",
    hideResolved: "해결된 메모 숨기기",
    resolve: "{n}번 메모 해결",
    reopen: "{n}번 메모 다시 열기",
    remove: "{n}번 메모 삭제",
    sendAgain: "{n}번 메모 다시 보내기",
    shotAlt: "{n}번 메모가 가리키는 요소",
    noteLabel: "{n}번 메모",
    otherPage: "{page} 페이지",
    sentNote: "에이전트에게 {n}개 보냄. 끝내는 대로 하나씩 해결로 표시돼요.",
    count: "{n}개 대기",
  },
};

function pathOf(url: string) {
  try {
    const u = new URL(url);
    return u.pathname + u.search;
  } catch {
    return url;
  }
}

function Row({ repo, id, note, selected, here, onSelect, busy, act }: { repo: string; id: FeatureId; note: AppNote; selected: boolean; here: string | null; onSelect: (n: number) => void; busy: boolean; act: ReturnType<typeof useNoteAction>["mutate"] }) {
  const t = useT(text);
  const shot = useNoteShot(repo, id, note.id, !!note.shot);
  const resolved = note.resolved_ms !== null;
  const sent = note.sent_ms !== null;
  const page = pathOf(note.anchor.url);
  return (
    <li className={`${styles.row} ${selected ? styles.rowOn : ""}`} data-note={note.id}>
      <button type="button" className={styles.rowMain} aria-label={t("noteLabel", { n: note.id })} aria-current={selected || undefined} onClick={() => onSelect(note.id)}>
        <span className={resolved ? styles.badgeDone : sent ? styles.badgeSent : styles.badge} aria-hidden>
          {resolved ? <Icon name="check" size={10} /> : note.id}
        </span>
        <span className={styles.rowText}>
          <span className={resolved ? styles.noteDone : styles.note}>{note.text}</span>
          <span className={styles.meta}>
            <span className={styles.selector}>{anchorLabel(note.anchor)}</span>
            {note.anchor.source && <span className={styles.source}>{note.anchor.source}</span>}
            {here !== null && here !== page && <span className={styles.page}>{t("otherPage", { page })}</span>}
          </span>
        </span>
        {shot.data && <img className={styles.thumb} src={shot.data} alt={t("shotAlt", { n: note.id })} draggable={false} />}
      </button>
      <span className={styles.rowActions}>
        {sent && !resolved && (
          <button type="button" className={styles.act} aria-label={t("sendAgain", { n: note.id })} title={t("sendAgain", { n: note.id })} disabled={busy} onClick={() => act({ do: "send", notes: [note.id] })}>
            <Icon name="send" size={13} />
          </button>
        )}
        <button
          type="button"
          className={styles.act}
          aria-label={t(resolved ? "reopen" : "resolve", { n: note.id })}
          title={t(resolved ? "reopen" : "resolve", { n: note.id })}
          disabled={busy}
          onClick={() => act({ do: "resolve", note: note.id, resolved: !resolved })}
        >
          <Icon name={resolved ? "undo" : "check"} size={13} />
        </button>
        <button type="button" className={styles.act} aria-label={t("remove", { n: note.id })} title={t("remove", { n: note.id })} disabled={busy} onClick={() => act({ do: "remove", note: note.id })}>
          <Icon name="trash" size={13} />
        </button>
      </span>
    </li>
  );
}

/** The side list of a feature's notes on its running app, with the button that sends them to the agent. */
export function NotesPanel({ repo, id, annotating, selected, onSelect, page }: { repo: string; id: FeatureId; annotating: boolean; selected: number | null; onSelect: (n: number) => void; page: string | null }) {
  const t = useT(text);
  const notes = useAppNotes(repo, id);
  const action = useNoteAction(repo, id);
  const [showResolved, setShowResolved] = useState(false);
  const [sentCount, setSentCount] = useState<number | null>(null);
  const g = groupNotes(notes.data?.notes ?? []);
  const here = page ? pathOf(page) : null;
  const send = () => {
    const n = g.open.length;
    action.mutate({ do: "send" }, { onSuccess: () => setSentCount(n) });
  };
  const sending = action.isPending && action.variables?.do === "send";
  const failed = action.error && action.variables?.do === "send" ? action.error.message : null;
  const rows = (list: AppNote[]) => list.map((n) => <Row key={n.id} repo={repo} id={id} note={n} selected={selected === n.id} here={here} onSelect={onSelect} busy={action.isPending} act={action.mutate} />);
  const none = g.open.length + g.sent.length + g.resolved.length === 0;
  return (
    <aside className={styles.panel} aria-label={t("title")}>
      <div className={styles.head}>
        <h3 className={styles.title}>{t("title")}</h3>
        {g.open.length > 0 && <span className={styles.count}>{t("count", { n: g.open.length })}</span>}
      </div>
      {none && <p className={styles.empty}>{annotating ? t("emptyOn") : t("emptyOff")}</p>}
      {g.open.length > 0 && <ol className={styles.rows}>{rows(g.open)}</ol>}
      {g.open.length > 0 && (
        <Button kind="primary" icon={<Icon name="send" size={12} />} className={styles.send} disabled={action.isPending} onClick={send}>
          {sending ? t("sending") : g.open.length === 1 ? t("sendOne") : t("send", { n: g.open.length })}
        </Button>
      )}
      {sentCount !== null && !action.error && (
        <Notice tone="info" onDismiss={() => setSentCount(null)}>
          {t("sentNote", { n: sentCount })}
        </Notice>
      )}
      {action.error && <Notice onDismiss={() => action.reset()}>{action.error.message}</Notice>}
      {failed && <BlockerCards repo={repo} text={failed} feature={id} onRetry={send} />}
      {g.sent.length > 0 && (
        <>
          <h4 className={styles.groupHead}>{t("sentHead")}</h4>
          <ol className={styles.rows}>{rows(g.sent)}</ol>
        </>
      )}
      {g.resolved.length > 0 && (
        <>
          <button type="button" className={styles.toggle} aria-expanded={showResolved} onClick={() => setShowResolved(!showResolved)}>
            <Icon name={showResolved ? "down" : "chev"} size={12} />
            {showResolved ? t("hideResolved") : t("showResolved", { n: g.resolved.length })}
          </button>
          {showResolved && <ol className={styles.rows}>{rows(g.resolved)}</ol>}
        </>
      )}
    </aside>
  );
}
