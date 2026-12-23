import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { FeatureView, QuestionView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { call } from "./api";
import { Checks } from "./Checks";
import { duration, useT, type Dict } from "./i18n";
import { agentLabel, chatRows, needOf, toneOf, type Row } from "./model";
import { NeedCard } from "./NeedCard";
import { href, type View } from "./route";
import styles from "./Feature.module.css";
import ui from "./ui.module.css";

const END = { finished: "endOk", failed: "endFailed", stopped: "endStopped", interrupted: "endInterrupted", unknown: "endEnded" } as const;

const text: Dict<
  | "back" | "chat" | "spec" | "checks" | "working" | "you" | "bad" | "ok" | "idle" | "message" | "messageAgent" | "send" | "stop" | "stopping"
  | "loading" | "loadFailed" | "retry" | "notFound" | "step" | "steps" | "refused" | "allowOnce" | "always" | "allowedOnce" | "allowedAlways" | "endOk"
  | "endFailed" | "endStopped" | "endInterrupted" | "endEnded" | "cost" | "queued" | "sendQueued" | "noSpec" | "approved" | "answered" | "empty" | "agent"
  | "specApproved" | "checksPassed" | "checksFailed" | "screenPassed" | "screenFailed" | "merged" | "prOpened" | "prMerged" | "prClosed" | "cleared" | "limit"
  | "seeChecks"
> = {
  en: {
    back: "Back",
    chat: "Chat",
    spec: "Spec",
    checks: "Checks",
    working: "{agent} · working",
    you: "Needs you",
    bad: "Failed",
    ok: "Shipped",
    idle: "Idle",
    message: "Message",
    messageAgent: "Message {agent}…",
    send: "Send",
    stop: "Stop",
    stopping: "Stopping…",
    loading: "Loading…",
    loadFailed: "Couldn’t load this feature.",
    retry: "Try again",
    notFound: "This feature isn’t on the Mac anymore.",
    step: "{n} step · {last}",
    steps: "{n} steps · {last}",
    refused: "{agent} wants to run",
    allowOnce: "Allow once",
    always: "Always",
    allowedOnce: "Allowed once",
    allowedAlways: "Always allowed",
    endOk: "Done in {time}",
    endFailed: "Run failed after {time}",
    endStopped: "You stopped it after {time}",
    endInterrupted: "Threadline stopped it after {time}",
    endEnded: "Run ended early after {time}",
    cost: " · ${cost}",
    queued: "Waiting to send",
    sendQueued: "Send now",
    noSpec: "No spec yet.",
    approved: "Approved",
    answered: "Answered: {answer}",
    empty: "Say what to build, or answer the agent.",
    agent: "Agent",
    specApproved: "Spec approved.",
    checksPassed: "Checks passed · {command}",
    checksFailed: "Checks failed · {command}",
    screenPassed: "Screen check passed · {name} · {passed} of {total}",
    screenFailed: "Screen check failed · {name} · {passed} of {total}",
    merged: "Merged into {target}.",
    prOpened: "Pull request opened against {target}.",
    prMerged: "Pull request merged.",
    prClosed: "Pull request closed without merging.",
    cleared: "Chat cleared.",
    limit: "Hit the plan limit.",
    seeChecks: "See",
  },
  ko: {
    back: "뒤로",
    chat: "대화",
    spec: "스펙",
    checks: "점검",
    working: "{agent} · 작업 중",
    you: "확인 필요",
    bad: "실패",
    ok: "출시",
    idle: "대기",
    message: "메시지",
    messageAgent: "{agent}에게 메시지…",
    send: "보내기",
    stop: "중지",
    stopping: "중지 중…",
    loading: "불러오는 중…",
    loadFailed: "기능을 불러오지 못했어요.",
    retry: "다시 시도",
    notFound: "Mac에 이 기능이 없어요.",
    step: "{n}단계 · {last}",
    steps: "{n}단계 · {last}",
    refused: "{agent} 실행 권한 요청",
    allowOnce: "이번만 허용",
    always: "항상 허용",
    allowedOnce: "이번만 허용함",
    allowedAlways: "항상 허용함",
    endOk: "{time} 만에 완료",
    endFailed: "{time} 만에 실패했어요",
    endStopped: "{time} 후 멈췄어요",
    endInterrupted: "{time} 후 Threadline이 멈췄어요",
    endEnded: "{time} 후 중간에 끝났어요",
    cost: " · ${cost}",
    queued: "보낼 메시지",
    sendQueued: "지금 보내기",
    noSpec: "스펙 없음",
    approved: "승인됨",
    answered: "답변: {answer}",
    empty: "만들 내용을 말하거나 에이전트 질문에 답하기",
    agent: "에이전트",
    specApproved: "스펙 승인",
    checksPassed: "점검 통과 · {command}",
    checksFailed: "점검 실패 · {command}",
    screenPassed: "화면 점검 통과 · {name} · {total}단계 중 {passed}",
    screenFailed: "화면 점검 실패 · {name} · {total}단계 중 {passed}",
    merged: "{target}에 병합",
    prOpened: "{target} 대상 PR 열림",
    prMerged: "PR 병합",
    prClosed: "PR이 병합되지 않고 닫힘",
    cleared: "대화 지움",
    limit: "사용 한도 도달",
    seeChecks: "보기",
  },
};

export function FeatureScreen({ repo, id, view }: { repo: string; id: string; view: View }) {
  const t = useT(text);
  const feature = useQuery({ queryKey: ["feature", repo, id], queryFn: () => call("feature.get", { repo, id }) });
  const f = feature.data;
  const tone = f ? toneOf(f) : "idle";
  const running = !!f?.last_run?.running;
  const agent = agentLabel(f?.last_run?.agent ?? "");
  const tab = (v: View) => href({ name: "feature", repo, id, view: v });

  return (
    <div className={styles.screen}>
      <header className={styles.head}>
        <a className={styles.back} href="#/" aria-label={t("back")}>
          <Icon name="back" size={20} />
        </a>
        <span className={styles.titles}>
          <span className={styles.title}>{f?.title ?? id}</span>
          <span className={`${styles.status} ${ui[tone]}`}>{running ? t("working", { agent }) : t(tone)}</span>
        </span>
        {f && running && <StopButton repo={repo} id={id} />}
      </header>
      <nav className={styles.segment} aria-label={f?.title ?? id}>
        {(["chat", "spec", "checks"] as View[]).map((v) => (
          <a key={v} href={tab(v)} className={view === v ? styles.segOn : styles.seg} aria-current={view === v ? "page" : undefined}>
            {t(v)}
          </a>
        ))}
      </nav>
      {feature.isLoading && <p className={ui.empty}>{t("loading")}</p>}
      {feature.isError && (
        <div className={ui.error} role="alert">
          {feature.error.message.includes("FEAT") || feature.error.message.includes("not found") ? t("notFound") : t("loadFailed")}{" "}
          <button className={ui.secondary} onClick={() => void feature.refetch()}>
            {t("retry")}
          </button>
        </div>
      )}
      {f && view === "chat" && <Chat repo={repo} f={f} />}
      {f && view === "spec" && <Spec repo={repo} f={f} />}
      {f && view === "checks" && <Checks repo={repo} f={f} />}
    </div>
  );
}

function StopButton({ repo, id }: { repo: string; id: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const stop = useMutation({ mutationFn: () => call("run.stop", { repo, id }), onSuccess: () => void client.invalidateQueries({ queryKey: ["feature", repo, id] }) });
  return (
    <button className={styles.stop} disabled={stop.isPending} onClick={() => stop.mutate()} aria-label={t("stop")}>
      <Icon name="stop" size={14} />
      {stop.isPending ? t("stopping") : t("stop")}
    </button>
  );
}

function useFeatureAction<P>(repo: string, id: string, fn: (p: P) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (f) => {
      client.setQueryData(["feature", repo, id], f);
      void client.invalidateQueries({ queryKey: ["thread", repo, id] });
      void client.invalidateQueries({ queryKey: ["features", repo] });
    },
  });
}

