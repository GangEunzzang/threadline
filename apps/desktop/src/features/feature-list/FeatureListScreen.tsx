import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { call, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd, MiniThread } from "@threadline/ui";
import { GROUP_LABEL, GROUP_ORDER, headline, knots, threadLabel } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useTrySample } from "../../shared/useTrySample";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./FeatureList.module.css";


function Row({ f }: { f: FeatureView }) {
  const go = useRoute((s) => s.go);
  const line = headline(f);
  const running = f.last_run?.running;
  return (
    <button className={styles.row} onClick={() => go({ name: "feature", id: f.id })}>
      <span className={styles.id}>{f.id}</span>
      <MiniThread states={knots(f)} label={threadLabel(f)} />
      <span className={styles.name}>{f.title}</span>
      <span className={`${styles.status} ${styles[`tone_${line.tone}`]}`}>
        {line.text}
      </span>
      <span>
        {running && (
          <span className={styles.agent}>
            <span className={styles.pulse} />
            {f.last_run?.agent === "codex" ? "Codex" : "Claude Code"}
          </span>
        )}
      </span>
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
    </button>
  );
}

type Tab = "all" | "needs" | "running" | "shipped";
const TABS: [Tab, string][] = [
  ["all", "All"],
  ["needs", "Needs you"],
  ["running", "Agents working"],
  ["shipped", "Shipped"],
];

export function FeatureListScreen({ repo }: { repo: RepoInfo }) {
  const sample = useTrySample();
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const all = features.data ?? [];
  const [tab, setTab] = useState<Tab>("all");
  const counts: Record<Tab, number> = {
    all: all.length,
    needs: all.filter((f) => f.group === "needs_you").length,
    running: all.filter((f) => f.last_run?.running || f.checks?.running).length,
    shipped: all.filter((f) => f.group === "shipped").length,
  };
  const list = all.filter((f) =>
    tab === "all" ? true : tab === "needs" ? f.group === "needs_you" : tab === "running" ? f.last_run?.running || f.checks?.running : f.group === "shipped",
  );

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Features" }]}
        right={
          list.length > 0 && (
          <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })} title="New feature (⌘N)">
            New feature
          </Button>
          )
        }
      />
      <div className={screenStyles.body}>
        {all.length > 0 && (
          <div className={styles.toolbar} role="tablist" aria-label="Filter features">
            {TABS.map(([id, label]) => (
              <button key={id} role="tab" aria-selected={tab === id} className={tab === id ? styles.tabOn : styles.tab} onClick={() => setTab(id)}>
                {label}
                <span className={styles.tabCount}>{counts[id]}</span>
              </button>
            ))}
          </div>
        )}
        {all.length > 0 && list.length === 0 && <p className={styles.noneInTab}>Nothing here right now.</p>}
        {features.error && (
          <div className={styles.error}>
            <Notice>{features.error.message}</Notice>
          </div>
        )}
        {features.isPending &&
          [0, 1, 2].map((i) => (
            <div key={i} className={styles.skeletonRow}>
              <span className={styles.skeletonBar} />
            </div>
          ))}
        {features.isSuccess && list.length === 0 && (
          <div className={styles.empty}>
            <p className={styles.emptyTitle}>No features yet</p>
            <span>Describe what you want to build, approve the spec, and an agent builds it on its own branch while you chat with it.</span>
            <Button kind="primary" size="large" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
              New feature
            </Button>
            <span className={styles.hint}>
              or press <Kbd>⌘N</Kbd>
            </span>
            <span className={styles.hint}>
              New to Threadline?{" "}
              <button className={styles.inlineLink} onClick={() => sample.mutate()} disabled={sample.isPending}>
                {sample.isPending ? "Setting up the sample…" : "Try it with a sample project"}
              </button>
            </span>
            {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}
          </div>
        )}
        {GROUP_ORDER.map((group) => {
          const rows = list.filter((f) => f.group === group);
          if (rows.length === 0) return null;
          return (
            <section key={group} aria-label={GROUP_LABEL[group]}>
              <div className={styles.groupHead}>
                <span className={`${styles.groupDot} ${styles[`group_${group}`]}`} />
                <span className={styles.groupName}>{GROUP_LABEL[group]}</span>
                <span className={styles.groupCount}>{rows.length}</span>
              </div>
              {rows.map((f) => (
                <Row key={f.id} f={f} />
              ))}
            </section>
          );
        })}
      </div>
    </>
  );
}
