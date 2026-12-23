import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import type { QueryClient } from "@tanstack/react-query";
import { call, type AutomationNotice, type CiNotice, type Event, type FeatureView, type PingKind, type PingPrefs, type PingView, type TermAgentStatus } from "@threadline/api-client";
import { agentName } from "../shared/agentName";
import { outcomeText } from "../features/automations";
import { muteKey, pausedNow, useNotifyPrefs } from "../shared/notifyPrefs";
import { tr, type Dict } from "../shared/i18n";
import { keys } from "../shared/queryKeys";
import { absoluteDate } from "../shared/time";
import { runEndOf, runEndText } from "../entities/feature";

const text: Dict<
  | "runDone" | "designsReadyOne" | "designsReady" | "noDesigns" | "checksPassed" | "checksFailed" | "merged" | "prOpened"
  | "screenFailed" | "docsReady" | "asked" | "blocked" | "ciFailed" | "prMerged" | "prClosed" | "termDone" | "termWaiting" | "termError"
  | "checksFailedOn" | "checksFailedPlain" | "readyToMerge" | "readyApproved" | "mergedByItself" | "reportTitle" | "reportReady"
> = {
  en: {
    runDone: "The agent finished. Take a look.",
    designsReadyOne: "{n} design is ready to pick.",
    designsReady: "{n} designs are ready to pick.",
    noDesigns: "No designs came back.",
    checksPassed: "Checks passed.",
    checksFailed: "Checks failed.",
    merged: "Merged into {target}.",
    prOpened: "Pull request opened.",
    docsReady: "Doc changes are ready to review.",
    screenFailed: "The {name} screen check failed.",
    asked: "The agent asked: {question}",
    blocked: "The agent needs permission to run {what}.",
    ciFailed: "CI checks failed on the pull request: {names}.",
    prMerged: "Pull request merged. The feature is shipped.",
    prClosed: "Pull request closed without merging.",
    termDone: "{agent} finished in the terminal.",
    termWaiting: "{agent} is waiting for you in the terminal.",
    termError: "{agent} stopped with an error in the terminal.",
    checksFailedOn: "Checks failed: {names}.",
    checksFailedPlain: "Checks failed.",
    readyToMerge: "Checks passed. Ready to merge.",
    readyApproved: "Approved and checks passed. Ready to merge.",
    mergedByItself: "Checks passed, so it was merged.",
    reportTitle: "Work report · {span}",
    reportReady: "The report for {repo} is ready to read and copy. It wasn’t sent anywhere.",
  },
  ko: {
    runDone: "에이전트가 작업을 마쳤어요. 확인해 보세요.",
    designsReadyOne: "디자인 시안 {n}개를 고를 수 있어요.",
    designsReady: "디자인 시안 {n}개를 고를 수 있어요.",
    noDesigns: "디자인 시안이 오지 않았어요.",
    checksPassed: "점검을 통과했어요.",
    checksFailed: "점검에 실패했어요.",
    merged: "{target}에 병합했어요.",
    prOpened: "PR을 열었어요.",
    docsReady: "검토할 문서 변경이 나왔어요.",
    screenFailed: "{name} 화면 점검에 실패했어요.",
    asked: "에이전트 질문: {question}",
    blocked: "에이전트가 {what} 실행 권한을 기다려요.",
    ciFailed: "PR의 CI 점검에 실패했어요: {names}.",
    prMerged: "PR이 병합돼서 출시를 마쳤어요.",
    prClosed: "PR이 병합되지 않고 닫혔어요.",
    termDone: "{agent}이(가) 터미널에서 작업을 마쳤어요.",
    termWaiting: "{agent}이(가) 터미널에서 나를 기다려요.",
    termError: "{agent}이(가) 터미널에서 오류로 멈췄어요.",
    checksFailedOn: "점검 실패: {names}",
    checksFailedPlain: "점검 실패",
    readyToMerge: "점검 통과 · 병합 가능",
    readyApproved: "승인·점검 통과 · 병합 가능",
    mergedByItself: "점검을 통과해 병합했어요.",
    reportTitle: "작업 보고 · {span}",
    reportReady: "{repo} 보고서를 읽고 복사할 수 있어요. 어디에도 보내지 않았어요.",
  },
};

