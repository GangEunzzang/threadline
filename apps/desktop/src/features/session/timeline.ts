import type { Event, FileChange, RunEnd, SpecSuggestion, TaskKind } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";
import { resetTime } from "../../shared/time";
import { agentName } from "../../shared/agentName";
import { classifyPrompt } from "../../shared/systemPrompt";
import { runEndOf } from "../../entities/feature";

const text: Dict<
  | "created" | "specApproved" | "specApprovedNoDesign" | "checksPassed" | "checksFailed" | "verified" | "merged" | "prOpened" | "released" | "imageAdded"
  | "drafting" | "designsReadyOne" | "designsReady" | "noDesigns" | "designApproved" | "designSkipped" | "designReopened"
  | "questionsOne" | "questions" | "noGaps" | "criteria" | "revising" | "revised" | "notRevised" | "agentPinOne" | "agentPins" | "pinsSentOne" | "pinsSent"
  | "questionsOne" | "questions" | "noGaps" | "criteria" | "screenPassed" | "screenFailed" | "screenPassedOne" | "screenFailedOne" | "screenRuns"
  | "docsDrafting" | "docsReadyOne" | "docsReady" | "docsNone" | "docsFailed" | "docAccepted" | "docApplied"
  | "cleared" | "forkedInto" | "forkedFrom" | "adopted" | "compactFailed"
  | "limitResumes" | "limitResets" | "limitHit" | "limitGoingOn" | "limitStays" | "switched" | "switchedBack" | "handedOff" | "handedFresh" | "attemptsStarted" | "attemptKept" | "attemptsDropped" | "branchFrom" | "threadAdopted" | "automation" | "stackedOn" | "restacked" | "branchUpdated" | "asked" | "ciFailed" | "ciPassed" | "prMerged" | "prClosed" | "committed" | "amended" | "renamed" | "notesOne" | "notes"
  | "cloudMoving" | "cloudReady" | "cloudPulledOne" | "cloudPulled" | "cloudStoppedIdle" | "cloudStopped" | "cloudFailed" | "cloudBackOne" | "cloudBack"
