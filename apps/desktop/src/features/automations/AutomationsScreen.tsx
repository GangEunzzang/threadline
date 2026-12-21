import { useQuery } from "@tanstack/react-query";
import { call, type Automation, type AutomationView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useMachine, useSetMachine } from "../../shared/machine";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRecordOnMac } from "../../shared/recordPlace";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { resetTime } from "../../shared/time";
import { useAutomationAction, useAutomations } from "./api";
import styles from "./Automations.module.css";
import { Editor } from "./Editor";
import { lastRun } from "./outcome";
import { describeWhen } from "./schedule";

const text: Dict<
  | "automations" | "lede" | "shared" | "onMac" | "new" | "name" | "when" | "agent" | "lastRun" | "next" | "offHere" | "defaultAgent" | "emptyTitle"
  | "emptyText" | "atOnce" | "atOnceMeta" | "loadFailed"
> = {
  en: {
    automations: "Automations",
    lede: "Prompts that run on a schedule, on a push or when a pull request opens. Each run gets its own feature folder.",
    shared: "Saved in threadline/config.json for the team · each Mac turns them on for itself",
    onMac: "Saved on this Mac only",
    new: "New automation",
    name: "Name",
    when: "When",
    agent: "Agent",
    lastRun: "Last run",
    next: "Next {time}",
    offHere: "Off on this Mac",
    defaultAgent: "Default",
    emptyTitle: "No automations yet",
    emptyText: "Run a prompt every night, on every push to main or for each new pull request. Each run starts a feature, and can run checks and open a draft PR.",
    atOnce: "Agents at once",
    atOnceMeta: "Scheduled runs wait while this many agents work in this repository. Also in Settings → This Mac.",
    loadFailed: "Couldn’t load automations: {error}",
  },
  ko: {
    automations: "자동화",
    lede: "일정, 푸시, 새 PR에 맞춰 실행하는 프롬프트 · 실행마다 새 기능 폴더",
    shared: "threadline/config.json에 저장해 팀과 공유 · 켜고 끄기는 Mac별",
    onMac: "이 Mac에만 저장",
    new: "새 자동화",
    name: "이름",
    when: "실행 조건",
    agent: "에이전트",
    lastRun: "마지막 실행",
    next: "다음 실행 {time}",
    offHere: "이 Mac에서 꺼짐",
    defaultAgent: "기본값",
    emptyTitle: "아직 자동화 없음",
    emptyText: "매일 밤, main에 푸시될 때, 새 PR마다 프롬프트 실행 · 실행마다 새 기능, 점검과 초안 PR까지",
    atOnce: "동시 작업 에이전트 수",
    atOnceMeta: "이 저장소에서 이만큼 작업 중이면 예약 실행 대기 · 설정 → 이 Mac과 같은 값",
    loadFailed: "자동화를 불러오지 못했어요: {error}",
  },
};

function Row({ view, label, selected, onSelect }: { view: AutomationView; label: string; selected: boolean; onSelect: () => void }) {
  const t = useT(text);
  const last = lastRun(view);
  const a = view.automation;
  return (
    <button className={`${styles.row} ${selected ? styles.rowOn : ""}`} aria-current={selected || undefined} onClick={onSelect}>
      <span className={styles.nameCell}>
        <span className={styles.name}>{a.name}</span>
        <span className={styles.meta}>{view.on ? (view.next_ms ? t("next", { time: resetTime(view.next_ms) }) : "") : t("offHere")}</span>
      </span>
      <span className={styles.cell}>
        <Icon name="calendar" size={13} />
        <span className={styles.cellText}>{describeWhen(a)}</span>
      </span>
      <span className={styles.cell}>
        <Icon name="agents" size={13} />
        <span className={styles.cellText}>{label}</span>
      </span>
      <span className={`${styles.cell} ${styles[last.tone]}`}>
        <span className={styles.dot} />
        <span className={styles.cellText}>{last.text}</span>
      </span>
    </button>
  );
}

