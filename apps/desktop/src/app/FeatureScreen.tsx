import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, type IconName } from "@threadline/ui";
import { useState } from "react";
import { StageBar } from "../entities/feature";
import { ChangesPanel, ChatColumn, useFeature } from "../features/session";
import { DesignPanel } from "../features/design";
import { ChecksPanel } from "../features/qa";
import { ShipPanel } from "../features/ship";
import { SpecPanel } from "../features/spec";
import { useGuide } from "../shared/guide";
import { Notice } from "../shared/Notice";
import { keys } from "../shared/queryKeys";
import { ScreenHeader } from "../shared/ScreenHeader";
import styles from "./FeatureScreen.module.css";

type Tab = "spec" | "design" | "changes" | "checks" | "ship";

const TABS: { id: Tab; label: string; icon: IconName }[] = [
  { id: "spec", label: "Spec", icon: "docs" },
  { id: "design", label: "Design", icon: "image" },
  { id: "changes", label: "Changes", icon: "branch" },
  { id: "checks", label: "Checks", icon: "check" },
  { id: "ship", label: "Ship", icon: "send" },
];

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
  const [active, setTab] = useState<Tab>(() => defaultTab(f));
  const requested = useGuide((s) => s.tab);
  const [seen, setSeen] = useState(requested?.at ?? 0);
  if (requested && requested.at !== seen) {
    setSeen(requested.at);
    setTab(requested.name);
  }
  const stageOf: Partial<Record<Tab, string>> = { design: "design", checks: "qa", ship: "ship" };
  const dot = (t: Tab) => {
    const status = f.stages.find((s) => s.id === stageOf[t])?.status;
    return status === "needs_you" || status === "failed" ? status : null;
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Features", to: { name: "features" } }, { label: `${f.id} · ${f.title}` }]} right={<StageBar feature={f} />} />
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
          <div className={styles.tabs} role="tablist">
            {TABS.map((t) => (
              <button
                key={t.id}
                role="tab"
                aria-selected={active === t.id}
                className={`${styles.tab} ${active === t.id ? styles.tabOn : ""}`}
                onClick={() => setTab(t.id)}
              >
                <Icon name={t.icon} size={13} />
                {t.label}
                {t.id === "changes" && f.files.length > 0 && <span className={styles.count}>{f.files.length}</span>}
                {dot(t.id) && <span className={dot(t.id) === "failed" ? styles.dotBad : styles.dotYou} aria-label={dot(t.id) === "failed" ? "failed" : "needs you"} />}
              </button>
            ))}
          </div>
          <div className={styles.sideBody} role="tabpanel">
            {active === "spec" && <SpecPanel key={`${f.id}-${f.spec_approved}`} repo={repo.path} feature={f} />}
            {active === "design" && <DesignPanel repo={repo.path} feature={f} />}
            {active === "changes" && <ChangesPanel repo={repo.path} feature={f} />}
            {active === "checks" && <ChecksPanel key={f.id} repo={repo.path} feature={f} />}
            {active === "ship" && <ShipPanel repo={repo.path} feature={f} />}
          </div>
        </section>
      </div>
    </>
  );
}
