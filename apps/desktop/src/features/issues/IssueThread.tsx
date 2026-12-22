import { useQueryClient } from "@tanstack/react-query";
import { call, type LinearComment, type LinearEvent, type LinearIssue, type LinearIssuePage, type LinearView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type T as Translate } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago } from "../../shared/time";
import { useDraft } from "../../shared/useDraft";
import styles from "./Issues.module.css";
import { Avatar } from "../../entities/linear";
import { labelOf } from "./model";
import { useParts } from "./parts";
import { text, type Key } from "./text";

type T = Translate<Key>;

function stamp(): number {
  return Date.now();
}

/** One line of history in words. */
export function eventLine(view: LinearView, event: LinearEvent, t: T): string {
  const who = view.people.find((p) => p.id === event.actor)?.name ?? t("someone");
  const states = view.teams.flatMap((x) => x.states);
  const state = (id: string | null) => states.find((s) => s.id === id)?.name ?? "";
  const person = (id: string | null) => view.people.find((p) => p.id === id)?.name ?? t("someone");
  const c = event.change;
  switch (c.kind) {
    case "state":
      return c.from ? t("evState", { who, from: state(c.from), to: state(c.to) }) : t("evStateTo", { who, to: state(c.to) });
    case "assignee":
      return c.to ? t("evAssigned", { who, to: person(c.to) }) : t("evUnassigned", { who });
    case "priority":
      return t("evPriority", { who, to: t(`p${(c.to ?? 0) as 0 | 1 | 2 | 3 | 4}`) });
    case "title":
      return t("evTitle", { who, to: c.to ?? "" });
    case "estimate":
      return t("evEstimate", { who, to: c.to == null ? t("noEstimate") : t("points", { n: c.to }) });
    case "cycle": {
      const cycle = view.teams.flatMap((x) => x.cycles).find((x) => x.id === c.to);
      return t("evCycle", { who, to: cycle ? (cycle.name ?? t("cycleN", { n: cycle.number })) : t("noCycle") });
    }
    case "project":
      return t("evProject", { who, to: view.projects.find((p) => p.id === c.to)?.name ?? t("noProject") });
    case "labels": {
      const names = (ids: string[]) => ids.map((l) => labelOf(view, l)?.name ?? l).join(", ");
      return c.added.length ? t("evLabelsAdded", { who, labels: names(c.added) }) : t("evLabelsRemoved", { who, labels: names(c.removed) });
    }
    default:
      return t("evDescription", { who });
  }
}

function Composer({ value, onChange, onSend, placeholder, action, busy, onCancel, autoFocus }: { value: string; onChange: (v: string) => void; onSend: () => void; placeholder: string; action: string; busy?: boolean; onCancel?: () => void; autoFocus?: boolean }) {
  const t = useT(text);
  return (
    <div className={styles.composer}>
      <textarea
        className={styles.composerInput}
        value={value}
        rows={3}
        placeholder={placeholder}
        aria-label={placeholder}
        autoFocus={autoFocus}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && value.trim()) {
            e.preventDefault();
            onSend();
          } else if (e.key === "Escape" && onCancel) {
            e.stopPropagation();
            onCancel();
          }
        }}
      />
      <div className={styles.composerFoot}>
        {onCancel && (
          <Button kind="ghost" onClick={onCancel}>
            {t("cancel")}
          </Button>
        )}
        <Button disabled={busy || !value.trim()} onClick={onSend}>
          {action}
        </Button>
      </div>
    </div>
  );
}