export function AutomationsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const list = useAutomations(repo.path);
  const onMac = useRecordOnMac(repo.path);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const machine = useMachine();
  const setMachine = useSetMachine();
  const [selected, setSelected] = useState<string | "new" | null>(null);
  const [version, setVersion] = useState(0);
  const save = useAutomationAction(repo.path, (automation: Automation) => call("automation.save", { repo: repo.path, automation }));
  const setOn = useAutomationAction(repo.path, (p: { id: string; on: boolean }) => call("automation.set_on", { repo: repo.path, ...p }));
  const run = useAutomationAction(repo.path, (id: string) => call("automation.run", { repo: repo.path, id }));
  const remove = useAutomationAction(repo.path, (id: string) => call("automation.delete", { repo: repo.path, id }));
  const views = list.data?.automations ?? [];
  const current = selected === "new" ? null : (views.find((v) => v.automation.id === selected) ?? views[0] ?? null);
  const editing = selected === "new" || current !== null;
  const label = (agent: string | null | undefined) => (agent ? (agents.data?.find((a) => a.agent === agent)?.label ?? agent) : t("defaultAgent"));
  const error = save.error ?? setOn.error ?? run.error ?? remove.error;
  const busy = save.isPending || setOn.isPending || run.isPending || remove.isPending;
  const atOnce = list.data?.agents_at_once ?? 3;
  const prefs = machine.data?.prefs;
  const reset = () => [save, setOn, run, remove].forEach((m) => m.reset());

  const onSave = (a: Automation) =>
    save.mutate(a, {
      onSuccess: (v) => {
        const before = new Set(views.map((x) => x.automation.id));
        setSelected(a.id || (v.automations.find((x) => !before.has(x.automation.id))?.automation.id ?? null));
        setVersion((n) => n + 1);
      },
    });

  const empty = !!list.data && views.length === 0 && selected !== "new";
  const startNew = () => {
    reset();
    setSelected("new");
    setVersion((n) => n + 1);
  };

  return (
    <div className={screenStyles.body}>
      <ScreenHeader crumbs={[{ label: t("automations") }]} />
      <div className={styles.split}>
        <div className={styles.list}>
          <div className={styles.intro}>
            <div className={styles.introText}>
              <h1 className={styles.title}>{t("automations")}</h1>
              <span className={styles.lede}>{t("lede")}</span>
              <span className={styles.shared}>{t(onMac ? "onMac" : "shared")}</span>
            </div>
            {!empty && (
              <Button icon={<Icon name="plus" size={13} />} onClick={startNew}>
                {t("new")}
              </Button>
            )}
          </div>
          {list.error && <Notice>{t("loadFailed", { error: list.error.message })}</Notice>}
          {list.isLoading && (
            <div className={styles.skeleton} aria-hidden>
              <span className={styles.bone} />
              <span className={styles.bone} />
              <span className={styles.bone} />
            </div>
          )}
          {empty && (
            <div className={styles.empty}>
              <h2 className={styles.emptyTitle}>{t("emptyTitle")}</h2>
              <p className={styles.emptyText}>{t("emptyText")}</p>
              <Button kind="primary" icon={<Icon name="plus" size={13} />} onClick={startNew}>
                {t("new")}
              </Button>
            </div>
          )}
          {views.length > 0 && (
            <div role="list">
              <div className={styles.cols} aria-hidden>
                <span>{t("name")}</span>
                <span>{t("when")}</span>
                <span>{t("agent")}</span>
                <span>{t("lastRun")}</span>
              </div>
              {views.map((v) => (
                <div role="listitem" key={v.automation.id}>
                  <Row
                    view={v}
                    label={label(v.automation.agent)}
                    selected={editing && selected !== "new" && current?.automation.id === v.automation.id}
                    onSelect={() => {
                      reset();
                      setSelected(v.automation.id);
                    }}
                  />
                </div>
              ))}
            </div>
          )}
          {list.data && (
            <div className={styles.foot}>
              <span className={styles.footText}>
                <span className={styles.footTitle}>{t("atOnce")}</span>
                <span className={styles.meta}>{t("atOnceMeta")}</span>
              </span>
              <select className={styles.control} aria-label={t("atOnce")} value={atOnce} disabled={!prefs || setMachine.isPending} onChange={(e) => prefs && setMachine.mutate({ ...prefs, parallel_agents: Number(e.target.value) }, { onSuccess: () => void list.refetch() })}>
                {[1, 2, 3, 4, 5, 6].map((n) => (
                  <option key={n} value={n}>
                    {n}
                  </option>
                ))}
              </select>
            </div>
          )}
        </div>
        {editing && (
          <Editor
            key={`${selected === "new" ? "new" : (current?.automation.id ?? "")}:${version}`}
            saved={selected === "new" ? null : current}
            agents={agents.data ?? []}
            busy={busy}
            error={error?.message ?? null}
            onDismissError={reset}
            onSave={onSave}
            onToggle={(on) => current && setOn.mutate({ id: current.automation.id, on })}
            onRun={() => current && run.mutate(current.automation.id)}
            onDelete={() => current && remove.mutate(current.automation.id, { onSuccess: () => setSelected(null) })}
          />
        )}
      </div>
    </div>
  );
}