let allowed: boolean | null = null;

async function canNotify(): Promise<boolean> {
  if (allowed !== null) return allowed;
  allowed = (await isPermissionGranted().catch(() => false)) || (await requestPermission().catch(() => "denied")) === "granted";
  return allowed;
}

export function message(event: Event): string | null {
  const k = event.kind;
  const t = tr(text);
  switch (k.type) {
    case "run_finished": {
      const end = runEndOf(k);
      if (!end || end === "finished") return t("runDone");
      return end === "stopped" ? null : runEndText(end, "notify");
    }
    case "design_round_finished":
      return k.variants.length > 0 ? t.plural(k.variants.length, "designsReadyOne", "designsReady") : t("noDesigns");
    case "checks_finished":
      return k.ok ? t("checksPassed") : t("checksFailed");
    case "screen_run_finished":
      return k.passed ? null : t("screenFailed", { name: k.name });
    case "shipped":
      return k.method === "merge" ? t("merged", { target: k.target }) : t("prOpened");
    case "docs_drafted":
      return k.ok && k.changes.length > 0 ? t("docsReady") : null;
    case "agent_asked":
      return t("asked", { question: k.question });
    case "tool_refused":
      return t("blocked", { what: k.target || k.tool });
    case "pr_checks":
      return k.failing.length > 0 ? t("ciFailed", { names: k.failing.join(", ") }) : null;
    case "pr_merged":
      return t("prMerged");
    case "pr_closed":
      return t("prClosed");
    default:
      return null;
  }
}

/** Which "waiting on you" kind an event is, so Settings → Notifications can turn it off. */
export function pingKindOf(event: Event): PingKind | null {
  const k = event.kind;
  switch (k.type) {
    case "agent_asked":
    case "tool_refused":
    case "spec_questions":
      return "question";
    case "design_round_finished":
      return k.variants.length > 0 ? "design" : "failed";
    case "run_finished": {
      const end = runEndOf(k);
      return !end || end === "finished" || end === "stopped" ? null : "failed";
    }
    case "checks_finished":
      return k.ok ? null : "failed";
    case "screen_run_finished":
      return k.passed ? null : "failed";
    case "pr_checks":
      return k.failing.length > 0 ? "failed" : null;
    default:
      return null;
  }
}

export function quietNow(p: Pick<PingPrefs, "quiet">, now = new Date()): boolean {
  if (!p.quiet || p.quiet.from === p.quiet.to) return false;
  const m = now.getHours() * 60 + now.getMinutes();
  return p.quiet.from < p.quiet.to ? m >= p.quiet.from && m < p.quiet.to : m >= p.quiet.from || m < p.quiet.to;
}

/** The kinds, quiet hours and pause from the background service, fetched once and kept fresh by Settings. */
function held(client: QueryClient, event: Event | null): boolean {
  return heldKind(client, event ? pingKindOf(event) : null);
}

function heldKind(client: QueryClient, kind: PingKind | null): boolean {
  const view = client.getQueryData<PingView>(keys.pings);
  if (!view) {
    void client.prefetchQuery({ queryKey: keys.pings, queryFn: () => call("pings.get") });
    return false;
  }
  return quietNow(view.prefs) || pausedNow(view.prefs) || (kind !== null && view.prefs.off.includes(kind));
}

/** An automation run's own notice says how it ended, so these steps of its feature stay quiet. */
const AUTOMATION_STEPS = new Set(["run_finished", "checks_finished", "shipped"]);