> = {
  en: {
    created: "Feature created. Edit the spec on the right, then approve it.",
    specApproved: "Spec approved. Draft designs on the Design tab, or tell the agent what to build.",
    specApprovedNoDesign: "Spec approved. No design step for this one. Tell the agent what to build.",
    checksPassed: "Checks passed · {command}",
    checksFailed: "Checks failed · {command}",
    verified: "You marked the changes as verified.",
    merged: "Merged into {target} as {commit}.",
    prOpened: "Pull request opened against {target}.",
    released: "Released to {env} in release {n}.",
    imageAdded: "You added an image as a design option.",
    drafting: "Drafting designs · round {round}",
    designsReadyOne: "{n} design ready. Open the Design tab to pick one.",
    designsReady: "{n} designs ready. Open the Design tab to pick one.",
    noDesigns: "No designs came back this round.",
    designApproved: "Design {key} approved. Tell the agent to build it.",
    designSkipped: "Design skipped.",
    designReopened: "Design opened again. Draft or add designs on the Design step.",
    questionsOne: "The agent asked {n} question about the spec.",
    questions: "The agent asked {n} questions about the spec.",
    noGaps: "The agent found no gaps in the spec.",
    criteria: "{met} of {total} done-when items met",
    revising: "Revising option {key} · v{revision}",
    revised: "Option {key} v{revision} is ready. The earlier version is kept.",
    notRevised: "Option {key} didn’t change this time.",
    agentPinOne: "The agent left {n} pin on the designs.",
    agentPins: "The agent left {n} pins on the designs.",
    pinsSentOne: "{n} pin sent to the agent.",
    pinsSent: "{n} pins sent to the agent.",
    docsDrafting: "Drafting doc changes from what shipped",
    docsReadyOne: "{n} doc change ready. Review it on the Docs screen.",
    docsReady: "{n} doc changes ready. Review them on the Docs screen.",
    docsNone: "No doc changes needed.",
    docsFailed: "Couldn’t draft doc changes.",
    docAccepted: "Doc change to {path} accepted into {into}.",
    docApplied: "Doc change to {path} added from {source}.",
    screenPassed: "Screen check passed · {name} · {passed} of {total} steps",
    screenFailed: "Screen check failed · {name} · {passed} of {total} steps",
    screenPassedOne: "Screen check passed · {name} · {passed} of {total} step",
    screenFailedOne: "Screen check failed · {name} · {passed} of {total} step",
    screenRuns: " · run {n} times",
    cleared: "Chat cleared. The agent starts fresh from your next message.",
    forkedInto: "Forked into {id}",
    forkedFrom: "Forked from {id}. This chat goes on from there in its own folder and branch.",
    adopted: "Continuing a {agent} session · {title}",
    compactFailed: "Couldn’t compact the chat.",
    limitResumes: "Hit the rate limit, resumes {time}",
    limitResets: "Hit the rate limit · resets {time}",
    limitHit: "Hit the rate limit",
    limitGoingOn: "The limit reset. Going on.",
    limitStays: "Won’t go on by itself.",
    switched: "Switched {agent} to {to} — {from} hit its limit.",
    handedOff: "Handed off from {from} to {to}",
    handedFresh: "Handed off to a fresh {to} session",
    attemptsStarted: "Trying {n} ways: {agents}",
    attemptKept: "Kept {id} out of {n} attempts",
    attemptsDropped: "Dropped the attempts",
    switchedBack: "Switched {agent} to {to} — {from} hit its limit. Back to it after {time}.",
    branchFrom: "Starts from {from}.",
    threadAdopted: "Started from collected work: {name}",
    automation: "Started by the automation “{name}”.",
    stackedOn: "Builds on {parent}, starting from its branch.",
    restacked: "{parent} landed. Moved onto {onto}; the pull request goes there now.",
    branchUpdated: "Brought in the latest {from}.",
    asked: "Asked you · {question}",
    ciFailed: "CI checks failed · {names}",
    ciPassed: "CI checks passed.",
    prMerged: "Pull request merged.",
    prClosed: "Pull request closed without merging.",
    cloudMoving: "Moving to {label}…",
    cloudReady: "Running on {label} · {name}",
    cloudPulledOne: "{n} file came back from the cloud machine.",
    cloudPulled: "{n} files came back from the cloud machine.",
    cloudStoppedIdle: "Cloud machine stopped after {min} min idle.",
    cloudStopped: "Cloud machine stopped.",
    cloudFailed: "Cloud machine: {message}",
    cloudBackOne: "Back on this Mac · {n} file brought back.",
    cloudBack: "Back on this Mac · {n} files brought back.",
    committed: "Committed · {subject}",
    amended: "Amended the last commit · {subject}",
    renamed: "Branch renamed to {to}.",
    notesOne: "{n} note on changed lines. See it in Changes.",
    notes: "{n} notes on changed lines. See them in Changes.",
  },
  ko: {
    created: "기능을 만들었어요. 오른쪽에서 스펙을 고친 뒤 승인해 주세요.",
    specApproved: "스펙을 승인했어요. 디자인 탭에서 시안을 그리거나, 에이전트에게 만들 걸 알려 주세요.",
    specApprovedNoDesign: "스펙을 승인했어요. 이번에는 디자인 단계가 없어요. 에이전트에게 만들 걸 알려 주세요.",
    checksPassed: "점검 통과 · {command}",
    checksFailed: "점검 실패 · {command}",
    verified: "변경을 확인했다고 표시했어요.",
    merged: "{target}에 병합했어요 ({commit}).",
    prOpened: "{target} 대상으로 PR을 열었어요.",
    released: "{env}에 배포했어요 (릴리스 {n}).",
    imageAdded: "이미지를 디자인 시안으로 추가했어요.",
    drafting: "디자인 시안을 그리는 중 · {round}회차",
    designsReadyOne: "디자인 시안 {n}개가 나왔어요. 디자인 탭에서 하나를 골라 주세요.",
    designsReady: "디자인 시안 {n}개가 나왔어요. 디자인 탭에서 하나를 골라 주세요.",
    noDesigns: "이번 회차에는 디자인 시안이 나오지 않았어요.",
    designApproved: "디자인 시안 {key} 승인했어요. 에이전트에게 만들어 달라고 해 주세요.",
    designSkipped: "디자인을 건너뛰었어요.",
    designReopened: "디자인을 다시 열었어요. 디자인 단계에서 시안을 그리거나 추가해 주세요.",
    questionsOne: "에이전트가 스펙에 대해 질문 {n}개를 남겼어요.",
    questions: "에이전트가 스펙에 대해 질문 {n}개를 남겼어요.",
    noGaps: "에이전트가 스펙에서 빠진 곳을 찾지 못했어요.",
    criteria: "완료 조건 {total}개 중 {met}개 충족",
    revising: "시안 {key} 고치는 중 · v{revision}",
    revised: "시안 {key} v{revision}이(가) 나왔어요. 이전 버전도 남겨 뒀어요.",
    notRevised: "이번에는 시안 {key}이(가) 바뀌지 않았어요.",
    agentPinOne: "에이전트가 시안에 핀 {n}개를 남겼어요.",
    agentPins: "에이전트가 시안에 핀 {n}개를 남겼어요.",
    pinsSentOne: "에이전트에게 핀 {n}개를 보냈어요.",
    pinsSent: "에이전트에게 핀 {n}개를 보냈어요.",
    docsDrafting: "출시한 내용으로 문서 변경을 만드는 중",
    docsReadyOne: "문서 변경 {n}개가 나왔어요. 문서 화면에서 검토해 주세요.",
    docsReady: "문서 변경 {n}개가 나왔어요. 문서 화면에서 검토해 주세요.",
    docsNone: "바꿀 문서가 없어요.",
    docsFailed: "문서 변경을 만들지 못했어요.",
    docAccepted: "{path} 문서 변경을 {into}에 반영했어요.",
    docApplied: "{source}의 {path} 문서 변경을 넣었어요.",
    screenPassed: "화면 점검 통과 · {name} · {total}단계 중 {passed}단계",
    screenFailed: "화면 점검 실패 · {name} · {total}단계 중 {passed}단계",
    screenPassedOne: "화면 점검 통과 · {name} · {total}단계 중 {passed}단계",
    screenFailedOne: "화면 점검 실패 · {name} · {total}단계 중 {passed}단계",
    screenRuns: " · {n}번 실행",
    cleared: "대화를 비웠어요. 다음 메시지부터 에이전트가 새로 시작해요.",
    forkedInto: "{id}(으)로 포크함",
    forkedFrom: "{id}에서 포크함. 이 대화는 자기 폴더와 브랜치에서 이어져요.",
    adopted: "{agent} 세션 이어 가기 · {title}",
    compactFailed: "대화를 줄이지 못했어요.",
    limitResumes: "사용 한도 도달 · {time}에 재개",
    limitResets: "사용 한도 도달 · {time} 초기화",
    limitHit: "사용 한도 도달",
    limitGoingOn: "한도 초기화 · 이어서 진행",
    limitStays: "자동 재개 취소",
    switched: "{agent} 계정 전환 · {from} 한도 도달 → {to}",
    handedOff: "{from}에서 {to}(으)로 인계",
    handedFresh: "새 {to} 세션으로 인계",
    attemptsStarted: "{n}가지 방법으로 시도: {agents}",
    attemptKept: "시도 {n}개 중 {id} 남김",
    attemptsDropped: "시도 모두 버림",
    switchedBack: "{agent} 계정 전환 · {from} 한도 도달 → {to} · {time} 이후 복귀",
    branchFrom: "{from}에서 시작해요.",
    threadAdopted: "수집된 작업에서 시작: {name}",
    automation: "자동화 “{name}”에서 시작",
    stackedOn: "{parent} 위에 쌓음 · 그 브랜치에서 시작",
    restacked: "{parent} 병합됨 · {onto} 위로 이동, PR 대상도 {onto}",
    branchUpdated: "{from}의 최신 변경을 가져왔어요.",
    asked: "질문 · {question}",
    ciFailed: "CI 점검 실패 · {names}",
    ciPassed: "CI 점검을 통과했어요.",
    prMerged: "PR을 병합했어요.",
    prClosed: "PR이 병합되지 않고 닫혔어요.",
    cloudMoving: "{label}(으)로 옮기는 중…",
    cloudReady: "{label}에서 실행 중 · {name}",
    cloudPulledOne: "클라우드 머신에서 파일 {n}개를 가져왔어요.",
    cloudPulled: "클라우드 머신에서 파일 {n}개를 가져왔어요.",
    cloudStoppedIdle: "{min}분 동안 쉬어서 클라우드 머신을 멈췄어요.",
    cloudStopped: "클라우드 머신을 멈췄어요.",
    cloudFailed: "클라우드 머신 · {message}",
    cloudBackOne: "이 Mac으로 돌아왔어요 · 파일 {n}개 가져옴",
    cloudBack: "이 Mac으로 돌아왔어요 · 파일 {n}개 가져옴",
    committed: "커밋했어요 · {subject}",
    amended: "마지막 커밋을 고쳤어요 · {subject}",
    renamed: "브랜치 이름을 바꿨어요 · {to}",
    notesOne: "바뀐 줄에 메모 {n}개를 남겼어요. 변경 내용에서 볼 수 있어요.",
    notes: "바뀐 줄에 메모 {n}개를 남겼어요. 변경 내용에서 볼 수 있어요.",
  },
};

