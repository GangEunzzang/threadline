import type { FolderUsage, ResourceItem, ResourceKind } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { useMachine, useSetMachine } from "../../shared/machine";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { since } from "../../shared/time";
import { Page, PageTitle, Path, Segmented, Truncate } from "../../shared/ui";
import { useRemoveFolder, useResources, useSleepIdle, useStopPart, useWakePart } from "./api";
import { bytes, cpu, groups, memoryAlert, memoryShare, SLEEP_CHOICES, type Group } from "./format";
import styles from "./Resources.module.css";

const text: Dict<
  | "agents" | "resources" | "sub" | "mac" | "cpu" | "memory" | "disk" | "memoryOf" | "free" | "working" | "workingMany" | "measuring"
  | "noIdle" | "onlyDaemon" | "pressureTitle" | "pressureTitleCritical" | "byFeature" | "sleepNow" | "slept" | "feature" | "state" | "none" | "stateWorking" | "stateIdle" | "stateAsleep" | "idleFor" | "asleepFor"
  | "stop" | "wake" | "open" | "daemon" | "daemonMeta" | "sleepTitle" | "sleepHelp" | "min" | "hour" | "never" | "macTight" | "pressureWarn" | "pressureWarnNone" | "pressureCritical"
  | "agent" | "agentPane" | "terminal" | "preview" | "command" | "journey" | "folders" | "foldersHelp" | "noFolders" | "remove" | "shipped" | "kept" | "runningHere"
  | "loading" | "threadline" | "processes" | "session"
> = {
  en: {
    agents: "Agents",
    resources: "Resources",
    sub: "What Threadline is using right now",
    mac: "This Mac",
    cpu: "CPU",
    memory: "Memory",
    disk: "Disk",
    memoryOf: "{used} of {total}",
    free: "{n} free",
    working: "{n} agent working",
    workingMany: "{n} agents working",
    measuring: "Measuring…",
    byFeature: "By feature",
    sleepNow: "Hibernate idle now",
    noIdle: "Nothing is idle right now.",
    onlyDaemon: "Only the background service is running. Agent runs, terminals and previews show here while they run.",
    pressureTitle: "Memory is getting tight",
    pressureTitleCritical: "This Mac is almost out of memory",
    slept: "{n} hibernated",
    feature: "Feature",
    state: "State",
    none: "Nothing running. Agent runs, terminals and previews show here while they run.",
    stateWorking: "Working",
    stateIdle: "Idle",
    stateAsleep: "Hibernated",
    idleFor: "idle {time}",
    asleepFor: "for {time}",
    stop: "Stop",
    wake: "Wake",
    open: "Open {title}",
    daemon: "Background service",
    daemonMeta: "Runs agents, terminals and previews",
    sleepTitle: "Hibernate agents and dev servers idle for",
    sleepHelp: "A hibernated feature keeps its chat, files and terminal history. It wakes when you open it. Running agents never hibernate.",
    min: "{n} min",
    hour: "1 h",
    never: "Never",
    macTight: "The Mac is short of memory, but nothing of Threadline’s can be let go.",
    pressureWarn: "Hibernating idle features gives back {n}.",
    pressureWarnNone: "Stop a preview or a terminal you don't need.",
    pressureCritical: "Hibernate idle features or stop a preview.",
    agent: "Agent run",
    agentPane: "Agent terminal",
    terminal: "Terminal",
    preview: "Preview",
    command: "Command",
    journey: "Journey run",
    folders: "Feature folders",
    foldersHelp: "Each feature works in its own copy of the repository. Removing a folder keeps the branch and thread; it comes back on the next run.",
    noFolders: "No feature folders yet.",
    remove: "Remove folder",
    shipped: "Shipped",
    kept: "Kept",
    runningHere: "In use",
    loading: "Reading what runs…",
    threadline: "Threadline uses {cpu} CPU and {memory}",
    processes: "{n} processes",
    session: "session {id}",
  },
  ko: {
    agents: "에이전트",
    resources: "리소스",
    sub: "Threadline이 지금 쓰는 자원이에요.",
    mac: "이 Mac",
    cpu: "CPU",
    memory: "메모리",
    disk: "디스크",
    memoryOf: "{total} 중 {used}",
    free: "{n} 남음",
    working: "에이전트 {n}개 작업 중",
    workingMany: "에이전트 {n}개 작업 중",
    measuring: "재는 중…",
    byFeature: "기능별",
    sleepNow: "쉬는 항목 절전",
    noIdle: "지금은 쉬는 항목이 없어요.",
    onlyDaemon: "지금은 백그라운드 서비스만 실행 중이에요. 에이전트, 터미널, 미리보기가 실행되면 여기에 보여요.",
    pressureTitle: "메모리가 부족해지고 있어요",
    pressureTitleCritical: "메모리가 거의 없어요",
    slept: "{n}개 절전",
    feature: "기능",
    state: "상태",
    none: "실행 중인 항목 없음 · 에이전트 실행, 터미널, 미리보기가 실행되는 동안 표시",
    stateWorking: "작업 중",
    stateIdle: "쉬는 중",
    stateAsleep: "절전",
    idleFor: "{time} 동안 쉼",
    asleepFor: "{time} 동안 절전",
    stop: "중지",
    wake: "깨우기",
    open: "{title} 열기",
    daemon: "백그라운드 서비스",
    daemonMeta: "에이전트, 터미널, 미리보기 실행",
    sleepTitle: "쉬는 에이전트와 개발 서버 절전",
    sleepHelp: "절전한 기능도 채팅, 파일, 터미널 기록은 그대로예요. 열면 다시 깨어나고, 작업 중인 에이전트는 절전하지 않아요.",
    min: "{n}분",
    hour: "1시간",
    never: "안 함",
    macTight: "Mac 메모리가 빠듯하지만 Threadline이 줄일 수 있는 건 없어요.",
    pressureWarn: "쉬는 기능을 절전하면 {n}을(를) 확보할 수 있어요.",
    pressureWarnNone: "필요 없는 미리보기나 터미널을 중지해 주세요.",
    pressureCritical: "쉬는 기능을 절전하거나 미리보기를 중지해 주세요.",
    agent: "에이전트 실행",
    agentPane: "에이전트 터미널",
    terminal: "터미널",
    preview: "미리보기",
    command: "명령",
    journey: "여정 실행",
    folders: "기능 폴더",
    foldersHelp: "기능마다 저장소 사본에서 작업해요. 폴더를 지워도 브랜치와 대화는 남고, 다음에 실행하면 다시 생겨요.",
    noFolders: "기능 폴더가 없어요.",
    remove: "폴더 지우기",
    shipped: "출시됨",
    kept: "보관",
    runningHere: "사용 중",
    loading: "실행 중인 항목 읽는 중…",
    threadline: "Threadline이 지금 CPU {cpu}, 메모리 {memory}을(를) 쓰고 있어요.",
    processes: "프로세스 {n}개",
    session: "세션 {id}",
  },
};

