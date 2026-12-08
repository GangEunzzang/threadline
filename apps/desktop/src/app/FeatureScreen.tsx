import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { needOf } from "../entities/feature";
import { ChangesPanel, ChatColumn, useFeature } from "../features/session";
import { DesignPanel } from "../features/design";
import { ChecksPanel } from "../features/qa";
import { ShipPanel } from "../features/ship";
import { SpecPanel } from "../features/spec";
import { useGuide } from "../shared/guide";
import { Notice } from "../shared/Notice";
import { keys } from "../shared/queryKeys";
import { ScreenHeader } from "../shared/ScreenHeader";
import { muteKey, useNotifyPrefs } from "../shared/notifyPrefs";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useSetupDialog } from "../shared/setupDialog";
import { PreviewPanel, TerminalPanel } from "../features/tools";
import styles from "./FeatureScreen.module.css";

type Tab = "spec" | "design" | "changes" | "checks" | "ship";

const TABS: { id: Tab; label: string; stage: string }[] = [
  { id: "spec", label: "Spec", stage: "spec" },
  { id: "design", label: "Design", stage: "design" },
  { id: "changes", label: "Build", stage: "build" },
  { id: "checks", label: "Checks", stage: "qa" },
  { id: "ship", label: "Ship", stage: "ship" },
];

function NextStep({ f, onOpen, active }: { f: FeatureView; onOpen: (t: Tab) => void; active: Tab }) {
  const need = needOf(f);
  const working = f.last_run?.running || f.checks?.running || f.reviewing;
  const shipped = f.stages.find((s) => s.id === "ship")?.status === "done";
  if (!need && !working && !shipped) return null;
  const tone = need?.kind === "failed" ? styles.nextBad : need ? styles.nextYou : shipped ? styles.nextOk : styles.nextWork;
  const title = need ? need.text : shipped ? "Shipped" : `${f.last_run?.agent === "codex" ? "Codex" : "Claude Code"} is working`;
  const here = need && (need.chat || need.tab === active);
  const sub = need
    ? need.chat
      ? "Type in the chat on the left. The agent works on its own branch."
      : need.tab === active
        ? "It's in the panel below."
        : null
    : shipped
      ? "This feature is done."
      : "You can keep chatting. You'll get a notification when it finishes.";
  return (
    <div className={`${styles.next} ${tone}`} role="status">
      <span className={styles.nextText}>
        <span className={styles.nextKicker}>{need ? "Next step" : shipped ? "Done" : "In progress"}</span>
        <span className={styles.nextTitle}>{title}</span>
        {sub && <span className={styles.nextSub}>{sub}</span>}
      </span>
      {need && (need.chat || !here) && (
        <Button
          kind="primary"
          onClick={() => {
            onOpen(need.tab);
            if (need.chat) document.getElementById("composer")?.focus();
          }}
        >
          {need.action}
        </Button>
      )}
    </div>
  );
}

function defaultTab(f: FeatureView): Tab {
  if (!f.spec_approved) return "spec";
  const status = (id: string) => f.stages.find((s) => s.id === id)?.status;
  const design = status("design");
  if (design === "needs_you" || design === "active" || design === "failed") return "design";
  const ship = status("ship");
  if (ship === "done" || ship === "needs_you") return "ship";
  const qa = status("qa");
  if (qa === "needs_you" || qa === "failed" || qa === "active") return "checks";
  return "changes";
}

export function FeatureScreen({ repo, id }: { repo: RepoInfo; id: FeatureId }) {
  const feature = useFeature(repo.path, id);
  if (feature.error)
    return (
      <div className={styles.error}>
        <Notice>{feature.error.message}</Notice>
      </div>
    );
  if (!feature.data) return <div className={styles.loading}>Loading…</div>;
  return <Workspace repo={repo} f={feature.data} />;
}