/** Only when Threadline isn't the window you're looking at. */
export function notifyIfAway(client: QueryClient, repo: string, event: Event) {
  const body = message(event);
  const prefs = useNotifyPrefs.getState();
  if (!body || document.hasFocus() || !prefs.enabled || prefs.muted.includes(muteKey(repo, event.feature_id)) || held(client, event)) return;
  const feature = client.getQueryData<FeatureView[]>(keys.features(repo))?.find((f) => f.id === event.feature_id);
  if (feature?.automation && AUTOMATION_STEPS.has(event.kind.type)) return;
  const title = feature?.title ?? event.feature_id;
  void canNotify().then((ok) => ok && sendNotification({ title: `${event.feature_id} · ${title}`, body, ...(prefs.sound ? { sound: "default" } : {}) }));
}

export function notifyAutomation(client: QueryClient, repo: string, notice: AutomationNotice) {
  const prefs = useNotifyPrefs.getState();
  if (document.hasFocus() || held(client, null) || !prefs.enabled || (notice.feature && prefs.muted.includes(muteKey(repo, notice.feature)))) return;
  const body = outcomeText(notice.outcome).text;
  void canNotify().then((ok) => ok && sendNotification({ title: notice.name, body, ...(prefs.sound ? { sound: "default" } : {}) }));
}

export function termAgentMessage(s: TermAgentStatus): string | null {
  const t = tr(text);
  const agent = agentName(s.agent);
  switch (s.state) {
    case "done":
      return t("termDone", { agent });
    case "waiting":
      return s.detail ?? t("termWaiting", { agent });
    case "error":
      return t("termError", { agent });
    default:
      return null;
  }
}

/** An agent in one of Threadline's terminals finished or needs you, told the same way as a feature's own runs. */
export function notifyTermAgent(client: QueryClient, s: TermAgentStatus) {
  const body = termAgentMessage(s);
  const prefs = useNotifyPrefs.getState();
  const kind: PingKind | null = s.state === "waiting" ? "question" : s.state === "error" ? "failed" : null;
  if (!body || document.hasFocus() || !prefs.enabled || prefs.muted.includes(muteKey(s.repo, s.feature)) || heldKind(client, kind)) return;
  const title = client.getQueryData<FeatureView[]>(keys.features(s.repo))?.find((f) => f.id === s.feature)?.title ?? agentName(s.agent);
  void canNotify().then((ok) => ok && sendNotification({ title: `${s.feature} · ${title}`, body, ...(prefs.sound ? { sound: "default" } : {}) }));
}

export function checksMessage(n: CiNotice): string {
  const t = tr(text);
  if (n.kind === "failed") return n.failing.length > 0 ? t("checksFailedOn", { names: n.failing.join(", ") }) : t("checksFailedPlain");
  if (n.kind === "merged") return t("mergedByItself");
  return n.review === "approved" ? t("readyApproved") : t("readyToMerge");
}

/** A pull request's remote checks failed, or it became ready to merge: told the same way as a feature's own steps. */
export function notifyChecks(client: QueryClient, repo: string, n: CiNotice) {
  const prefs = useNotifyPrefs.getState();
  const kind: PingKind = n.kind === "failed" ? "failed" : "ship";
  if (document.hasFocus() || !prefs.enabled || (n.feature && prefs.muted.includes(muteKey(repo, n.feature))) || heldKind(client, kind)) return;
  void canNotify().then((ok) => ok && sendNotification({ title: `#${n.number} · ${n.title}`, body: checksMessage(n), ...(prefs.sound ? { sound: "default" } : {}) }));
}

/** A report was prepared on schedule: told, never sent. */
export function notifyReport(client: QueryClient, repo: string, from_ms: number, to_ms: number) {
  const prefs = useNotifyPrefs.getState();
  if (document.hasFocus() || !prefs.enabled || heldKind(client, null)) return;
  const t = tr(text);
  const day = (ms: number) => absoluteDate(ms);
  const name = repo.split("/").pop() ?? repo;
  void canNotify().then((ok) => ok && sendNotification({ title: t("reportTitle", { span: `${day(from_ms)} – ${day(to_ms - 1)}` }), body: t("reportReady", { repo: name }), ...(prefs.sound ? { sound: "default" } : {}) }));
}
