import type { Detection, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { elementLabel, refShots, refTarget, useComposerRefs, withRefs } from "../../shared/composerRefs";
import { isSendKey } from "../../shared/isSendKey";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { duration } from "../../shared/time";
import { useDraft } from "../../shared/useDraft";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useSend, useStop, useThread } from "./api";
import styles from "./Chat.module.css";
import { useAllowCommands } from "../../shared/useAllowCommands";
import { agentLabel, buildTimeline, type AgentItem, type Item, type PlanItem } from "./timeline";

const text: Dict<
  | "workedThrough" | "planLabel" | "planTitle" | "done" | "doing" | "todo" | "startingOn" | "working" | "finishedIn"
  | "stopped" | "attachTitle" | "hintRunning" | "hintNewRound" | "hintSkipDesign" | "hintContinue" | "hintNew" | "dropHint"
  | "loading" | "jump" | "attached" | "remove" | "messageAgent" | "phDesign" | "phChange" | "phFirst" | "attachFiles"
  | "attachFilesTitle" | "agent" | "canRunTitle" | "editOnlyTitle" | "canRun" | "stop" | "send" | "hintTarget" | "refs" | "optionRef"
  | "phTarget" | "phElement"
> = {
  en: {
    workedThrough: "Worked through {n} steps",
    planLabel: "The agent's plan",
    planTitle: "Plan · {done} of {total} done",
    done: "Done",
    doing: "In progress",
    todo: "To do",
    startingOn: "Starting on {branch}…",
    working: "Working…",
    finishedIn: "Finished in {time}",
    stopped: "The run stopped before finishing.",
    attachTitle: "Attach files for the agent",
    hintRunning: "{agent} is working. Type your next message.",
    hintNewRound: "Starts a new design round",
    hintSkipDesign: "Skips design and builds",
    hintContinue: "Continues on {branch}",
    hintNew: "Starts a new branch and folder for this feature",
    dropHint: "Drop files to attach them to your message",
    loading: "Loading the thread…",
    jump: "Jump to latest",
    attached: "Attached files",
    remove: "Remove {name}",
    messageAgent: "Message the agent",
    phDesign: "Describe what to change in the designs…",
    phChange: "Tell the agent what to change…",
    phFirst: "What should the agent build first?",
    attachFiles: "Attach files",
    attachFilesTitle: "Attach files, or drop them here",
    agent: "Agent",
    canRunTitle: "The agent can run commands such as tests and builds in its folder.",
    editOnlyTitle: "The agent can only edit files.",
    canRun: "Can run commands",
    stop: "Stop",
    send: "Send (Enter)",
    hintTarget: "Revises option {key} only",
    refs: "What this message is about",
    optionRef: "Option {key}",
    phTarget: "What should change in option {key}?",
    phElement: "What about this element?",
  },
  ko: {
    workedThrough: "{n}단계를 진행했어요",
    planLabel: "에이전트의 계획",
    planTitle: "계획 · {total}개 중 {done}개 완료",
    done: "완료",
    doing: "진행 중",
    todo: "할 일",
    startingOn: "{branch}에서 시작하는 중…",
    working: "작업 중…",
    finishedIn: "{time} 만에 끝났어요",
    stopped: "끝나기 전에 멈췄어요.",
    attachTitle: "에이전트에게 줄 파일 첨부",
    hintRunning: "{agent}가 작업 중이에요. 다음 메시지를 적어 두세요.",
    hintNewRound: "새 디자인 회차를 시작해요",
    hintSkipDesign: "디자인을 건너뛰고 빌드해요",
    hintContinue: "{branch}에서 이어서 작업해요",
    hintNew: "이 기능의 새 브랜치와 기능 폴더를 만들어요",
    dropHint: "파일을 놓으면 메시지에 첨부돼요",
    loading: "대화를 불러오는 중…",
    jump: "최신으로 이동",
    attached: "첨부한 파일",
    remove: "{name} 빼기",
    messageAgent: "에이전트에게 메시지 보내기",
    phDesign: "디자인 시안에서 바꿀 점을 적어 주세요…",
    phChange: "에이전트에게 바꿀 점을 알려 주세요…",
    phFirst: "에이전트가 먼저 무엇을 만들까요?",
    attachFiles: "파일 첨부",
    attachFilesTitle: "파일을 첨부하거나 여기에 끌어다 놓으세요",
    agent: "에이전트",
    canRunTitle: "에이전트가 자기 폴더에서 테스트·빌드 같은 명령을 실행할 수 있어요.",
    editOnlyTitle: "에이전트는 파일만 고칠 수 있어요.",
    canRun: "명령 실행 허용",
    stop: "중지",
    send: "보내기 (Enter)",
    hintTarget: "시안 {key}만 고쳐요",
    refs: "이 메시지가 가리키는 것",
    optionRef: "시안 {key}",
    phTarget: "시안 {key}에서 무엇을 바꿀까요?",
    phElement: "이 요소에 대해 무엇을 할까요?",
  },
};

