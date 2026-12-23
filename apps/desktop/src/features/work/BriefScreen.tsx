import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type Finished, type LiveSession, type PingView } from "@threadline/api-client";
import { Button, Icon, StateCard, StatusIcon } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { GateCard, headline, runEndOf, runEndText, statusOf, workFailed, type NeedTab } from "../../entities/feature";
import { mapKey } from "../../entities/ia/useIa";
import { useLiveSessions } from "../../entities/outside";
import { PortsLink } from "../../entities/ports";
import { TermAgentDot, useTermAgents } from "../../entities/term-agent";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime, ago } from "../../shared/time";
import { KeysHint, Page, PageTitle } from "../../shared/ui";
import { useOpenThread } from "./Collected";
import { useAllFeatures, useAllFinished } from "./data";
import { isBlocked, type WorkRow } from "./model";
import { moveFocus, useOpenFeature, useSlow } from "./WorkScreen";
import { briefOf, useBriefSeen, type Change } from "./brief";
import styles from "./Brief.module.css";

const text: Dict<
  | "goneLine" | "seeInWork" | "title" | "needOne" | "needMany" | "nothing" | "sub" | "subFirst" | "blockedSub" | "newFeature" | "dailyOn" | "dailyOff" | "changeOne" | "changeMany" | "repoOne" | "repoMany" | "markSeen" | "writeReport" | "needs" | "blocked" | "changed" | "noneNeeds" | "noneBlocked" | "noneChanged"
  | "build_ok" | "design_ok" | "design_bad" | "checks_ok" | "checks_bad" | "pr_opened" | "merged" | "pr_checks_ok" | "pr_checks_bad" | "map_run_ok" | "map_run_bad"
  | "moved" | "mapUpdated" | "screensOne" | "screensMany" | "open" | "openPr" | "openMap" | "map" | "daily" | "dailyMeta" | "dailyAt" | "sendNow" | "sent"
  | "loadFailed" | "retry" | "slow" | "keys" | "caughtUp" | "caughtUpBody" | "allWork" | "more" | "less"
  | "outside" | "outsideTitle" | "out_working" | "out_waiting" | "openThread" | "openOutside"
