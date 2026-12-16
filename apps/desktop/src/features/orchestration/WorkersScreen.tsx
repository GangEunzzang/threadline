import type { DropReason, FeatureId, LogLine, RepoInfo, WorkerView, WorkersView, WorkState } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useReply, useStopAll, useWorkers } from "./api";
import { agentName, anyRunning, counts, firstAsking, groups, taskBody, toneOf, workerLine } from "./model";
import { ApplyWorker } from "./ApplyWorker";
import { StartWorker, StopWorker } from "./StartWorker";
import { AttemptsPanel } from "./AttemptsPanel";
import { StartAttempts } from "./StartAttempts";
import styles from "./Workers.module.css";

type Key =
  | "addWorker" | "tryMany" | "features" | "workers" | "stopAll" | "summaryOne" | "summaryMany" | "working" | "asking" | "lead" | "answer" | "answerTo" | "placeholder"
  | "send" | "filesOne" | "filesMany" | "log" | "logEmpty" | "emptyTitle" | "emptyBody" | "loading" | "open" | "copy" | "copied" | "after" | "slot" | "whyFailed" | "whyGone" | "whyStopped" | "whyStart"
  | `log_${LogLine["kind"]}`;

const text: Dict<Key> = {
  en: {
    features: "Features",
    workers: "Workers",
    addWorker: "Add worker",
    tryMany: "Try several ways",
    stopAll: "Stop all",
    summaryOne: "1 lead · {n} worker",
    summaryMany: "1 lead · {n} workers",
    working: "{n} working",
    asking: "{n} waiting on you",
    lead: "Lead",
    answer: "Answer {name}",
    answerTo: "Answer to {name}",
    placeholder: "Your answer",
    send: "Send",
    filesOne: "{n} file · +{added} −{removed}",
    filesMany: "{n} files · +{added} −{removed}",
    log: "Lead’s log",
    logEmpty: "Nothing yet. Workers starting, asking and finishing show up here.",
    emptyTitle: "No workers yet",
    emptyBody: "The agent in this feature can hand parts of its work to worker features, each in its own folder. Ask it in the chat, or run this in a terminal:",
    loading: "Loading workers…",
    open: "Open {id}",
    copy: "Copy",
    copied: "Copied",
    log_started: "{who} started: {text}",
    log_asked: "{who} asked: {text}",
    log_answered: "{who} was told: {text}",
    log_done: "{who} done: {text}",
    log_failed: "{who} stopped: {text}",
    log_note: "{text}",
    log_dropped: "{who} won’t start: {text}",
    after: "Starts after {ids}",
    slot: "Starts when an agent is free",
    whyFailed: "{id} failed",
    whyGone: "{id} no longer exists",
    whyStopped: "stopped",
    whyStart: "couldn’t start ({message})",
  },
  ko: {
    features: "기능",
    workers: "워커",
    addWorker: "워커 추가",
    tryMany: "여러 방법으로 시도",
    stopAll: "모두 멈추기",
    summaryOne: "리드 1 · 워커 {n}",
    summaryMany: "리드 1 · 워커 {n}",
    working: "작업 중 {n}",
    asking: "내 차례 {n}",
    lead: "리드",
    answer: "{name}에 답하기",
    answerTo: "{name}에 보낼 답",
    placeholder: "답변",
    send: "보내기",
    filesOne: "파일 {n}개 · +{added} −{removed}",
    filesMany: "파일 {n}개 · +{added} −{removed}",
    log: "리드 기록",
    logEmpty: "아직 기록 없음. 워커가 시작하고, 묻고, 끝내면 여기 남아요.",
    emptyTitle: "아직 워커 없음",
    emptyBody: "이 기능의 에이전트가 일을 나눠 워커 기능에 맡길 수 있어요. 워커마다 자기 폴더에서 일해요. 채팅으로 부탁하거나 터미널에서 실행해요:",
    loading: "워커 불러오는 중…",
    open: "{id} 열기",
    copy: "복사",
    copied: "복사됨",
    log_started: "{who} 시작: {text}",
    log_asked: "{who} 질문: {text}",
    log_answered: "{who}에 답: {text}",
    log_done: "{who} 완료: {text}",
    log_failed: "{who} 멈춤: {text}",
    log_note: "{text}",
    log_dropped: "{who} 시작 안 함: {text}",
    after: "{ids} 다음에 시작",
    slot: "에이전트가 비면 시작",
    whyFailed: "{id} 실패",
    whyGone: "{id} 없음",
    whyStopped: "멈춤",
    whyStart: "시작 실패 ({message})",
  },
};

