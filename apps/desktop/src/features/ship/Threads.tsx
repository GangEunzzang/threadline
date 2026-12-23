import type { FeatureView, Reaction, ReplyDraftView, ReviewThread, ThreadComment } from "@threadline/api-client";
import { Button, Icon, type IconName } from "@threadline/ui";
import { useState } from "react";
import { HOST_LABEL } from "../../shared/hosts";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { useDraftReply, usePrThreads, useThreadAction, useThreadToAgent } from "./api";
import { isLong, readable } from "./commentText";
import { Markdown } from "../../shared/Markdown";
import styles from "./Ship.module.css";

type Key =
  | "title" | "loading" | "empty" | "conversation" | "line" | "open" | "resolved" | "resolvedSome" | "on" | "reply" | "replyLabel" | "placeholder"
  | "send" | "sending" | "comment" | "more" | "less" | "toAgent" | "resolve" | "reopen" | "addReaction" | "cancel" | "draftReply" | "redraft" | "drafting" | "drafted" | "draftFailed" | "stop" | Reaction;

const text: Dict<Key> = {
  en: {
    title: "Review comments",
    loading: "Loading comments…",
    empty: "No comments yet.",
    conversation: "Conversation",
    line: "{path} · line {line}",
    open: "Open",
    resolved: "Resolved",
    resolvedSome: "{n} resolved",
    on: "on {host} · {ago}",
    reply: "Reply",
    replyLabel: "Reply to {who}",
    placeholder: "Reply on {host}…",
    send: "Send",
    sending: "Sending…",
    comment: "Comment",
    toAgent: "Ask agent to change it",
    resolve: "Resolve",
    reopen: "Reopen",
    addReaction: "Add reaction",
    more: "Show more",
    less: "Show less",
    cancel: "Cancel",
    draftReply: "Draft a reply",
    redraft: "Draft again",
    drafting: "{agent} is drafting a reply…",
    drafted: "{agent} drafted this · not sent. Edit it, then send.",
    draftFailed: "No draft: {why}",
    stop: "Stop",
    thumbs_up: "Thumbs up",
    thumbs_down: "Thumbs down",
    heart: "Heart",
    hooray: "Hooray",
    rocket: "Rocket",
    eyes: "Eyes",
  },
  ko: {
    title: "리뷰 의견",
    loading: "의견 불러오는 중…",
    empty: "아직 의견이 없어요.",
    conversation: "대화",
    line: "{path} · {line}행",
    open: "열림",
    resolved: "해결됨",
    resolvedSome: "해결된 대화 {n}개",
    on: "{host} · {ago}",
    reply: "답글",
    replyLabel: "{who}에게 답글",
    placeholder: "{host}에 답글…",
    send: "보내기",
    sending: "보내는 중…",
    comment: "의견",
    toAgent: "에이전트에게 수정 요청",
    resolve: "해결",
    reopen: "다시 열기",
    addReaction: "반응 추가",
    more: "더 보기",
    less: "접기",
    cancel: "취소",
    draftReply: "답글 초안 받기",
    redraft: "다시 받기",
    drafting: "{agent} 답글 초안 작성 중…",
    drafted: "{agent} 초안 · 보내지 않음. 고친 뒤 보내기",
    draftFailed: "초안 없음: {why}",
    stop: "멈추기",
    thumbs_up: "좋아요",
    thumbs_down: "싫어요",
    heart: "하트",
    hooray: "축하",
    rocket: "로켓",
    eyes: "눈",
  },
};

const ICON: Record<Reaction, IconName> = { thumbs_up: "thumbsUp", thumbs_down: "thumbsDown", heart: "heart", hooray: "hooray", rocket: "rocket", eyes: "eyes" };

function initials(name: string): string {
  return name.replace(/[^\p{L}\p{N}]/gu, "").slice(0, 2).toUpperCase() || "?";
}

type Act = ReturnType<typeof useThreadAction>;

function agentName(id: string): string {
  return id === "codex" ? "Codex" : "Claude Code";
}