const KIND: Record<ResourceKind, "agent" | "agentPane" | "terminal" | "preview" | "command" | "journey" | "daemon"> = {
  agent: "agent",
  agent_pane: "agentPane",
  terminal: "terminal",
  preview: "preview",
  command: "command",
  journey: "journey",
  daemon: "daemon",
};

/** What "Hibernate idle now" counts as idle, as the background service does. */
const IDLE_NOW_MS = 60_000;

export function ResourcesScreen() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const res = useResources(true);
  const machine = useMachine();
  const setMachine = useSetMachine();
  const stop = useStopPart();
  const wake = useWakePart();
  const sleepNow = useSleepIdle();
  const removeFolder = useRemoveFolder();
  const v = res.data;
  const mac = v?.machine;
  const alert = v ? memoryAlert(v) : null;
  const prefs = machine.data?.prefs;
  const list = v ? groups(v.items) : [];
  const working = v?.items.filter((i) => i.kind === "agent").length ?? 0;
  const busy = stop.isPending || wake.isPending || sleepNow.isPending;
  const error = res.error ?? stop.error ?? wake.error ?? sleepNow.error ?? removeFolder.error ?? setMachine.error;
  const anyIdle = v?.items.some((i) => (i.kind === "preview" || i.kind === "agent_pane") && i.state === "idle" && (i.idle_ms ?? (i.kind === "preview" ? IDLE_NOW_MS : 0)) >= IDLE_NOW_MS) ?? false;

  const stateText = (i: ResourceItem | Group) => (i.state === "working" ? t("stateWorking") : i.state === "asleep" ? t("stateAsleep") : t("stateIdle"));
  const meta = (i: ResourceItem) => {
    const parts = [t(KIND[i.kind])];
    if (i.label) parts.push(i.label);
    if (i.state === "asleep" && i.asleep_since_ms && v && v.sampled_ms - i.asleep_since_ms >= 60_000) parts.push(t("asleepFor", { time: since(i.asleep_since_ms, v?.sampled_ms) }));
    else if (i.idle_ms != null && i.idle_ms >= 60_000 && v) parts.push(t("idleFor", { time: since(v.sampled_ms - i.idle_ms, v.sampled_ms) }));
    if (i.state === "asleep" && i.session) parts.push(t("session", { id: i.session.slice(0, 8) }));
    if (i.processes > 1) parts.push(t("processes", { n: i.processes }));
    return parts.join(" · ");
  };

  const row = (i: ResourceItem) => (
    <div key={i.id} className={styles.part}>
      <span className={styles.partText}>
        <span className={styles.partMeta}>{meta(i)}</span>
      </span>
      <span className={styles.num}>{i.state === "asleep" ? "–" : cpu(i.cpu)}</span>
      <span className={styles.num}>{i.state === "asleep" ? "–" : bytes(i.memory)}</span>
      <span className={styles.state} data-state={i.state}>
        {stateText(i)}
      </span>
      <span className={styles.action}>
        {i.kind === "daemon" ? null : i.state === "asleep" ? (
          <Button kind="ghost" onClick={() => wake.mutate({ repo: i.repo, id: i.id })} disabled={busy}>
            {t("wake")}
          </Button>
        ) : (
          <Button kind="ghost" icon={<Icon name="stop" size={11} />} onClick={() => stop.mutate({ repo: i.repo, id: i.id })} disabled={busy}>
            {t("stop")}
          </Button>
        )}
      </span>
    </div>
  );

  const folder = (f: FolderUsage) => (
    <div key={f.path} className={styles.row}>
      <button className={styles.rowText} onClick={() => go({ name: "feature", id: f.feature })}>
        <Truncate className={styles.rowTitle}>{`${f.feature} · ${f.title}`}</Truncate>
      </button>
      <span className={styles.folderPath}>
        <Path value={f.path} />
      </span>
      {f.shipped && <span className={styles.tag}>{t("shipped")}</span>}
      {f.kept && <span className={styles.tag}>{t("kept")}</span>}
      <span className={styles.num}>{f.bytes == null ? t("measuring") : bytes(f.bytes)}</span>
      <span className={styles.action}>
        <Button kind="ghost" onClick={() => removeFolder.mutate({ repo: f.repo, id: f.feature })} disabled={f.running || f.kept || removeFolder.isPending} title={f.running ? t("runningHere") : undefined}>
          {t("remove")}
        </Button>
      </span>
    </div>
  );

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("agents"), to: { name: "agents" } }, { label: t("resources") }]} />
      <div className={screenStyles.body}>
        <Page>
        <PageTitle title={t("resources")} sub={v ? t("threadline", { cpu: cpu(v.cpu), memory: bytes(v.memory) }) : t("sub")} />
        {error && (
          <Notice
            onDismiss={() => {
              [stop, wake, sleepNow, removeFolder, setMachine].forEach((m) => m.reset());
            }}
          >
            {error.message}
          </Notice>
        )}
        {mac && alert && (
          <StateCard
            icon="alert"
            size="inline"
            role="alert"
            tone={alert === "critical" ? "bad" : "you"}
            title={t(alert === "critical" ? "pressureTitleCritical" : "pressureTitle")}
            actions={
              anyIdle && (
                <Button onClick={() => sleepNow.mutate()} disabled={busy}>
                  {t("sleepNow")}
                </Button>
              )
            }
          >
            <p>{mac.pressure === "critical" ? t("pressureCritical") : v && v.idle_memory > 0 ? t("pressureWarn", { n: bytes(v.idle_memory) }) : t("pressureWarnNone")}</p>
          </StateCard>
        )}
        {mac && (
          <section className={styles.section}>
            <h2 className={styles.sectionTitle}>
              {t("mac")}
              <span className={styles.chip}>
                {mac.chip} · {bytes(mac.memory_total)}
              </span>
            </h2>
            <div className={styles.stats}>
              <div className={styles.stat}>
                <span className={styles.statLabel}>{t("cpu")}</span>
                <span className={styles.statValue}>{Math.round(mac.cpu)}%</span>
                <meter className={styles.meter} min={0} max={100} value={Math.min(100, Math.round(mac.cpu))} aria-label={t("cpu")} />
                <span className={styles.statMeta}>{working > 0 ? t.plural(working, "working", "workingMany") : "\u00a0"}</span>
              </div>
              <div className={styles.stat}>
                <span className={styles.statLabel}>{t("memory")}</span>
                <span className={styles.statValue}>{t("memoryOf", { used: bytes(mac.memory_used), total: bytes(mac.memory_total) })}</span>
                <meter className={styles.meter} data-level={alert ?? "normal"} min={0} max={100} value={memoryShare(mac.memory_used, mac.memory_total)} aria-label={t("memory")} />
                <span className={styles.statMeta}>{!alert && mac.pressure !== "normal" ? t("macTight") : "\u00a0"}</span>
              </div>
              <div className={styles.stat}>
                <span className={styles.statLabel}>{t("disk")}</span>
                <span className={styles.statValue}>{mac.disk_free != null ? t("free", { n: bytes(mac.disk_free) }) : "–"}</span>
                {mac.disk_free != null && mac.disk_total ? <meter className={styles.meter} min={0} max={100} value={memoryShare(mac.disk_total - mac.disk_free, mac.disk_total)} aria-label={t("disk")} /> : null}
                <span className={styles.statMeta}>{"\u00a0"}</span>
              </div>
            </div>
          </section>
        )}
        <section className={styles.section}>
          <div className={styles.sectionHead}>
            <h2 className={styles.sectionTitle}>{t("byFeature")}</h2>
            {sleepNow.isSuccess && <span className={styles.help} role="status">{t("slept", { n: sleepNow.data })}</span>}
            {v && !anyIdle && !sleepNow.isSuccess && <span className={styles.help}>{t("noIdle")}</span>}
            <Button onClick={() => sleepNow.mutate()} disabled={busy || !anyIdle} title={anyIdle ? undefined : t("noIdle")}>
              {t("sleepNow")}
            </Button>
          </div>
          <div className={styles.card}>
            <div className={styles.head} aria-hidden>
              <span className={styles.partText}>{t("feature")}</span>
              <span className={styles.num}>{t("cpu")}</span>
              <span className={styles.num}>{t("memory")}</span>
              <span className={styles.state}>{t("state")}</span>
              <span className={styles.action} />
            </div>
            {!v && res.isPending && <p className={styles.none}>{t("loading")}</p>}
            {v && list.length === 0 && <p className={styles.none}>{t("none")}</p>}
            {list.map((g) => (
              <div key={g.key} className={styles.group}>
                <div className={styles.groupHead}>
                  {g.feature ? (
                    <button className={styles.rowText} onClick={() => go({ name: "feature", id: g.feature ?? "" })} aria-label={t("open", { title: g.title ?? g.feature })}>
                      <Truncate className={styles.rowTitle}>{`${g.feature} · ${g.title}`}</Truncate>
                      <span className={styles.rowMeta}>{g.repoName}</span>
                    </button>
                  ) : (
                    <span className={styles.rowText}>
                      <span className={styles.rowTitle}>{t("daemon")}</span>
                      <span className={styles.rowMeta}>{t("daemonMeta")}</span>
                    </span>
                  )}
                  <span className={styles.numStrong}>{g.state === "asleep" ? "–" : cpu(g.cpu)}</span>
                  <span className={styles.numStrong}>{g.state === "asleep" ? "–" : bytes(g.memory)}</span>
                  <span className={styles.state} data-state={g.state}>
                    {stateText(g)}
                  </span>
                  <span className={styles.action} />
                </div>
                {g.key !== "daemon" && g.items.map(row)}
              </div>
            ))}
            {v && list.length > 0 && list.every((g) => g.key === "daemon") && <p className={styles.noneAfter}>{t("onlyDaemon")}</p>}
          </div>
          <div className={styles.setting}>
            <span className={styles.settingTitle}>{t("sleepTitle")}</span>
            <Segmented
              mode="radio"
              label={t("sleepTitle")}
              value={String(prefs?.sleep_after_min ?? "")}
              disabled={!prefs || setMachine.isPending}
              onChange={(m) => prefs && setMachine.mutate({ ...prefs, sleep_after_min: Number(m) })}
              options={SLEEP_CHOICES.map((m) => ({ value: String(m), label: m === 0 ? t("never") : m === 60 ? t("hour") : t("min", { n: m }) }))}
            />
          </div>
          <p className={styles.help}>{t("sleepHelp")}</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("folders")}</h2>
          <div className={styles.card}>
            {v && v.folders.length === 0 && <p className={styles.none}>{t("noFolders")}</p>}
            {v?.folders.map(folder)}
          </div>
          <p className={styles.help}>{t("foldersHelp")}</p>
        </section>
        </Page>
      </div>
    </>
  );
}
