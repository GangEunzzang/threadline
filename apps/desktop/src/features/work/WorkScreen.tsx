import { useEffect, useState, type KeyboardEvent } from "react";
import type { RepoInfo, RunRecord } from "@threadline/api-client";
import { Button, Icon, StatusIcon } from "@threadline/ui";
import { headline, statusOf } from "../../entities/feature";
import { useTermAgents } from "../../entities/term-agent";
import { agentName } from "../../shared/agentName";
import { useGuide } from "../../shared/guide";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { RepoUnavailable } from "../../shared/RepoUnavailable";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { gapSummary, money, spent, total } from "../../shared/runCost";
import { relativeTime } from "../../shared/time";
import { useAllFeatures, useRunsByFeature } from "./data";
import { branchOf, matches, rowsOf, sortRows, type Filter, type WorkRow } from "./model";
import styles from "./Work.module.css";

const text: Dict<
  | "title" | "needOne" | "needMany" | "working" | "nothing" | "summary" | "filters" | "all" | "needs" | "running" | "review" | "done"
  | "who_running" | "who_crew" | "who_terminal" | "who_queued" | "who_you" | "who_idle" | "who_done" | "emptyTitle" | "emptyBody" | "newFeature" | "none_all" | "none_needs"
  | "none_running" | "none_review" | "none_done" | "showAll" | "loadFailed" | "retry" | "slow" | "keys" | "open" | "pr" | "noBranch" | "allRepos" | "repository" | "cost" | "costTitle" | "costCell" | "reviewFinished"
> = {
  en: {
    title: "All work",
    needOne: "{n} needs you",
    needMany: "{n} need you",
    working: "Agents are working on {n}",
    nothing: "Nothing needs you",
    summary: "{active} in progress · {running} running · {review} in review · {repos} repositories",
    filters: "Filter work",
    all: "All",
    needs: "Needs me",
    running: "Running",
    review: "In review",
    done: "Done",
    who_running: "{agent} running",
    who_crew: "{working} of {total} workers running",
    who_terminal: "{agent} in terminal",
    who_queued: "Queued",
    who_you: "Waiting on you",
    who_idle: "Idle",
    who_done: "Shipped",
    emptyTitle: "Nothing in progress",
    emptyBody: "Features you start in any repository show up here.",
    newFeature: "New feature",
    reviewFinished: "Review finished",
    none_all: "Nothing in progress.",
    none_needs: "Nothing needs you.",
    none_running: "No agent is running.",
    none_review: "No pull request is open.",
    none_done: "Nothing shipped yet.",
    showAll: "Show all",
    loadFailed: "Couldn’t load {repo}: {error}",
    retry: "Try again",
    slow: "Waiting for the background service to read every repository…",
    keys: "↑↓ move · Enter open",
    open: "Open {id} in {repo}",
    pr: "Pull request {pr}",
    noBranch: "No branch yet",
    allRepos: "All repositories",
    repository: "Repository",
    cost: "Cost",
    costTitle: "Show what each feature’s agent runs cost and took",
    costCell: "{runs} runs · {time}",
  },
  ko: {
    title: "전체 작업",
    needOne: "{n}개가 나를 기다려요",
    needMany: "{n}개가 나를 기다려요",
    working: "에이전트가 {n}개를 작업하고 있어요",
    nothing: "기다리는 일이 없어요",
    summary: "진행 중 {active} · 실행 중 {running} · 리뷰 중 {review} · 저장소 {repos}",
    filters: "작업 걸러 보기",
    all: "전체",
    needs: "내 차례",
    running: "실행 중",
    review: "리뷰 중",
    done: "완료",
    who_running: "{agent} 실행 중",
    who_crew: "워커 {total}개 중 {working}개 실행 중",
    who_terminal: "터미널의 {agent}",
    who_queued: "대기열",
    who_you: "내 차례",
    who_idle: "쉬는 중",
    who_done: "출시됨",
    emptyTitle: "진행 중인 작업 없음",
    emptyBody: "어느 저장소에서 시작한 기능이든 여기에 모여요.",
    newFeature: "새 기능",
    reviewFinished: "끝난 작업 검토",
    none_all: "진행 중인 작업 없음",
    none_needs: "나를 기다리는 일 없음",
    none_running: "실행 중인 에이전트 없음",
    none_review: "열린 PR 없음",
    none_done: "출시한 기능 없음",
    showAll: "전체 보기",
    loadFailed: "{repo}를 불러오지 못했어요: {error}",
    retry: "다시 시도",
    slow: "백그라운드 서비스가 저장소를 읽는 중…",
    keys: "↑↓ 이동 · Enter 열기",
    open: "{repo}의 {id} 열기",
    pr: "PR {pr}",
    noBranch: "브랜치 없음",
    allRepos: "모든 저장소",
    repository: "저장소",
    cost: "비용",
    costTitle: "기능마다 에이전트 실행 비용과 시간 보기",
    costCell: "실행 {runs}건 · {time}",
  },
};

const FILTERS: Filter[] = ["all", "needs", "running", "review", "done"];

