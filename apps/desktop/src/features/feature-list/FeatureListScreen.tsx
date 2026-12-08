import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd, MiniThread } from "@threadline/ui";
import { GROUP_LABEL, GROUP_ORDER, headline, knots, threadLabel } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./FeatureList.module.css";

const GROUP_COLOR = { needs_you: "var(--tl-you)", in_progress: "var(--tl-accent)", shipped: "var(--tl-ok)" } as const;
const TONE_COLOR = { you: "var(--tl-you)", bad: "var(--tl-bad)", accent: "var(--tl-sub)", ok: "var(--tl-ok)", neutral: "var(--tl-sub)" } as const;

function Row({ f }: { f: FeatureView }) {
  const go = useRoute((s) => s.go);
  const line = headline(f);
  const running = f.last_run?.running;
  return (
    <button className={styles.row} onClick={() => go({ name: "feature", id: f.id })}>
      <span className={styles.id}>{f.id}</span>
      <MiniThread states={knots(f)} label={threadLabel(f)} />
      <span className={styles.name}>{f.title}</span>
      <span className={styles.status} style={{ color: TONE_COLOR[line.tone] }}>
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

export function FeatureListScreen({ repo }: { repo: RepoInfo }) {
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const list = features.data ?? [];
  const needs = list.filter((f) => f.group === "needs_you").length;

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
        {list.length > 0 && (
          <div className={styles.toolbar}>
            <span className={styles.summary}>
              {list.length} feature{list.length === 1 ? "" : "s"}
              {needs > 0 ? ` · ${needs} need${needs === 1 ? "s" : ""} you` : ""}
            </span>
          </div>
        )}
        {features.error && (
          <div style={{ padding: "0 24px 12px" }}>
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
            <span style={{ fontSize: 12 }}>
              or press <Kbd>⌘N</Kbd>
            </span>
          </div>
        )}
        {GROUP_ORDER.map((group) => {
          const rows = list.filter((f) => f.group === group);
          if (rows.length === 0) return null;
          return (
            <section key={group} aria-label={GROUP_LABEL[group]}>
              <div className={styles.groupHead}>
                <span className={styles.groupDot} style={{ background: GROUP_COLOR[group] }} />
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