> = {
  en: {
    title: "Brief",
    outside: "Running outside Threadline",
    outsideTitle: "Agent sessions you started in other terminals, in repositories whose outside work is collected",
    out_working: "Working",
    out_waiting: "Waiting for you",
    openThread: "Open",
    openOutside: "Open the collected work of {agent} in {repo}",
    needOne: "{n} needs you",
    needMany: "{n} need you",
    nothing: "Nothing needs you",
    blockedSub: "{n} blocked",
    newFeature: "New feature",
    dailyOn: "On",
    dailyOff: "Off",
    sub: "{changes} since you last looked {when} · {repos}",
    subFirst: "{changes} in the last day · {repos}",
    changeOne: "{n} change",
    changeMany: "{n} changes",
    repoOne: "{n} repository",
    repoMany: "{n} repositories",
    markSeen: "Mark all seen",
    writeReport: "Write a report",
    needs: "Needs you",
    blocked: "Blocked",
    changed: "What changed",
    noneNeeds: "Nothing waits on you.",
    noneBlocked: "Nothing is blocked.",
    noneChanged: "Nothing changed since you last looked.",
    build_ok: "Build done",
    design_ok: "Designs ready",
    design_bad: "No designs",
    checks_ok: "Checks passed",
    checks_bad: "Checks failed",
    pr_opened: "PR opened",
    merged: "Merged",
    pr_checks_ok: "CI passed",
    pr_checks_bad: "CI failed",
    map_run_ok: "Map run passed",
    map_run_bad: "Map run failed",
    moved: "Moved",
    mapUpdated: "Map updated",
    screensOne: "{n} screen changed",
    screensMany: "{n} screens changed",
    open: "Open",
    openPr: "Open PR",
    openMap: "Open map",
    map: "Map",
    daily: "Daily brief",
    dailyMeta: "A notification with this summary every day. Where it goes is set in Settings → Notifications.",
    dailyAt: "Time of the daily brief",
    sendNow: "Send now",
    sent: "Sent the brief to {places}.",
    goneLine: "The folder for {repo} can’t be read, so its work isn’t counted here.",
    seeInWork: "Show in All work",
    loadFailed: "Couldn’t load {repo}: {error}",
    retry: "Try again",
    slow: "Waiting for the background service to read every repository…",
    keys: "↑↓ move · Enter open",
    caughtUp: "All caught up",
    caughtUpBody: "Nothing needs you, nothing is blocked and nothing changed since you last looked.",
    allWork: "See all work",
    more: "Show {n} more",
    less: "Show less",
  },
  ko: {
    title: "브리핑",
    outside: "Threadline 밖에서 실행 중",
    outsideTitle: "수집을 켠 저장소에서, 다른 터미널로 시작한 에이전트 세션",
    out_working: "작업 중",
    out_waiting: "나를 기다림",
    openThread: "열기",
    openOutside: "{repo}에서 {agent}의 수집된 작업 열기",
    needOne: "{n}개가 나를 기다려요",
    needMany: "{n}개가 나를 기다려요",
    nothing: "기다리는 일이 없어요",
    blockedSub: "막힘 {n}개",
    newFeature: "새 기능",
    dailyOn: "켜짐",
    dailyOff: "꺼짐",
    sub: "마지막 확인({when}) 이후 {changes} · {repos}",
    subFirst: "최근 하루 {changes} · {repos}",
    changeOne: "변경 {n}개",
    changeMany: "변경 {n}개",
    repoOne: "저장소 {n}개",
    repoMany: "저장소 {n}개",
    markSeen: "모두 확인함",
    writeReport: "보고서 쓰기",
    needs: "내 차례",
    blocked: "막힘",
    changed: "바뀐 것",
    noneNeeds: "기다리는 일이 없어요.",
    noneBlocked: "막힌 일이 없어요.",
    noneChanged: "마지막 확인 이후 바뀐 것이 없어요.",
    build_ok: "빌드 완료",
    design_ok: "디자인 시안 도착",
    design_bad: "시안 없음",
    checks_ok: "점검 통과",
    checks_bad: "점검 실패",
    pr_opened: "PR 열림",
    merged: "병합됨",
    pr_checks_ok: "CI 통과",
    pr_checks_bad: "CI 실패",
    map_run_ok: "지도 실행 통과",
    map_run_bad: "지도 실행 실패",
    moved: "단계 이동",
    mapUpdated: "지도 갱신",
    screensOne: "화면 {n}개 변경",
    screensMany: "화면 {n}개 변경",
    open: "열기",
    openPr: "PR 열기",
    openMap: "지도 열기",
    map: "지도",
    daily: "매일 브리핑",
    dailyMeta: "매일 이 요약을 알림으로 보내요. 보낼 곳은 설정 → 알림에서 정해요.",
    dailyAt: "매일 브리핑 시간",
    sendNow: "지금 보내기",
    sent: "{places}에 브리핑을 보냈어요.",
    goneLine: "{repo} 폴더를 읽을 수 없어서 그 저장소의 작업은 여기에 세지 않았어요.",
    seeInWork: "전체 작업에서 보기",
    loadFailed: "{repo}을(를) 불러오지 못했어요: {error}",
    retry: "다시 시도",
    slow: "백그라운드 서비스가 저장소를 읽는 중…",
    keys: "↑↓ 이동 · Enter 열기",
    caughtUp: "모두 확인했어요",
    caughtUpBody: "기다리는 일, 막힌 일, 마지막 확인 이후 바뀐 것이 없어요.",
    allWork: "전체 작업 보기",
    more: "{n}개 더 보기",
    less: "접기",
  },
};

const TAB: Record<Finished["kind"], NeedTab> = { build: "changes", design: "design", checks: "checks", pr_opened: "ship", merged: "ship", pr_checks: "ship", map_run: "checks" };
const SHOWN = 12;

const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;

function useMaps() {
  const repos = useRoute((s) => s.repos);
  return useQueries({
    queries: repos.map((repo) => ({ queryKey: mapKey(repo.path), queryFn: () => call("map.get", { repo: repo.path }), staleTime: 30_000, retry: false })),
    combine: (results) => results.map((r, i) => ({ repo: repos[i] as (typeof repos)[number], data: r.data })),
  });
}

