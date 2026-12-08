import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { StageBar } from "../entities/feature";
import { ChangesPanel, ChatColumn, useFeature } from "../features/session";
import { SpecPanel } from "../features/spec";
import { Notice } from "../shared/Notice";
import { keys } from "../shared/queryKeys";
import { ScreenHeader } from "../shared/ScreenHeader";
import styles from "./FeatureScreen.module.css";

type Tab = "spec" | "changes";

export function FeatureScreen({ repo, id }: { repo: RepoInfo; id: FeatureId }) {
  const feature = useFeature(repo.path, id);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const [tab, setTab] = useState<Tab | null>(null);

  if (feature.error) return <div style={{ padding: 24 }}><Notice>{feature.error.message}</Notice></div>;
  const f = feature.data;
  if (!f) return <div className={styles.loading}>Loading…</div>;

  const active: Tab = tab ?? (f.spec_approved ? "changes" : "spec");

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
            <button role="tab" aria-selected={active === "spec"} className={`${styles.tab} ${active === "spec" ? styles.tabOn : ""}`} onClick={() => setTab("spec")}>
              <Icon name="docs" size={13} />
              Spec
            </button>
            <button role="tab" aria-selected={active === "changes"} className={`${styles.tab} ${active === "changes" ? styles.tabOn : ""}`} onClick={() => setTab("changes")}>
              <Icon name="branch" size={13} />
              Changes
              {f.files.length > 0 && <span className={styles.count}>{f.files.length}</span>}
            </button>
          </div>
          <div className={styles.sideBody}>
            {active === "spec" ? <SpecPanel key={`${f.id}-${f.spec_approved}`} repo={repo.path} feature={f} /> : <ChangesPanel repo={repo.path} feature={f} />}
          </div>
        </section>
      </div>
    </>
  );
}
