import { useEffect, useState, type KeyboardEvent } from "react";
import type { CiView, RepoInfo, RunRecord } from "@threadline/api-client";
import { Button, Icon, StatusIcon } from "@threadline/ui";
import { asksAutoMerge, AutoMergeAsk, CiMark, CiProblemCard, useCiOf, watchedFor } from "../../entities/ci";
import { GateCard, headline, statusOf } from "../../entities/feature";
import { collected, threadHas, threadMatches, useThreadsOf } from "../../entities/outside";
import { PortsLink } from "../../entities/ports";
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
import { CollectedCard } from "./Collected";
import { useAllFeatures, useRunsByFeature, useUnreadDoneCount } from "./data";
import { branchOf, filterCounts, FILTERS, inProgress, matches, rowsOf, sortRows, type Filter, type WorkRow } from "./model";
import styles from "./Work.module.css";

const text: Dict<
  | "title" | "needOne" | "needMany" | "working" | "nothing" | "summary" | "filters" | "all" | "needs" | "running" | "review" | "done"
  | "who_running" | "who_crew" | "who_terminal" | "who_queued" | "who_you" | "who_idle" | "who_done" | "emptyTitle" | "emptyBody" | "newFeature" | "none_all" | "none_needs"
  | "none_running" | "none_review" | "none_done" | "showAll" | "loadFailed" | "retry" | "slow" | "keys" | "open" | "pr" | "noBranch" | "allRepos" | "repository" | "cost" | "costTitle" | "costCell" | "reviewFinished" | "writeReport" | "doneInbox" | "doneInboxNew"
  | "source" | "src_all" | "src_native" | "src_collected" | "find" | "findLabel" | "none_found" | "clearFind" | "offerTitle" | "offerBody" | "offerAction" | "offerLater"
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
    writeReport: "Write a report",
    doneInbox: "Done inbox",
    doneInboxNew: "Done inbox · {n} finished, not reviewed",
    none_all: "Nothing here yet.",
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
    source: "Where the work was started",
    src_all: "Everything",
    src_native: "Threadline",
    src_collected: "Collected",
    find: "Issue key, PR or branch",
    findLabel: "Find work",
    none_found: "Nothing matches “{query}”.",
    clearFind: "Clear",
    offerTitle: "Collect work done outside Threadline",
    offerBody: "Claude Code and Codex sessions in other terminals, with their commits and pull requests, grouped by issue. It is turned on per repository and stays on this Mac.",
    offerAction: "Set up",
    offerLater: "Not now",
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
    writeReport: "보고서 쓰기",
    doneInbox: "완료함",
    doneInboxNew: "완료함 · 확인 안 한 완료 {n}개",
    none_all: "아직 작업이 없어요",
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
    source: "작업을 시작한 곳",
    src_all: "전체",
    src_native: "Threadline",
    src_collected: "수집됨",
    find: "이슈 키, PR, 브랜치",
    findLabel: "작업 찾기",
    none_found: "“{query}”에 맞는 작업 없음",
    clearFind: "지우기",
    offerTitle: "Threadline 밖에서 한 작업 모으기",
    offerBody: "다른 터미널의 Claude Code·Codex 세션과 커밋, PR을 이슈별로 묶어요. 저장소마다 켜고, 이 Mac에만 저장돼요.",
    offerAction: "설정",
    offerLater: "나중에",
  },
};

type Source = "all" | "native" | "collected";
const SOURCES: Source[] = ["all", "native", "collected"];
const OFFER_KEY = "threadline.work.collect-offer";
const CHECKS_LATER_KEY = "threadline.work.checks-later";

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