function Comment({ c, host, reactions, act }: { c: ThreadComment; host: string; reactions: Reaction[]; act: Act }) {
  const t = useT(text);
  const [picking, setPicking] = useState(false);
  const [more, setMore] = useState(false);
  const body = readable(c.body);
  const long = isLong(body);
  const shown = c.reactions.filter((r) => reactions.includes(r.reaction));
  const react = (reaction: Reaction, on: boolean) => {
    setPicking(false);
    act.mutate({ kind: "react", comment: c.id, reaction, on });
  };
  return (
    <div className={styles.comment}>
      <span className={styles.avatar} aria-hidden="true">
        {initials(c.author)}
      </span>
      <div className={styles.commentMain}>
        <span className={styles.commentHead}>
          <b>{c.author}</b> <span className={styles.muted}>{t("on", { host, ago: c.at_ms ? ago(c.at_ms) : "" })}</span>
        </span>
        <div className={long && !more ? styles.commentFolded : styles.commentBody}>
          <Markdown text={body} />
        </div>
        {long && (
          <button className={styles.link} onClick={() => setMore(!more)}>
            {t(more ? "less" : "more")}
          </button>
        )}
        {reactions.length > 0 && (
          <span className={styles.reactions}>
            {shown.map((r) => (
              <button
                key={r.reaction}
                className={r.mine ? styles.reactionOn : styles.reaction}
                aria-pressed={r.mine}
                aria-label={`${t(r.reaction)} ${r.count}`}
                disabled={act.isPending}
                onClick={() => react(r.reaction, !r.mine)}
              >
                <Icon name={ICON[r.reaction]} size={12} />
                {r.count}
              </button>
            ))}
            {picking ? (
              <span className={styles.picker} role="group" aria-label={t("addReaction")}>
                {reactions.map((r) => (
                  <button key={r} className={styles.pick} aria-label={t(r)} title={t(r)} disabled={act.isPending} onClick={() => react(r, !shown.some((s) => s.reaction === r && s.mine))}>
                    <Icon name={ICON[r]} size={14} />
                  </button>
                ))}
                <button className={styles.pick} aria-label={t("cancel")} onClick={() => setPicking(false)}>
                  <Icon name="x" size={12} />
                </button>
              </span>
            ) : (
              <button className={styles.pick} aria-label={t("addReaction")} title={t("addReaction")} onClick={() => setPicking(true)}>
                <Icon name="plus" size={14} />
              </button>
            )}
          </span>
        )}
      </div>
    </div>
  );
}

type ThreadProps = {
  thread: ReviewThread;
  host: string;
  reactions: Reaction[];
  act: Act;
  toAgent: ReturnType<typeof useThreadToAgent>;
  drafter: ReturnType<typeof useDraftReply>;
  drafts: ReplyDraftView[];
  running: boolean;
};

