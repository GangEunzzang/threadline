import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type ScreenVersion } from "@threadline/api-client";
import { Badge, Button, Icon, StatusIcon, type Tone } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { headline, statusOf } from "../../entities/feature";
import { iaText, mapKey, ScreenShot, ScreenTree, specSection, useIa, type Place } from "../../entities/ia";
import { DesignFrame } from "../../shared/DesignFrame";
import { useT, type Dict } from "../../shared/i18n";
import { useImageDesign } from "../../shared/imageDesign";
import { imageDesignText } from "../../shared/imageDesignText";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useQuery } from "@tanstack/react-query";
import styles from "./ScreenPage.module.css";

const text: Dict<
  | "map" | "now" | "noRun" | "run" | "running" | "history" | "noDesigns" | "features" | "noFeatures" | "journeys" | "noJourneys" | "decisions" | "noDecisions" | "docs"
  | "noDocs" | "versionOne" | "versionMany" | "passed" | "lastRun" | "loading" | "notOnMap" | "approved" | "steps" | "stepOne" | "page"
> = {
  en: {
    map: "Map",
    now: "Now",
    noRun: "No run yet. Run its journeys to see the screen here.",
    run: "Run",
    running: "Running…",
    history: "Design history",
    noDesigns: "No designs for this screen yet.",
    features: "Features that changed it",
    noFeatures: "No feature has changed this screen yet.",
    journeys: "Journeys",
    noJourneys: "No journeys yet. Add them on the Map.",
    decisions: "Decisions",
    noDecisions: "No decisions recorded yet.",
    docs: "Docs",
    noDocs: "No docs filed here.",
    versionOne: "{n} version",
    versionMany: "{n} versions",
    passed: "{done} of {total} steps passed",
    lastRun: "Last run {when}",
    loading: "Loading…",
    notOnMap: "This screen isn’t on the map anymore.",
    approved: "Approved",
    steps: "{n} steps",
    stepOne: "1 step",
    page: "Screen",
  },
  ko: {
    map: "지도",
    now: "지금",
    noRun: "아직 실행 기록 없음. 사용 흐름을 실행하면 여기 화면이 보임",
    run: "실행",
    running: "실행 중…",
    history: "디자인 이력",
    noDesigns: "아직 이 화면의 디자인 없음",
    features: "이 화면을 바꾼 기능",
    noFeatures: "아직 이 화면을 바꾼 기능 없음",
    journeys: "사용 흐름",
    noJourneys: "아직 사용 흐름 없음. 지도에서 추가",
    decisions: "결정",
    noDecisions: "아직 기록된 결정 없음",
    docs: "문서",
    noDocs: "여기 정리된 문서 없음",
    versionOne: "버전 {n}개",
    versionMany: "버전 {n}개",
    passed: "{total}단계 중 {done}단계 통과",
    lastRun: "마지막 실행 {when}",
    loading: "불러오는 중…",
    notOnMap: "이 화면은 이제 지도에 없음",
    approved: "승인됨",
    steps: "{n}단계",
    stepOne: "{n}단계",
    page: "화면",
  },
};

const HEALTH_TONE: Record<string, Tone> = { passing: "ok", failing: "bad", running: "accent", changing: "you", untested: "neutral" };

function Card({ title, count, children, wide }: { title: string; count?: number; children: ReactNode; wide?: boolean }) {
  return (
    <section className={wide ? styles.cardWide : styles.card} aria-label={title}>
      <h3 className={styles.cardTitle}>
        {title}
        {count !== undefined && <span className={styles.count}>{count}</span>}
      </h3>
      {children}
    </section>
  );
}

function Version({ repo, v, n, onOpen }: { repo: string; v: ScreenVersion; n: number; onOpen: () => void }) {
  const t = useT(text);
  const html = useQuery({ queryKey: keys.designFile(repo, v.feature, v.path, 0), queryFn: () => call("design.file", { repo, id: v.feature, path: v.path }), staleTime: Infinity });
  return (
    <button className={styles.version} onClick={onOpen} title={`${v.feature_title} · ${v.title}`}>
      <DesignFrame html={html.data} title={v.title} error={html.error?.message} />
      <span className={styles.versionLabel}>
        <span className={styles.vTag}>v{n}</span>
        <span className={styles.ellipsis}>{v.title}</span>
        {v.approved && <Icon name="check" size={11} />}
      </span>
      <span className={styles.muted}>
        {v.feature} · {v.approved ? t("approved") : relativeTime(v.at_ms)}
      </span>
    </button>
  );
}