function Chat({ repo, f }: { repo: string; f: FeatureView }) {
  const t = useT(text);
  const thread = useQuery({ queryKey: ["thread", repo, f.id], queryFn: () => call("feature.thread", { repo, id: f.id }) });
  const [draft, setDraft] = useState("");
  const send = useFeatureAction(repo, f.id, (msg: string) => call("message.send", { repo, id: f.id, text: msg, agent: null, allow_commands: null, attachments: [] }));
  const sendQueued = useFeatureAction(repo, f.id, () => call("message.send_queued", { repo, id: f.id }));
  const allow = useFeatureAction(repo, f.id, (p: { rule: string; always: boolean }) => call("tools.allow", { repo, id: f.id, ...p, allow_commands: null }));
  const answer = useFeatureAction(repo, f.id, (p: { question: string; answer: string }) => call("spec.answer", { repo, id: f.id, ...p }));
  const end = useRef<HTMLDivElement>(null);
  const rows = chatRows(thread.data ?? []);
  const need = needOf(f);
  const agent = agentLabel(f.last_run?.agent ?? "");
  const error = (send.error ?? sendQueued.error ?? allow.error ?? answer.error)?.message;

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [rows.length, f.queued.length]);

  const row = (r: Row) => {
    switch (r.kind) {
      case "you":
        return (
          <div key={r.key} className={styles.you}>
            {r.text}
          </div>
        );
      case "agent":
        return (
          <div key={r.key} className={styles.agent}>
            <span className={styles.who}>
              <span className={styles.avatar}>
                <Icon name="agents" size={11} />
              </span>
              {agentLabel(r.agent) || t("agent")}
            </span>
            {r.text && <span className={styles.text}>{r.text}</span>}
            {r.steps > 0 && <span className={styles.steps}>{t.plural(r.steps, "step", "steps", { last: r.last ?? "" })}</span>}
            {r.files.length > 0 && (
              <span className={styles.files}>
                {r.files.map((file) => (
                  <span key={file.path} className={styles.file}>
                    {file.path.split("/").pop()}
                    <span className={ui.ok}>+{file.added}</span>
                    <span className={ui.bad}>−{file.removed}</span>
                  </span>
                ))}
              </span>
            )}
          </div>
        );
      case "refused":
        return (
          <div key={r.key} className={r.allowed ? styles.refusedDone : styles.refused} role="group" aria-label={t("refused", { agent })}>
            <span className={ui.cardHead}>
              <Icon name="lock" size={15} />
              {t("refused", { agent: agent || t("agent") })}
            </span>
            <span className={ui.mono}>{r.target || r.tool}</span>
            {r.allowed ? (
              <span className={ui.ok}>{r.allowed === "always" ? t("allowedAlways") : t("allowedOnce")}</span>
            ) : (
              <span className={ui.actions}>
                <button className={ui.primary} disabled={allow.isPending} onClick={() => allow.mutate({ rule: r.rule, always: false })}>
                  {t("allowOnce")}
                </button>
                <button className={ui.secondary} disabled={allow.isPending} onClick={() => allow.mutate({ rule: r.rule, always: true })}>
                  {t("always")}
                </button>
              </span>
            )}
          </div>
        );
      case "questions":
        return (
          <div key={r.key} className={styles.questions}>
            {r.questions.map((q) => (
              <QuestionCard key={q.id} q={f.questions.find((v) => v.id === q.id) ?? { ...q, answer: null }} busy={answer.isPending} onAnswer={(a) => answer.mutate({ question: q.id, answer: a })} />
            ))}
          </div>
        );
      case "end":
        return (
          <p key={r.key} className={r.end === "failed" ? `${styles.end} ${ui.bad}` : styles.end}>
            {t(END[r.end], { time: duration(r.ms) })}
            {r.cost !== null && t("cost", { cost: r.cost.toFixed(2) })}
          </p>
        );
      case "note":
        return (
          <p key={r.key} className={styles.end}>
            {t(r.note, r.vars)}
            {r.screen && (
              <>
                {" · "}
                <a className={styles.link} href={href({ name: "feature", repo, id: f.id, view: "checks" })}>
                  {t("seeChecks")}
                </a>
              </>
            )}
          </p>
        );
    }
  };

  return (
    <>
      <div className={styles.chat}>
        {need && (need.kind === "approve" || need.kind === "limit" || need.kind === "failed") && <NeedCard repo={repo} feature={f} need={need} inChat />}
        {thread.isLoading && <p className={ui.empty}>{t("loading")}</p>}
        {thread.isSuccess && rows.length === 0 && <p className={ui.empty}>{t("empty")}</p>}
        {rows.map(row)}
        {f.queued.length > 0 && (
          <div className={styles.queued}>
            <span className={styles.who}>{t("queued")}</span>
            {f.queued.map((q) => (
              <span key={q.seq} className={styles.queuedText}>
                {q.text}
              </span>
            ))}
            {!f.last_run?.running && (
              <button className={`${ui.secondary} ${ui.rowButton}`} disabled={sendQueued.isPending} onClick={() => sendQueued.mutate(undefined)}>
                {t("sendQueued")}
              </button>
            )}
          </div>
        )}
        {error && <p className={ui.error}>{error}</p>}
        <div ref={end} />
      </div>
      <form
        className={styles.composer}
        onSubmit={(e) => {
          e.preventDefault();
          const msg = draft.trim();
          if (!msg) return;
          send.mutate(msg, { onSuccess: () => setDraft("") });
        }}
      >
        <label htmlFor="message" className={styles.hidden}>
          {t("message")}
        </label>
        <input
          id="message"
          className={styles.input}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder={t("messageAgent", { agent: agent || t("agent") })}
          enterKeyHint="send"
          autoComplete="off"
        />
        <button className={styles.send} type="submit" disabled={!draft.trim() || send.isPending} aria-label={t("send")}>
          <Icon name="send" size={18} />
        </button>
      </form>
    </>
  );
}

