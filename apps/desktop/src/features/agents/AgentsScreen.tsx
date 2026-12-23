import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type RunRecord } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { CappedList, Page, PageTitle, Truncate } from "../../shared/ui";
import { relativeTime, ago } from "../../shared/time";
import styles from "./Agents.module.css";
import { spend } from "./summary";
import { AgentLimits, useRefreshUsage, useUsage } from "../../entities/usage";
import { agentName } from "../../shared/agentName";
import { SignInButton } from "../../entities/account";
import { runEndOf, runEndText } from "../../entities/feature";

const text: Dict<
  | "agents" | "workingOne" | "workingMany" | "noneWorking" | "started" | "stop" | "spendIn" | "version" | "installed" | "notInstalled" | "missing"
  | "today" | "week" | "runs" | "spendHelp" | "recent" | "noRuns" | "running" | "done" | "secs" | "mins"
  | "resources" | "build" | "design" | "specReview" | "specAsk" | "specCheck" | "docs" | "limits" | "refresh" | "limitsHelp" | "noAgents" | "compact"
  | "tidy" | "ruleSummary" | "ruleName" | "reportWording" | "reviewReply" | "docsAnswer" | "docsSort" | "agentTrial" | "byItself" | "repoWide"
> = {
  en: {
    agents: "Agents",
    workingOne: "{n} agent is working",
    workingMany: "{n} agents are working",
    noneWorking: "No agents working right now",
    started: "started {when}",
    stop: "Stop",
    spendIn: "Spend in {name}",
    version: "Version {v}",
    installed: "Installed",
    notInstalled: "Not installed",
    missing: "Not installed: {names}",
    today: "Today",
    week: "7 days",
    runs: "Runs",
    spendHelp: "Costs are what each agent reports for its runs here.",
    limits: "Plan limits",
    refresh: "Refresh",
    limitsHelp: "Read from each agent’s own sign-in every five minutes while Threadline is open, and after each run.",
    noAgents: "No agents installed.",
    recent: "Recent runs",
    noRuns: "No runs yet.",
    running: "Running",
    done: "Done",
    secs: "{n}s",
    mins: "{n}m",
    build: "Build",
    design: "Design",
    specReview: "Spec review",
    specAsk: "Spec question",
    specCheck: "Spec check",
    docs: "Doc changes",
    compact: "Compact chat",
    resources: "Resources",
    tidy: "Clean-ups for the map and docs",
    ruleSummary: "Rule file summary",
    ruleName: "Name for a rule",
    reportWording: "Report wording",
    reviewReply: "Reply to a review comment",
    docsAnswer: "Answer from the docs",
    docsSort: "Sorting docs",
    agentTrial: "Trying an agent entry",
    byItself: "Started by Threadline",
    repoWide: "Whole repository",
  },
  ko: {
    agents: "에이전트",
    workingOne: "에이전트 {n}개가 작업하고 있어요",
    workingMany: "에이전트 {n}개가 작업하고 있어요",
    noneWorking: "지금 작업 중인 에이전트가 없어요",
    started: "{when} 시작",
    stop: "중지",
    spendIn: "{name} 비용",
    version: "버전 {v}",
    installed: "설치됨",
    notInstalled: "설치 안 됨",
    missing: "설치 안 됨: {names}",
    today: "오늘",
    week: "7일",
    runs: "실행",
    spendHelp: "비용은 여기서 실행한 만큼 에이전트가 알려 준 값이에요.",
    limits: "요금제 한도",
    refresh: "새로고침",
    limitsHelp: "각 에이전트에 로그인한 계정의 한도예요. Threadline이 열려 있는 동안 5분마다, 그리고 실행이 끝날 때마다 확인해요.",
    noAgents: "설치된 에이전트가 없어요.",
    recent: "최근 실행",
    noRuns: "아직 실행한 적이 없어요.",
    running: "실행 중",
    done: "완료",
    secs: "{n}초",
    mins: "{n}분",
    build: "빌드",
    design: "디자인",
    specReview: "스펙 검토",
    specAsk: "스펙 질문",
    specCheck: "스펙 점검",
    docs: "문서 변경",
    compact: "대화 줄이기",
    resources: "리소스",
    tidy: "지도와 문서 정리안",
    ruleSummary: "규칙 파일 요약",
    ruleName: "규칙 이름 짓기",
    reportWording: "보고서 문장 다듬기",
    reviewReply: "리뷰 댓글 답글",
    docsAnswer: "문서에서 답 찾기",
    docsSort: "문서 분류",
    agentTrial: "에이전트 항목 시험 실행",
    byItself: "Threadline이 시작",
    repoWide: "저장소 전체",
  },
};