const STATE_TEXT: Dict<WorkState> = {
  en: { queued: "Queued", waiting: "Waiting", working: "Working", needs_you: "Needs you", paused: "Paused", done: "Done", failed: "Failed" },
  ko: { queued: "대기", waiting: "기다리는 중", working: "작업 중", needs_you: "내 차례", paused: "일시 정지", done: "완료", failed: "실패" },
};

function clock(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

function StatePill({ state }: { state: WorkState }) {
  const s = useT(STATE_TEXT);
  return (
    <span className={`${styles.pill} ${styles[`pill_${toneOf(state)}`]}`}>
      {state === "working" && <span className={styles.pulse} aria-hidden />}
      {s(state)}
    </span>
  );
}

function Changes({ w }: { w: WorkerView }) {
  const t = useT(text);
  if (w.files === 0) return <span className={styles.meta}>—</span>;
  return <span className={styles.meta}>{t.plural(w.files, "filesOne", "filesMany", { added: w.added, removed: w.removed })}</span>;
}

function AnswerBox({ repo, lead, w, inputRef }: { repo: string; lead: FeatureId; w: WorkerView; inputRef?: React.Ref<HTMLTextAreaElement> }) {
  const t = useT(text);
  const [draft, setDraft] = useState("");
  const reply = useReply(repo, lead);
  const send = () => {
    const answer = draft.trim();
    if (!answer || reply.isPending) return;
    reply.mutate({ id: w.id, answer }, { onSuccess: () => setDraft("") });
  };
  return (
    <div className={styles.answer} onClick={(e) => e.stopPropagation()}>
      <textarea
        ref={inputRef}
        className={styles.answerInput}
        rows={2}
        value={draft}
        placeholder={t("placeholder")}
        aria-label={t("answerTo", { name: w.title })}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if (isSendKey(e)) {
            e.preventDefault();
            send();
          }
        }}
      />
      <Button kind="primary" icon={<Icon name="send" size={12} />} disabled={!draft.trim() || reply.isPending} onClick={send}>
        {t("send")}
      </Button>
      {reply.error && <Notice onDismiss={() => reply.reset()}>{reply.error.message}</Notice>}
    </div>
  );
}

function WorkerCard({ repo, lead, w, answerRef }: { repo: string; lead: FeatureId; w: WorkerView; answerRef?: React.Ref<HTMLTextAreaElement> }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const tone = toneOf(w.state);
  return (
    <article className={`${styles.card} ${styles[`card_${tone}`]} ${w.depth > 1 ? styles[`nested${Math.min(w.depth, 3)}`] : ""}`}>
      <button className={styles.cardMain} aria-label={t("open", { id: w.id })} onClick={() => go({ name: "feature", id: w.id })}>
        <span className={styles.cardHead}>
          <Icon name="agents" size={14} />
          <span className={styles.name} title={w.title}>
            {w.title}
          </span>
          <span className={styles.agent}>{agentName(w.agent)}</span>
          <span className={styles.grow} />
          <StatePill state={w.state} />
        </span>
        <span className={`${styles.line} ${w.question ? styles.lineYou : ""}`} title={w.question ?? w.said ?? taskBody(w)}>
          {workerLine(w)}
        </span>
        {w.state === "waiting" && <span className={styles.meta}>{w.after.length > 0 ? t("after", { ids: w.after.join(", ") }) : t("slot")}</span>}
        <span className={styles.cardFoot}>
          <Changes w={w} />
          <span className={styles.id}>{w.id}</span>
        </span>
      </button>
      {w.state === "done" && w.files > 0 && w.parent === lead && <ApplyWorker repo={repo} parent={lead} worker={w.id} />}
      {(w.state === "working" || w.state === "needs_you" || w.state === "waiting") && <StopWorker repo={repo} parent={lead} worker={w.id} label={w.title} />}
      {w.state === "needs_you" && w.question && <AnswerBox repo={repo} lead={lead} w={w} inputRef={answerRef} />}
    </article>
  );
}

