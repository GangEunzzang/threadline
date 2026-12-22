import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ConfluenceComment } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { relativeTime } from "../../../shared/time";
import styles from "./Comments.module.css";

const text: Dict<"title" | "none" | "onText" | "resolved" | "resolve" | "reopen" | "reply" | "replyTo" | "add" | "placeholder" | "send" | "sending" | "cancel" | "loading" | "someone" | "showResolved" | "hideResolved"> = {
  en: {
    title: "Comments",
    none: "No comments on this page yet.",
    onText: "On the text",
    resolved: "Resolved",
    resolve: "Resolve",
    reopen: "Reopen",
    reply: "Reply",
    replyTo: "Reply to {name}",
    add: "Add a comment",
    placeholder: "Write a comment. It is posted to Confluence under your name.",
    send: "Comment",
    sending: "Posting…",
    cancel: "Cancel",
    loading: "Reading comments…",
    someone: "Someone",
    showResolved: "Show {n} resolved",
    hideResolved: "Hide resolved",
  },
  ko: {
    title: "댓글",
    none: "아직 이 페이지에 댓글이 없어요.",
    onText: "본문에 단 댓글",
    resolved: "해결됨",
    resolve: "해결",
    reopen: "다시 열기",
    reply: "답글",
    replyTo: "{name} 님에게 답글",
    add: "댓글 추가",
    placeholder: "댓글을 써 주세요. 내 이름으로 Confluence에 게시돼요.",
    send: "댓글 달기",
    sending: "게시 중…",
    cancel: "취소",
    loading: "댓글을 읽는 중…",
    someone: "누군가",
    showResolved: "해결된 {n}개 보기",
    hideResolved: "해결된 댓글 숨기기",
  },
};

const initials = (name: string) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]?.toUpperCase() ?? "").join("") || "?";
const key = (repo: string, path: string) => ["confluence", "comments", repo, path] as const;

function Who({ name, when }: { name: string; when: string }) {
  const t = useT(text);
  const at = Date.parse(when);
  return (
    <span className={styles.who}>
      <span className={styles.avatar} aria-hidden>
        {initials(name)}
      </span>
      <span className={styles.name}>{name || t("someone")}</span>
      {Number.isFinite(at) && <time className={styles.when}>{relativeTime(at)}</time>}
    </span>
  );
}

function Box({ label, busy, onSend, onCancel }: { label: string; busy: boolean; onSend: (text: string) => void; onCancel?: () => void }) {
  const t = useT(text);
  const [value, setValue] = useState("");
  return (
    <form
      className={styles.box}
      onSubmit={(e) => {
        e.preventDefault();
        if (value.trim()) onSend(value);
      }}
    >
      <textarea className={styles.input} rows={2} aria-label={label} placeholder={t("placeholder")} value={value} autoFocus={!!onCancel} onChange={(e) => setValue(e.target.value)} />
      <span className={styles.boxFoot}>
        {onCancel && (
          <Button kind="ghost" onClick={onCancel}>
            {t("cancel")}
          </Button>
        )}
        <Button type="submit" kind="primary" disabled={busy || !value.trim()}>
          {busy ? t("sending") : t("send")}
        </Button>
      </span>
    </form>
  );
}

/** The comments on a Confluence page: read them, reply, and resolve the ones made on a piece of text. Each write is one explicit click. */
export function ConfluenceComments({ repo, path, version }: { repo: string; path: string; version: number }) {
  const t = useT(text);
  const client = useQueryClient();
  const got = useQuery({ queryKey: [...key(repo, path), version], queryFn: () => call("confluence.comments", { repo, path }), retry: false, staleTime: 30_000 });
  const put = (list: ConfluenceComment[]) => client.setQueryData([...key(repo, path), version], list);
  const add = useMutation({ mutationFn: (v: { text: string; reply_to?: string }) => call("confluence.comment", { repo, path, confirm: true, ...v }), onSuccess: put });
  const resolve = useMutation({ mutationFn: (v: { id: string; resolved: boolean }) => call("confluence.comment_resolve", { repo, path, confirm: true, ...v }), onSuccess: put });
  const [replying, setReplying] = useState<string | null>(null);
  const [showDone, setShowDone] = useState(false);
  const all = got.data ?? [];
  const done = all.filter((c) => c.resolved).length;
  const shown = all.filter((c) => showDone || !c.resolved);
  const error = got.error ?? add.error ?? resolve.error;
  return (
    <section className={styles.comments} aria-label={t("title")}>
      <h2 className={styles.title}>
        {t("title")}
        {all.length > 0 && <span className={styles.count}>{all.length - done}</span>}
        {done > 0 && (
          <button className={styles.textLink} onClick={() => setShowDone(!showDone)}>
            {showDone ? t("hideResolved") : t("showResolved", { n: done })}
          </button>
        )}
      </h2>
      {error && (
        <Notice
          onDismiss={() => {
            add.reset();
            resolve.reset();
          }}
        >
          {(error as Error).message}
        </Notice>
      )}
      {got.isPending && <p className={styles.empty}>{t("loading")}</p>}
      {got.data && shown.length === 0 && <p className={styles.empty}>{t("none")}</p>}
      <ul className={styles.list}>
        {shown.map((c) => (
          <li key={c.id} className={styles.thread} data-comment={c.id} data-resolved={c.resolved || undefined}>
            <div className={styles.head}>
              <Who name={c.author} when={c.created} />
              {c.resolved && (
                <span className={styles.done}>
                  <Icon name="check" size={12} />
                  {t("resolved")}
                </span>
              )}
            </div>
            {c.inline && c.quote && (
              <blockquote className={styles.quote} title={t("onText")}>
                {c.quote}
              </blockquote>
            )}
            <p className={styles.text}>{c.text}</p>
            {c.replies.map((r) => (
              <div key={r.id} className={styles.reply}>
                <Who name={r.author} when={r.created} />
                <p className={styles.text}>{r.text}</p>
              </div>
            ))}
            {replying === c.id ? (
              <Box label={t("replyTo", { name: c.author || t("someone") })} busy={add.isPending} onCancel={() => setReplying(null)} onSend={(value) => add.mutate({ text: value, reply_to: c.id }, { onSuccess: () => setReplying(null) })} />
            ) : (
              <span className={styles.actions}>
                <button className={styles.action} onClick={() => setReplying(c.id)}>
                  <Icon name="reply" size={12} />
                  {t("reply")}
                </button>
                {c.inline && (
                  <button className={styles.action} disabled={resolve.isPending} onClick={() => resolve.mutate({ id: c.id, resolved: !c.resolved })}>
                    <Icon name={c.resolved ? "undo" : "check"} size={12} />
                    {c.resolved ? t("reopen") : t("resolve")}
                  </button>
                )}
              </span>
            )}
          </li>
        ))}
      </ul>
      {replying === null && <Box key={all.length} label={t("add")} busy={add.isPending} onSend={(value) => add.mutate({ text: value })} />}
    </section>
  );
}