const PURPOSE = { build: "build", design: "design", spec_review: "specReview", spec_ask: "specAsk", verify: "specCheck", docs: "docs", compact: "compact" } as const;
const SIDE = { tidy: "tidy", rule_summary: "ruleSummary", rule_name: "ruleName", report_wording: "reportWording", review_reply: "reviewReply", docs_answer: "docsAnswer", docs_sort: "docsSort", agent_trial: "agentTrial" } as const;
const money = (n: number) => `$${n.toFixed(2)}`;

/** What the run is and who started it. A run of the whole repository has no feature to open. */
function RunText({ r, title, meta }: { r: RunRecord; title: string; meta: string }) {
  const go = useRoute((s) => s.go);
  const feature = r.feature;
  const body = (
    <>
      <Truncate className={styles.rowTitle}>{title}</Truncate>
      <Truncate className={styles.rowMeta}>{meta}</Truncate>
    </>
  );
  if (!feature) return <div className={styles.rowStill}>{body}</div>;
  return (
    <button className={styles.rowText} onClick={() => go({ name: "feature", id: feature })}>
      {body}
    </button>
  );
}

/** A run that is not ok ended for a reason; without one, nobody recorded why. */
const ended = (r: RunRecord) => {
  const end = runEndOf(r);
  return end && end !== "finished" ? end : "unknown";
};

