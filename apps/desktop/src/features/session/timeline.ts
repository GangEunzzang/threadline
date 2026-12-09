import type { Event, FileChange, SpecSuggestion } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";
import { resetTime } from "../../shared/time";

const text: Dict<
  | "created" | "specApproved" | "checksPassed" | "checksFailed" | "verified" | "merged" | "prOpened" | "released" | "imageAdded"
  | "drafting" | "designsReadyOne" | "designsReady" | "noDesigns" | "designApproved" | "designSkipped" | "designReopened"
  | "questionsOne" | "questions" | "noGaps" | "criteria" | "revising" | "revised" | "notRevised" | "agentPinOne" | "agentPins" | "pinsSentOne" | "pinsSent"
  | "questionsOne" | "questions" | "noGaps" | "criteria" | "screenPassed" | "screenFailed" | "screenPassedOne" | "screenFailedOne" | "screenRuns"
  | "docsDrafting" | "docsReadyOne" | "docsReady" | "docsNone" | "docsFailed" | "docAccepted" | "docApplied"
  | "limitResumes" | "limitResets" | "limitHit" | "limitGoingOn" | "limitStays" | "branchFrom" | "branchUpdated" | "asked" | "ciFailed" | "ciPassed" | "prMerged" | "prClosed" | "committed" | "amended" | "renamed" | "notesOne" | "notes"
> = {
  en: {
    created: "Feature created. Edit the spec on the right, then approve it.",
    specApproved: "Spec approved. Draft designs on the Design tab, or tell the agent what to build.",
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
    limitResumes: "Hit the rate limit, resumes {time}",
    limitResets: "Hit the rate limit · resets {time}",
    limitHit: "Hit the rate limit",
    limitGoingOn: "The limit reset. Going on.",
    limitStays: "Won’t go on by itself.",
    branchFrom: "Starts from {from}.",
    branchUpdated: "Brought in the latest {from}.",
    asked: "Asked you · {question}",
    ciFailed: "CI checks failed · {names}",
    ciPassed: "CI checks passed.",
    prMerged: "Pull request merged on GitHub.",
    prClosed: "Pull request closed without merging.",
    committed: "Committed · {subject}",
    amended: "Amended the last commit · {subject}",
    renamed: "Branch renamed to {to}.",
    notesOne: "{n} note on changed lines. See it in Changes.",
    notes: "{n} notes on changed lines. See them in Changes.",
  },
  ko: {
    created: "기능을 만들었어요. 오른쪽에서 스펙을 고친 뒤 승인해 주세요.",
    specApproved: "스펙을 승인했어요. 디자인 탭에서 시안을 그리거나, 에이전트에게 만들 걸 알려 주세요.",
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
    revised: "시안 {key} v{revision}이 나왔어요. 이전 버전도 남겨 뒀어요.",
    notRevised: "이번에는 시안 {key}가 바뀌지 않았어요.",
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
    limitResumes: "사용 한도 도달 · {time}에 재개",
    limitResets: "사용 한도 도달 · {time} 초기화",
    limitHit: "사용 한도 도달",
    limitGoingOn: "한도 초기화 · 이어서 진행",
    limitStays: "자동 재개 취소",
    branchFrom: "{from}에서 시작해요.",
    branchUpdated: "{from}의 최신 변경을 가져왔어요.",
    asked: "질문 · {question}",
    ciFailed: "CI 점검 실패 · {names}",
    ciPassed: "CI 점검을 통과했어요.",
    prMerged: "GitHub에서 PR을 병합했어요.",
    prClosed: "PR이 병합되지 않고 닫혔어요.",
    committed: "커밋했어요 · {subject}",
    amended: "마지막 커밋을 고쳤어요 · {subject}",
    renamed: "브랜치 이름을 바꿨어요 · {to}",
    notesOne: "바뀐 줄에 메모 {n}개를 남겼어요. 변경 내용에서 볼 수 있어요.",
    notes: "바뀐 줄에 메모 {n}개를 남겼어요. 변경 내용에서 볼 수 있어요.",
  },
};

