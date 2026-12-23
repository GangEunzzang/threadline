import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView, type SplitDir, type TermLayout, type TermPane, type TermTab } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { mostUrgent, missingHooks, untrustedHooks, ofFeature, TermAgentDot, planAgentHooks, useAgentHooks, useHookConsent, useHookTrust, useSetAgentHooks, useTermAgents, useTermAgentText } from "../../entities/term-agent";
import { Notice } from "../../shared/Notice";
import { remoteOf } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { useT, type Dict } from "../../shared/i18n";
import { useOpenTerminalApp, usePreviewLayout, useSaveLayout, useTermLayout } from "./api";
import { useQuickRun, type QuickWhere } from "../../shared/quickCommands";
import { activeTab, addTab, agentLabel, agentPane, allPanes, closePane, closeTab, focusPane, neighbor, newPane, panesOf, place, renamePane, selectTab, setRatio, split, toggleZoom, type Box, type Divider, type Path } from "./layout";
import { forget, typeInto } from "./panes";
import { QuickMenu } from "./QuickMenu";
import { TermView } from "./TermView";
import styles from "./Terminal.module.css";

const text: Dict<
  | "terminal" | "runsInFolder" | "runsInRepo" | "continue" | "continueTitle" | "openApp" | "openAppTitle" | "continueApp" | "continueAppTitle"
  | "tabs" | "newTab" | "addAgent" | "splitRight" | "splitDown" | "layout" | "closeTab" | "shell" | "chat" | "emptyTitle" | "empty"
  | "newShell" | "loading" | "agentsHere" | "agentsHereOne" | "working" | "idle" | "inPane" | "ended" | "sameFolder" | "resize"
  | "hooksOffer" | "hooksOn" | "hooksWhy" | "hooksUntrusted" | "agentTab"
> = {
  en: {
    terminal: "Terminal",
    runsInFolder: "Runs in this feature’s folder.",
    runsInRepo: "Runs in the repository.",
    continue: "Continue this chat here",
    continueTitle: "Opens this agent session in a pane, so you can keep talking to it in its own terminal",
    openApp: "Open in Terminal.app",
    openAppTitle: "Opens this folder in Terminal.app",
    continueApp: "Continue in Terminal.app",
    continueAppTitle: "Opens Terminal.app with this agent session",
    tabs: "Terminal tabs",
    newTab: "New terminal tab",
    addAgent: "Add agent",
    splitRight: "Split right",
    splitDown: "Split down",
    layout: "Layout · {n} panes",
    closeTab: "Close tab",
    shell: "Shell",
    chat: "{agent} · this chat",
    emptyTitle: "No terminals open",
    empty: "Shells and agents here run in this feature’s folder and keep running when you close the window.",
    newShell: "New terminal",
    loading: "Loading…",
    agentsHere: "{n} agents on this feature",
    agentsHereOne: "1 agent on this feature",
    working: "working",
    idle: "chat",
    inPane: "in a pane",
    ended: "ended",
    sameFolder: "Same folder and branch",
    resize: "Drag to resize",
    hooksOffer: "See when {agents} in these terminals finish or need you.",
    hooksOn: "Turn on",
    hooksWhy: "The hooks tell Threadline when an agent in these terminals is working, waiting for you or done. They sit next to any hooks already there, and Settings → Agent hooks takes them out. This is what goes into its settings:",
    hooksUntrusted: "{agents} has Threadline’s hooks but won’t run them until it trusts them, so its status doesn’t show here yet.",
    agentTab: "Open {agent} in a terminal",
  },
  ko: {
    terminal: "터미널",
    runsInFolder: "이 기능의 폴더에서 실행해요",
    runsInRepo: "저장소에서 실행해요",
    continue: "여기서 대화 이어 가기",
    continueTitle: "이 에이전트 세션을 창으로 열기",
    openApp: "터미널 앱에서 열기",
    openAppTitle: "이 폴더를 터미널 앱에서 열기",
    continueApp: "터미널 앱에서 이어 가기",
    continueAppTitle: "이 에이전트 세션을 터미널 앱에서 열기",
    tabs: "터미널 탭",
    newTab: "새 터미널 탭",
    addAgent: "에이전트 추가",
    splitRight: "오른쪽으로 나누기",
    splitDown: "아래로 나누기",
    layout: "레이아웃 · 창 {n}개",
    closeTab: "탭 닫기",
    shell: "셸",
    chat: "{agent} · 이 대화",
    emptyTitle: "열린 터미널이 없어요",
    empty: "셸과 에이전트를 이 기능 폴더에서 실행해요. 창을 닫아도 계속 돌아가요.",
    newShell: "새 터미널",
    loading: "불러오는 중…",
    agentsHere: "이 기능의 에이전트 {n}개",
    agentsHereOne: "이 기능의 에이전트 1개",
    working: "작업 중",
    idle: "대화",
    inPane: "창에서 실행",
    ended: "종료됨",
    sameFolder: "같은 폴더와 브랜치",
    resize: "끌어서 크기 조절",
    hooksOffer: "이 터미널의 {agents}이(가) 끝나거나 나를 기다릴 때 알 수 있어요.",
    hooksOn: "켜기",
    hooksWhy: "훅은 이 터미널의 에이전트가 작업 중인지, 나를 기다리는지, 끝났는지 알려 줘요. 이미 있는 훅은 그대로 두고, 설정 → 에이전트 훅에서 언제든 뺄 수 있어요. 설정에 들어가는 내용은 이래요.",
    hooksUntrusted: "{agents}에 Threadline 훅이 있지만 신뢰하기 전에는 실행하지 않아서, 아직 여기에 상태가 보이지 않아요.",
    agentTab: "{agent} 터미널 열기",
  },
};

