import { useMutation, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type QueueView, type ReadyGoal, type ReadyItem, type ReadyNote, type ReadyView } from "@threadline/api-client";
import { Button, StatusIcon } from "@threadline/ui";
import { useCallback, useEffect, useState } from "react";
import { useT, type Dict, type T } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { asking, byHand, dontAskAgain, progressOf, ringOf, sorted, unseen } from "./readyModel";
import { useReadySettings, useSetReadySettings } from "./readySettings";
import styles from "./GetReady.module.css";

type Key =
  | "askTitle" | "askHelp" | "askHelpNone" | "goingTitle" | "goingHelp" | "stuckTitle" | "stuckHelp" | "pausedTitle" | "pausedHelp"
  | "startRun" | "tryAgain" | "runAnyway" | "cancel" | "stopAll" | "list" | "ready" | "waiting" | "starting" | "startingFor" | "installingFor"
  | "asks" | "byHand" | "failed" | "runs" | "getIt" | "output" | "againTitle" | "againHelp" | "autoHelp" | "auto" | "log" | "noteReady"
  | "noteFailed" | "noteGoing" | "dontAsk" | "fixedTitle" | "dismiss";

const text: Dict<Key> = {
  en: {
    askTitle: "Get ready to run",
    askHelp: "{n} need your OK. The rest start by themselves, then the runs go.",
    askHelpNone: "Fix what’s left by hand, then try again.",
    goingTitle: "Getting ready…",
    goingHelp: "The runs start once everything is ready.",
    stuckTitle: "Not ready",
    stuckHelp: "Something didn’t come up in time. Try again, or fix it by hand.",
    pausedTitle: "Run all paused at {name}",
    pausedHelp: "Something on the Mac stopped it, not the app. Once it’s fixed, {name} runs again and the rest go on.",
    startRun: "Start and run",
    tryAgain: "Try again",
    runAnyway: "Run anyway",
    cancel: "Cancel",
    stopAll: "Stop Run all",
    list: "What the runs need",
    ready: "Ready",
    waiting: "Waits for the rest",
    starting: "Starting…",
    startingFor: "Starting… {s} s",
    installingFor: "Installing… {s} s",
    asks: "Asks first",
    byHand: "Needs you",
    failed: "Didn’t come up",
    runs: "Runs",
    getIt: "Get it",
    output: "Output",
    againTitle: "{name} stopped on the Mac",
    againHelp: "Something on the Mac stopped it, not the app. Once it’s fixed, {name} runs again.",
    autoHelp: "Fixing the Mac without asking. The runs start once everything is ready.",
    auto: "Without asking",
    log: "Done so far",
    noteReady: "Ready in {s} s",
    noteFailed: "Didn’t come up",
    noteGoing: "Going…",
    dontAsk: "Don’t ask again",
    fixedTitle: "Fixed on the Mac · {n}",
    dismiss: "Dismiss",
  },
  ko: {
    askTitle: "실행 준비",
    askHelp: "허락 필요 {n}개 · 나머지는 자동으로 켠 뒤 실행",
    askHelpNone: "남은 항목 직접 해결 후 다시 시도",
    goingTitle: "실행 준비 중…",
    goingHelp: "모두 준비되면 실행 시작",
    stuckTitle: "준비 안 됨",
    stuckHelp: "제때 켜지지 않은 항목 있음. 다시 시도 또는 직접 해결",
    pausedTitle: "전체 실행 일시정지 · {name}",
    pausedHelp: "앱이 아닌 Mac 환경 문제로 멈춤. 해결되면 {name}부터 다시 실행",
    startRun: "켜고 실행",
    tryAgain: "다시 시도",
    runAnyway: "그대로 실행",
    cancel: "취소",
    stopAll: "전체 실행 멈추기",
    list: "실행에 필요한 것",
    ready: "준비됨",
    waiting: "앞 항목 대기",
    starting: "켜는 중…",
    startingFor: "켜는 중… {s}초",
    installingFor: "설치 중… {s}초",
    asks: "허락 필요",
    byHand: "직접 해결 필요",
    failed: "켜지지 않음",
    runs: "실행",
    getIt: "받기",
    output: "출력",
    againTitle: "{name} 중단 · Mac 환경 문제",
    againHelp: "앱이 아닌 Mac 환경 문제로 멈춤. 해결되면 {name} 다시 실행",
    autoHelp: "묻지 않고 Mac 준비 중 · 모두 준비되면 실행",
    auto: "자동",
    log: "진행한 작업",
    noteReady: "{s}초 만에 준비됨",
    noteFailed: "켜지지 않음",
    noteGoing: "진행 중…",
    dontAsk: "다시 묻지 않기",
    fixedTitle: "Mac에서 처리한 작업 {n}",
    dismiss: "닫기",
  },
};

