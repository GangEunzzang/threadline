import type { DropReason, FeatureId, LogLine, RepoInfo, WorkerView, WorkersView, WorkState } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useReply, useStopAll, useWorkers } from "./api";
import { activityOf, agentName, anyRunning, counts, firstAsking, firstFailedCheck, shownState, taskBody, toneOf, workerElapsed, workerLine, type Activity } from "./model";
import { ApplyWorker } from "./ApplyWorker";
import { StartWorker, StopWorker } from "./StartWorker";
import { AttemptsPanel } from "./AttemptsPanel";
import { StartAttempts } from "./StartAttempts";
import { useVerb, WorkerDetails } from "./WorkerDetails";
import styles from "./Workers.module.css";

type Key =
  | "addWorker" | "tryMany" | "features" | "workers" | "stopAll" | "summaryOne" | "summaryMany" | "working" | "asking" | "lead" | "answer" | "answerTo" | "placeholder"
  | "send" | "filesOne" | "filesMany" | "log" | "logEmpty" | "emptyTitle" | "emptyBody" | "loading" | "open" | "copy" | "copied" | "after" | "slot" | "whyFailed" | "whyGone" | "whyStopped" | "whyStart"
  | "details" | "from" | "checking" | "checkFailed" | "screenPassed" | "viewFailure" | "failure" | "earlier" | "live"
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
    log: "Recent activity",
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
    details: "{title} details",
    from: "From {worker}",
    checking: "Checking",
    checkFailed: "{command} failed",
    screenPassed: "{name} · {n} of {total} steps passed",
    viewFailure: "View failure",
    failure: "{name} failed on {worker}",
    earlier: "Earlier activity · {n}",
    live: "Live",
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
    log: "최근 활동",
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
    details: "{title} 상세",
    from: "{worker} 결과",
    checking: "점검 중",
    checkFailed: "{command} 실패",
    screenPassed: "{name} · {total}단계 중 {n} 통과",
    viewFailure: "실패 보기",
    failure: "{worker}에서 {name} 실패",
    earlier: "이전 활동 · {n}",
    live: "실시간",
  },
};

const STATE_TEXT: Dict<WorkState> = {
  en: { queued: "Queued", waiting: "Waiting", working: "Working", needs_you: "Needs you", paused: "Paused", done: "Done", failed: "Failed" },
  ko: { queued: "대기", waiting: "기다리는 중", working: "작업 중", needs_you: "내 차례", paused: "일시 정지", done: "완료", failed: "실패" },
};