type Live = Record<string, { running?: boolean; title?: string }>;

const HOOKS_LATER = "threadline.agentHooks.later";

type PanelProps = {
  repo: string;
  feature: FeatureView;
  /** Opens a file of the feature folder in Files, at a line when one is known. */
  onOpenFile: (path: string, line: number | null) => void;
  onOpenUrl: (url: string) => void;
  onToChat: (text: string) => void;
};

export function TerminalPanel({ repo, feature, onOpenFile, onOpenUrl, onToChat }: PanelProps) {
  const t = useT(text);
  const [commandsOpen, setCommandsOpen] = useState(false);
  const pendingRun = useQuickRun((s) => s.pending);
  const takeRun = useQuickRun((s) => s.take);
  const layoutQuery = useTermLayout(repo, feature.id);
  const save = useSaveLayout(repo, feature.id);
  const preview = usePreviewLayout(repo, feature.id);
  const openApp = useOpenTerminalApp(repo, feature.id);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const [live, setLive] = useState<Live>({});
  const layout = layoutQuery.data;
  const local = !remoteOf(repo);
  const statuses = ofFeature(useTermAgents(local).data, repo, feature.id);
  const byPane = new Map(statuses.map((s) => [s.pane, s]));
  const stateText = useTermAgentText();
  const hooks = useAgentHooks(local);
  const setHooks = useSetAgentHooks();
  const hookConsent = useHookConsent();
  const [later, setLater] = useState(() => localStorage.getItem(HOOKS_LATER) === "1");
  const hookTrust = useHookTrust("secondary");
  const missing = missingHooks(hooks.data);
  const untrusted = local ? untrustedHooks(hooks.data) : [];
  const offerHooks = local && !later && missing.length > 0;
  const hooksLater = () => {
    localStorage.setItem(HOOKS_LATER, "1");
    setLater(true);
  };
  const session = feature.last_run?.session_id ?? null;
  const chatAgent = feature.last_run?.agent ?? "claude_code";
  const installed = (agents.data ?? []).filter((a) => a.installed);

  const label = (p: TermPane) => {
    if (p.title) return p.title;
    if (p.kind.kind === "agent") return session && p.kind.session === session ? t("chat", { agent: agentLabel(p.kind.agent) }) : agentLabel(p.kind.agent);
    const agent = byPane.get(p.id)?.agent;
    return agent ? agentLabel(agent) : live[p.id]?.title || t("shell");
  };
  const update = (next: TermLayout) => save.mutate(next);
  const setPane = (id: string, patch: Live[string]) => setLive((all) => ({ ...all, [id]: { ...all[id], ...patch } }));

  const addShell = () => layout && update(addTab(layout, newPane({ kind: "shell" })));
  const addAgent = (agent: string) => layout && update(addTab(layout, agentPane(agent)));
  const continueHere = () => {
    if (!layout || !session) return;
    const existing = layout.tabs.find((tab) => panesOf(tab.root).some((p) => p.kind.kind === "agent" && p.kind.session === session));
    if (existing) {
      const pane = panesOf(existing.root).find((p) => p.kind.kind === "agent" && p.kind.session === session)!;
      update(focusPane(layout, existing.id, pane.id));
      return;
    }
    update(addTab(layout, newPane({ kind: "agent", agent: chatAgent, session, started: true })));
  };
  const tab = layout ? activeTab(layout) : undefined;
  const splitFocused = (dir: SplitDir) => {
    if (layout && tab) update(split(layout, tab.id, tab.focus, dir, newPane({ kind: "shell" })));
  };

  const runQuick = useCallback(
    (run: string, where: QuickWhere) => {
      if (!layout) return;
      const current = activeTab(layout);
      if (current && where === "focused") {
        typeInto(current.focus, `${run}\r`);
        return;
      }
      const pane = newPane({ kind: "shell" });
      typeInto(pane.id, `${run}\r`);
      save.mutate(current ? split(layout, current.id, current.focus, "right", pane) : addTab(layout, pane));
    },
    [layout, save],
  );
  useEffect(() => {
    if (!layout || pendingRun?.feature !== feature.id) return;
    const next = takeRun(feature.id);
    if (next) runQuick(next.run, next.where);
  }, [layout, pendingRun, feature.id, takeRun, runQuick]);
  const close = (pane: string) => {
    if (!layout) return;
    forget(pane);
    update(closePane(layout, pane));
  };

  const agentPanes = layout ? allPanes(layout).filter((p) => p.kind.kind === "agent" || byPane.has(p.id)) : [];
  const chatHasPane = !!session && agentPanes.some((p) => p.kind.kind === "agent" && p.kind.session === session);
  const agentCount = agentPanes.length + (feature.last_run && !chatHasPane ? 1 : 0);

  const empty = !!layout && layout.tabs.length === 0;
  const appLabel = session ? t("continueApp") : t("openApp");

  return (
    <div className={empty ? styles.panelIdle : styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>{t("terminal")}</h2>
          <span className={styles.sub} title={feature.last_run?.branch}>
            {feature.last_run ? t("runsInFolder") : t("runsInRepo")}
          </span>
        </div>
        <span className={styles.headActions}>
          {empty && <QuickMenu repo={repo} feature={feature.id} open={commandsOpen} onOpen={setCommandsOpen} onRun={runQuick} />}
          {local && (
            <Button kind="ghost" className={styles.appBtn} aria-label={appLabel} title={session ? t("continueAppTitle") : t("openAppTitle")} icon={<Icon name="popOut" size={14} />} onClick={() => openApp.mutate(!!session)}>
              <span className={styles.appLabel}>{appLabel}</span>
            </Button>
          )}
          {session && (
            <Button title={t("continueTitle")} disabled={!layout || save.isPending} onClick={continueHere}>
              {t("continue")}
            </Button>
          )}
        </span>
      </div>
      {(openApp.error || save.error) && <Notice onDismiss={() => (openApp.reset(), save.reset())}>{(openApp.error ?? save.error)?.message ?? ""}</Notice>}
      {(setHooks.error ?? hookConsent.error) && <Notice onDismiss={() => (setHooks.reset(), hookConsent.reset())}>{(setHooks.error ?? hookConsent.error)?.message ?? ""}</Notice>}
      {hookConsent.dialog}
      {hookTrust.error && <Notice onDismiss={hookTrust.reset}>{hookTrust.error.message}</Notice>}
      {untrusted.length > 0 && (
        <Notice tone="info" action={hookTrust.button}>
          {t("hooksUntrusted", { agents: untrusted.join(" · ") })}
        </Notice>
      )}
      {offerHooks && (
        <Notice
          tone="info"
          onDismiss={hooksLater}
          action={
            <span className={styles.offerActions}>
              <Button disabled={setHooks.isPending || hookConsent.busy} onClick={() => void hookConsent.ask({ plan: () => planAgentHooks(), why: t("hooksWhy"), run: (consent) => setHooks.mutateAsync({ on: true, consent }) })}>
                {t("hooksOn")}
              </Button>
            </span>
          }
        >
          {t("hooksOffer", { agents: missing.join(" · ") })}
        </Notice>
      )}
      {layoutQuery.error ? (
        <Notice>{layoutQuery.error.message}</Notice>
      ) : !layout ? (
        <p className={styles.muted}>{t("loading")}</p>
      ) : empty ? (
        <div className={styles.idle}>
          <StateCard
            icon="terminal"
            title={t("emptyTitle")}
            actions={
              <>
                <Button kind="primary" icon={<Icon name="plus" size={13} />} onClick={addShell}>
                  {t("newShell")}
                </Button>
                {installed.map((a) => (
                  <Button key={a.agent} title={t("agentTab", { agent: a.label })} onClick={() => addAgent(a.agent)}>
                    {a.label}
                  </Button>
                ))}
              </>
            }
          >
            {t("empty")}
          </StateCard>
        </div>
      ) : (
        <div className={styles.frame}>
          <div className={styles.bar}>
            <div className={styles.tabs} role="tablist" aria-label={t("tabs")}>
              {layout.tabs.map((tb) => {
                const panes = panesOf(tb.root);
                const on = tb.id === tab?.id;
                const running = panes.some((p) => live[p.id]?.running);
                const agent = panes.some((p) => p.kind.kind === "agent");
                const status = mostUrgent(panes.flatMap((p) => byPane.get(p.id) ?? []));
                const said = status && stateText(status);
                return (
                  <span key={tb.id} className={`${styles.tab} ${on ? styles.tabOn : ""}`}>
                    <button role="tab" aria-selected={on} className={styles.tabBtn} title={said?.title} onClick={() => update(selectTab(layout, tb.id))}>
                      {status ? <TermAgentDot state={status.state} /> : <span className={`${styles.dot} ${running ? (agent ? styles.dotAgent : styles.dotLive) : ""}`} aria-hidden />}
                      <span className={styles.tabLabel}>{panes.length > 1 || !panes[0] ? t("layout", { n: panes.length }) : label(panes[0])}</span>
                      {said && <span className={styles.tabState}>{said.label}</span>}
                    </button>
                    <button className={styles.tabClose} title={t("closeTab")} aria-label={t("closeTab")} onClick={() => update(closeTab(layout, tb.id))}>
                      <Icon name="x" size={11} />
                    </button>
                  </span>
                );
              })}
              <button className={styles.iconBtn} title={t("newTab")} aria-label={t("newTab")} onClick={addShell}>
                <Icon name="plus" size={14} />
              </button>
            </div>
            <QuickMenu repo={repo} feature={feature.id} open={commandsOpen} onOpen={setCommandsOpen} onRun={runQuick} />
            <AgentPicker label={t("addAgent")} agents={installed.map((a) => ({ id: a.agent, label: a.label }))} onPick={addAgent} />
            <button className={`${styles.iconBtn} ${styles.barSplit}`} title={t("splitRight")} aria-label={t("splitRight")} onClick={() => splitFocused("right")}>
              <Icon name="splitRight" size={14} />
            </button>
            <button className={`${styles.iconBtn} ${styles.barSplit}`} title={t("splitDown")} aria-label={t("splitDown")} onClick={() => splitFocused("down")}>
              <Icon name="splitDown" size={14} />
            </button>
          </div>
          <div className={styles.stage}>
            {layout.tabs.map((tb) => (
              <TabBody
                key={tb.id}
                tab={tb}
                visible={tb.id === tab?.id}
                resizeLabel={t("resize")}
                onRatio={(path, ratio, done) => {
                  const next = setRatio(layout, tb.id, path, ratio);
                  if (done) update(next);
                  else preview(next);
                }}
                render={(pane) => {
                  const status = byPane.get(pane.id);
                  const said = status && stateText(status);
                  const count = panesOf(tb.root).length;
                  return (
                    <TermView
                      repo={repo}
                      feature={feature.id}
                      pane={pane.id}
                      title={label(pane)}
                      named={pane.title ?? null}
                      agent={pane.kind.kind === "agent"}
                      focused={tb.focus === pane.id}
                      visible={tb.id === tab?.id && (!tb.zoom || tb.zoom === pane.id)}
                      folder={feature.last_run?.worktree ?? repo}
                      status={status && said ? { state: status.state, label: said.label, title: said.title } : null}
                      zoomed={tb.zoom === pane.id}
                      canZoom={count > 1}
                      onFocus={() => {
                        if (tb.focus !== pane.id || layout.active !== tb.id) update(focusPane(layout, tb.id, pane.id));
                      }}
                      onSplit={(dir) => update(split(layout, tb.id, pane.id, dir, newPane({ kind: "shell" })))}
                      onClose={() => close(pane.id)}
                      onRunning={(running) => setPane(pane.id, { running })}
                      onTitle={(title) => setPane(pane.id, { title })}
                      onZoom={() => update(toggleZoom(layout, tb.id, pane.id))}
                      onRename={(title) => update(renamePane(layout, pane.id, title))}
                      onNavigate={(side) => {
                        const next = neighbor(tb.root, pane.id, side);
                        if (next) update(focusPane(layout, tb.id, next));
                      }}
                      onOpenFile={onOpenFile}
                      onOpenUrl={onOpenUrl}
                      onToChat={onToChat}
                      onCommands={() => setCommandsOpen(true)}
                    />
                  );
                }}
              />
            ))}
          </div>
          {agentCount > 0 && (
            <div className={styles.agents}>
              <span className={styles.agentsTitle}>{agentCount === 1 ? t("agentsHereOne") : t("agentsHere", { n: agentCount })}</span>
              {feature.last_run && !chatHasPane && (
                <span className={styles.agentChip}>
                  <Icon name="agents" size={12} />
                  {agentLabel(feature.last_run.agent)} · {feature.last_run.running ? t("working") : t("idle")}
                </span>
              )}
              {agentPanes.map((p) => {
                const status = byPane.get(p.id);
                const said = status && stateText(status);
                return (
                  <span key={p.id} className={styles.agentChip} title={said?.title}>
                    {status ? <TermAgentDot state={status.state} /> : <Icon name="agents" size={12} />}
                    {label(p)} · {said?.label ?? (live[p.id]?.running === false ? t("ended") : t("inPane"))}
                  </span>
                );
              })}
              <span className={styles.agentsNote}>{t("sameFolder")}</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function AgentPicker({ label, agents, onPick }: { label: string; agents: { id: string; label: string }[]; onPick: (agent: string) => void }) {
  if (agents.length === 0) return null;
  return (
    <span className={styles.picker}>
      <Icon name="plus" size={13} />
      <select className={styles.pickerSelect} value="" aria-label={label} onChange={(e) => e.target.value && onPick(e.target.value)}>
        <option value="" disabled>
          {label}
        </option>
        {agents.map((a) => (
          <option key={a.id} value={a.id}>
            {a.label}
          </option>
        ))}
      </select>
    </span>
  );
}

function useBox(box: Box) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.setProperty("--x", String(box.x));
    el.style.setProperty("--y", String(box.y));
    el.style.setProperty("--w", String(box.w));
    el.style.setProperty("--h", String(box.h));
  }, [box.x, box.y, box.w, box.h]);
  return ref;
}

function Cell({ box, hidden, children }: { box: Box; hidden: boolean; children: React.ReactNode }) {
  const ref = useBox(box);
  return (
    <div ref={ref} className={hidden ? styles.cellHidden : styles.cell}>
      {children}
    </div>
  );
}

function Handle({ divider, label, stage, onRatio }: { divider: Divider; label: string; stage: React.RefObject<HTMLDivElement | null>; onRatio: (path: Path, ratio: number, done: boolean) => void }) {
  const right = divider.dir === "right";
  const { area } = divider;
  const ratio = right ? (divider.at - area.x) / area.w : (divider.at - area.y) / area.h;
  const ref = useBox(right ? { x: divider.at, y: area.y, w: 0, h: area.h } : { x: area.x, y: divider.at, w: area.w, h: 0 });
  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = stage.current;
    if (!el) return;
    e.preventDefault();
    const rect = el.getBoundingClientRect();
    const at = (ev: PointerEvent) =>
      right ? ((ev.clientX - rect.left) / rect.width - area.x) / area.w : ((ev.clientY - rect.top) / rect.height - area.y) / area.h;
    let last = ratio;
    const move = (ev: PointerEvent) => {
      last = at(ev);
      onRatio(divider.path, last, false);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      onRatio(divider.path, last, true);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  const step = (e: React.KeyboardEvent) => {
    const back = right ? "ArrowLeft" : "ArrowUp";
    const fwd = right ? "ArrowRight" : "ArrowDown";
    if (e.key === back || e.key === fwd) {
      e.preventDefault();
      onRatio(divider.path, ratio + (e.key === fwd ? 0.05 : -0.05), true);
    }
  };
  return (
    <div
      ref={ref}
      className={right ? styles.dividerV : styles.dividerH}
      role="separator"
      aria-orientation={right ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(ratio * 100)}
      aria-label={label}
      tabIndex={0}
      onPointerDown={drag}
      onKeyDown={step}
    />
  );
}

type TabBodyProps = {
  tab: TermTab;
  visible: boolean;
  resizeLabel: string;
  render: (pane: TermPane) => React.ReactNode;
  onRatio: (path: Path, ratio: number, done: boolean) => void;
};

const FULL: Box = { x: 0, y: 0, w: 1, h: 1 };

function TabBody({ tab, visible, resizeLabel, render, onRatio }: TabBodyProps) {
  const stage = useRef<HTMLDivElement>(null);
  const { panes, dividers } = place(tab.root);
  const zoom = panes.length > 1 && panes.some((p) => p.pane.id === tab.zoom) ? tab.zoom : undefined;
  return (
    <div ref={stage} className={visible ? styles.tabBody : styles.tabHidden} role="tabpanel" data-zoomed={zoom ? "" : undefined}>
      {panes.map(({ pane, box }) => (
        <Cell key={pane.id} box={zoom === pane.id ? FULL : box} hidden={!!zoom && zoom !== pane.id}>
          {render(pane)}
        </Cell>
      ))}
      {!zoom && dividers.map((d) => <Handle key={d.path.join("") || "root"} divider={d} label={resizeLabel} stage={stage} onRatio={onRatio} />)}
    </div>
  );
}