function statusText(t: T<Key>, item: ReadyItem, now: number): string {
  switch (item.status) {
    case "ready":
      return t("ready");
    case "waiting":
      return t("waiting");
    case "starting": {
      if (item.started_ms === null) return t("starting");
      const s = Math.max(0, Math.round((now - item.started_ms) / 1000));
      return item.command?.includes("install") ? t("installingFor", { s }) : t("startingFor", { s });
    }
    case "needs_you":
      return item.consent && item.command ? t("asks") : t("byHand");
    case "failed":
      return t("failed");
  }
}

/** A title with `code` in backticks. */
function Words({ text }: { text: string }) {
  return (
    <>
      {text.split("`").map((part, i) => (i % 2 === 1 ? <code key={i} className={styles.inline}>{part}</code> : part))}
    </>
  );
}

function Item({ item, now, showCommand }: { item: ReadyItem; now: number; showCommand: boolean }) {
  const t = useT(text);
  const status = statusText(t, item, now);
  return (
    <li className={styles.item}>
      <span className={styles.ring}>
        <StatusIcon state={ringOf(item)} progress={progressOf(item, now)} label={status} />
      </span>
      <span className={styles.body}>
        <span className={styles.line}>
          <span className={styles.name} title={item.title.replaceAll("`", "")}>
            <Words text={item.title} />
          </span>
          {item.auto && item.status !== "ready" && <span className={styles.auto}>{t("auto")}</span>}
          <span className={`${styles.state} ${styles[item.status]}`}>{status}</span>
        </span>
        {item.detail && item.status !== "ready" && <span className={styles.detail}>{item.detail}</span>}
        {showCommand && item.command && item.status !== "ready" && (
          <span className={styles.runs}>
            {t("runs")}
            <code className={styles.code}>{item.command}</code>
          </span>
        )}
        {item.link && !item.command && item.status !== "ready" && (
          <span className={styles.runs}>
            <Button kind="ghost" onClick={() => void openUrl(item.link ?? "")}>
              {t("getIt")}
            </Button>
          </span>
        )}
        {item.output && (item.status === "failed" || item.status === "starting") && (
          <details className={styles.output}>
            <summary>{t("output")}</summary>
            <pre>{item.output}</pre>
          </details>
        )}
      </span>
    </li>
  );
}

function noteState(t: T<Key>, note: ReadyNote): string {
  if (note.ok === true) return t("noteReady", { s: note.took_s ?? 0 });
  if (note.ok === false) return t("noteFailed");
  return t("noteGoing");
}

function Notes({ notes }: { notes: ReadyNote[] }) {
  const t = useT(text);
  return (
    <ul className={styles.notes} aria-label={t("log")}>
      {notes.map((n) => (
        <li key={`${n.at_ms}-${n.fix}-${n.item}`} className={styles.note}>
          <span className={styles.noteText}>
            {n.fix} · <Words text={n.item} />
          </span>
          {n.auto && <span className={styles.auto}>{t("auto")}</span>}
          <span className={`${styles.noteState} ${n.ok === false ? styles.failed : ""}`}>{noteState(t, n)}</span>
        </li>
      ))}
    </ul>
  );
}

const seenAt = new Map<string, number>();

/** What getting ready started on the Mac after its panel went, until put away. */
export function FixedOnMac({ repo, notes }: { repo: string; notes: ReadyNote[] }) {
  const t = useT(text);
  const [seen, setSeen] = useState(() => seenAt.get(repo) ?? 0);
  const fresh = unseen(notes, seen);
  if (fresh.length === 0) return null;
  const dismiss = () => {
    const last = Math.max(...fresh.map((n) => n.at_ms));
    seenAt.set(repo, last);
    setSeen(last);
  };
  return (
    <section className={styles.fixed} role="status" aria-label={t("fixedTitle", { n: fresh.length })}>
      <details className={styles.fixedBody}>
        <summary className={styles.fixedSummary}>{t("fixedTitle", { n: fresh.length })}</summary>
        <Notes notes={fresh} />
      </details>
      <Button kind="ghost" onClick={dismiss}>
        {t("dismiss")}
      </Button>
    </section>
  );
}

function useNow(on: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!on) return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [on]);
  return now;
}

