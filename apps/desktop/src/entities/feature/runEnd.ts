import type { RunEnd } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";

/**
 * How a run that ended is worded, in one place. `state` is what a list, a tab and the palette say about the feature,
 * `line` is the sentence in the chat, `head` the Build tab's headline, `badge` one word, `notify` the notification,
 * `build` the label of a build in Done and the Brief.
 * A run somebody stopped is never called a failure; keep the `state` words in step with `tl-core/src/run_end.rs`.
 */
export type RunEndForm = "state" | "line" | "head" | "badge" | "notify" | "build";

type Key = `${Exclude<RunEnd, "finished">}_${RunEndForm}`;

const text: Dict<Key> = {
  en: {
    failed_state: "Last run failed",
    failed_line: "The run failed.",
    failed_head: "{agent} · failed after {time}",
    failed_badge: "Failed",
    failed_build: "Build failed",
    failed_notify: "The agent’s run failed.",
    stopped_state: "You stopped the last run",
    stopped_line: "You stopped the run.",
    stopped_head: "{agent} · stopped after {time}",
    stopped_badge: "Stopped",
    stopped_build: "Build stopped",
    stopped_notify: "You stopped the agent.",
    interrupted_state: "Threadline stopped the last run",
    interrupted_line: "Threadline stopped the run.",
    interrupted_head: "{agent} · stopped by Threadline after {time}",
    interrupted_badge: "Interrupted",
    interrupted_build: "Build interrupted",
    interrupted_notify: "Threadline stopped the agent’s run.",
    unknown_state: "Last run ended early",
    unknown_line: "The run ended early.",
    unknown_head: "{agent} · ended after {time}",
    unknown_badge: "Ended early",
    unknown_build: "Build ended early",
    unknown_notify: "The agent’s run ended early.",
  },
  ko: {
    failed_state: "마지막 실행이 실패했어요",
    failed_line: "실행이 실패했어요.",
    failed_head: "{agent} · {time} 만에 실패했어요",
    failed_badge: "실패",
    failed_build: "빌드 실패",
    failed_notify: "에이전트 작업이 실패했어요.",
    stopped_state: "마지막 실행을 멈췄어요",
    stopped_line: "실행을 멈췄어요.",
    stopped_head: "{agent} · {time} 후 멈췄어요",
    stopped_badge: "멈춤",
    stopped_build: "빌드 멈춤",
    stopped_notify: "에이전트를 멈췄어요.",
    interrupted_state: "Threadline이 마지막 실행을 멈췄어요",
    interrupted_line: "Threadline이 실행을 멈췄어요.",
    interrupted_head: "{agent} · {time} 후 Threadline이 멈췄어요",
    interrupted_badge: "중단됨",
    interrupted_build: "빌드 중단됨",
    interrupted_notify: "Threadline이 에이전트 작업을 멈췄어요.",
    unknown_state: "마지막 실행이 중간에 끝났어요",
    unknown_line: "실행이 중간에 끝났어요.",
    unknown_head: "{agent} · {time} 후 끝났어요",
    unknown_badge: "중간에 끝남",
    unknown_build: "빌드가 중간에 끝남",
    unknown_notify: "에이전트 작업이 중간에 끝났어요.",
  },
};

type Ended = { ok?: boolean | null; end?: RunEnd | null };

/** Why a run ended: what the event or the view says, else the most `ok` alone allows. Null while it runs. */
export function runEndOf(run: Ended | null | undefined): RunEnd | null {
  if (!run) return null;
  if (run.end) return run.end;
  if (run.ok == null) return null;
  return run.ok ? "finished" : "unknown";
}

/** The words for a run that did not finish. */
export function runEndText(end: Exclude<RunEnd, "finished">, form: RunEndForm, vars?: Record<string, string | number>): string {
  return tr(text)(`${end}_${form}`, vars);
}

/** Red is for a failure only; a stopped or interrupted run is neutral. */
export function runEndTone(end: RunEnd | null): "ok" | "bad" | "neutral" {
  return end === "finished" ? "ok" : end === "failed" ? "bad" : "neutral";
}

const STAGE: Record<string, Exclude<RunEnd, "finished">> = { build_failed: "failed", build_stopped: "stopped", build_interrupted: "interrupted", build_ended: "unknown" };

/** The reason behind a build stage's note, from the code the background service sends with it. */
export function runEndOfStage(code: string | undefined): Exclude<RunEnd, "finished"> | null {
  return (code && STAGE[code]) || null;
}

/** A piece of finished work that failed. A build that is not ok failed only when its run did. */
export function workFailed(item: { ok: boolean; kind: string; end?: RunEnd | null }): boolean {
  return !item.ok && (item.kind !== "build" || runEndOf(item) === "failed");
}