function why(t: ReturnType<typeof useT<Key>>, reason: DropReason): string {
  switch (reason.kind) {
    case "dependency_failed":
      return t("whyFailed", { id: reason.feature });
    case "dependency_gone":
      return t("whyGone", { id: reason.feature });
    case "stopped":
      return t("whyStopped");
    case "start_failed":
      return t("whyStart", { message: reason.message });
  }
}

function logText(t: ReturnType<typeof useT<Key>>, line: LogLine, names: Map<string, string>): string {
  const who = line.worker ? (names.get(line.worker) ?? line.worker) : "";
  if (line.reason) return t("log_dropped", { who, text: why(t, line.reason) });
  if (!line.text && (line.kind === "done" || line.kind === "failed" || line.kind === "dropped")) return t(`log_${line.kind}`, { who, text: "" }).replace(/:\s*$/, "");
  return t(`log_${line.kind}`, { who, text: line.text });
}

function Log({ view }: { view: WorkersView }) {
  const t = useT(text);
  const names = new Map(view.workers.map((w) => [w.id, w.title]));
  return (
    <section className={styles.logCard} aria-label={t("log")}>
      <h2 className={styles.logTitle}>{t("log")}</h2>
      {view.log.length === 0 ? (
        <p className={styles.logEmpty}>{t("logEmpty")}</p>
      ) : (
        <ol className={styles.logList}>
          {view.log.map((l, i) => (
            <li key={i} className={styles.logRow}>
              <time className={styles.logTime}>{clock(l.at_ms)}</time>
              <span className={`${styles.logText} ${l.kind === "asked" ? styles.lineYou : l.kind === "failed" ? styles.lineBad : ""}`}>{logText(t, l, names)}</span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

function Empty({ view }: { view: WorkersView }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  const command = `threadline feature new "API" --parent ${view.lead.id} --agent codex --prompt "Add the endpoint and its tests"`;
  return (
    <section className={styles.empty}>
      <h2 className={styles.emptyTitle}>{t("emptyTitle")}</h2>
      <p className={styles.emptyBody}>{t("emptyBody")}</p>
      <div className={styles.command}>
        <code className={styles.code}>{command}</code>
        <Button
          kind="ghost"
          onClick={() => {
            void navigator.clipboard?.writeText(command).then(() => setCopied(true));
          }}
        >
          {copied ? t("copied") : t("copy")}
        </Button>
      </div>
    </section>
  );
}

export function WorkersScreen({ repo, id, embedded = false }: { repo: RepoInfo; id: FeatureId; embedded?: boolean }) {
  const t = useT(text);
  const workers = useWorkers(repo.path, id);
  const stop = useStopAll(repo.path, id);
  const [addWorker, setAddWorker] = useState(false);
  const [tryMany, setTryMany] = useState(false);
  const answerRef = useRef<HTMLTextAreaElement>(null);
  const view = workers.data;
  const asking = view ? firstAsking(view) : null;
  const n = view ? counts(view) : null;
  const actions = view && (
    <span className={styles.actions}>
      <Button icon={<Icon name="plus" size={14} />} onClick={() => setAddWorker(true)}>{t("addWorker")}</Button>
      <Button icon={<Icon name="stack" size={14} />} onClick={() => setTryMany(true)}>{t("tryMany")}</Button>
      {anyRunning(view) && (
        <Button kind="ghost" icon={<Icon name="x" size={12} />} disabled={stop.isPending} onClick={() => stop.mutate()}>
          {t("stopAll")}
        </Button>
      )}
    </span>
  );
  return (
    <>
      {!embedded && (
        <ScreenHeader
          crumbs={[{ label: t("features"), to: { name: "features" } }, { label: view ? `${view.lead.id} · ${view.lead.title}` : id, to: { name: "feature", id } }, { label: t("workers") }]}
          right={actions}
        />
      )}
      {addWorker && view && <StartWorker repo={repo.path} parent={id} workers={view.workers} onClose={() => setAddWorker(false)} />}
      {tryMany && <StartAttempts repo={repo.path} lead={id} onClose={() => setTryMany(false)} />}
      <div className={embedded ? `${styles.page} ${styles.embedded}` : styles.page}>
        {embedded && <div className={styles.top}><h2 className={styles.title}>{t("workers")}</h2><span className={styles.grow} />{actions}</div>}
        {workers.error && <Notice>{workers.error.message}</Notice>}
        {stop.error && <Notice onDismiss={() => stop.reset()}>{stop.error.message}</Notice>}
        {!view && !workers.error && (
          <div className={styles.skeleton} aria-busy="true" aria-label={t("loading")}>
            <span className={styles.skLead} />
            <span className={styles.skRow}>
              <span className={styles.skCard} />
              <span className={styles.skCard} />
            </span>
          </div>
        )}
        {view && (
          <>
            <div className={styles.top}>
              <h1 className={styles.title}>
                {view.lead.id} · {view.lead.title}
              </h1>
              <span className={styles.summary}>
                {t.plural(view.workers.length, "summaryOne", "summaryMany", { n: view.workers.length })}
                {n && n.working > 0 && ` · ${t("working", { n: n.working })}`}
                {n && n.asking > 0 && ` · ${t("asking", { n: n.asking })}`}
              </span>
              <span className={styles.grow} />
              {asking && (
                <Button kind="primary" onClick={() => answerRef.current?.focus()}>
                  {t("answer", { name: asking.title })}
                </Button>
              )}
            </div>
            <AttemptsPanel repo={repo.path} lead={id} history />
            <div className={styles.tree}>
              <LeadCard repo={repo.path} w={view.lead} />
              {view.workers.length > 0 && <span className={styles.trunk} aria-hidden />}
              {view.workers.length > 0 ? (
                <div className={styles.grid}>
                  {groups(view.workers).map((group) => (
                    <div key={group[0]?.id} className={styles.group}>
                      {group.map((w) => (
                        <WorkerCard key={w.id} repo={repo.path} lead={id} w={w} answerRef={asking?.id === w.id ? answerRef : undefined} />
                      ))}
                    </div>
                  ))}
                </div>
              ) : (
                <Empty view={view} />
              )}
            </div>
            <Log view={view} />
          </>
        )}
      </div>
    </>
  );
}

function LeadCard({ repo, w }: { repo: string; w: WorkerView }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  return (
    <article className={`${styles.card} ${styles.leadCard} ${styles[`card_${toneOf(w.state)}`]}`}>
      <button className={styles.cardMain} aria-label={t("open", { id: w.id })} onClick={() => go({ name: "feature", id: w.id })}>
        <span className={styles.cardHead}>
          <Icon name="agents" size={14} />
          <span className={styles.name}>
            {t("lead")}
            {w.agent && ` · ${agentName(w.agent)}`}
          </span>
          <span className={styles.grow} />
          <StatePill state={w.state} />
        </span>
        <span className={styles.leadLine}>{workerLine(w)}</span>
      </button>
      {w.state === "needs_you" && w.question && <AnswerBox repo={repo} lead={w.id} w={w} />}
    </article>
  );
}