function QuestionCard({ q, busy, onAnswer }: { q: QuestionView; busy: boolean; onAnswer: (a: string) => void }) {
  const t = useT(text);
  const [own, setOwn] = useState("");
  return (
    <div className={q.answer === null ? `${ui.card} ${ui.cardLine}` : styles.answered}>
      <span className={ui.cardText}>{q.question}</span>
      {q.answer !== null ? (
        <span className={ui.rowMeta}>{t("answered", { answer: q.answer })}</span>
      ) : (
        <>
          {q.options.length > 0 && (
            <span className={ui.actions}>
              {q.options.map((o, i) => (
                <button key={o} className={i === 0 ? ui.primary : ui.secondary} disabled={busy} onClick={() => onAnswer(o)}>
                  {o}
                </button>
              ))}
            </span>
          )}
          <form
            className={styles.ownAnswer}
            onSubmit={(e) => {
              e.preventDefault();
              if (own.trim()) onAnswer(own.trim());
            }}
          >
            <input className={styles.input} value={own} onChange={(e) => setOwn(e.target.value)} aria-label={q.question} />
            <button className={styles.send} type="submit" disabled={busy || !own.trim()} aria-label={t("send")}>
              <Icon name="send" size={18} />
            </button>
          </form>
        </>
      )}
    </div>
  );
}

function Spec({ repo, f }: { repo: string; f: FeatureView }) {
  const t = useT(text);
  const need = needOf(f);
  return (
    <div className={styles.chat}>
      {need && (need.kind === "approve" || need.kind === "questions") && <NeedCard repo={repo} feature={f} need={need} inChat />}
      {f.spec_approved && <p className={`${styles.end} ${ui.ok}`}>{t("approved")}</p>}
      {f.spec.trim() ? <pre className={styles.spec}>{f.spec}</pre> : <p className={ui.empty}>{t("noSpec")}</p>}
    </div>
  );
}
