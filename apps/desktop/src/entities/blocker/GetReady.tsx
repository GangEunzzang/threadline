import { useMutation, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type QueueView, type ReadyGoal, type ReadyItem, type ReadyView } from "@threadline/api-client";
import { Button, StatusIcon } from "@threadline/ui";
import { useCallback, useEffect, useState } from "react";
import { useT, type Dict, type T } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { asking, byHand, progressOf, ringOf, sorted } from "./readyModel";
import styles from "./GetReady.module.css";

type Key =
  | "askTitle" | "askHelp" | "askHelpNone" | "goingTitle" | "goingHelp" | "stuckTitle" | "stuckHelp" | "pausedTitle" | "pausedHelp"
  | "startRun" | "tryAgain" | "runAnyway" | "cancel" | "stopAll" | "list" | "ready" | "waiting" | "starting" | "startingFor" | "installingFor"
  | "asks" | "byHand" | "failed" | "runs" | "getIt" | "output";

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
  const yes = useMutation({ mutationFn: () => call("map.get_ready", { repo, goal: view.goal, consent: true }), onSuccess: (a) => onQueue(a.queue) });
  const again = useMutation({ mutationFn: () => call("map.get_ready", { repo, goal: view.goal, consent: false }), onSuccess: (a) => onQueue(a.queue) });
  const anyway = useMutation({ mutationFn: () => call("map.ready_anyway", { repo }), onSuccess: onQueue });
  const cancel = useMutation({ mutationFn: () => call("map.ready_cancel", { repo }), onSuccess: onQueue });
  const busy = yes.isPending || again.isPending || anyway.isPending || cancel.isPending;
  const paused = view.goal.kind === "resume" ? view.goal.name : null;
  const ask = asking(view);
  const title = paused !== null ? t("pausedTitle", { name: paused }) : view.phase === "asking" ? t("askTitle") : view.phase === "stuck" ? t("stuckTitle") : t("goingTitle");
  const help =
    paused !== null
      ? t("pausedHelp", { name: paused })
      : view.phase === "asking"
        ? ask.length > 0
          ? t("askHelp", { n: ask.length })
          : t("askHelpNone")
        : view.phase === "stuck"
          ? t("stuckHelp")
          : t("goingHelp");
  const error = yes.error ?? again.error ?? anyway.error ?? cancel.error;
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
      {view.error && <Notice>{view.error}</Notice>}
      {error && <Notice onDismiss={() => [yes, again, anyway, cancel].forEach((m) => m.reset())}>{error.message}</Notice>}
      <div className={styles.actions}>
        {view.phase === "asking" && ask.length > 0 && (
          <Button kind="primary" disabled={busy} onClick={() => yes.mutate()}>
            {t("startRun")}
          </Button>
        )}
        {(view.phase === "stuck" || (view.phase === "asking" && ask.length === 0 && byHand(view).length > 0)) && !view.error && (
          <Button kind="primary" disabled={busy} onClick={() => again.mutate()}>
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
