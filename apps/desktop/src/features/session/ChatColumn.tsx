import type { Detection, FeatureView, FileChange, RunEnd, SpecSuggestion } from "@threadline/api-client";
import { runEndText } from "../../entities/feature";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { hasSpecDraft, splitTranslation } from "../../shared/agentText";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { CappedList, Quote, Truncate } from "../../shared/ui";
import { duration, resetTime } from "../../shared/time";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { useAllowCommands } from "../../shared/useAllowCommands";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useAddToSpec, useAllowTool, useCancelResume, useThread } from "./api";
import { Refused, type ToolLink } from "./Refused";
import styles from "./Chat.module.css";
import { Composer } from "./Composer";
import { FindBar } from "./FindBar";
import { agentLabel, buildTimeline, latestTasks, saysLimitHit, saysSignedOut, tokenCount, toolLabel, type AgentItem, type Item, type PlanItem } from "./timeline";
import { CompactCard, FeatureLink, ReplyActions, RewoundRow, UserRow } from "./ChatRows";
import { HelpersChip, HelpersStrip } from "./Helpers";
import { ComputerAskCard, ComputerCard } from "./Computer";
import { SignInButton } from "../../entities/account";

const text: Dict<
  | "workedThrough" | "planLabel" | "planTitle" | "planEnded" | "done" | "doing" | "todo" | "startingOn" | "working" | "finishedIn" | "tokens"
  | "attachTitle" | "suggested" | "criterion" | "decision" | "addToSpec" | "added" | "dropHint" | "loading" | "jump"
  | "filesOne" | "files" | "times" | "original" | "agentSaid" | "why" | "earlierOne" | "earlier" | "pausedUntil" | "dontResume" | "dontResumeTitle" | "handoffNote" | "editsNote" | "editsNoteOne" | "specDrafted" | "openSpec"
> = {
  en: {
    workedThrough: "Worked through {n} steps",
    planLabel: "The agent's plan",
    planTitle: "Plan · {done} of {total} done",
    planEnded: "Plan",
    done: "Done",
    doing: "In progress",
    todo: "To do",
    startingOn: "Starting on {branch}…",
    working: "Working…",
    finishedIn: "Finished in {time}",
    tokens: "{n} tokens",
    attachTitle: "Attach files for the agent",
    suggested: "Suggested for the spec",
    criterion: "Done when",
    decision: "Decision",
    addToSpec: "Add to spec",
    added: "Added",
    dropHint: "Drop files to attach them to your message",
    loading: "Loading the thread…",
    jump: "Jump to latest",
    filesOne: "{n} file changed",
    files: "{n} files changed",
    times: "{n} times",
    original: "Show original",
    agentSaid: "{agent} said",
    why: "Why",
    earlierOne: "Show {n} earlier message",
    earlier: "Show {n} earlier messages",
    pausedUntil: "Goes on at {time}",
    handoffNote: "Handoff note",
    editsNote: "{n} hand edits to design {option}",
    editsNoteOne: "{n} hand edit to design {option}",
    dontResume: "Don’t go on",
    dontResumeTitle: "Keep the run stopped; send a message when you want it to go on",
    specDrafted: "Wrote the spec draft.",
    openSpec: "Open the spec",
  },
  ko: {
    workedThrough: "{n}단계를 진행했어요",
    planLabel: "에이전트의 계획",
    planTitle: "계획 · {total}개 중 {done}개 완료",
    planEnded: "계획",
    done: "완료",
    doing: "진행 중",
    todo: "할 일",
    startingOn: "{branch}에서 시작하는 중…",
    working: "작업 중…",
    finishedIn: "{time} 만에 끝났어요",
    tokens: "토큰 {n}",
    attachTitle: "에이전트에게 줄 파일 첨부",
    suggested: "스펙 수정 제안",
    criterion: "완료 조건",
    decision: "결정",
    addToSpec: "스펙에 추가",
    added: "추가함",
    dropHint: "파일을 놓으면 메시지에 첨부돼요",
    loading: "대화를 불러오는 중…",
    jump: "최신으로 이동",
    filesOne: "파일 {n}개 변경",
    files: "파일 {n}개 변경",
    times: "{n}번",
    original: "원문 보기",
    agentSaid: "{agent}의 말",
    why: "이유",
    earlierOne: "이전 메시지 {n}개 보기",
    earlier: "이전 메시지 {n}개 보기",
    pausedUntil: "{time}에 자동 재개",
    handoffNote: "인계 메모",
    editsNote: "시안 {option} 직접 수정 {n}개",
    editsNoteOne: "시안 {option} 직접 수정 {n}개",
    dontResume: "재개 안 함",
    dontResumeTitle: "실행 멈춘 상태 유지 · 이어 가려면 메시지 전송",
    specDrafted: "스펙 초안을 썼어요.",
    openSpec: "스펙 열기",
  },
};