/** Everything about one screen in one place: how it looks now, its design history, the features that changed it, its journeys, decisions and docs. */
export function ScreenPage({ repo, screen: id, fallback }: { repo: RepoInfo; screen: string; fallback: ReactNode }) {
  const t = useT(text);
  const it = useT(iaText);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const { ia, map, loading, error } = useIa(repo.path);
  const run = useMutation({ mutationFn: () => call("map.run", { repo: repo.path, screen: id }), onSuccess: (v) => client.setQueryData(mapKey(repo.path), v) });
  const st = useT(imageDesignText);
  const openImage = useImageDesign((s) => s.open);
  const [capturing, setCapturing] = useState(false);
  if (error) return <Notice>{error.message}</Notice>;
  if (loading) return <p className={styles.loading}>{t("loading")}</p>;
  const node = ia.screen(id);
  const ref = map?.map.areas.flatMap((a) => a.screens).find((s) => s.id === id);
  const captureDesign = async (runId: string, cover: string) => {
    setCapturing(true);
    try {
      const dataUrl = await client.fetchQuery({ queryKey: ["runFile", repo.path, runId, cover], queryFn: () => call("map.run_file", { repo: repo.path, run: runId, name: cover }), staleTime: Infinity });
      openImage({ image: { name: node?.name ?? st("screenshot"), dataUrl } });
    } finally {
      setCapturing(false);
    }
  };
  if (!node || !ref) return <>{fallback}</>;
  const view = map?.screens.find((s) => s.id === id);
  const health = view?.health ?? "untested";
  const versions = node.designs.flatMap((d) => d.versions).sort((a, b) => a.at_ms - b.at_ms);
  const decisions = node.features.flatMap((f) => specSection(f.spec, "decisions").map((d) => ({ d, f: f.id })));
  const pick = (p: Place) => {
    if (p.kind === "screen") go({ name: "screen", screen: p.id });
    else go({ name: "map" });
  };
  const count = (sid: string | null) => {
    const n = sid ? ia.screen(sid) : null;
    return n ? n.features.length : ia.areas.reduce((a, x) => a + x.screens.length, 0);
  };
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("map"), to: { name: "map" } }, { label: node.area }, { label: node.name }]}
        right={
          <Button icon={<Icon name="play" size={13} />} disabled={run.isPending || !!view?.running} onClick={() => run.mutate()}>
            {view?.running ? t("running") : t("run")}
          </Button>
        }
      />
      <div className={styles.body}>
        <ScreenTree ia={ia} map={map} at={{ kind: "screen", id }} onPick={pick} count={count} unsorted={0} />
        <div className={styles.main}>
          <header className={styles.head}>
            <h1 className={styles.title}>{node.name}</h1>
            <code className={styles.route}>{node.route}</code>
            <Badge tone={HEALTH_TONE[health] ?? "neutral"}>{it(`health_${health}` as "health_passing")}</Badge>
            {view?.latest && <span className={styles.muted}>{t("lastRun", { when: relativeTime(view.latest.started_ms) })}</span>}
          </header>
          {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
          <div className={styles.grid}>
            <div className={styles.col}>
              <Card title={t("now")}>
                <ScreenShot repo={repo.path} map={map} id={id} className={styles.shot} />
                {!view?.latest && <p className={styles.muted}>{t("noRun")}</p>}
                {view?.latest?.cover && (
                  <div>
                    <Button title={st("captureDesignTitle")} icon={<Icon name="image" size={13} />} disabled={capturing} onClick={() => void captureDesign(view.latest!.id, view.latest!.cover!)}>
                      {st("captureDesign")}
                    </Button>
                  </div>
                )}
              </Card>
              <Card title={t("history")} count={versions.length}>
                {versions.length === 0 ? (
                  <p className={styles.muted}>{t("noDesigns")}</p>
                ) : (
                  <div className={styles.versions}>
                    {versions.map((v, i) => (
                      <Version key={`${v.feature}-${v.round}`} repo={repo.path} v={v} n={i + 1} onOpen={() => go({ name: "design", screen: node.designs.find((d) => d.versions.includes(v))?.screen ?? "" })} />
                    ))}
                  </div>
                )}
              </Card>
            </div>
            <div className={styles.col}>
              <Card title={t("features")} count={node.features.length}>
                {node.features.length === 0 && <p className={styles.muted}>{t("noFeatures")}</p>}
                <ul className={styles.rows}>
                  {node.features.map((f) => {
                    const s = statusOf(f);
                    return (
                      <li key={f.id}>
                        <button className={styles.row} onClick={() => go({ name: "feature", id: f.id })}>
                          <StatusIcon state={s.state} progress={s.progress} />
                          <span className={styles.id}>{f.id}</span>
                          <span className={styles.ellipsis}>{f.title}</span>
                          <span className={styles.rowMeta}>{headline(f).text}</span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </Card>
              <Card title={t("journeys")} count={ref.journeys.length}>
                {ref.journeys.length === 0 && <p className={styles.muted}>{t("noJourneys")}</p>}
                <ul className={styles.rows}>
                  {ref.journeys.map((j, i) => (
                    <li key={`${i}-${j.name}`} className={styles.rowStatic}>
                      <span className={`${styles.dot} ${styles[`dot_${health}`] ?? ""}`} />
                      <span className={styles.ellipsis}>{j.name}</span>
                      <span className={styles.rowMeta}>{t.plural(j.steps.length, "stepOne", "steps")}</span>
                    </li>
                  ))}
                </ul>
                {view?.latest && <p className={styles.muted}>{t("passed", { done: view.latest.steps_passed, total: view.latest.steps })}</p>}
              </Card>
              <Card title={t("decisions")} count={decisions.length}>
                {decisions.length === 0 && <p className={styles.muted}>{t("noDecisions")}</p>}
                <ul className={styles.rows}>
                  {decisions.map(({ d, f }) => (
                    <li key={`${f}-${d}`} className={styles.rowStatic}>
                      <span className={styles.decision}>{d}</span>
                      <span className={styles.id}>{f}</span>
                    </li>
                  ))}
                </ul>
              </Card>
              <Card title={t("docs")} count={node.docs.length}>
                {node.docs.length === 0 && <p className={styles.muted}>{t("noDocs")}</p>}
                <ul className={styles.rows}>
                  {node.docs.map((d) => (
                    <li key={d.path}>
                      <button className={styles.row} onClick={() => go({ name: "docs", path: d.path })}>
                        <Icon name="docs" size={14} />
                        <span className={styles.ellipsis}>{d.title}</span>
                        <code className={styles.rowMeta}>{d.path}</code>
                      </button>
                    </li>
                  ))}
                </ul>
              </Card>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