function Row({ row, runs, ci }: { row: WorkRow; runs: Map<string, RunRecord[]> | null; ci?: CiView }) {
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
  const watched = watchedFor(ci, f);
  const pressing = watched?.state === "failed" || watched?.state === "ready";
  const checks = watched && watched.state !== "none" && (!need || (pressing && need.kind !== "failed")) ? watched : null;
  return (
    <button className={styles.row} data-nav onClick={() => (crew ? openWorkers(row.repo, f.id) : open(row.repo, f.id, need?.tab))} aria-label={`${t("open", { id: f.id, repo: row.repo.name })}: ${f.title}`}>
      <StatusIcon state={need?.kind === "failed" ? "failed" : need ? "needs_you" : status.state} progress={status.progress} />
      <span className={styles.id}>{f.id}</span>
      <span className={styles.name} title={f.title}>
        {f.title}
      </span>
      {checks ? (
        <span className={styles.stageMark}>
          <CiMark pr={checks} />
        </span>
      ) : (
        <span className={styles.stage} title={stage}>
          {stage}
        </span>
      )}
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
  const doneNew = useUnreadDoneCount(true);
  const [showCost, setShowCost] = useState(() => localStorage.getItem(COST_KEY) === "true");
  const runs = useRunsByFeature(showCost);
  const terminals = useTermAgents().data;
  const toggleCost = () => {
    localStorage.setItem(COST_KEY, String(!showCost));
    setShowCost(!showCost);
  };
  const [source, setSource] = useState<Source>("all");
  const [query, setQuery] = useState("");
  const [offered, setOffered] = useState(() => localStorage.getItem(OFFER_KEY) !== "seen");
  const outside = useThreadsOf(loads.filter((l) => l.data).map((l) => l.repo));
  const checks = useCiOf(loads.filter((l) => l.data).map((l) => l.repo));
  const ciOf = (repo: string) => checks.find((c) => c.repo.path === repo)?.data;
  const [later, setLater] = useState(() => localStorage.getItem(CHECKS_LATER_KEY) === "true");
  const fixes = later ? [] : checks.filter((c) => c.data?.problem && (c.data.problem.kind === "no_cli" || c.data.problem.kind === "signed_out")).slice(0, 1);
  const fixLater = () => {
    localStorage.setItem(CHECKS_LATER_KEY, "true");
    setLater(true);
  };
  const asks = checks.filter((c) => asksAutoMerge(c.data)).slice(0, 1);
  const threadsOf = (repo: string) => collected(outside.find((o) => o.repo.path === repo)?.data);
  const anyCollected = outside.some((o) => (o.data?.length ?? 0) > 0);
  const shown = anyCollected ? source : "all";
  const q = query.trim().toLowerCase();
  const featureHas = (r: WorkRow) => !q || r.f.title.toLowerCase().includes(q) || r.f.id.toLowerCase().includes(q) || (r.f.last_run?.branch ?? "").toLowerCase().includes(q) || (r.f.shipped?.url ?? "").toLowerCase().includes(q.replace("#", "/"));
  const featureRows = (l: (typeof loads)[number]) => (shown === "collected" || !l.data ? [] : rowsOf(l.repo, l.data, terminals).filter(featureHas));
  const threadRows = (repo: string) => (shown === "native" ? [] : threadsOf(repo).filter((t) => threadHas(t, query)));
  const featuresOf = (l: (typeof loads)[number], f: Filter) => featureRows(l).filter((r) => matches(r, f));
  const collectedOf = (repo: string, f: Filter) => threadRows(repo).filter((t) => threadMatches(t, f));
  const listed = { rows: loads.flatMap(featureRows), threads: loads.flatMap((l) => threadRows(l.repo.path)) };
  const counts = filterCounts(listed.rows, listed.threads);
  const rows = loads.flatMap((l) => (l.data ? rowsOf(l.repo, l.data, terminals) : []));
  const pending = loads.some((l) => l.pending && !l.error);
  const slow = useSlow(pending);
  const active = inProgress(listed.rows, listed.threads);
  const needs = counts.needs;
  const running = counts.running;
  const repos = loads.length;
  const anyLoaded = loads.some((l) => l.data);
  const empty = !selected && !pending && anyLoaded && rows.length === 0 && !anyCollected && !loads.some((l) => l.error || l.gone);
  const offer = offered && !anyCollected && !pending && anyLoaded && outside.every((o) => !o.pending);
  const dismissOffer = () => {
    localStorage.setItem(OFFER_KEY, "seen");
    setOffered(false);
  };

  const offerCard = offer && (
    <div className={styles.offer}>
      <span className={styles.offerIcon}>
        <Icon name="stack" size={18} />
      </span>
      <span className={styles.offerText}>
        <span className={styles.offerTitle}>{t("offerTitle")}</span>
        <span className={styles.offerBody}>{t("offerBody")}</span>
      </span>
      <Button onClick={() => go({ name: "settings", at: "repo-work" })}>{t("offerAction")}</Button>
      <Button kind="ghost" onClick={dismissOffer}>
        {t("offerLater")}
      </Button>
    </div>
  );

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("title") }]}
        right={
          <span className={styles.headActions}>
            {!empty && <PortsLink />}
            {!empty && (
              <Button kind="ghost" icon={<Icon name="docs" size={14} />} onClick={() => go({ name: "report" })}>
                {t("writeReport")}
              </Button>
            )}
            <Button kind="ghost" icon={<Icon name="inbox" size={14} />} aria-label={doneNew > 0 ? t("doneInboxNew", { n: doneNew }) : undefined} onClick={() => go({ name: "done" })}>
              {t("doneInbox")}
              {doneNew > 0 && ` · ${doneNew}`}
            </Button>
            {!empty && (
              <Button kind="ghost" icon={<Icon name="eyes" size={14} />} onClick={() => go({ name: "review" })}>
                {t("reviewFinished")}
              </Button>
            )}
            {!empty && (
              <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
                {t("newFeature")}
              </Button>
            )}
          </span>
        }
      />
      <div className={`${screenStyles.body} ${styles.page}`}>
        {empty ? (
          <>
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
            {offerCard}
          </>
        ) : (
          <>
            <section className={styles.hero} aria-label={t("title")}>
              <h1 className={styles.heroTitle}>
                {needs > 0 ? t.plural(needs, "needOne", "needMany") : running > 0 ? t("working", { n: running }) : t("nothing")}
              </h1>
              <p className={styles.heroSub}>{t("summary", { active, running, review: counts.review, repos })}</p>
            </section>
            <div className={styles.bar}>
              <div className={styles.left}>
                <div className={styles.pills} role="tablist" aria-label={t("filters")}>
                  {FILTERS.map((id) => (
                    <button key={id} role="tab" aria-selected={filter === id} className={filter === id ? styles.pillOn : styles.pill} onClick={() => setFilter(id)}>
                      {t(id)}
                      <span className={styles.pillCount}>{counts[id]}</span>
                    </button>
                  ))}
                </div>
                {anyCollected && (
                  <div className={styles.pills} role="tablist" aria-label={t("source")}>
                    {SOURCES.map((id) => (
                      <button key={id} role="tab" aria-selected={shown === id} className={shown === id ? styles.pillOn : styles.pill} onClick={() => setSource(id)}>
                        {t(`src_${id}`)}
                      </button>
                    ))}
                  </div>
                )}
              </div>
              <div className={styles.filters}>
                {anyCollected ? (
                  <label className={styles.find}>
                    <Icon name="search" size={12} />
                    <input type="text" className={styles.findInput} value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("find")} aria-label={t("findLabel")} spellCheck={false} />
                  </label>
                ) : (
                  <span className={styles.keys}>{t("keys")}</span>
                )}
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
            {fixes.map((c) => c.data?.problem && <CiProblemCard key={c.repo.path} repo={c.repo} problem={c.data.problem} quiet={false} onDismiss={fixLater} />)}
            {asks.map((c) => c.data && <AutoMergeAsk key={c.repo.path} repo={c.repo} view={c.data} />)}
            <div className={styles.groups} onKeyDown={moveFocus}>
              {loads.map((l) => {
                const list = sortRows(featuresOf(l, filter));
                const threads = collectedOf(l.repo.path, filter);
                if (l.data && list.length === 0 && threads.length === 0) return null;
                return (
                  <section key={l.repo.path} className={styles.group} aria-label={l.repo.name}>
                    <div className={styles.groupHead}>
                      <h2 className={styles.groupName} title={l.repo.path}>
                        {l.repo.name}
                      </h2>
                      {l.data && <span className={styles.groupCount}>{list.length + threads.length}</span>}
                      {l.head && <span className={styles.groupMeta}>{l.head}</span>}
                    </div>
                    {l.gone ? (
                      <RepoUnavailable repo={l.repo} state={l.gone} size="inline" />
                    ) : l.error ? (
                      <Notice action={<Button onClick={l.refetch}>{t("retry")}</Button>}>{t("loadFailed", { repo: l.repo.name, error: l.error.message })}</Notice>
                    ) : l.pending ? (
                      <Skeleton />
                    ) : (
                      <>
                        {list.length > 0 && (
                          <div className={styles.card}>
                            {list.map((r) =>
                              r.f.gate ? (
                                <GateCard key={r.f.id} repo={l.repo.path} id={r.f.id} title={r.f.title} gate={r.f.gate} flat compact />
                              ) : (
                                <Row key={r.f.id} row={r} runs={runs} ci={ciOf(l.repo.path)} />
                              ),
                            )}
                          </div>
                        )}
                        <CollectedCard repo={l.repo} threads={threads} ci={ciOf(l.repo.path)} />
                      </>
                    )}
                  </section>
                );
              })}
              {!pending && anyLoaded && counts[filter] === 0 && (
                <div className={styles.card}>
                  <p className={styles.none}>
                    {q ? t("none_found", { query: query.trim() }) : t(`none_${filter}`)}
                    {q ? (
                      <button className={styles.textLink} onClick={() => setQuery("")}>
                        {t("clearFind")}
                      </button>
                    ) : (
                      filter !== "all" && (
                        <button className={styles.textLink} onClick={() => setFilter("all")}>
                          {t("showAll")}
                        </button>
                      )
                    )}
                  </p>
                </div>
              )}
              {offerCard}
            </div>
          </>
        )}
      </div>
    </>
  );
}