type Step = { tool: string; target: string };

/** One tool call: what ran and on what, on one line with the whole command on hover. */
function StepRow({ step }: { step: Step }) {
  return (
    <span className={styles.stepRow} title={step.target || undefined}>
      <span className={styles.stepTool}>{toolLabel(step.tool)}</span>{" "}
      {step.target && <span className={styles.stepTarget}>{step.target}</span>}
    </span>
  );
}

function Steps({ steps }: { steps: Step[] }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const only = steps.length === 1 ? steps[0] : undefined;
  if (only)
    return (
      <div className={styles.steps}>
        <div className={styles.stepOne}>
          <StepRow step={only} />
        </div>
      </div>
    );
  return (
    <div className={styles.steps}>
      <button className={styles.stepsToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={styles.stepsChev}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.stepsLabel}>{t("workedThrough", { n: steps.length })}</span>
      </button>
      {open && <CappedList as="ol" className={styles.stepList} items={steps} limit={24} step={48} render={(step, i) => <li key={i} className={styles.step}><StepRow step={step} /></li>} />}
    </div>
  );
}

const shortName = (path: string) => path.split("/").filter(Boolean).slice(-2).join("/");

/** What a turn changed: the count first, a handful of files, the rest behind "show more". */
function ChangedFiles({ files }: { files: FileChange[] }) {
  const t = useT(text);
  const added = files.reduce((n, f) => n + f.added, 0);
  const removed = files.reduce((n, f) => n + f.removed, 0);
  return (
    <div className={styles.changed}>
      <span className={styles.changedHead}>
        {t.plural(files.length, "filesOne", "files", { n: files.length })}
        {added > 0 && <span className={styles.add}>+{added}</span>}
        {removed > 0 && <span className={styles.del}>−{removed}</span>}
      </span>
      <CappedList
        as="div"
        className={styles.files}
        items={files}
        limit={6}
        render={(f) => (
          <span key={f.path} className={styles.file} title={f.path}>
            <Truncate middle title={f.path}>{shortName(f.path)}</Truncate>
            {f.added > 0 && <span className={styles.add}>+{f.added}</span>}
            {f.removed > 0 && <span className={styles.del}>−{f.removed}</span>}
          </span>
        )}
      />
    </div>
  );
}

/** A note that opens: a hand-off, a list of hand edits, or a message Threadline sent for the person. */
function Fold({ label, detail, body, own }: { label: string; detail?: string; body: string; own?: boolean }) {
  return (
    <details className={own ? styles.handoffNote : styles.note}>
      <summary>
        <span className={styles.foldChev}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.foldLabel}>{label}</span>
        {detail && <code className={styles.noteDetail}>{detail}</code>}
      </summary>
      <div className={styles.handoffBody} data-selectable data-quoted>
        <Markdown text={body} />
      </div>
    </details>
  );
}