function Steps({ steps }: { steps: { tool: string; target: string }[] }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.steps}>
      <button className={styles.stepsToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={styles.stepsChev}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.stepsLabel}>{steps.length === 1 ? `${steps[0]?.tool} ${steps[0]?.target}`.trim() : t("workedThrough", { n: steps.length })}</span>
      </button>
      {open && (
        <ol className={styles.stepList}>
          {steps.map((s, i) => (
            <li key={i} className={styles.step} title={s.target}>
              {s.tool}
              {s.target && <span className={styles.stepTarget}>{s.target}</span>}
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function Plan({ items }: { items: PlanItem[] }) {
  const t = useT(text);
  const done = items.filter((i) => i.state === "done").length;
  return (
    <div className={styles.plan} aria-label={t("planLabel")}>
      <span className={styles.planTitle}>
        {t("planTitle", { done, total: items.length })}
      </span>
      <ul className={styles.planList}>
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

function AgentMessage({ item, running }: { item: AgentItem; running: boolean }) {
  const t = useT(text);
  const lastText = [...item.blocks].reverse().find((b) => b.type === "text");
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
          <Markdown key={i} text={b.text} />
        ) : b.type === "plan" ? (
          <Plan key={i} items={b.items} />
        ) : (
          <Steps key={i} steps={b.steps} />
        ),
      )}
      {item.files.length > 0 && (
        <div className={styles.files}>
          {item.files.map((f) => (
            <span key={f.path} className={styles.file} title={f.path}>
              {f.path.split("/").pop()}
              <span className={styles.add}>+{f.added}</span>
              {f.removed > 0 && <span className={styles.del}>−{f.removed}</span>}
            </span>
          ))}
        </div>
      )}
      {!item.finished && running && (
        <span className={styles.working} role="status">
          <span className={styles.pulse} />
          {item.blocks.length === 0 ? t("startingOn", { branch: item.branch }) : t("working")}
        </span>
      )}
      {item.finished && item.finished.ok && (
        <span className={styles.done}>
          {t("finishedIn", { time: duration(item.finished.durationMs) })}
          {item.finished.costUsd != null ? ` · $${item.finished.costUsd.toFixed(2)}` : ""}
        </span>
      )}
      {item.finished && !item.finished.ok && (
        <span className={styles.failed}>
          {item.finished.summary && item.finished.summary !== lastText?.text ? item.finished.summary : t("stopped")}
        </span>
      )}
    </div>
  );
}

function Row({ item, running }: { item: Item; running: boolean }) {
  if (item.kind === "user") return <div className={styles.user} data-selectable>{item.text}</div>;
  if (item.kind === "system")
    return (
      <div className={`${styles.system} ${item.tone === "ok" ? styles.systemOk : item.tone === "bad" ? styles.systemBad : ""}`}>
        {item.tone === "ok" && <Icon name="check" size={12} />}
        {item.tone === "bad" && <Icon name="x" size={12} />}
        <span className={styles.systemText}>{item.text}</span>
      </div>
    );
  return <AgentMessage item={item} running={running} />;
}

export function ChatColumn({
  repo,
  feature,
  agents,
  locked,
}: {
  repo: string;
  feature: FeatureView;
  agents: Detection[];
  locked?: ReactNode;
}) {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  const thread = useThread(repo, feature.id);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- buildTimeline reads the language through tr()
  const items = useMemo(() => buildTimeline(thread.data ?? []), [thread.data, lang]);
  const running = !!feature.last_run?.running;
  const send = useSend(repo, feature.id);
  const stop = useStop(repo, feature.id);
  const [draft, setDraft, clearDraft] = useDraft(`chat:${repo}:${feature.id}`);
  const installed = agents.filter((a) => a.installed);
  const [agent, setAgent] = useState(feature.last_run?.agent ?? installed[0]?.agent ?? "claude_code");
  const [allowCommands, setAllowCommands] = useAllowCommands();
  const scroller = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const [pinned, setPinned] = useState(true);
  const [files, setFiles] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  const refs = useComposerRefs((s) => s.byFeature[feature.id]) ?? [];
  const removeRef = useComposerRefs((s) => s.remove);
  const clearRefs = useComposerRefs((s) => s.clear);
  const target = refTarget(refs);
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

  const pickFiles = async () => {
    const picked = await open({ multiple: true, title: t("attachTitle") });
    if (Array.isArray(picked)) addFiles(picked);
    else if (typeof picked === "string") addFiles([picked]);
  };

  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && pinned) el.scrollTop = el.scrollHeight;
  }, [items, pinned, running]);

  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [draft]);

  const onScroll = () => {
    const el = scroller.current;
    if (el) setPinned(el.scrollHeight - el.scrollTop - el.clientHeight < 40);
  };

  const submit = () => {
    const message = draft.trim();
    if (!message || running || send.isPending) return;
    send.mutate(
      { text: withRefs(message, refs), agent, allowCommands, attachments: [...files, ...refShots(refs)], target },
      {
        onSuccess: () => {
          clearDraft();
          setFiles([]);
          clearRefs(feature.id);
          setPinned(true);
        },
      },
    );
  };

  const designStatus = feature.stages.find((s) => s.id === "design")?.status;
  const designOpen = designStatus === "needs_you" || designStatus === "failed";
  const hint = running
    ? t("hintRunning", { agent: agentLabel(feature.last_run?.agent ?? agent) })
    : designOpen && target
      ? t("hintTarget", { key: target.key })
      : designOpen && feature.design
      ? t("hintNewRound")
      : designOpen
        ? t("hintSkipDesign")
        : feature.last_run
          ? t("hintContinue", { branch: feature.last_run.branch })
          : t("hintNew");

  return (
    <div className={`${styles.column} ${dragging ? styles.dropping : ""}`}>
      {dragging && <div className={styles.dropHint}>{t("dropHint")}</div>}
      <div className={styles.scroll} ref={scroller} onScroll={onScroll} aria-live="polite">
        {thread.isPending && <span className={styles.system}>{t("loading")}</span>}
        {items.map((item) => (
          <Row key={item.key} item={item} running={running} />
        ))}
        {!pinned && (
          <button className={styles.jump} onClick={() => setPinned(true)}>
            {t("jump")}
          </button>
        )}
      </div>
      {send.error && (
        <div className={styles.noticeWrap}>
          <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>
        </div>
      )}
      {!feature.spec_approved && locked ? (
        <div className={styles.locked}>{locked}</div>
      ) : (
        <div className={styles.composerWrap}>
          <div className={styles.composer}>
            {refs.length > 0 && (
              <ul className={styles.attachments} aria-label={t("refs")}>
                {refs.map((r) => {
                  const label = r.kind === "variant" ? t("optionRef", { key: r.key }) : elementLabel(r);
                  return (
                    <li key={r.id} className={`${styles.attachment} ${styles.ref}`} title={r.kind === "variant" ? r.title : `${r.selector}\n${r.url}`}>
                      <Icon name={r.kind === "variant" ? "image" : "search"} size={12} />
                      <span className={styles.fileName}>{label}</span>
                      <button className={styles.fileRemove} aria-label={t("remove", { name: label })} onClick={() => removeRef(feature.id, r.id)}>
                        <Icon name="x" size={10} />
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
            {files.length > 0 && (
              <ul className={styles.attachments} aria-label={t("attached")}>
                {files.map((f) => (
                  <li key={f} className={styles.attachment} title={f}>
                    <Icon name="docs" size={12} />
                    <span className={styles.fileName}>{f.split("/").pop()}</span>
                    <button className={styles.fileRemove} aria-label={t("remove", { name: f.split("/").pop() ?? f })} onClick={() => setFiles(files.filter((x) => x !== f))}>
                      <Icon name="x" size={10} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <label htmlFor="composer" className="tl-sr-only">
              {t("messageAgent")}
            </label>
            <textarea
              id="composer"
              ref={input}
              rows={2}
              className={styles.input}
              value={draft}
              placeholder={
                designOpen && target
                  ? t("phTarget", { key: target.key })
                  : refs.some((r) => r.kind === "element")
                    ? t("phElement")
                    : designOpen && feature.design
                      ? t("phDesign")
                      : feature.last_run
                        ? t("phChange")
                        : t("phFirst")
              }
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (isSendKey(e)) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
            <div className={styles.bar}>
              <button type="button" className={styles.attach} onClick={() => void pickFiles()} aria-label={t("attachFiles")} title={t("attachFilesTitle")}>
                <Icon name="plus" size={13} />
              </button>
              <span className={styles.hint}>{hint}</span>
              {installed.length > 1 && !feature.last_run && (
                <select className={styles.select} value={agent} onChange={(e) => setAgent(e.target.value)} aria-label={t("agent")}>
                  {installed.map((a) => (
                    <option key={a.agent} value={a.agent}>
                      {a.label}
                    </option>
                  ))}
                </select>
              )}
              {agent === "claude_code" && (
                <button
                  type="button"
                  className={styles.toggle}
                  aria-pressed={allowCommands}
                  onClick={() => setAllowCommands(!allowCommands)}
                  title={allowCommands ? t("canRunTitle") : t("editOnlyTitle")}
                >
                  <span className={styles.check} aria-hidden>{allowCommands ? "✓" : ""}</span>
                  {t("canRun")}
                </button>
              )}
              {running ? (
                <Button icon={<Icon name="stop" size={13} />} onClick={() => stop.mutate()} disabled={stop.isPending}>
                  {t("stop")}
                </Button>
              ) : (
                <button className={styles.send} aria-label={t("send")} onClick={submit} disabled={!draft.trim() || send.isPending}>
                  <Icon name="send" size={14} color="var(--tl-panel)" />
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
