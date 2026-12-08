import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { call, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { headline, needOf, type Need } from "../../entities/feature";
import { useGuide } from "../../shared/guide";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useTrySample } from "../../shared/useTrySample";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./FeatureList.module.css";



function NeedRow({ f, need }: { f: FeatureView; need: Need }) {
  const go = useRoute((s) => s.go);
  const show = useGuide((s) => s.show);
  const open = () => {
    go({ name: "feature", id: f.id });
    show(need.tab);
  };
  const tone = need.kind === "failed" ? "bad" : need.kind === "ready" ? "ok" : "you";
  return (
    <div className={styles.row}>
      <button className={styles.rowText} onClick={open}>
        <span className={`${styles.name} ${styles[`tone_${tone}`]}`}>{need.text}</span>
        <span className={styles.meta}>
          {f.id} · {f.title}
        </span>
      </button>
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
      <Button kind={need.kind === "failed" ? "primary" : "secondary"} onClick={open}>
        {need.action}
      </Button>
    </div>
  );
}

function Row({ f }: { f: FeatureView }) {
  const go = useRoute((s) => s.go);
  const line = headline(f);
  const running = f.last_run?.running || f.checks?.running;
  return (
    <button className={styles.row} onClick={() => go({ name: "feature", id: f.id })}>
      <span className={styles.rowText}>
        <span className={styles.name}>{f.title}</span>
        <span className={styles.meta}>
          {f.id} · <span className={styles[`tone_${line.tone}`]}>{line.text}</span>
        </span>
      </span>
      {running && (
        <span className={styles.agent}>
          <span className={styles.pulse} />
          Working
        </span>
      )}
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
    </button>
  );
}

type Tab = "active" | "shipped" | "all";

export function FeatureListScreen({ repo }: { repo: RepoInfo }) {
  const sample = useTrySample();
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const all = features.data ?? [];
  const [tab, setTab] = useState<Tab>("active");
  const needs = all.flatMap((f) => {
    const need = needOf(f);
    return need ? [{ f, need }] : [];
  });
  const order = { failed: 0, approve: 1, decide: 2, ready: 3 } as const;
  needs.sort((a, b) => order[a.need.kind] - order[b.need.kind] || b.f.updated_ms - a.f.updated_ms);
  const working = all.filter((f) => f.last_run?.running || f.checks?.running).length;
  const shipped = all.filter((f) => f.group === "shipped");
  const waiting = new Set(needs.map((n) => n.f.id));
  const list = tab === "all" ? all : tab === "shipped" ? shipped : all.filter((f) => f.group !== "shipped" && !waiting.has(f.id));

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Features" }]}
        right={
          all.length > 0 && (
            <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })} title="New feature (⌘N)">
              New feature
            </Button>
          )
        }
      />
      <div className={`${screenStyles.body} ${styles.page}`}>
        {features.error && <Notice>{features.error.message}</Notice>}
        {features.isPending && (
          <div className={styles.card}>
            {[0, 1, 2].map((i) => (
              <div key={i} className={styles.skeletonRow}>
                <span className={styles.skeletonBar} />
              </div>
            ))}
          </div>
        )}
        {features.isSuccess && all.length === 0 && (
          <div className={styles.empty}>
            <span className={styles.emptyIcon}>
              <Icon name="plus" size={22} />
            </span>
            <p className={styles.emptyTitle}>Start your first feature</p>
            <span>Describe it, approve the spec, and an agent builds it on its own branch.</span>
            <Button kind="primary" size="large" onClick={() => go({ name: "new" })}>
              New feature
            </Button>
            <span className={styles.hint}>
              or press <Kbd>⌘N</Kbd> ·{" "}
              <button className={styles.inlineLink} onClick={() => sample.mutate()} disabled={sample.isPending}>
                {sample.isPending ? "Setting up the sample…" : "try a sample project"}
              </button>
            </span>
            {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}
          </div>
        )}
        {all.length > 0 && (
          <>
            <section className={styles.hero} aria-label="Summary">
              <h1 className={styles.heroTitle}>
                {needs.length > 0 ? (
                  <>
                    <span className={styles.heroNum}>{needs.length}</span> {needs.length === 1 ? "feature needs" : "features need"} you
                  </>
                ) : working > 0 ? (
                  <>Agents are working on {working}</>
                ) : (
                  <>Nothing needs you</>
                )}
              </h1>
              <p className={styles.heroSub}>
                {all.length - shipped.length} in progress · {working} agent{working === 1 ? "" : "s"} working · {shipped.length} shipped
              </p>
            </section>
            {needs.length > 0 && (
              <section className={styles.listSection} aria-label="Needs you">
                <div className={styles.card}>
                  {needs.map(({ f, need }) => (
                    <NeedRow key={f.id} f={f} need={need} />
                  ))}
                </div>
              </section>
            )}
            <section className={styles.listSection} aria-label="All features">
              <div className={styles.listHead}>
                <h2 className={styles.sectionTitle}>Features</h2>
                <div className={styles.pills} role="tablist" aria-label="Filter features">
                  {(
                    [
                      ["active", needs.length > 0 ? "Others in progress" : "In progress"],
                      ["shipped", "Shipped"],
                      ["all", "All"],
                    ] as const
                  ).map(([id, label]) => (
                    <button key={id} role="tab" aria-selected={tab === id} className={tab === id ? styles.pillOn : styles.pill} onClick={() => setTab(id)}>
                      {label}
                    </button>
                  ))}
                </div>
              </div>
              <div className={styles.card}>
                {list.length === 0 && <p className={styles.noneInTab}>{tab === "active" && needs.length > 0 ? "Everything in progress is waiting on you, above." : "Nothing here yet."}</p>}
                {list.map((f) => (
                  <Row key={f.id} f={f} />
                ))}
              </div>
            </section>
          </>
        )}
      </div>
    </>
  );
}