export function AgentsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const what = (r: RunRecord) => (r.side ? t(SIDE[r.side]) : t(PURPOSE[r.purpose]));
  const title = (r: RunRecord) => (r.feature ? `${r.feature} · ${r.title}` : what(r));
  const meta = (r: RunRecord, when: string) => [agentName(r.agent), r.feature ? what(r) : t("repoWide"), r.auto ? t("byItself") : null, when].filter(Boolean).join(" · ");
  const secs = (ms: number | null) => (ms == null ? "" : ms < 60_000 ? t("secs", { n: Math.round(ms / 1000) }) : t("mins", { n: Math.round(ms / 60_000) }));
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const runs = useQuery({ queryKey: ["runs", repo.path], queryFn: () => call("runs.list", { repo: repo.path }), refetchInterval: 5000 });
  const agents = useQuery({ queryKey: ["agents"], queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const stop = useMutation({ mutationFn: (id: string) => call("run.stop", { repo: repo.path, id }), onSuccess: () => void client.invalidateQueries({ queryKey: ["runs", repo.path] }) });
  const list = runs.data ?? [];
  const now = runs.dataUpdatedAt;
  const running = list.filter((r) => r.ok === null && now - r.started_ms < 6 * 60 * 60 * 1000);
  const totals = spend(list, now);
  const usage = useUsage();
  const refresh = useRefreshUsage();
  const installed = (agents.data ?? []).filter((a) => a.installed);
  const used = (a: { agent: string; installed: boolean }) => a.installed || totals.some((x) => x.agent === a.agent && x.runs > 0);
  const unused = (agents.data ?? []).filter((a) => !used(a));

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("agents") }]}
        tools={
          <Button kind="ghost" icon={<Icon name="gauge" size={14} />} onClick={() => go({ name: "resources" })}>
            {t("resources")}
          </Button>
        }
      />
      <div className={screenStyles.body}>
        <Page>
        <section className={styles.section}>
          <PageTitle title={running.length > 0 ? t.plural(running.length, "workingOne", "workingMany") : t("noneWorking")} />
          {running.length > 0 && (
            <div className={styles.card}>
              {running.map((r) => (
                <div key={`${r.feature}-${r.started_ms}`} className={styles.row}>
                  <span className={styles.pulse} aria-hidden />
                  <RunText r={r} title={title(r)} meta={meta(r, t("started", { when: ago(r.started_ms) }))} />
                  {r.feature && !r.side && (
                    <Button icon={<Icon name="stop" size={12} />} onClick={() => r.feature && stop.mutate(r.feature)} disabled={stop.isPending}>
                      {t("stop")}
                    </Button>
                  )}
                </div>
              ))}
            </div>
          )}
          {stop.error && <Notice onDismiss={() => stop.reset()}>{stop.error.message}</Notice>}
        </section>
        <section className={styles.section}>
          <div className={styles.sectionHead}>
            <h2 className={styles.sectionTitle}>{t("limits")}</h2>
            {installed.length > 0 && (
              <Button kind="ghost" icon={<Icon name="reload" size={14} />} onClick={() => refresh.mutate()} disabled={refresh.isPending || usage.isFetching}>
                {t("refresh")}
              </Button>
            )}
          </div>
          <div className={styles.spend}>
            {agents.isPending && <div className={styles.spendCard} aria-hidden />}
            {agents.isSuccess && installed.length === 0 && <p className={styles.none}>{t("noAgents")}</p>}
            {installed.map((a) => {
              const report = usage.data?.find((r) => r.agent === a.agent);
              return (
                <div key={a.agent} className={styles.spendCard}>
                  <span className={styles.rowTitle}>
                    {a.label}
                    {report?.plan && <span className={styles.plan}>{report.plan}</span>}
                  </span>
                  <AgentLimits agent={a.agent} report={report} loading={usage.isPending || refresh.isPending} />
                  {(report?.status === "signed_out" || report?.status === "expired") && (
                    <span className={styles.signIn}>
                      <SignInButton agent={a.agent} />
                    </span>
                  )}
                </div>
              );
            })}
          </div>
          {(usage.error ?? refresh.error) && <Notice onDismiss={() => refresh.reset()}>{(usage.error ?? refresh.error)?.message ?? ""}</Notice>}
          <p className={styles.help}>{t("limitsHelp")}</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("spendIn", { name: repo.name })}</h2>
          <div className={styles.spend}>
            {(agents.data ?? []).filter(used).map((a) => {
              const s = totals.find((x) => x.agent === a.agent);
              return (
                <div key={a.agent} className={styles.spendCard}>
                  <span className={styles.rowTitle}>{a.label}</span>
                  <span className={styles.rowMeta}>{a.installed ? (a.version ? t("version", { v: a.version }) : t("installed")) : t("notInstalled")}</span>
                  <dl className={styles.figures}>
                    <dt>{t("today")}</dt>
                    <dd>{money(s?.today ?? 0)}</dd>
                    <dt>{t("week")}</dt>
                    <dd>{money(s?.week ?? 0)}</dd>
                    <dt>{t("runs")}</dt>
                    <dd>{s?.runs ?? 0}</dd>
                  </dl>
                </div>
              );
            })}
          </div>
          {unused.length > 0 && <p className={styles.help}>{t("missing", { names: unused.map((a) => a.label).join(", ") })}</p>}
          <p className={styles.help}>{t("spendHelp")}</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("recent")}</h2>
          <div className={styles.card}>
            {list.length === 0 && <p className={styles.none}>{t("noRuns")}</p>}
            <CappedList
              as="div"
              items={list}
              limit={12}
              step={24}
              render={(r) => (
                <div key={`${r.feature}-${r.started_ms}`} className={styles.row}>
                  <RunText r={r} title={title(r)} meta={meta(r, relativeTime(r.started_ms))} />
                  <span className={styles.num}>{secs(r.duration_ms)}</span>
                  <span className={styles.num}>{r.cost_usd != null ? money(r.cost_usd) : ""}</span>
                  <span className={r.ok === null ? styles.stateRun : r.ok ? styles.stateOk : ended(r) === "failed" ? styles.stateBad : styles.stateEnded}>{r.ok === null ? t("running") : r.ok ? t("done") : runEndText(ended(r), "badge")}</span>
                </div>
              )}
            />
          </div>
        </section>
        </Page>
      </div>
    </>
  );
}