/** Everything the runs need, ready or not, with one answer for the fixes that ask first. The runs start by themselves once it is all ready. */
export function GetReadyPanel({ repo, view, onQueue }: { repo: string; view: ReadyView; onQueue: (q: QueueView) => void }) {
  const t = useT(text);
  const now = useNow(view.phase === "starting" || view.items.some((i) => i.status === "starting"));
  const settings = useReadySettings(repo);
  const save = useSetReadySettings(repo);
  const [dontAsk, setDontAsk] = useState(false);
  const ask = asking(view);
  const remember = settings.data ? dontAskAgain(ask, settings.data) : null;
  const yes = useMutation({
    mutationFn: async () => {
      if (dontAsk && remember) await save.mutateAsync(remember);
      return call("map.get_ready", { repo, goal: view.goal, consent: true });
    },
    onSuccess: (a) => onQueue(a.queue),
  });
  const retry = useMutation({ mutationFn: () => call("map.get_ready", { repo, goal: view.goal, consent: false }), onSuccess: (a) => onQueue(a.queue) });
  const anyway = useMutation({ mutationFn: () => call("map.ready_anyway", { repo }), onSuccess: onQueue });
  const cancel = useMutation({ mutationFn: () => call("map.ready_cancel", { repo }), onSuccess: onQueue });
  const busy = yes.isPending || retry.isPending || anyway.isPending || cancel.isPending;
  const paused = view.goal.kind === "resume" ? view.goal.name : null;
  const again = view.goal.kind === "again" ? view.goal.name : null;
  const fixing = view.items.some((i) => i.auto && i.status === "starting");
  const title =
    paused !== null ? t("pausedTitle", { name: paused }) : again !== null ? t("againTitle", { name: again }) : view.phase === "asking" ? t("askTitle") : view.phase === "stuck" ? t("stuckTitle") : t("goingTitle");
  const help =
    paused !== null
      ? t("pausedHelp", { name: paused })
      : again !== null
        ? t("againHelp", { name: again })
        : view.phase === "asking"
          ? ask.length > 0
            ? t("askHelp", { n: ask.length })
            : t("askHelpNone")
          : view.phase === "stuck"
            ? t("stuckHelp")
            : fixing
              ? t("autoHelp")
              : t("goingHelp");
  const error = yes.error ?? retry.error ?? anyway.error ?? cancel.error;
  const waitingOnYou = view.phase === "asking" || view.phase === "stuck";
  return (
    <section className={`${styles.panel} ${waitingOnYou ? styles.you : ""}`} aria-label={title} role={waitingOnYou ? "alert" : "status"}>
      <div className={styles.head}>
        <span className={styles.text}>
          <h3 className={styles.title}>{title}</h3>
          <p className={styles.help}>{help}</p>
        </span>
      </div>
      {view.items.length > 0 && (
        <ul className={styles.list} aria-label={t("list")}>
          {sorted(view.items).map((i) => (
            <Item key={i.id} item={i} now={now} showCommand={i.status === "needs_you" || i.status === "starting" || i.status === "failed"} />
          ))}
        </ul>
      )}
      {view.log.length > 0 && (
        <div className={styles.logBlock}>
          <span className={styles.logTitle}>{t("log")}</span>
          <Notes notes={view.log} />
        </div>
      )}
      {view.error && <Notice>{view.error}</Notice>}
      {error && <Notice onDismiss={() => [yes, retry, anyway, cancel].forEach((m) => m.reset())}>{error.message}</Notice>}
      <div className={styles.actions}>
        {view.phase === "asking" && ask.length > 0 && (
          <Button kind="primary" disabled={busy} onClick={() => yes.mutate()}>
            {t("startRun")}
          </Button>
        )}
        {view.phase === "asking" && ask.length > 0 && remember && (
          <label className={styles.check}>
            <input type="checkbox" checked={dontAsk} disabled={busy} onChange={(e) => setDontAsk(e.target.checked)} />
            {t("dontAsk")}
          </label>
        )}
        {(view.phase === "stuck" || (view.phase === "asking" && ask.length === 0 && byHand(view).length > 0)) && !view.error && (
          <Button kind="primary" disabled={busy} onClick={() => retry.mutate()}>
            {t("tryAgain")}
          </Button>
        )}
        {!view.error && (
          <Button kind="secondary" disabled={busy} onClick={() => anyway.mutate()}>
            {t("runAnyway")}
          </Button>
        )}
        <Button kind="ghost" disabled={busy} onClick={() => cancel.mutate()}>
          {paused !== null ? t("stopAll") : t("cancel")}
        </Button>
      </div>
    </section>
  );
}

/** Wraps a run so it first gets the Mac ready. Ready already: the run goes now; otherwise the panel shows in the queue and the runs start by themselves. */
export function useReadyGate(repo: string, onQueue: (q: QueueView) => void) {
  const client = useQueryClient();
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const gate = useCallback(
    async (goal: ReadyGoal, go: () => void) => {
      setChecking(true);
      setError(null);
      try {
        const answer = await call("map.get_ready", { repo, goal, consent: false });
        if (answer.go) go();
        else {
          onQueue(answer.queue);
          void client.invalidateQueries({ queryKey: ["map", repo] });
        }
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setChecking(false);
      }
    },
    [repo, onQueue, client],
  );
  return { gate, checking, error, clearError: () => setError(null) };
}