function NeedRow({ row }: { row: WorkRow }) {
  const blocked = isBlocked(row);
  const open = useOpenFeature();
  const client = useQueryClient();
  const { f, need } = row;
  const status = statusOf(f);
  const approve = useMutation({
    mutationFn: () => call("spec.approve", { repo: row.repo.path, id: f.id }),
    onSuccess: () => void client.invalidateQueries({ queryKey: keys.features(row.repo.path) }),
  });
  const what = need?.text ?? headline(f).text;
  const act = () => (need?.approve ? approve.mutate() : open(row.repo, f.id, need?.tab));
  return (
    <div className={styles.row}>
      <button className={styles.open} data-nav onClick={() => open(row.repo, f.id, need?.tab)} aria-label={`${f.id} · ${f.title}: ${what}`}>
        <StatusIcon state={blocked ? "failed" : "needs_you"} progress={status.progress} />
        <span className={styles.id}>{f.id}</span>
        <span className={styles.name} title={f.title}>
          {f.title}
        </span>
        <span className={styles.what} title={what}>
          {what}
        </span>
        <span className={styles.repo} title={row.repo.name}>
          {row.repo.name}
        </span>
        <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
      </button>
      <span className={styles.action}>
        {need && (
          <Button onClick={act} disabled={approve.isPending}>
            {need.action}
          </Button>
        )}
      </span>
    </div>
  );
}

function ChangeRow({ change }: { change: Change }) {
  const t = useT(text);
  const open = useOpenFeature();
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const go = useRoute((s) => s.go);
  const toMap = () => {
    if (change.repo.path !== current?.path) setRepo(change.repo);
    go({ name: "map" });
  };
  let icon: "done" | "failed" | "active" | "needs_you" = "done";
  let label = "";
  let id = "";
  let title = "";
  let detail = "";
  let onOpen = toMap;
  let action = t("openMap");
  if (change.kind === "finished") {
    const item = change.item;
    const end = runEndOf(item);
    icon = item.ok ? "done" : workFailed(item) ? "failed" : "needs_you";
    label =
      item.kind === "pr_opened"
        ? t("pr_opened")
        : item.kind === "merged"
          ? t("merged")
          : item.kind === "build"
            ? item.ok
              ? t("build_ok")
              : runEndText(end && end !== "finished" ? end : "unknown", "build")
            : t(`${item.kind}_${item.ok ? "ok" : "bad"}`);
    id = item.feature ?? t("map");
    title = item.title;
    detail = item.kind === "map_run" ? item.detail : item.kind === "pr_checks" && !item.ok ? item.detail : "";
    if (item.feature) {
      const fid = item.feature;
      onOpen = () => open(change.repo, fid, TAB[item.kind]);
      action = t("open");
    }
    if (item.url) {
      const url = item.url;
      onOpen = () => void openUrl(url);
      action = t("openPr");
    }
  } else if (change.kind === "moved") {
    icon = "active";
    label = t("moved");
    id = change.f.id;
    title = change.f.title;
    detail = headline(change.f).text;
    onOpen = () => open(change.repo, change.f.id);
    action = t("open");
  } else {
    label = t("mapUpdated");
    id = t("map");
    title = change.update.changes.map((c) => c.name).slice(0, 3).join(", ");
    detail = t.plural(change.update.changes.length, "screensOne", "screensMany");
  }
  return (
    <div className={styles.row}>
      <button className={styles.open} data-nav onClick={onOpen} aria-label={`${label}: ${id} · ${title}`}>
        <StatusIcon state={icon} progress={icon === "active" ? 0.5 : 1} />
        <span className={styles.id}>{id}</span>
        <span className={styles.name} title={title}>
          {title}
        </span>
        <span className={styles.what} title={detail}>
          {detail}
        </span>
        <span className={styles.label}>{label}</span>
        <span className={styles.repo} title={change.repo.name}>
          {change.repo.name}
        </span>
        <span className={styles.when}>{relativeTime(change.at)}</span>
      </button>
      <span className={styles.action}>
        <Button kind="ghost" onClick={onOpen}>
          {action}
        </Button>
      </span>
    </div>
  );
}