function Thread({ thread, host, reactions, act, toAgent, drafter, drafts, running }: ThreadProps) {
  const t = useT(text);
  const [draft, setDraft] = useState("");
  const agentDraft = drafts.find((d) => d.thread === thread.id);
  const [taken, setTaken] = useState<number | null>(null);
  const sent = !!agentDraft && thread.comments.some((c) => c.body.trim() === agentDraft.text.trim());
  if (agentDraft && !agentDraft.running && agentDraft.ok && !sent && agentDraft.at_ms !== taken) {
    setTaken(agentDraft.at_ms);
    setDraft(agentDraft.text);
  }
  const fromAgent = !!agentDraft?.ok && !agentDraft.running && draft === agentDraft.text && draft !== "";
  const conversation = thread.path == null;
  const first = thread.comments[0];
  const sending = act.isPending && act.variables?.kind === "reply" && act.variables.thread === (conversation ? null : thread.id);
  const send = () => act.mutate({ kind: "reply", thread: conversation ? null : thread.id, body: draft }, { onSuccess: () => setDraft("") });
  const inputId = `reply-${thread.id}`;
  return (
    <div className={styles.thread}>
      <div className={styles.threadHead}>
        <Icon name={conversation ? "comment" : "docs"} size={13} color="var(--tl-muted)" />
        <span className={styles.threadWhere} data-selectable>
          {conversation ? t("conversation") : thread.line != null ? t("line", { path: thread.path ?? "", line: thread.line }) : thread.path}
        </span>
        {thread.resolvable && <span className={thread.resolved ? styles.badgeOk : styles.badgeOpen}>{t(thread.resolved ? "resolved" : "open")}</span>}
      </div>
      {thread.comments.map((c) => (
        <Comment key={c.id} c={c} host={host} reactions={reactions} act={act} />
      ))}
      <label className="tl-sr-only" htmlFor={inputId}>
        {t("replyLabel", { who: first?.author ?? "" })}
      </label>
      {fromAgent && agentDraft && <span className={styles.draftNote}>{t("drafted", { agent: agentName(agentDraft.agent) })}</span>}
      <textarea id={inputId} className={styles.replyInput} rows={fromAgent ? 4 : 2} value={draft} placeholder={t("placeholder", { host })} onChange={(e) => setDraft(e.target.value)} />
      {agentDraft && !agentDraft.running && !agentDraft.ok && <span className={styles.blockedNote}>{t("draftFailed", { why: agentDraft.text })}</span>}
      <div className={styles.threadActions}>
        <Button icon={<Icon name="reply" size={13} />} disabled={!draft.trim() || sending} onClick={send}>
          {sending ? t("sending") : conversation ? t("comment") : t("reply")}
        </Button>
        {thread.comments.length > 0 &&
          (agentDraft?.running ? (
            <>
              <span className={styles.drafting}>{t("drafting", { agent: agentName(agentDraft.agent) })}</span>
              <Button kind="ghost" icon={<Icon name="stop" size={12} />} disabled={drafter.isPending} onClick={() => drafter.mutate({ thread: thread.id, stop: true })}>
                {t("stop")}
              </Button>
            </>
          ) : (
            <Button icon={<Icon name="comment" size={13} />} disabled={drafter.isPending} onClick={() => drafter.mutate({ thread: thread.id })}>
              {t(agentDraft?.ok ? "redraft" : "draftReply")}
            </Button>
          ))}
        {!conversation && (
          <Button icon={<Icon name="agents" size={13} />} disabled={running || toAgent.isPending} onClick={() => toAgent.mutate(thread.id)}>
            {t("toAgent")}
          </Button>
        )}
        {thread.resolvable && (
          <Button kind="ghost" disabled={act.isPending} onClick={() => act.mutate({ kind: "resolve", thread: thread.id, resolved: !thread.resolved })}>
            {t(thread.resolved ? "reopen" : "resolve")}
          </Button>
        )}
      </div>
    </div>
  );
}

export function Threads({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const url = feature.shipped?.url ?? null;
  const threads = usePrThreads(repo, feature.id, url);
  const act = useThreadAction(repo, feature.id, url);
  const toAgent = useThreadToAgent(repo, feature.id);
  const drafter = useDraftReply(repo, feature.id);
  if (!url) return null;
  const data = threads.data;
  const host = data ? HOST_LABEL[data.host] : "";
  const list = data?.threads ?? [];
  const open = list.filter((th) => !th.resolved);
  const done = list.filter((th) => th.resolved);
  const running = !!feature.last_run?.running;
  const props = { host, reactions: data?.reactions ?? [], act, toAgent, drafter, drafts: feature.reply_drafts, running };
  return (
    <section className={styles.card} aria-label={t("title")}>
      <div className={styles.cardHead}>
        <h3 className={styles.cardTitle}>{t("title")}</h3>
        {data && <span className={styles.count}>{list.reduce((n, th) => n + th.comments.length, 0)}</span>}
      </div>
      {threads.isPending && <p className={styles.help}>{t("loading")}</p>}
      {threads.error && <Notice>{threads.error.message}</Notice>}
      {data && list.length === 0 && <p className={styles.help}>{t("empty")}</p>}
      {open.map((th) => (
        <Thread key={th.id} thread={th} {...props} />
      ))}
      {data && !list.some((th) => th.path == null) && (
        <Thread thread={{ id: "conversation", path: null, line: null, resolved: false, resolvable: false, comments: [] }} {...props} />
      )}
      {done.length > 0 && (
        <details className={styles.resolvedList}>
          <summary className={styles.fold}>
            <span className={styles.chevron}>
              <Icon name="down" size={12} />
            </span>
            {t("resolvedSome", { n: done.length })}
          </summary>
          {done.map((th) => (
            <Thread key={th.id} thread={th} {...props} />
          ))}
        </details>
      )}
      {act.error && <Notice onDismiss={() => act.reset()}>{act.error.message}</Notice>}
      {toAgent.error && <Notice onDismiss={() => toAgent.reset()}>{toAgent.error.message}</Notice>}
      {drafter.error && <Notice onDismiss={() => drafter.reset()}>{drafter.error.message}</Notice>}
    </section>
  );
}