export type PlanItem = { state: "done" | "doing" | "todo"; text: string };
export type ComputerStepView = { name: string; action: string; ok: boolean; detail: string; shot: string | null; ms: number };
export type ComputerBlock = { type: "computer"; run: string; app: string; steps: ComputerStepView[] };
export type Block = { type: "text"; text: string } | { type: "steps"; steps: { tool: string; target: string }[] } | { type: "plan"; items: PlanItem[] } | ComputerBlock;

export function parsePlan(target: string): PlanItem[] {
  return target
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => ({ state: l.startsWith("[x]") ? "done" : l.startsWith("[~]") ? "doing" : "todo", text: l.replace(/^\[[ x~]\]\s*/, "") }) as PlanItem);
}

export function tokenCount(n: number): string {
  const short = (v: number, unit: string) => `${v >= 100 ? Math.round(v) : Number(v.toFixed(1))}${unit}`;
  if (n >= 1_000_000) return short(n / 1_000_000, "M");
  if (n >= 1_000) return short(n / 1_000, "k");
  return String(n);
}

export type Task = {
  id: string;
  kind: TaskKind;
  name: string;
  description: string;
  prompt: string;
  steps: { tool: string; target: string }[];
  state: "running" | "done" | "failed" | "stopped";
  summary: string | null;
  startedAt: number;
  durationMs: number | null;
};
export type Refusal = { tool: string; target: string; rule: string; allowed: null | "once" | "always" };

/** `mcp__pencil__get_guidelines` reads as `pencil · get_guidelines`. */
export function toolLabel(tool: string): string {
  const m = /^mcp__(.+?)__(.+)$/.exec(tool);
  return m ? `${m[1]} · ${m[2]}` : tool;
}

/** For an MCP tool, its server and the rule that allows all of that server's tools. */
export function serverOf(tool: string): { name: string; rule: string } | null {
  const m = /^mcp__(.+?)__(.+)$/.exec(tool);
  const server = m?.[1];
  return server ? { name: server, rule: `mcp__${server}__*` } : null;
}