/** True once `pending` has lasted two seconds. */
export function useSlow(pending: boolean): boolean {
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!pending) return;
    const id = setTimeout(() => setLate(true), 2000);
    return () => {
      clearTimeout(id);
      setLate(false);
    };
  }, [pending]);
  return pending && late;
}

/** ↑↓ (and J/K) move between the rows marked `data-nav` inside the element; Home and End jump to the ends. */
export function moveFocus(e: KeyboardEvent<HTMLElement>) {
  const keys: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, j: 1, k: -1, Home: -Infinity, End: Infinity };
  const step = keys[e.key];
  if (step === undefined || e.metaKey || e.ctrlKey || e.altKey || (e.target as HTMLElement).matches("input[type=text], textarea")) return;
  const rows = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-nav]")];
  if (rows.length === 0) return;
  e.preventDefault();
  const at = rows.indexOf(document.activeElement as HTMLElement);
  const next = step === -Infinity ? 0 : step === Infinity ? rows.length - 1 : at < 0 ? 0 : Math.min(rows.length - 1, Math.max(0, at + step));
  rows[next]?.focus();
}

/** Opens a feature in its own repository, switching to it first. */
export function useOpenFeature() {
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const go = useRoute((s) => s.go);
  const show = useGuide((s) => s.show);
  return (repo: RepoInfo, id: string, tab?: Parameters<typeof show>[0]) => {
    if (repo.path !== current?.path) setRepo(repo);
    go({ name: "feature", id });
    if (tab) show(tab);
  };
}

/** Opens a lead's Workers view in its own repository. */
export function useOpenWorkers() {
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const go = useRoute((s) => s.go);
  return (repo: RepoInfo, id: string) => {
    if (repo.path !== current?.path) setRepo(repo);
    go({ name: "workers", id });
  };
}

const COST_KEY = "threadline.work.cost";

function CostCell({ runs }: { runs: RunRecord[] | undefined }) {
  const t = useT(text);
  if (!runs?.length) return <span className={styles.cost}>—</span>;
  const sum = total(runs);
  const why = gapSummary(runs);
  const title = [t("costCell", { runs: sum.runs, time: spent(sum.ms) }), why].filter(Boolean).join("\n");
  const estimated = runs.some((r) => r.cost_source === "table");
  return (
    <span className={styles.cost} title={title}>
      {sum.priced > 0 ? `${estimated ? "~" : ""}${money(sum.cost)}` : <span className={styles.costTime}>{spent(sum.ms)}</span>}
    </span>
  );
}

function Row({ row, runs }: { row: WorkRow; runs: Map<string, RunRecord[]> | null }) {
  const t = useT(text);
  const open = useOpenFeature();
  const openWorkers = useOpenWorkers();
  const { f, need, who } = row;
  const status = statusOf(f);
  const ref = branchOf(f);
  const stage = need?.text ?? headline(f).text;
  const runner = f.last_run?.running ? f.last_run.agent : (row.term?.agent ?? f.last_run?.agent ?? "");
  const crew = row.crew && !f.last_run?.running ? row.crew : null;
  const whoText = crew
    ? t("who_crew", { working: crew.working, total: crew.total })
    : who === "running" ? t(row.term && !f.last_run?.running ? "who_terminal" : "who_running", { agent: agentName(runner) || "Agent" }) : t(`who_${who}`);
  const refText = ref.pr ? t("pr", { pr: ref.pr }) : (ref.branch ?? t("noBranch"));
  return (
    <button className={styles.row} data-nav onClick={() => (crew ? openWorkers(row.repo, f.id) : open(row.repo, f.id, need?.tab))} aria-label={`${t("open", { id: f.id, repo: row.repo.name })}: ${f.title}`}>
      <StatusIcon state={need?.kind === "failed" ? "failed" : need ? "needs_you" : status.state} progress={status.progress} />
      <span className={styles.id}>{f.id}</span>
      <span className={styles.name} title={f.title}>
        {f.title}
      </span>
      <span className={styles.stage} title={stage}>
        {stage}
      </span>
      <span className={styles.whoCell}>
        <span className={styles.who}>
          <span className={`${styles.dot} ${styles[`dot_${who}`] ?? ""}`} aria-hidden />
          {whoText}
        </span>
      </span>
      <span className={styles.ref} title={ref.pr ? (f.shipped?.url ?? "") : (ref.branch ?? "")}>
        <Icon name={ref.pr ? "release" : "branch"} size={11} />
        <span className={styles.refText}>{refText}</span>
      </span>
      {runs && <CostCell runs={runs.get(`${row.repo.path}#${f.id}`)} />}
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
    </button>
  );
}

function Skeleton() {
  return (
    <div className={styles.card}>
      {[0, 1, 2].map((i) => (
        <div key={i} className={styles.skeletonRow}>
          <span className={`${styles.skeletonBar} ${styles.skeletonShort}`} />
          <span className={styles.skeletonBar} />
        </div>
      ))}
    </div>
  );
}