/** What happened to the issue and what people said, oldest first, with a box to answer. */
export function IssueThread({ repo, view, issue, page }: { repo: string; view: LinearView; issue: LinearIssue; page: LinearIssuePage }) {
  const t = useT(text);
  const { Rendered } = useParts();
  const client = useQueryClient();
  const me = view.workspace?.me ?? null;
  const [draft, setDraft, clearDraft] = useDraft(`linear.comment.${issue.id}`);
  const [replyTo, setReplyTo] = useState<string | null>(null);
  const [reply, setReply] = useState("");
  const [editing, setEditing] = useState<{ id: string; body: string } | null>(null);
  const [deleting, setDeleting] = useState<LinearComment | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [seq, setSeq] = useState(0);

  const setPage = (fn: (p: LinearIssuePage) => LinearIssuePage) => client.setQueryData<LinearIssuePage>(keys.linearIssue(issue.id), (p) => (p ? fn(p) : p));

  const send = (body: string, parent: string | null) => {
    const temp: LinearComment = { id: `sending-${seq}`, body, user: me, parent, url: "", created_ms: stamp(), edited_ms: null };
    setSeq(seq + 1);
    setError(null);
    setPage((p) => ({ ...p, comments: [...p.comments, temp] }));
    if (parent) {
      setReply("");
      setReplyTo(null);
    } else clearDraft();
    call("linear.comment", { issue: issue.id, body, parent: parent ?? undefined }).then(
      (saved) => setPage((p) => ({ ...p, comments: p.comments.map((c) => (c.id === temp.id ? saved : c)) })),
      (e: Error) => {
        setPage((p) => ({ ...p, comments: p.comments.filter((c) => c.id !== temp.id) }));
        if (parent) {
          setReplyTo(parent);
          setReply(body);
        } else setDraft(body);
        setError(t("commentFailed", { message: e.message }));
      },
    );
  };

  const saveEdit = () => {
    if (!editing) return;
    const { id, body } = editing;
    const before = page.comments.find((c) => c.id === id);
    if (!before || !body.trim() || body === before.body) return setEditing(null);
    setEditing(null);
    setError(null);
    setPage((p) => ({ ...p, comments: p.comments.map((c) => (c.id === id ? { ...c, body, edited_ms: stamp() } : c)) }));
    call("linear.comment_edit", { id, body }).then(
      (saved) => setPage((p) => ({ ...p, comments: p.comments.map((c) => (c.id === id ? saved : c)) })),
      (e: Error) => {
        setPage((p) => ({ ...p, comments: p.comments.map((c) => (c.id === id ? before : c)) }));
        setEditing({ id, body });
        setError(t("changeFailed", { message: e.message }));
      },
    );
  };

  const remove = (comment: LinearComment) => {
    const before = page.comments;
    setDeleting(null);
    setPage((p) => ({ ...p, comments: p.comments.filter((c) => c.id !== comment.id && c.parent !== comment.id) }));
    call("linear.comment_delete", { id: comment.id }).catch((e: Error) => {
      setPage((p) => ({ ...p, comments: before }));
      setError(t("changeFailed", { message: e.message }));
    });
  };

  const roots = page.comments.filter((c) => !c.parent || !page.comments.some((x) => x.id === c.parent));
  const items = [...page.events.map((e) => ({ at: e.at_ms, event: e, comment: null as LinearComment | null })), ...roots.map((c) => ({ at: c.created_ms, event: null as LinearEvent | null, comment: c }))].sort((a, b) => a.at - b.at);

  const one = (c: LinearComment, nested: boolean) => {
    const person = view.people.find((p) => p.id === c.user);
    const sending = c.id.startsWith("sending-");
    const mine = !!me && c.user === me && !sending;
    return (
      <div key={c.id} className={nested ? styles.replyItem : styles.commentItem} data-comment={c.id}>
        <div className={styles.commentHead}>
          <Avatar person={person} />
          <span className={styles.commentWho}>{person?.name ?? t("someone")}</span>
          <span className={styles.commentWhen}>{sending ? t("sending") : ago(c.created_ms)}</span>
          {c.edited_ms && !sending && <span className={styles.commentWhen}>{t("editedMark")}</span>}
          <span className={styles.grow} />
          {!sending && !nested && (
            <button type="button" className={styles.commentAction} onClick={() => setReplyTo(c.id)}>
              {t("reply")}
            </button>
          )}
          {mine && (
            <>
              <button type="button" className={styles.commentAction} onClick={() => setEditing({ id: c.id, body: c.body })}>
                {t("edit")}
              </button>
              <button type="button" className={styles.commentAction} onClick={() => setDeleting(c)}>
                {t("delete")}
              </button>
            </>
          )}
        </div>
        {editing?.id === c.id ? (
          <Composer value={editing.body} onChange={(body) => setEditing({ id: c.id, body })} onSend={saveEdit} placeholder={t("comment")} action={t("save")} onCancel={() => setEditing(null)} autoFocus />
        ) : (
          <div className={styles.commentBody}>
            <Rendered repo={repo} source={c.body} />
          </div>
        )}
      </div>
    );
  };

  return (
    <section className={styles.thread} aria-label={t("activity")}>
      <h2 className={styles.sectionTitle}>{t("activity")}</h2>
      <div className={styles.timeline}>
        {items.map((item) =>
          item.event ? (
            <p key={item.event.id} className={styles.eventLine}>
              <span className={styles.eventDot} aria-hidden />
              <span className={styles.eventText}>{eventLine(view, item.event, t)}</span>
              <span className={styles.commentWhen}>{ago(item.event.at_ms)}</span>
            </p>
          ) : item.comment ? (
            <article key={item.comment.id} className={styles.comment}>
              {one(item.comment, false)}
              {page.comments.filter((c) => c.parent === item.comment?.id).map((c) => one(c, true))}
              {replyTo === item.comment.id && (
                <div className={styles.replyItem}>
                  <Composer value={reply} onChange={setReply} onSend={() => send(reply.trim(), item.comment?.id ?? null)} placeholder={t("replyPlaceholder")} action={t("reply")} onCancel={() => setReplyTo(null)} autoFocus />
                </div>
              )}
            </article>
          ) : null,
        )}
      </div>
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      <Composer value={draft} onChange={setDraft} onSend={() => send(draft.trim(), null)} placeholder={t("commentPlaceholder")} action={t("comment")} />
      {deleting && (
        <ConfirmDialog title={t("deleteCommentTitle")} action={t("delete")} danger onConfirm={() => remove(deleting)} onClose={() => setDeleting(null)}>
          {t("deleteCommentBody")}
        </ConfirmDialog>
      )}
    </section>
  );
}