export type AgentItem = {
  kind: "agent";
  key: string;
  seq: number;
  /** The message whose run this is; forks continue after it. */
  turn: number | null;
  tasks: Task[];
  agent: string;
  branch: string;
  blocks: Block[];
  files: FileChange[];
  /** The files whose numbers moved since the run before: a turn doesn't list again what an earlier one already showed. */
  changed: FileChange[];
  finished: null | { ok: boolean; end: RunEnd; summary: string | null; durationMs: number; costUsd: number | null };
  /** Input plus output tokens, when the agent reports them. */
  tokens: number | null;
  suggestions: SpecSuggestion[];
  refused: Refusal[];
  /** The run went on after a message sent mid-run; the rest shows below that message. */
  continued: boolean;
};

export type CompactItem = {
  kind: "compact";
  key: string;
  seq: number;
  state: "running" | "done" | "failed";
  before: number | null;
  after: number | null;
  summary: string | null;
  command: string;
  earlier: Item[];
};

export type RewoundItem = { kind: "rewound"; key: string; seq: number; to: string; chat: boolean; files: boolean; hidden: Item[] };

/** The agent asked to drive a desktop app; `answer` once the person replied. */
export type ComputerAskItem = { kind: "computer_ask"; key: string; seq: number; app: string; answer: null | "once" | "always" | "deny" };

export type Item =
  | { kind: "user"; key: string; seq: number; text: string; at: number; handoff?: boolean; edits?: { option: string; count: number }; note?: { label: string; detail?: string }; times?: number }
  | { kind: "system"; key: string; seq: number; text: string; tone: "ok" | "bad" | "neutral"; feature?: string; times?: number }
  | AgentItem
  | CompactItem
  | RewoundItem
  | ComputerAskItem
  | (ComputerBlock & { kind: "computer"; key: string; seq: number });

type Draft<T> = T extends unknown ? Omit<T, "seq"> : never;

/** `FEAT-1-run-12` → 12, the message that started the run. */
/** The agent's own words for a plan limit (e.g. "Claude AI usage limit reached|1797000000"); the limit row says it better. */
export function saysLimitHit(text: string): boolean {
  return /usage limit|rate limit|hit your limit|limit reached|limit has been reached/i.test(text);
}