export type PlanItem = { state: "done" | "doing" | "todo"; text: string };
export type Block = { type: "text"; text: string } | { type: "steps"; steps: { tool: string; target: string }[] } | { type: "plan"; items: PlanItem[] };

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
  agent: string;
  branch: string;
  blocks: Block[];
  files: FileChange[];
  finished: null | { ok: boolean; summary: string | null; durationMs: number; costUsd: number | null };
  /** Input plus output tokens, when the agent reports them. */
  tokens: number | null;
  suggestions: SpecSuggestion[];
  refused: Refusal[];
  /** The run went on after a message sent mid-run; the rest shows below that message. */
  continued: boolean;
};

export type Item =
  | { kind: "user"; key: string; text: string; at: number }
  | { kind: "system"; key: string; text: string; tone: "ok" | "bad" | "neutral" }
  | AgentItem;

export function buildTimeline(events: Event[]): Item[] {
  const t = tr(text);
  const items: Item[] = [];
  const runs = new Map<string, AgentItem>();
  let current: string | null = null;
  const imported = new Set<number>();
  let agentPins: { item: Extract<Item, { kind: "system" }>; n: number } | null = null;
  const screenRuns = new Map<string, { item: Item; count: number }>();
  for (const e of events) {
    const k = e.kind;
    switch (k.type) {
      case "feature_created":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("created"), tone: "neutral" });
        break;
      case "spec_approved":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("specApproved"), tone: "ok" });
        break;
      case "message_sent": {
        items.push({ kind: "user", key: `u${e.seq}`, text: k.text, at: e.at_ms });
        const before = current ? runs.get(current) : undefined;
        if (current && before && !before.finished) {
          before.continued = true;
          const after: AgentItem = { ...before, key: `r${e.seq}c`, blocks: [], files: [], refused: [], continued: false };
          runs.set(current, after);
          items.push(after);
        }
        break;
      }
      case "run_started": {
        const left = current ? runs.get(current) : undefined;
        if (left && !left.finished && left.blocks.length === 0 && left.key.endsWith("c")) items.splice(items.indexOf(left), 1);
        current = k.run_id;
        const item: AgentItem = { kind: "agent", key: `r${e.seq}`, agent: k.agent, branch: k.branch, blocks: [], files: [], finished: null, tokens: null, suggestions: [], refused: [], continued: false };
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
        if (run) run.files = k.files;
        break;
      }
      case "run_finished": {
        const run = runs.get(k.run_id);
        if (run) run.finished = { ok: k.ok, summary: k.summary, durationMs: k.duration_ms, costUsd: k.cost_usd };
        break;
      }
      case "run_paused":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.resets_ms == null ? t("limitHit") : t(k.resumes ? "limitResumes" : "limitResets", { time: resetTime(k.resets_ms) }),
          tone: "bad",
        });
        break;
      case "pause_ended":
        items.push({ kind: "system", key: `s${e.seq}`, text: t(k.resumed ? "limitGoingOn" : "limitStays"), tone: "neutral" });
        break;
      case "checks_finished":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: t(k.ok ? "checksPassed" : "checksFailed", { command: k.command }),
          tone: k.ok ? "ok" : "bad",
        });
        break;
      case "qa_verified":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("verified"), tone: "ok" });
        break;
      case "screen_run_finished": {
        const before = screenRuns.get(k.screen);
        if (before) items.splice(items.indexOf(before.item), 1);
        const count = (before?.count ?? 0) + 1;
        const item: Item = {
          kind: "system",
          key: `screen-${k.screen}`,
          text: t.plural(k.steps, k.passed ? "screenPassedOne" : "screenFailedOne", k.passed ? "screenPassed" : "screenFailed", { name: k.name, passed: k.steps_passed, total: k.steps }) + (count > 1 ? t("screenRuns", { n: count }) : ""),
          tone: k.passed ? "ok" : "bad",
        };
        screenRuns.set(k.screen, { item, count });
        items.push(item);
        break;
      }
      case "shipped":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.method === "merge" ? t("merged", { target: k.target, commit: k.commit.slice(0, 7) }) : t("prOpened", { target: k.target }),
          tone: "ok",
        });
        break;
      case "released":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("released", { env: k.environment, n: k.release }), tone: "ok" });
        break;
      case "design_requested":
        if (k.brief.startsWith("Imported ")) {
          imported.add(k.round);
          items.push({ kind: "system", key: `s${e.seq}`, text: t("imageAdded"), tone: "neutral" });
        } else items.push({ kind: "system", key: `s${e.seq}`, text: t("drafting", { round: k.round }), tone: "neutral" });
        break;
      case "design_round_finished":
        if (imported.has(k.round)) break;
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.variants.length > 0 ? t.plural(k.variants.length, "designsReadyOne", "designsReady") : t("noDesigns"),
          tone: k.variants.length > 0 ? "ok" : "bad",
        });
        break;
      case "design_approved":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("designApproved", { key: k.key }), tone: "ok" });
        break;
      case "design_skipped":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("designSkipped"), tone: "neutral" });
        break;
      case "design_reopened":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("designReopened"), tone: "neutral" });
        break;
      case "spec_questions":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.questions.length > 0 ? t.plural(k.questions.length, "questionsOne", "questions") : t("noGaps"),
          tone: k.questions.length > 0 ? "neutral" : "ok",
        });
        break;
      case "criteria_report": {
        const met = k.items.filter((i) => i.status === "done").length;
        items.push({ kind: "system", key: `s${e.seq}`, text: t("criteria", { met, total: k.items.length }), tone: met === k.items.length ? "ok" : "neutral" });
        break;
      }
      case "design_revision_requested":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("revising", { key: k.key, revision: k.revision }), tone: "neutral" });
        break;
      case "design_revised":
        items.push({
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
          agentPins = { item: { kind: "system", key: `s${e.seq}`, text: "", tone: "neutral" }, n: 1 };
          items.push(agentPins.item);
        }
        agentPins.item.text = t.plural(agentPins.n, "agentPinOne", "agentPins");
        break;
      }
      case "pins_sent":
        items.push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.ids.length, "pinsSentOne", "pinsSent"), tone: "neutral" });
        break;
      case "docs_draft_started":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("docsDrafting"), tone: "neutral" });
        break;
      case "docs_drafted":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: !k.ok ? t("docsFailed") : k.changes.length > 0 ? t.plural(k.changes.length, "docsReadyOne", "docsReady") : t("docsNone"),
          tone: !k.ok ? "bad" : k.changes.length > 0 ? "ok" : "neutral",
        });
        break;
      case "doc_change_accepted":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("docAccepted", { path: k.path, into: k.into }), tone: "ok" });
        break;
      case "docs_applied":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("docApplied", { path: k.path, source: k.source }), tone: "neutral" });
        break;
      case "branch_from_chosen":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("branchFrom", { from: k.from }), tone: "neutral" });
        break;
      case "branch_updated":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("branchUpdated", { from: k.from }), tone: "neutral" });
        break;
      case "agent_asked": {
        const said = runs.get(k.run_id)?.blocks.some((b) => b.type === "text" && b.text.includes(k.question));
        if (!said) items.push({ kind: "system", key: `s${e.seq}`, text: t("asked", { question: k.question }), tone: "neutral" });
        break;
      }
      case "pr_checks":
        items.push(
          k.failing.length > 0
            ? { kind: "system", key: `s${e.seq}`, text: t("ciFailed", { names: k.failing.join(", ") }), tone: "bad" }
            : { kind: "system", key: `s${e.seq}`, text: t("ciPassed"), tone: "ok" },
        );
        break;
      case "pr_merged":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("prMerged"), tone: "ok" });
        break;
      case "pr_closed":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("prClosed"), tone: "bad" });
        break;
      case "committed":
        items.push({ kind: "system", key: `s${e.seq}`, text: t(k.amend ? "amended" : "committed", { subject: k.subject }), tone: "neutral" });
        break;
      case "line_notes":
        items.push({ kind: "system", key: `s${e.seq}`, text: t.plural(k.notes.length, "notesOne", "notes"), tone: "neutral" });
        break;
      case "review_marked":
        break;
      case "branch_renamed":
        items.push({ kind: "system", key: `s${e.seq}`, text: t("renamed", { to: k.to }), tone: "neutral" });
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
        break;
    }
  }
  return items;
}

export function agentLabel(id: string): string {
  return id === "codex" ? "Codex" : id === "threadline" ? "Threadline" : "Claude Code";
}