function clock(ms: number): string {
  const d = new Date(ms);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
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

function LiveLine({ w }: { w: WorkerView }) {
  const t = useT(text);
  const verb = useVerb();
  const check = w.screen_running ?? w.check_running;
  const tool = w.state === "working" ? w.activity[0] : undefined;
  if (check) {
    return (
      <span className={styles.live}>
        <span className={styles.liveVerb}>{t("checking")}</span>
        <code className={styles.target} title={check}>{check}</code>
      </span>
    );
  }
  if (tool) {
    return (
      <span className={styles.live} key={tool.seq}>
        <span className={styles.liveVerb}>{verb(tool.tool)}</span>
        {tool.target && <code className={styles.target} title={tool.target}>{tool.target}</code>}
      </span>
    );
  }
  if (w.state === "waiting") return <span className={styles.line}>{w.after.length > 0 ? t("after", { ids: w.after.join(", ") }) : t("slot")}</span>;
  return (
    <span className={styles.line} title={w.question ?? w.said ?? taskBody(w)}>
      {w.question && <span className={`${styles.dot} ${styles.dot_you}`} aria-hidden />}
      {workerLine(w)}
    </span>
  );
}

function CheckLine({ w }: { w: WorkerView }) {
  const t = useT(text);
  if (w.screen_running || w.check_running) return null;
  const screen = w.screen_result;
  if (screen) {
    return (
      <span className={styles.check}>
        <span className={`${styles.dot} ${screen.passed ? styles.dot_ok : styles.dot_bad}`} aria-hidden />
        {t("screenPassed", { name: screen.name, n: screen.steps_passed, total: screen.steps })}
      </span>
    );
  }
  if (w.check_failed) {
    return (
      <span className={styles.check}>
        <span className={`${styles.dot} ${styles.dot_bad}`} aria-hidden />
        {t("checkFailed", { command: w.check_failed })}
      </span>
    );
  }
  return null;
}

function WorkerRow({ repo, lead, w, source, now, selected, focus, onSelect, onRetest, answerRef }: {
  repo: string; lead: FeatureId; w: WorkerView; source?: WorkerView; now: number; selected: boolean; focus: number;
  onSelect: (open: boolean) => void; onRetest: (id: FeatureId) => void; answerRef?: React.Ref<HTMLTextAreaElement>;
}) {
  const t = useT(text);
  const state = shownState(w);
  const elapsed = workerElapsed(w, now);
  return (
    <li className={`${styles.row} ${w.depth > 1 ? styles[`nested${Math.min(w.depth, 3)}`] : ""}`} aria-label={w.title}>
      <div className={styles.rowTop}>
        <button className={styles.rowMain} aria-label={t("details", { title: w.title })} aria-expanded={selected}
          aria-controls={selected ? `worker-details-${w.id}` : undefined} onClick={() => onSelect(!selected)}>
          <span className={styles.rowHead}>
            <span className={selected ? styles.chevOpen : styles.chev} aria-hidden><Icon name="chev" size={12} /></span>
            <span className={styles.id}>{w.id}</span>
            <span className={styles.name} title={w.title}>{w.title}</span>
            <span className={styles.agent}>{agentName(w.agent)}</span>
            <span className={styles.grow} />
            {w.files > 0 && <Changes w={w} />}
            {elapsed && <span className={styles.elapsed}>{elapsed}</span>}
            <StatePill state={state} />
          </span>
          <span className={styles.rowBody}>
            <LiveLine w={w} />
            {w.input && (
              <span className={`${styles.input} ${w.state === "working" ? styles.inputLive : ""}`} title={w.input.commit}>
                <span className={styles.inputArrow} aria-hidden><Icon name="branch" size={12} /></span>
                {t("from", { worker: source?.title ?? w.input.worker })}
                <code className={styles.target}>{w.input.commit.slice(0, 8)}</code>
              </span>
            )}
            <CheckLine w={w} />
          </span>
        </button>
        {((w.state === "done" && w.files > 0 && w.parent === lead) || w.state === "working" || w.state === "needs_you" || w.state === "waiting") && (
          <div className={styles.rowActions}>
            {w.state === "done" && w.files > 0 && w.parent === lead && <ApplyWorker repo={repo} parent={lead} worker={w.id} />}
            {(w.state === "working" || w.state === "needs_you" || w.state === "waiting") && <StopWorker repo={repo} parent={lead} worker={w.id} label={w.title} />}
          </div>
        )}
      </div>
      {w.state === "needs_you" && w.question && <AnswerBox repo={repo} lead={lead} w={w} inputRef={answerRef} />}
      {selected && <WorkerDetails repo={repo} lead={lead} worker={w} source={source} focus={focus} onClose={() => onSelect(false)} onRetest={onRetest} />}
    </li>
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

const SHOWN = 8;

function Log({ view }: { view: WorkersView }) {
  const t = useT(text);
  const verb = useVerb();
  const names = new Map(view.workers.map((w) => [w.id, w.title]));
  const items = activityOf(view);
  const row = (a: Activity) => (
    <li key={a.key} className={styles.logRow}>
      <time className={styles.logTime}>{clock(a.at)}</time>
      {a.tool ? (
        <span className={styles.logText}>
          <span className={styles.logWho}>{a.who.id === view.lead.id ? t("lead") : a.who.title}</span>
          <span className={styles.liveVerb}>{verb(a.tool.tool)}</span>
          {a.tool.target && <code className={styles.target} title={a.tool.target}>{a.tool.target}</code>}
        </span>
      ) : (
        <span className={styles.logText}>
          {a.line && (a.line.kind === "asked" || a.line.kind === "failed" || a.line.kind === "done") && (
            <span className={`${styles.dot} ${styles[`dot_${a.line.kind === "asked" ? "you" : a.line.kind === "failed" ? "bad" : "ok"}`]}`} aria-hidden />
          )}
          {a.line && logText(t, a.line, names)}
        </span>
      )}
    </li>
  );
  return (
    <section className={styles.logCard} aria-label={t("log")}>
      <h2 className={styles.logTitle}>{t("log")}</h2>
      {items.length === 0 ? (
        <p className={styles.logEmpty}>{t("logEmpty")}</p>
      ) : (
        <ol className={styles.logList}>{items.slice(0, SHOWN).map(row)}</ol>
      )}
      {items.length > SHOWN && (
        <details className={styles.more}>
          <summary>{t("earlier", { n: items.length - SHOWN })}</summary>
          <ol className={styles.logList}>{items.slice(SHOWN).map(row)}</ol>
        </details>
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
  const [selected, setSelected] = useState<{ id: FeatureId; at: number } | null>(null);
  const [now, setNow] = useState(Date.now);
  const answerRef = useRef<HTMLTextAreaElement>(null);
  const view = workers.data;
  const asking = view ? firstAsking(view) : null;
  const failed = view && !asking ? firstFailedCheck(view) : null;
  const ticking = !!view && anyRunning(view);
  useEffect(() => {
    if (!ticking) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1_000);
    return () => window.clearInterval(timer);
  }, [ticking]);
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
            {failed && selected?.id !== failed.id && (
              <div className={styles.attention} role="status">
                <span className={styles.attentionIcon} aria-hidden><Icon name="alert" size={14} /></span>
                <span className={styles.attentionText}>
                  {t("failure", { name: failed.screen_result?.passed === false ? failed.screen_result.name : (failed.check_failed ?? ""), worker: failed.title })}
                </span>
                <Button kind="primary" onClick={() => setSelected({ id: failed.id, at: Date.now() })}>{t("viewFailure")}</Button>
              </div>
            )}
            <AttemptsPanel repo={repo.path} lead={id} history />
            {(view.lead.state === "working" || view.lead.state === "needs_you") && <LeadCard repo={repo.path} w={view.lead} now={now} />}
            {view.workers.length > 0 ? (
              <ol className={styles.list} aria-label={t("workers")}>
                {view.workers.map((w) => (
                  <WorkerRow
                    key={w.id}
                    repo={repo.path}
                    lead={id}
                    w={w}
                    source={view.workers.find((other) => other.id === (w.input?.worker ?? w.input_from))}
                    now={now}
                    selected={selected?.id === w.id}
                    focus={selected?.id === w.id ? selected.at : 0}
                    onSelect={(open) => setSelected(open ? { id: w.id, at: Date.now() } : null)}
                    onRetest={(next) => setSelected({ id: next, at: Date.now() })}
                    answerRef={asking?.id === w.id ? answerRef : undefined}
                  />
                ))}
              </ol>
            ) : (
              <Empty view={view} />
            )}
            <Log view={view} />
          </>
        )}
      </div>
    </>
  );
}

function LeadCard({ repo, w, now }: { repo: string; w: WorkerView; now: number }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const elapsed = workerElapsed(w, now);
  return (
    <article className={styles.leadCard} aria-label={t("lead")}>
      <button className={styles.rowMain} aria-label={t("open", { id: w.id })} onClick={() => go({ name: "feature", id: w.id })}>
        <span className={styles.rowHead}>
          <Icon name="agents" size={14} />
          <span className={styles.name}>
            {t("lead")}
            {w.agent && ` · ${agentName(w.agent)}`}
          </span>
          <span className={styles.grow} />
          {elapsed && <span className={styles.elapsed}>{elapsed}</span>}
          <StatePill state={w.state} />
        </span>
        <span className={styles.rowBody}>
          <LiveLine w={w} />
        </span>
      </button>
      {w.state === "needs_you" && w.question && <AnswerBox repo={repo} lead={w.id} w={w} />}
    </article>
  );
}