/** A run that failed because the agent isn't signed in, or its sign-in ran out. */
export function saysSignedOut(text: string): boolean {
  return /not logged in|please run \/login|invalid api key|oauth token (has )?expired|authentication[_ ]error|run `?codex login/i.test(text);
}

export function runSeq(runId: string): number | null {
  const n = Number(runId.split("-run-")[1]);
  return Number.isFinite(n) ? n : null;
}

/** The helpers of the latest run that had any. */
export function latestTasks(items: Item[]): { tasks: Task[]; running: boolean; agent: string } | null {
  for (let i = items.length - 1; i >= 0; i--) {
    const it = items[i];
    if (it?.kind === "agent" && it.tasks.length > 0) return { tasks: it.tasks, running: !it.finished, agent: it.agent };
  }
  return null;
}

/** The run a helper belongs to, also when the chat before a compaction is folded away. */
export function tasksWith(items: Item[], task: string | null): { tasks: Task[]; agent: string } | null {
  const runs: AgentItem[] = [];
  const walk = (list: Item[]) => {
    for (const it of list) {
      if (it.kind === "compact") walk(it.earlier);
      if (it.kind === "agent" && it.tasks.length > 0) runs.push(it);
    }
  };
  walk(items);
  const run = (task ? runs.find((r) => r.tasks.some((x) => x.id === task)) : undefined) ?? runs[runs.length - 1];
  return run ? { tasks: run.tasks, agent: run.agent } : null;
}

/** Rewound ranges `[from, to)` by event seq, for rewinds that weren't undone. */
function hiddenRanges(events: Event[]): { from: number; to: number }[] {
  const undone = new Set(events.flatMap((e) => (e.kind.type === "rewind_undone" ? [e.kind.rewind] : [])));
  return events.flatMap((e) => (e.kind.type === "rewound" && e.kind.chat && !undone.has(e.seq) ? [{ from: e.kind.seq, to: e.seq }] : []));
}

/** The first words of the message the design editor sends with a person's hand edits. */
export const EDITS_PREFIX = "Hand edits to design option ";

/** Which option a hand-edits message is about and how many changes it lists; undefined for any other message. */
export function designEdits(text: string): { option: string; count: number } | undefined {
  if (!text.startsWith(EDITS_PREFIX)) return undefined;
  const option = text.slice(EDITS_PREFIX.length).split(/[\s(]/)[0] ?? "";
  return { option, count: text.split("\n").filter((l) => /^\d+\. /.test(l)).length };
}

export function buildTimeline(events: Event[]): Item[] {
  const t = tr(text);
  const items: Item[] = [];
  let at = 0;
  const push = (item: Draft<Item>) => items.push({ ...item, seq: at } as Item);
  const compacts = new Map<string, CompactItem>();
  const tasks = new Map<string, Task>();
  const texts = new Map<number, string>();
  const undone = new Set(events.flatMap((e) => (e.kind.type === "rewind_undone" ? [e.kind.rewind] : [])));
  const runs = new Map<string, AgentItem>();
  let current: string | null = null;
  const imported = new Set<number>();
  let agentPins: { item: Extract<Item, { kind: "system" }>; n: number } | null = null;
  const screenRuns = new Map<string, { item: Item; count: number }>();
  const asks = new Map<string, ComputerAskItem>();
  let idleMin = 20;
  let cloudLabel = "";
  let stackedOn: string | null = null;
  let restacked = false;
  let handoff = false;
  let lastCriteria = "";
  const attempts = new Map<number, number>();
  const noDesign = new Set<number>();
  events.forEach((e, i) => {
    const next = events[i + 1];
    if (e.kind.type === "spec_approved" && next?.kind.type === "design_skipped") noDesign.add(e.seq).add(next.seq);
  });
  for (const e of events) {
    const k = e.kind;
    if (!["restacked", "branch_updated", "files_changed", "shipped"].includes(k.type)) restacked = false;
    at = e.seq;
    switch (k.type) {
      case "feature_created":
        push({ kind: "system", key: `s${e.seq}`, text: t("created"), tone: "neutral" });
        break;
      case "spec_approved":
        push({ kind: "system", key: `s${e.seq}`, text: t(noDesign.has(e.seq) ? "specApprovedNoDesign" : "specApproved"), tone: "ok" });
        break;
      case "message_sent": {
        texts.set(e.seq, k.text);
        push({ kind: "user", key: `u${e.seq}`, text: k.text, at: e.at_ms, handoff, edits: designEdits(k.text), note: classifyPrompt(k.text) ?? undefined });
        handoff = false;
        const before = current ? runs.get(current) : undefined;
        if (current && before && !before.finished) {
          before.continued = true;
          const after: AgentItem = { ...before, key: `r${e.seq}c`, seq: e.seq, blocks: [], files: [], changed: [], refused: [], continued: false };
          runs.set(current, after);
          items.push(after);
        }
        break;
      }
      case "run_started": {
        const left = current ? runs.get(current) : undefined;
        if (left && !left.finished && left.blocks.length === 0 && left.key.endsWith("c")) items.splice(items.indexOf(left), 1);
        if (k.purpose === "compact") {
          const turn = runSeq(k.run_id);
          const card: CompactItem = { kind: "compact", key: `c${e.seq}`, seq: e.seq, state: "running", before: null, after: null, summary: null, command: (turn != null && texts.get(turn)) || "/compact", earlier: [] };
          compacts.set(k.run_id, card);
          items.push(card);
          current = null;
          break;
        }
        current = k.run_id;
        const item: AgentItem = { kind: "agent", key: `r${e.seq}`, seq: e.seq, turn: runSeq(k.run_id), tasks: [], agent: k.agent, branch: k.branch, blocks: [], files: [], changed: [], finished: null, tokens: null, suggestions: [], refused: [], continued: false };
        runs.set(k.run_id, item);
        items.push(item);
        break;
      }
      case "spec_suggestions": {
        const run = runs.get(k.run_id);
        if (run) run.suggestions = k.items;
        break;
      }
      case "agent_text": {
        runs.get(k.run_id)?.blocks.push({ type: "text", text: k.text });
        break;
      }
      case "agent_tool": {
        const run = runs.get(k.run_id);
        if (!run) break;
        if (k.tool === "TodoWrite") {
          const plan = run.blocks.find((b) => b.type === "plan");
          if (plan && plan.type === "plan") plan.items = parsePlan(k.target);
          else run.blocks.push({ type: "plan", items: parsePlan(k.target) });
          break;
        }
        const last = run.blocks[run.blocks.length - 1];
        if (last?.type === "steps") last.steps.push({ tool: k.tool, target: k.target });
        else run.blocks.push({ type: "steps", steps: [{ tool: k.tool, target: k.target }] });
        break;
      }
      case "agent_usage": {
        const run = runs.get(k.run_id);
        if (run) run.tokens = (run.tokens ?? 0) + k.input_tokens + k.output_tokens;
        break;
      }
      case "tool_refused": {
        runs.get(k.run_id)?.refused.push({ tool: k.tool, target: k.target, rule: k.rule, allowed: null });
        break;
      }
      case "tool_allowed": {
        for (const run of runs.values())
          for (const r of run.refused) if (!r.allowed && (r.rule === k.rule || serverOf(r.tool)?.rule === k.rule)) r.allowed = k.always ? "always" : "once";
        break;
      }
      case "files_changed": {
        const run = runs.get(k.run_id);
        if (run && !run.finished) run.files = k.files;
        break;
      }
      case "run_finished": {
        const card = compacts.get(k.run_id);
        if (card && card.state === "running") card.state = k.ok ? "done" : "failed";
        const run = runs.get(k.run_id);
        if (run) {
          run.finished = { ok: k.ok, end: runEndOf(k) ?? "unknown", summary: k.summary, durationMs: k.duration_ms, costUsd: k.cost_usd };
          for (const task of run.tasks) if (task.state === "running") task.state = "stopped";
        }
        break;
      }
      case "compacted": {
        const card = compacts.get(k.run_id);
        if (card) Object.assign(card, { state: "done", before: k.before_tokens, after: k.after_tokens, summary: k.summary });
        break;
      }
      case "task_started": {
        const run = runs.get(k.run_id);
        const task: Task = { id: k.task, kind: k.kind, name: k.name, description: k.description, prompt: k.prompt, steps: [], state: "running", summary: null, startedAt: e.at_ms, durationMs: null };
        tasks.set(k.task, task);
        run?.tasks.push(task);
        break;
      }
      case "task_step":
        tasks.get(k.task)?.steps.push({ tool: k.tool, target: k.target });
        break;
      case "task_finished": {
        const task = tasks.get(k.task);
        if (task) Object.assign(task, { state: k.status, summary: k.summary, durationMs: k.duration_ms || e.at_ms - task.startedAt });
        break;
      }
      case "rewound":
        if (undone.has(e.seq)) break;
        push({ kind: "rewound", key: `w${e.seq}`, to: texts.get(k.seq) ?? "", chat: k.chat, files: k.files, hidden: [] });
        break;
      case "session_cleared":
        push({ kind: "system", key: `s${e.seq}`, text: t("cleared"), tone: "neutral" });
        break;
      case "forked":
        push({ kind: "system", key: `s${e.seq}`, text: t("forkedInto", { id: k.into }), tone: "neutral", feature: k.into });
        break;
      case "forked_from":
        push({ kind: "system", key: `s${e.seq}`, text: t("forkedFrom", { id: k.source }), tone: "neutral", feature: k.source });
        break;
      case "session_adopted":
        push({ kind: "system", key: `s${e.seq}`, text: t("adopted", { agent: agentLabel(k.session.agent), title: k.title }), tone: "neutral" });
        break;
      case "run_paused":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.resets_ms == null ? t("limitHit") : t(k.resumes ? "limitResumes" : "limitResets", { time: resetTime(k.resets_ms) }),
          tone: "bad",
        });
        break;
      case "account_switched":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: t(k.back_ms == null ? "switched" : "switchedBack", { agent: agentLabel(k.agent), to: k.to_label, from: k.from_label, time: k.back_ms == null ? "" : resetTime(k.back_ms) }),
          tone: "neutral",
        });
        break;
      case "attempts_started":
        attempts.set(k.group, k.attempts.length);
        push({ kind: "system", key: `s${e.seq}`, text: t("attemptsStarted", { n: k.attempts.length, agents: k.attempts.map((a) => agentLabel(a.agent)).join(", ") }), tone: "neutral" });
        break;
      case "attempt_picked":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.winner ? t("attemptKept", { id: k.winner, n: attempts.get(k.group) ?? k.kept.length + 1 }) : t("attemptsDropped"),
          tone: k.winner ? "ok" : "neutral",
          feature: k.winner ?? undefined,
        });
        break;
      case "handed_off":
        handoff = true;
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.from && k.from !== k.to ? t("handedOff", { from: agentLabel(k.from), to: agentLabel(k.to) }) : t("handedFresh", { to: agentLabel(k.to) }),
          tone: "neutral",
        });
        break;
      case "pause_ended":
        push({ kind: "system", key: `s${e.seq}`, text: t(k.resumed ? "limitGoingOn" : "limitStays"), tone: "neutral" });
        break;
      case "checks_finished":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: t(k.ok ? "checksPassed" : "checksFailed", { command: k.command }),
          tone: k.ok ? "ok" : "bad",
        });
        break;
      case "qa_verified":
        push({ kind: "system", key: `s${e.seq}`, text: t("verified"), tone: "ok" });
        break;
      case "screen_run_finished": {
        const before = screenRuns.get(k.screen);
        if (before) items.splice(items.indexOf(before.item), 1);
        const count = (before?.count ?? 0) + 1;
        const item: Item = {
          kind: "system",
          key: `screen-${k.screen}`,
          seq: e.seq,
          text: t.plural(k.steps, k.passed ? "screenPassedOne" : "screenFailedOne", k.passed ? "screenPassed" : "screenFailed", { name: k.name, passed: k.steps_passed, total: k.steps }) + (count > 1 ? t("screenRuns", { n: count }) : ""),
          tone: k.passed ? "ok" : "bad",
        };
        screenRuns.set(k.screen, { item, count });
        items.push(item);
        break;
      }
      case "shipped":
        if (restacked && k.method === "pull_request") {
          restacked = false;
          break;
        }
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.method === "merge" ? t("merged", { target: k.target, commit: k.commit.slice(0, 7) }) : t("prOpened", { target: k.target }),
          tone: "ok",
        });
        break;
      case "released":
        push({ kind: "system", key: `s${e.seq}`, text: t("released", { env: k.environment, n: k.release }), tone: "ok" });
        break;
      case "design_requested":
        if (k.brief.startsWith("Imported ")) {
          imported.add(k.round);
          push({ kind: "system", key: `s${e.seq}`, text: t("imageAdded"), tone: "neutral" });
        } else push({ kind: "system", key: `s${e.seq}`, text: t("drafting", { round: k.round }), tone: "neutral" });
        break;
      case "design_round_finished":
        if (imported.has(k.round)) break;
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.variants.length > 0 ? t.plural(k.variants.length, "designsReadyOne", "designsReady") : t("noDesigns"),
          tone: k.variants.length > 0 ? "ok" : "bad",
        });
        break;
      case "design_approved":
        push({ kind: "system", key: `s${e.seq}`, text: t("designApproved", { key: k.key }), tone: "ok" });
        break;
      case "design_skipped":
        if (noDesign.has(e.seq)) break;
        push({ kind: "system", key: `s${e.seq}`, text: t("designSkipped"), tone: "neutral" });
        break;
      case "design_reopened":
        push({ kind: "system", key: `s${e.seq}`, text: t("designReopened"), tone: "neutral" });
        break;
      case "spec_questions":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.questions.length > 0 ? t.plural(k.questions.length, "questionsOne", "questions") : t("noGaps"),
          tone: k.questions.length > 0 ? "neutral" : "ok",
        });
        break;
      case "criteria_report": {
        const met = k.items.filter((i) => i.status === "done").length;
        const line = t("criteria", { met, total: k.items.length });
        if (line !== lastCriteria) push({ kind: "system", key: `s${e.seq}`, text: line, tone: met === k.items.length ? "ok" : "neutral" });
        lastCriteria = line;
        break;
      }
      case "design_revision_requested":
        push({ kind: "system", key: `s${e.seq}`, text: t("revising", { key: k.key, revision: k.revision }), tone: "neutral" });
        break;
      case "design_revised":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.variant ? t("revised", { key: k.key, revision: k.revision }) : t("notRevised", { key: k.key }),
          tone: k.variant ? "ok" : "bad",
        });
        break;
      case "pin_added": {
        if (k.pin.by !== "agent") break;
        if (agentPins && items[items.length - 1] === agentPins.item) agentPins.n += 1;
        else {
          agentPins = { item: { kind: "system", key: `s${e.seq}`, seq: e.seq, text: "", tone: "neutral" }, n: 1 };
          items.push(agentPins.item);
        }
        agentPins.item.text = t.plural(agentPins.n, "agentPinOne", "agentPins");
        break;
      }
      case "pins_sent":
        push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.ids.length, "pinsSentOne", "pinsSent"), tone: "neutral" });
        break;
      case "docs_draft_started":
        push({ kind: "system", key: `s${e.seq}`, text: t("docsDrafting"), tone: "neutral" });
        break;
      case "docs_drafted":
        push({
          kind: "system",
          key: `s${e.seq}`,
          text: !k.ok ? t("docsFailed") : k.changes.length > 0 ? t.plural(k.changes.length, "docsReadyOne", "docsReady") : t("docsNone"),
          tone: !k.ok ? "bad" : k.changes.length > 0 ? "ok" : "neutral",
        });
        break;
      case "doc_change_accepted":
        push({ kind: "system", key: `s${e.seq}`, text: t("docAccepted", { path: k.path, into: k.into }), tone: "ok" });
        break;
      case "docs_applied":
        push({ kind: "system", key: `s${e.seq}`, text: t("docApplied", { path: k.path, source: k.source }), tone: "neutral" });
        break;
      case "stacked_on":
        stackedOn = k.parent;
        push({ kind: "system", key: `s${e.seq}`, text: t("stackedOn", { parent: k.parent }), tone: "neutral" });
        break;
      case "restacked":
        restacked = true;
        push({ kind: "system", key: `s${e.seq}`, text: t("restacked", { parent: stackedOn ?? "", onto: k.onto }), tone: "neutral" });
        break;
      case "thread_adopted":
        push({ kind: "system", key: `s${e.seq}`, text: t("threadAdopted", { name: k.issue_key ? `${k.issue_key} · ${k.title}` : k.title }), tone: "neutral" });
        break;
      case "branch_from_chosen":
        push({ kind: "system", key: `s${e.seq}`, text: t("branchFrom", { from: k.from }), tone: "neutral" });
        break;
      case "automation_started":
        push({ kind: "system", key: `s${e.seq}`, text: t("automation", { name: k.name }), tone: "neutral" });
        break;
      case "branch_updated":
        push({ kind: "system", key: `s${e.seq}`, text: t("branchUpdated", { from: k.from }), tone: "neutral" });
        break;
      case "agent_asked": {
        const said = runs.get(k.run_id)?.blocks.some((b) => b.type === "text" && b.text.includes(k.question));
        if (!said) push({ kind: "system", key: `s${e.seq}`, text: t("asked", { question: k.question }), tone: "neutral" });
        break;
      }
      case "pr_checks":
        push(
          k.failing.length > 0
            ? { kind: "system", key: `s${e.seq}`, text: t("ciFailed", { names: k.failing.join(", ") }), tone: "bad" }
            : { kind: "system", key: `s${e.seq}`, text: t("ciPassed"), tone: "ok" },
        );
        break;
      case "pr_merged":
        push({ kind: "system", key: `s${e.seq}`, text: t("prMerged"), tone: "ok" });
        break;
      case "pr_closed":
        push({ kind: "system", key: `s${e.seq}`, text: t("prClosed"), tone: "bad" });
        break;
      case "computer_asked": {
        const ask: ComputerAskItem = { kind: "computer_ask", key: `ca${e.seq}`, seq: e.seq, app: k.app, answer: null };
        asks.set(k.app.toLowerCase(), ask);
        items.push(ask);
        break;
      }
      case "computer_answered": {
        const ask = asks.get(k.app.toLowerCase());
        if (ask && !ask.answer) ask.answer = k.answer;
        break;
      }
      case "computer_used": {
        const step: ComputerStepView = { name: k.name, action: k.action, ok: k.ok, detail: k.detail, shot: k.shot, ms: k.ms };
        const run = current ? runs.get(current) : undefined;
        const host: Block[] | null = run && !run.finished ? run.blocks : null;
        const last = host ? host[host.length - 1] : null;
        if (last?.type === "computer" && last.run === k.run && last.app === k.app) last.steps.push(step);
        else if (host) host.push({ type: "computer", run: k.run, app: k.app, steps: [step] });
        else {
          const prev = items[items.length - 1];
          if (prev?.kind === "computer" && prev.run === k.run && prev.app === k.app) prev.steps.push(step);
          else push({ kind: "computer", key: `cu${e.seq}`, type: "computer", run: k.run, app: k.app, steps: [step] });
        }
        break;
      }
      case "cloud_requested":
        idleMin = k.idle_min;
        cloudLabel = k.label;
        push({ kind: "system", key: `s${e.seq}`, text: t("cloudMoving", { label: k.label }), tone: "neutral" });
        break;
      case "cloud_ready":
        push({ kind: "system", key: `s${e.seq}`, text: t("cloudReady", { label: cloudLabel, name: k.name }), tone: "ok" });
        break;
      case "cloud_pulled":
        if (k.files > 0) push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.files, "cloudPulledOne", "cloudPulled"), tone: "neutral" });
        break;
      case "cloud_stopped":
        push({ kind: "system", key: `s${e.seq}`, text: k.by === "idle" ? t("cloudStoppedIdle", { min: idleMin }) : t("cloudStopped"), tone: "neutral" });
        break;
      case "cloud_failed":
        push({ kind: "system", key: `s${e.seq}`, text: t("cloudFailed", { message: k.message }), tone: "bad" });
        break;
      case "cloud_removed":
        push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.files, "cloudBackOne", "cloudBack"), tone: "ok" });
        break;
      case "committed":
        push({ kind: "system", key: `s${e.seq}`, text: t(k.amend ? "amended" : "committed", { subject: k.subject }), tone: "neutral" });
        break;
      case "line_notes":
        push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.notes.length, "notesOne", "notes"), tone: "neutral" });
        break;
      case "review_marked":
      case "cloud_step":
      case "cloud_stopping":
        break;
      case "branch_renamed":
        push({ kind: "system", key: `s${e.seq}`, text: t("renamed", { to: k.to }), tone: "neutral" });
        break;
      case "doc_change_dismissed":
      case "doc_change_restored":
      case "pin_resolved":
      case "spec_answered":
      case "message_queued":
      case "message_unqueued":
      case "agent_session":
      case "spec_edited":
      case "checks_started":
      case "files_snapshot":
      case "agent_checkpoint":
      case "rewind_undone":
        break;
    }
  }
  for (const card of compacts.values()) if (card.state === "failed") Object.assign(card, { summary: t("compactFailed") });
  const seen = new Map<string, string>();
  for (const item of items) {
    if (item.kind !== "agent") continue;
    item.changed = item.files.filter((f) => seen.get(f.path) !== `${f.added}/${f.removed}`);
    for (const f of item.files) seen.set(f.path, `${f.added}/${f.removed}`);
  }
  let out = sayOnce(items);
  for (const { from, to } of hiddenRanges(events)) {
    const rewind = out.find((i): i is RewoundItem => i.kind === "rewound" && i.seq === to);
    const gone = out.filter((i) => i.seq >= from && i.seq < to);
    if (rewind) rewind.hidden.push(...gone);
    out = out.filter((i) => !gone.includes(i));
  }
  const last = [...out].reverse().find((i): i is CompactItem => i.kind === "compact" && i.state === "done");
  if (last) {
    const index = out.indexOf(last);
    last.earlier = out.slice(0, index);
    out = out.slice(index);
  }
  return out;
}

/**
 * A system line said again before anyone spoke is one line that says how many times, also when another system line sits
 * between the two; so is a message Threadline sent for the person twice in a row.
 */
function sayOnce(items: Item[]): Item[] {
  const out: Item[] = [];
  for (const item of items) {
    const before = out[out.length - 1];
    if (item.kind === "system") {
      let said: Item | undefined;
      for (let i = out.length - 1; i >= 0 && out[i]?.kind === "system"; i--) {
        const o = out[i];
        if (o?.kind === "system" && o.text === item.text && o.tone === item.tone && o.feature === item.feature) {
          said = o;
          break;
        }
      }
      if (said?.kind === "system") {
        said.times = (said.times ?? 1) + 1;
        continue;
      }
    }
    if (item.kind === "user" && item.note && before?.kind === "user" && before.note && before.text === item.text) {
      before.times = (before.times ?? 1) + 1;
      continue;
    }
    out.push(item);
  }
  return out;
}

export function agentLabel(id: string): string {
  return agentName(id);
}