/** `ended`: the run finished well, so items the agent never ticked off aren't counted as left to do. */
function Plan({ items, ended }: { items: PlanItem[]; ended: boolean }) {
  const t = useT(text);
  const done = items.filter((i) => i.state === "done").length;
  return (
    <div className={styles.plan} aria-label={t("planLabel")}>
      <span className={styles.planTitle}>
        {ended && done < items.length ? t("planEnded") : t("planTitle", { done, total: items.length })}
      </span>
      <ul className={styles.planList} data-quoted>
        {items.map((it, i) => (
          <li key={i} className={styles.planItem}>
            <span className={`${styles.planMark} ${it.state === "done" ? styles.planDone : it.state === "doing" ? styles.planDoing : ""}`} aria-label={t(it.state === "done" ? "done" : it.state === "doing" ? "doing" : "todo")}>
              {it.state === "done" && <Icon name="check" size={9} />}
            </span>
            <span className={it.state === "done" ? styles.planItemDone : undefined}>{it.text}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

type SpecLink = { approved: boolean; has: (s: SpecSuggestion) => boolean; add: (s: SpecSuggestion) => void; adding: boolean };

function Suggestions({ items, spec }: { items: SpecSuggestion[]; spec: SpecLink }) {
  const t = useT(text);
  return (
    <div className={styles.suggestions} aria-label={t("suggested")}>
      <span className={styles.planTitle}>{t("suggested")}</span>
      <ul className={styles.planList} data-quoted>
        {items.map((s) => {
          const added = spec.has(s);
          return (
            <li key={`${s.kind}-${s.text}`} className={styles.suggestion}>
              <span className={styles.suggestionText}>
                <span className={styles.suggestionKind}>{t(s.kind)}</span>
                {s.text}
              </span>
              {added ? (
                <span className={styles.suggestionAdded}>
                  <Icon name="check" size={11} />
                  {t("added")}
                </span>
              ) : (
                !spec.approved && (
                  <Button icon={<Icon name="plus" size={12} />} onClick={() => spec.add(s)} disabled={spec.adding}>
                    {t("addToSpec")}
                  </Button>
                )
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** How many of the latest timeline items are mounted until the person asks for earlier ones. */
const RECENT = 40;

type Ctx = { repo: string; feature: FeatureView; openSpec?: () => void };

function AgentMessage({ item, running, spec, tools, ctx }: { item: AgentItem; running: boolean; spec: SpecLink; tools: ToolLink; ctx: Ctx }) {
  const t = useT(text);
  const lastText = [...item.blocks].reverse().find((b) => b.type === "text");
  const drafted = item.blocks.some((b) => b.type === "text" && hasSpecDraft(b.text));
  return (
    <div className={styles.agent}>
      <span className={styles.who}>
        <span className={styles.avatar}>
          <Icon name="agents" size={11} color="var(--tl-accent)" />
        </span>
        {agentLabel(item.agent)}
      </span>
      {item.blocks.map((b, i) =>
        b.type === "text" ? (
          <AgentText key={i} text={b.text} />
        ) : b.type === "plan" ? (
          <Plan key={i} items={b.items} ended={!!item.finished?.ok} />
        ) : b.type === "computer" ? (
          <ComputerCard key={i} repo={ctx.repo} run={b.run} app={b.app} steps={b.steps} />
        ) : (
          <Steps key={i} steps={b.steps} />
        ),
      )}
      {drafted && (
        <span className={styles.specDraft}>
          <Icon name="docs" size={12} color="var(--tl-muted)" />
          {t("specDrafted")}
          {ctx.openSpec && (
            <button className={styles.specOpen} onClick={ctx.openSpec}>
              {t("openSpec")}
            </button>
          )}
        </span>
      )}
      {item.changed.length > 0 && <ChangedFiles files={item.changed} />}
      {item.tasks.length > 0 && <HelpersChip featureId={ctx.feature.id} tasks={item.tasks} running={!item.finished && running} />}
      {item.suggestions.length > 0 && <Suggestions items={item.suggestions} spec={spec} />}
      {item.refused.length > 0 && <Refused items={item.refused} tools={tools} />}
      {!item.finished && !item.continued && running && (
        <span className={styles.working} role="status">
          <span className={styles.pulse} />
          {item.blocks.length === 0 ? t("startingOn", { branch: item.branch }) : t("working")}
        </span>
      )}
      {item.finished && item.finished.ok && (
        <div className={styles.turnFoot}>
          <span className={styles.done}>
            {t("finishedIn", { time: duration(item.finished.durationMs) })}
            {item.finished.costUsd != null ? ` · $${item.finished.costUsd.toFixed(2)}` : ""}
            {item.tokens != null ? ` · ${t("tokens", { n: tokenCount(item.tokens) })}` : ""}
          </span>
          {item.turn != null && !item.continued && !running && <ReplyActions repo={ctx.repo} feature={ctx.feature} turn={item.turn} reply={lastText?.type === "text" ? lastText.text : ""} />}
        </div>
      )}
      {item.finished && item.finished.end !== "finished" && <RunEnded end={item.finished.end} summary={item.finished.summary !== lastText?.text ? item.finished.summary : null} agent={agentLabel(item.agent)} />}
      {item.finished && !item.finished.ok && saysSignedOut(`${item.finished.summary ?? ""}\n${lastText?.type === "text" ? lastText.text : ""}`) && (
        <span className={styles.signIn}>
          <SignInButton agent={item.agent} primary />
        </span>
      )}
    </div>
  );
}

/**
 * How a run that did not finish ended, in the words every other place uses. Only a failure is red. What the agent said is
 * quoted under a failure or an end nobody explained; a run you or Threadline stopped needs no excuse from the agent.
 */
function RunEnded({ end, summary, agent }: { end: Exclude<RunEnd, "finished">; summary: string | null; agent: string }) {
  const t = useT(text);
  const failed = end === "failed";
  const said = summary && !saysLimitHit(summary) ? summary : null;
  return (
    <div className={styles.stopped} data-run-end={end}>
      <span className={failed ? `${styles.system} ${styles.systemBad}` : styles.system}>
        {failed && <Icon name="x" size={12} />}
        <span className={styles.systemText}>{runEndText(end, "line")}</span>
      </span>
      {said && end !== "stopped" && (
        <Quote label={end === "interrupted" ? t("why") : t("agentSaid", { agent })} title={said}>
          {said}
        </Quote>
      )}
    </div>
  );
}

/** An agent's words. A message that says the same thing in two languages shows the app's language; the other half is behind **Show original**. */
function AgentText({ text: body }: { text: string }) {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  const halves = splitTranslation(body, lang);
  return (
    <div className={styles.said} data-quoted>
      <Markdown text={halves ? halves.shown : body} />
      {halves && <Fold label={t("original")} body={halves.original} />}
    </div>
  );
}

function Row({ item, running, spec, tools, ctx }: { item: Item; running: boolean; spec: SpecLink; tools: (item: Item) => ToolLink; ctx: Ctx }) {
  const t = useT(text);
  const rows = (list: Item[]) => list.map((i) => <Row key={i.key} item={i} running={running} spec={spec} tools={tools} ctx={ctx} />);
  if (item.kind === "user" && item.handoff) return <Fold own label={t("handoffNote")} body={item.text} />;
  if (item.kind === "user" && item.edits) return <Fold own label={t.plural(item.edits.count, "editsNoteOne", "editsNote", { n: item.edits.count, option: item.edits.option })} body={item.text} />;
  if (item.kind === "user" && item.note)
    return item.text.trim().includes("\n") ? (
      <Fold label={item.note.label} detail={item.note.detail} body={item.text} />
    ) : (
      <div className={styles.system}>
        <span className={styles.systemText}>
          {item.note.label}
          {item.note.detail && <code className={styles.noteDetail}>{item.note.detail}</code>}
          {item.times && <span className={styles.systemTimes}>{t("times", { n: item.times })}</span>}
        </span>
      </div>
    );
  if (item.kind === "user")
    return (
      <UserRow feature={ctx.feature} seq={item.seq} text={item.text}>
        <div className={styles.user} data-quoted>
          <Markdown text={item.text} breaks />
        </div>
      </UserRow>
    );
  if (item.kind === "system")
    return (
      <div className={`${styles.system} ${item.tone === "ok" ? styles.systemOk : item.tone === "bad" ? styles.systemBad : ""}`}>
        {item.tone === "ok" && <Icon name="check" size={12} />}
        {item.tone === "bad" && <Icon name="x" size={12} />}
        <span className={styles.systemText}>
          {item.text}
          {item.times && <span className={styles.systemTimes}>{t("times", { n: item.times })}</span>}
        </span>
        {item.feature && <FeatureLink id={item.feature} />}
      </div>
    );
  if (item.kind === "compact") return <CompactCard item={item} render={rows} />;
  if (item.kind === "rewound") return <RewoundRow repo={ctx.repo} feature={ctx.feature} item={item} render={rows} />;
  if (item.kind === "computer_ask") return <ComputerAskCard repo={ctx.repo} feature={ctx.feature.id} item={item} />;
  if (item.kind === "computer") return <ComputerCard repo={ctx.repo} run={item.run} app={item.app} steps={item.steps} />;
  return <AgentMessage item={item} running={running} spec={spec} tools={tools(item)} ctx={ctx} />;
}

export function ChatColumn({
  repo,
  feature,
  agents,
  locked,
  openSpec,
}: {
  repo: string;
  feature: FeatureView;
  agents: Detection[];
  locked?: ReactNode;
  openSpec?: () => void;
}) {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  const thread = useThread(repo, feature.id);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- buildTimeline reads the language through tr()
  const items = useMemo(() => buildTimeline(thread.data ?? []), [thread.data, lang]);
  const running = !!feature.last_run?.running;
  const addToSpec = useAddToSpec(repo, feature.id);
  const allowTool = useAllowTool(repo, feature.id);
  const cancelResume = useCancelResume(repo, feature.id);
  const error = addToSpec.error ?? allowTool.error ?? cancelResume.error;
  const asking = !feature.spec_approved;
  const spec: SpecLink = {
    approved: feature.spec_approved,
    has: (s) => feature.spec.split("\n").some((l) => l.trim() === `- ${s.text}`),
    add: (s) => addToSpec.mutate(s),
    adding: addToSpec.isPending,
  };
  const column = useRef<HTMLDivElement>(null);
  const [allowCommands, setAllowCommands] = useAllowCommands();
  const lastRun = [...items].reverse().find((i) => i.kind === "agent");
  const tools = (item: Item): ToolLink => ({
    canAllow: !running && item === lastRun,
    allow: (rule, always) => allowTool.mutate({ rule, always, allowCommands }, { onSuccess: () => setPinned(true) }),
    pending: allowTool.isPending,
  });
  const scroller = useRef<HTMLDivElement>(null);
  const [pinned, setPinned] = useState(true);
  const [files, setFiles] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  const [finding, setFinding] = useState(false);
  const [extra, setExtra] = useState(0);
  const cut = finding ? 0 : Math.max(0, items.length - RECENT - extra);
  const shownItems = cut > 0 ? items.slice(cut) : items;
  const keepFrom = useRef<number | null>(null);
  const showEarlier = () => {
    const el = scroller.current;
    keepFrom.current = el ? el.scrollHeight - el.scrollTop : null;
    setExtra(extra + RECENT);
  };
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && keepFrom.current != null) el.scrollTop = el.scrollHeight - keepFrom.current;
    keepFrom.current = null;
  }, [extra]);
  const helpers = latestTasks(items);
  const lastAgent = [...items].reverse().find((i) => i.kind === "agent");
  const ctx: Ctx = { repo, feature, openSpec };
  const addFiles = (paths: string[]) => setFiles((prev) => [...prev, ...paths.filter((p) => !prev.includes(p))].slice(0, 10));

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const over = (x: number, y: number) => {
        const r = scroller.current?.parentElement?.getBoundingClientRect();
        return !!r && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
      };
      if (e.payload.type === "over") setDragging(over(e.payload.position.x / devicePixelRatio, e.payload.position.y / devicePixelRatio));
      else if (e.payload.type === "drop") {
        setDragging(false);
        if (over(e.payload.position.x / devicePixelRatio, e.payload.position.y / devicePixelRatio)) addFiles(e.payload.paths);
      } else setDragging(false);
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "f" || e.shiftKey || e.altKey) return;
      const focused = document.activeElement;
      if (focused instanceof HTMLElement && focused.closest(".cm-editor") && !column.current?.contains(focused)) return;
      e.preventDefault();
      setFinding(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const pickFiles = async () => {
    const picked = await open({ multiple: true, title: t("attachTitle") });
    if (Array.isArray(picked)) addFiles(picked);
    else if (typeof picked === "string") addFiles([picked]);
  };

  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && pinned && !finding) el.scrollTop = el.scrollHeight;
  }, [items, pinned, running, feature.queued.length, finding]);

  const onScroll = () => {
    const el = scroller.current;
    if (el) setPinned(el.scrollHeight - el.scrollTop - el.clientHeight < 40);
  };

  return (
    <div ref={column} className={`${styles.column} ${dragging ? styles.dropping : ""}`}>
      {dragging && <div className={styles.dropHint}>{t("dropHint")}</div>}
      {finding && (
        <FindBar
          scope={scroller}
          version={items}
          onClose={() => {
            setFinding(false);
            document.getElementById("composer")?.focus();
          }}
        />
      )}
      <div className={styles.scroll} ref={scroller} onScroll={onScroll} aria-live="polite">
        {thread.isPending && (
          <div className={styles.skeleton} role="status" aria-label={t("loading")}>
            <span />
            <span />
            <span />
          </div>
        )}
        {cut > 0 && (
          <button className={styles.earlier} onClick={showEarlier} data-find-skip>
            {t.plural(cut, "earlierOne", "earlier", { n: cut })}
          </button>
        )}
        {shownItems.map((item) => (
          <Row key={item.key} item={item} running={running} spec={spec} tools={tools} ctx={ctx} />
        ))}
        {feature.paused?.resumes && feature.paused.resets_ms != null && !running && (
          <span className={styles.queuedMeta} role="status">
            {t("pausedUntil", { time: resetTime(feature.paused.resets_ms) })}
            <button className={styles.queuedCancel} title={t("dontResumeTitle")} onClick={() => cancelResume.mutate(undefined)} disabled={cancelResume.isPending}>
              {t("dontResume")}
            </button>
          </span>
        )}
      </div>
      {!pinned && (
        <div className={styles.jumpStrip}>
          <button className={styles.jump} onClick={() => setPinned(true)}>
            <Icon name="down" size={12} />
            {t("jump")}
          </button>
        </div>
      )}
      {error && (
        <div className={styles.noticeWrap}>
          <Notice
            onDismiss={() => {
              addToSpec.reset();
              allowTool.reset();
              cancelResume.reset();
            }}
          >
            {error.message}
          </Notice>
        </div>
      )}
      {asking && locked && <div className={styles.locked}>{locked}</div>}
      {helpers?.running && lastAgent?.kind === "agent" && lastAgent.tasks === helpers.tasks && <HelpersStrip key={lastAgent.key} featureId={feature.id} tasks={helpers.tasks} live={helpers.running} />}
      <Composer
        repo={repo}
        feature={feature}
        agents={agents}
        files={files}
        setFiles={setFiles}
        commands={{ on: allowCommands, set: setAllowCommands }}
        onPickFiles={() => void pickFiles()}
        onSent={() => setPinned(true)}
      />
    </div>
  );
}