function OutsideRow({ session }: { session: LiveSession }) {
  const t = useT(text);
  const repos = useRoute((s) => s.repos);
  const openThread = useOpenThread();
  const repo = repos.find((r) => r.path === session.repo);
  const name = repo?.name ?? session.repo.split("/").pop() ?? session.repo;
  const onOpen = () => repo && openThread(repo, session.thread);
  const agent = agentName(session.agent);
  return (
    <div className={styles.row}>
      <button className={styles.open} data-nav onClick={onOpen} disabled={!repo} aria-label={t("openOutside", { agent, repo: name })}>
        <TermAgentDot state={session.state} />
        <span className={styles.label}>{t(session.state === "waiting" ? "out_waiting" : "out_working")}</span>
        <span className={styles.name} title={session.title}>
          {session.title || agent}
        </span>
        <span className={styles.what} title={session.detail ?? session.branch ?? ""}>
          {session.detail ?? [agent, session.branch].filter(Boolean).join(" · ")}
        </span>
        <span className={styles.repo} title={name}>
          {name}
        </span>
        <span className={styles.when}>{relativeTime(session.at_ms)}</span>
      </button>
      <span className={styles.action}>
        <Button kind="ghost" onClick={onOpen} disabled={!repo}>
          {t("openThread")}
        </Button>
      </span>
    </div>
  );
}

function Group({ title, count, action, children }: { title: string; count?: number; action?: ReactNode; children: ReactNode }) {
  return (
    <section className={styles.group} aria-label={title}>
      <div className={styles.groupHead}>
        <h2 className={styles.groupName}>{title}</h2>
        {count !== undefined && <span className={styles.groupCount}>{count}</span>}
        {action && <span className={styles.groupAction}>{action}</span>}
      </div>
      <div className={styles.card}>{children}</div>
    </section>
  );
}

