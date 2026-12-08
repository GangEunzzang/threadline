import type { Detection, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { isSendKey } from "../../shared/isSendKey";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { duration } from "../../shared/time";
import { useDraft } from "../../shared/useDraft";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useSend, useStop, useThread } from "./api";
import styles from "./Chat.module.css";
import { useAllowCommands } from "./useAllowCommands";
import { agentLabel, buildTimeline, type AgentItem, type Item, type PlanItem } from "./timeline";

function Steps({ steps }: { steps: { tool: string; target: string }[] }) {
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.steps}>
      <button className={styles.stepsToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={styles.stepsChev}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.stepsLabel}>{steps.length === 1 ? `${steps[0]?.tool} ${steps[0]?.target}`.trim() : `Worked through ${steps.length} steps`}</span>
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
  const done = items.filter((i) => i.state === "done").length;
  return (
    <div className={styles.plan} aria-label="The agent's plan">
      <span className={styles.planTitle}>
        Plan · {done} of {items.length} done
      </span>
      <ul className={styles.planList}>
        {items.map((it, i) => (
          <li key={i} className={styles.planItem}>
            <span className={`${styles.planMark} ${it.state === "done" ? styles.planDone : it.state === "doing" ? styles.planDoing : ""}`} aria-label={it.state === "done" ? "Done" : it.state === "doing" ? "In progress" : "To do"}>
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
          {item.blocks.length === 0 ? `Starting on ${item.branch}…` : "Working…"}
        </span>
      )}
      {item.finished && item.finished.ok && (
        <span className={styles.done}>
          Finished in {duration(item.finished.durationMs)}
          {item.finished.costUsd != null ? ` · $${item.finished.costUsd.toFixed(2)}` : ""}
        </span>
      )}
      {item.finished && !item.finished.ok && (
        <span className={styles.failed}>
          {item.finished.summary && item.finished.summary !== lastText?.text ? item.finished.summary : "The run stopped before finishing."}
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
  const thread = useThread(repo, feature.id);
  const items = useMemo(() => buildTimeline(thread.data ?? []), [thread.data]);
  const running = !!feature.last_run?.running;
  const send = useSend(repo, feature.id);
  const stop = useStop(repo, feature.id);
  const [text, setText, clearText] = useDraft(`chat:${repo}:${feature.id}`);
  const installed = agents.filter((a) => a.installed);
  const [agent, setAgent] = useState(feature.last_run?.agent ?? installed[0]?.agent ?? "claude_code");
  const [allowCommands, setAllowCommands] = useAllowCommands();
  const scroller = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const [pinned, setPinned] = useState(true);
  const [files, setFiles] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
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
    const picked = await open({ multiple: true, title: "Attach files for the agent" });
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
  }, [text]);

  const onScroll = () => {
    const el = scroller.current;
    if (el) setPinned(el.scrollHeight - el.scrollTop - el.clientHeight < 40);
  };

  const submit = () => {
    const message = text.trim();
    if (!message || running || send.isPending) return;
    send.mutate(
      { text: message, agent, allowCommands, attachments: files },
      {
        onSuccess: () => {
          clearText();
          setFiles([]);
          setPinned(true);
        },
      },
    );
  };

  const designStatus = feature.stages.find((s) => s.id === "design")?.status;
  const designOpen = designStatus === "needs_you" || designStatus === "failed";
  const hint = running
    ? `${agentLabel(feature.last_run?.agent ?? agent)} is working. Type your next message.`
    : designOpen && feature.design
      ? "Starts a new design round"
      : designOpen
        ? "Skips design and builds"
        : feature.last_run
          ? `Continues on ${feature.last_run.branch}`
          : "Starts a new branch and folder for this feature";

  return (
    <div className={`${styles.column} ${dragging ? styles.dropping : ""}`}>
      {dragging && <div className={styles.dropHint}>Drop files to attach them to your message</div>}
      <div className={styles.scroll} ref={scroller} onScroll={onScroll} aria-live="polite">
        {thread.isPending && <span className={styles.system}>Loading the thread…</span>}
        {items.map((item) => (
          <Row key={item.key} item={item} running={running} />
        ))}
        {!pinned && (
          <button className={styles.jump} onClick={() => setPinned(true)}>
            Jump to latest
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
            {files.length > 0 && (
              <ul className={styles.attachments} aria-label="Attached files">
                {files.map((f) => (
                  <li key={f} className={styles.attachment} title={f}>
                    <Icon name="docs" size={12} />
                    <span className={styles.fileName}>{f.split("/").pop()}</span>
                    <button className={styles.fileRemove} aria-label={`Remove ${f.split("/").pop() ?? f}`} onClick={() => setFiles(files.filter((x) => x !== f))}>
                      <Icon name="x" size={10} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <label htmlFor="composer" className="tl-sr-only">
              Message the agent
            </label>
            <textarea
              id="composer"
              ref={input}
              rows={2}
              className={styles.input}
              value={text}
              placeholder={designOpen && feature.design ? "Describe what to change in the designs…" : feature.last_run ? "Tell the agent what to change…" : "What should the agent build first?"}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (isSendKey(e)) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
            <div className={styles.bar}>
              <button type="button" className={styles.attach} onClick={() => void pickFiles()} aria-label="Attach files" title="Attach files, or drop them here">
                <Icon name="plus" size={13} />
              </button>
              <span className={styles.hint}>{hint}</span>
              {installed.length > 1 && !feature.last_run && (
                <select className={styles.select} value={agent} onChange={(e) => setAgent(e.target.value)} aria-label="Agent">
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
                  title={allowCommands ? "The agent can run commands such as tests and builds in its folder." : "The agent can only edit files."}
                >
                  <span className={styles.check} aria-hidden>{allowCommands ? "✓" : ""}</span>
                  Can run commands
                </button>
              )}
              {running ? (
                <Button icon={<Icon name="stop" size={13} />} onClick={() => stop.mutate()} disabled={stop.isPending}>
                  Stop
                </Button>
              ) : (
                <button className={styles.send} aria-label="Send (Enter)" onClick={submit} disabled={!text.trim() || send.isPending}>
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