function Workspace({ repo, f }: { repo: RepoInfo; f: FeatureView }) {
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const tabKey = `threadline.tab.${repo.path}.${f.id}`;
  const [active, setActiveState] = useState<Tab>(() => (localStorage.getItem(tabKey) as Tab | null) ?? defaultTab(f));
  const setActive = (t: Tab) => {
    localStorage.setItem(tabKey, t);
    setActiveState(t);
  };
  const [tool, setTool] = useState<"preview" | "terminal" | null>(null);
  const setTab = (t: Tab) => {
    setTool(null);
    setActive(t);
  };
  const openSetup = useSetupDialog((s) => s.setOpen);
  const muted = useNotifyPrefs((s) => s.muted.includes(muteKey(repo.path, f.id)));
  const toggleMute = useNotifyPrefs((s) => s.toggleMute);
  const requested = useGuide((s) => s.tab);
  const [seen, setSeen] = useState(requested?.at ?? 0);
  if (requested && requested.at !== seen) {
    setSeen(requested.at);
    setTab(requested.name);
  }

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Features", to: { name: "features" } }, { label: `${f.id} · ${f.title}` }]}
        right={
          <span className={styles.tools}>
            {f.issue && (
              <Button kind="ghost" title={f.issue.title} onClick={() => void openUrl(f.issue!.url)}>
                {f.issue.key}
              </Button>
            )}
            <Button
              kind="ghost"
              aria-pressed={muted}
              title={muted ? "Notifications for this feature are off" : "Mute notifications for this feature"}
              onClick={() => toggleMute(muteKey(repo.path, f.id))}
            >
              {muted ? "Muted" : "Mute"}
            </Button>
            <Button kind={tool === "preview" ? "primary" : "secondary"} aria-pressed={tool === "preview"} onClick={() => setTool(tool === "preview" ? null : "preview")}>
              Preview
            </Button>
            <Button kind={tool === "terminal" ? "primary" : "secondary"} aria-pressed={tool === "terminal"} onClick={() => setTool(tool === "terminal" ? null : "terminal")}>
              Terminal
            </Button>
          </span>
        }
      />
      <div className={styles.body}>
        <section className={styles.chat} aria-label="Chat with the agent">
          <ChatColumn
            repo={repo.path}
            feature={f}
            agents={agents.data ?? []}
            locked={
              <>
                <span>Approve the spec on the Spec tab to start. The agent then builds on its own branch, and you can keep talking to it here.</span>
                {active !== "spec" && (
                  <span>
                    <Button onClick={() => setTab("spec")}>Open the spec</Button>
                  </span>
                )}
              </>
            }
          />
        </section>
        <section className={styles.side} aria-label="Feature details">
          <div className={styles.steps} role="tablist" aria-label="Stages">
            {TABS.map((t, i) => {
              const stage = f.stages.find((s) => s.id === t.stage);
              const status = stage?.status ?? "waiting";
              return (
                <button key={t.id} role="tab" aria-selected={!tool && active === t.id} className={`${styles.step} ${!tool && active === t.id ? styles.stepOn : ""}`} onClick={() => setTab(t.id)}>
                  <span className={`${styles.stepMark} ${styles[`mark_${status}`] ?? ""}`}>
                    {status === "done" ? <Icon name="check" size={12} /> : status === "failed" ? <Icon name="x" size={12} /> : status === "skipped" ? "–" : i + 1}
                  </span>
                  <span className={styles.stepText}>
                    <span className={styles.stepLabel}>
                      {t.label}
                      {t.id === "changes" && f.files.length > 0 && <span className={styles.count}>{f.files.length}</span>}
                    </span>
                    <span className={`${styles.stepNote} ${status === "needs_you" ? styles.noteYou : status === "failed" ? styles.noteBad : ""}`}>{stage?.note || "Waiting"}</span>
                  </span>
                </button>
              );
            })}
          </div>
          {!tool && <NextStep f={f} active={active} onOpen={setTab} />}
          <div className={styles.sideBody} role="tabpanel">
            {tool === "preview" && <PreviewPanel repo={repo.path} feature={f} onSetup={() => openSetup(true)} />}
            {tool === "terminal" && <TerminalPanel repo={repo.path} feature={f} />}
            {!tool && active === "spec" && <SpecPanel key={`${f.id}-${f.spec_approved}`} repo={repo.path} feature={f} />}
            {!tool && active === "design" && <DesignPanel repo={repo.path} feature={f} />}
            {!tool && active === "changes" && <ChangesPanel repo={repo.path} feature={f} />}
            {!tool && active === "checks" && <ChecksPanel key={f.id} repo={repo.path} feature={f} />}
            {!tool && active === "ship" && <ShipPanel repo={repo.path} feature={f} />}
          </div>
        </section>
      </div>
    </>
  );
}