function Daily() {
  const t = useT(text);
  const client = useQueryClient();
  const view = useQuery({ queryKey: keys.pings, queryFn: () => call("pings.get") });
  const save = useMutation({ mutationFn: (brief_at: number | null) => call("pings.save", { prefs: { ...(view.data as PingView).prefs, brief_at } }), onSuccess: (v) => client.setQueryData(keys.pings, v) });
  const [sent, setSent] = useState<string | null>(null);
  const send = useMutation({
    mutationFn: () => call("pings.brief"),
    onSuccess: (s) => setSent(s.delivered.map((d) => (d === "mac" ? "macOS" : d === "discord" ? "Discord" : "Slack")).join(", ")),
  });
  const at = view.data?.prefs.brief_at ?? null;
  return (
    <Group
      title={t("daily")}
      action={
        <Button kind="ghost" onClick={() => send.mutate()} disabled={send.isPending || !view.data}>
          {t("sendNow")}
        </Button>
      }
    >
      {sent !== null && (
        <Notice tone="info" onDismiss={() => setSent(null)}>
          {t("sent", { places: sent || "—" })}
        </Notice>
      )}
      {(save.error ?? send.error) && <Notice onDismiss={() => (save.reset(), send.reset())}>{(save.error ?? send.error)?.message ?? ""}</Notice>}
      <div className={styles.dailyRow}>
        <span className={styles.dailyMeta}>{t("dailyMeta")}</span>
        {at !== null && (
          <input
            type="time"
            className={styles.time}
            aria-label={t("dailyAt")}
            value={hhmm(at)}
            onChange={(e) => {
              const [h = NaN, m = NaN] = e.target.value.split(":").map(Number);
              if (Number.isFinite(h) && Number.isFinite(m)) save.mutate(h * 60 + m);
            }}
          />
        )}
        <span className={styles.switchState}>{t(at !== null ? "dailyOn" : "dailyOff")}</span>
        <button role="switch" aria-checked={at !== null} aria-label={t("daily")} disabled={!view.data} className={at !== null ? styles.switchOn : styles.switch} onClick={() => save.mutate(at === null ? 9 * 60 : null)} />
      </div>
    </Group>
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

export function BriefScreen() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const features = useAllFeatures();
  const finished = useAllFinished();
  const maps = useMaps();
  const seen = useBriefSeen((s) => s.seen);
  const markSeen = useBriefSeen((s) => s.markSeen);
  const [all, setAll] = useState(false);
  const firstLook = localStorage.getItem("threadline.brief.seen") === null;
  const terminals = useTermAgents().data;
  const { needs, blocked, changes } = briefOf(features, finished, maps, seen, terminals);
  const outside = useLiveSessions().data ?? [];
  const pending = features.some((l) => l.pending && !l.error) || finished.some((l) => l.pending && !l.error);
  const slow = useSlow(pending);
  const problems = features.filter((l) => l.gone || l.error);
  const gone = [...new Set(problems.filter((l) => l.gone).map((l) => l.repo.name))];
  const repos = features.length;
  const caughtUp = !pending && needs.length === 0 && changes.length === 0 && problems.length === 0 && outside.length === 0;
  const shown = all ? changes : changes.slice(0, SHOWN);
  const since = t(firstLook ? "subFirst" : "sub", { changes: t.plural(changes.length, "changeOne", "changeMany"), when: ago(seen), repos: t.plural(repos, "repoOne", "repoMany") });

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("title") }]}
        tools={
          <>
            <PortsLink />
            <Button kind="ghost" icon={<Icon name="docs" size={14} />} onClick={() => go({ name: "report" })}>
              {t("writeReport")}
            </Button>
            {changes.length > 0 && (
              <Button kind="ghost" icon={<Icon name="check" size={14} />} onClick={() => markSeen()}>
                {t("markSeen")}
              </Button>
            )}
          </>
        }
        primary={
          <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
            {t("newFeature")}
          </Button>
        }
      />
      <div className={screenStyles.body} onKeyDown={moveFocus}>
        <Page>
          <PageTitle
            title={needs.length > 0 ? t.plural(needs.length, "needOne", "needMany") : t("nothing")}
            sub={blocked > 0 ? `${t("blockedSub", { n: blocked })} · ${since}` : since}
            aside={!caughtUp && <KeysHint />}
          />
          {slow && <p className={styles.slow}>{t("slow")}</p>}
          {gone.length > 0 && (
            <Notice tone="info" action={<Button kind="ghost" onClick={() => go({ name: "work" })}>{t("seeInWork")}</Button>}>
              {t("goneLine", { repo: gone.join(", ") })}
            </Notice>
          )}
          {problems
            .filter((l) => !l.gone)
            .map((l) => (
              <Notice key={l.repo.path} action={<Button onClick={l.refetch}>{t("retry")}</Button>}>
                {t("loadFailed", { repo: l.repo.name, error: l.error?.message ?? "" })}
              </Notice>
            ))}
          {pending && needs.length === 0 && changes.length === 0 ? (
            <Skeleton />
          ) : caughtUp ? (
            <StateCard icon="check" title={t("caughtUp")} actions={<Button onClick={() => go({ name: "work" })}>{t("allWork")}</Button>}>
              <p>{t("caughtUpBody")}</p>
            </StateCard>
          ) : (
            <>
              <Group title={t("needs")} count={needs.length}>
                {needs.length === 0 ? <p className={styles.none}>{t("noneNeeds")}</p> : needs.map((r) => (r.f.gate ? <GateCard key={`${r.repo.path}#${r.f.id}`} repo={r.repo.path} id={r.f.id} title={r.f.title} gate={r.f.gate} flat compact /> : <NeedRow key={`${r.repo.path}#${r.f.id}`} row={r} />))}
              </Group>
              {outside.length > 0 && (
                <Group title={t("outside")} count={outside.length}>
                  {outside.map((o) => (
                    <OutsideRow key={`${o.repo}#${o.session}`} session={o} />
                  ))}
                </Group>
              )}
              <Group title={t("changed")} count={changes.length}>
                {changes.length === 0 ? (
                  <p className={styles.none}>{t("noneChanged")}</p>
                ) : (
                  <>
                    {shown.map((c) => (
                      <ChangeRow key={c.key} change={c} />
                    ))}
                    {changes.length > SHOWN && (
                      <button className={styles.more} onClick={() => setAll((v) => !v)}>
                        {all ? t("less") : t("more", { n: changes.length - SHOWN })}
                      </button>
                    )}
                  </>
                )}
              </Group>
            </>
          )}
          <Daily />
        </Page>
      </div>
    </>
  );
}