export function WorkScreen() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const available = useAllFeatures();
  const [repository, setRepository] = useState("");
  const selected = available.some((load) => load.repo.path === repository) ? repository : "";
  const loads = selected ? available.filter((load) => load.repo.path === selected) : available;
  const [filter, setFilter] = useState<Filter>("all");
  const [showCost, setShowCost] = useState(() => localStorage.getItem(COST_KEY) === "true");
  const runs = useRunsByFeature(showCost);
  const terminals = useTermAgents().data;
  const toggleCost = () => {
    localStorage.setItem(COST_KEY, String(!showCost));
    setShowCost(!showCost);
  };
  const rows = loads.flatMap((l) => (l.data ? rowsOf(l.repo, l.data, terminals) : []));
  const count = (f: Filter) => rows.filter((r) => matches(r, f)).length;
  const pending = loads.some((l) => l.pending && !l.error);
  const slow = useSlow(pending);
  const needs = count("needs");
  const running = count("running");
  const repos = loads.length;
  const anyLoaded = loads.some((l) => l.data);
  const empty = !selected && !pending && anyLoaded && rows.length === 0 && !loads.some((l) => l.error || l.gone);

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("title") }]}
        right={
          !empty && (
            <span className={styles.headActions}>
              <Button kind="ghost" icon={<Icon name="eyes" size={14} />} onClick={() => go({ name: "review" })}>
                {t("reviewFinished")}
              </Button>
              <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
                {t("newFeature")}
              </Button>
            </span>
          )
        }
      />
      <div className={`${screenStyles.body} ${styles.page}`}>
        {empty ? (
          <div className={styles.empty}>
            <span className={styles.emptyIcon}>
              <Icon name="gauge" size={22} />
            </span>
            <p className={styles.emptyTitle}>{t("emptyTitle")}</p>
            <p className={styles.emptyBody}>{t("emptyBody")}</p>
            <Button kind="primary" size="large" onClick={() => go({ name: "new" })}>
              {t("newFeature")}
            </Button>
          </div>
        ) : (
          <>
            <section className={styles.hero} aria-label={t("title")}>
              <h1 className={styles.heroTitle}>
                {needs > 0 ? t.plural(needs, "needOne", "needMany") : running > 0 ? t("working", { n: running }) : t("nothing")}
              </h1>
              <p className={styles.heroSub}>{t("summary", { active: count("all"), running, review: count("review"), repos })}</p>
            </section>
            <div className={styles.bar}>
              <div className={styles.pills} role="tablist" aria-label={t("filters")}>
                {FILTERS.map((id) => (
                  <button key={id} role="tab" aria-selected={filter === id} className={filter === id ? styles.pillOn : styles.pill} onClick={() => setFilter(id)}>
                    {t(id)}
                    <span className={styles.pillCount}>{count(id)}</span>
                  </button>
                ))}
              </div>
              <div className={styles.filters}>
                <span className={styles.keys}>{t("keys")}</span>
                <Button kind="ghost" aria-pressed={showCost} title={t("costTitle")} icon={<Icon name="clock" size={14} />} onClick={toggleCost}>
                  {t("cost")}
                </Button>
                {available.length > 1 && (
                  <select className={styles.repoFilter} aria-label={t("repository")} value={selected} onChange={(e) => setRepository(e.target.value)}>
                    <option value="">{t("allRepos")}</option>
                    {available.map((load) => <option key={load.repo.path} value={load.repo.path}>{load.repo.name}</option>)}
                  </select>
                )}
              </div>
            </div>
            {slow && <p className={styles.slow}>{t("slow")}</p>}
            <div className={styles.groups} onKeyDown={moveFocus}>
              {loads.map((l) => {
                const list = sortRows(l.data ? rowsOf(l.repo, l.data, terminals).filter((r) => matches(r, filter)) : []);
                if (l.data && list.length === 0) return null;
                return (
                  <section key={l.repo.path} className={styles.group} aria-label={l.repo.name}>
                    <div className={styles.groupHead}>
                      <h2 className={styles.groupName} title={l.repo.path}>
                        {l.repo.name}
                      </h2>
                      {l.data && <span className={styles.groupCount}>{list.length}</span>}
                      {l.head && <span className={styles.groupMeta}>{l.head}</span>}
                    </div>
                    {l.gone ? (
                      <RepoUnavailable repo={l.repo} state={l.gone} size="inline" />
                    ) : l.error ? (
                      <Notice action={<Button onClick={l.refetch}>{t("retry")}</Button>}>{t("loadFailed", { repo: l.repo.name, error: l.error.message })}</Notice>
                    ) : l.pending ? (
                      <Skeleton />
                    ) : (
                      <div className={styles.card}>
                        {list.map((r) => (
                          <Row key={r.f.id} row={r} runs={runs} />
                        ))}
                      </div>
                    )}
                  </section>
                );
              })}
              {!pending && anyLoaded && count(filter) === 0 && (
                <div className={styles.card}>
                  <p className={styles.none}>
                    {t(`none_${filter}`)}
                    {filter !== "all" && (
                      <button className={styles.textLink} onClick={() => setFilter("all")}>
                        {t("showAll")}
                      </button>
                    )}
                  </p>
                </div>
              )}
            </div>
          </>
        )}
      </div>
    </>
  );
}
