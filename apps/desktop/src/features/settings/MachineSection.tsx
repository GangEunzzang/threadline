import type { KeepAwake, OpenApp } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { useMachine, useSetMachine } from "../../shared/machine";
import { Notice } from "../../shared/Notice";
import { MemorySection } from "./MemorySection";
import { APP_LABELS, pickApp, useOpenApps, useOpenInPref } from "../../shared/openIn";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const SLEEP_CHOICES = [15, 30, 60, 0] as const;

const text: Dict<
  "title" | "login" | "sleep" | "sleepMeta" | "never" | "hour" | "min" | "loginMeta" | "awake" | "awakeMeta" | "awakeNow" | "on" | "whileAgents" | "off" | "openIn" | "openInMeta" | "loading" | "noEditors" | "parallel" | "parallelMeta"
> = {
  en: {
    title: "This Mac",
    login: "Start the background service at login",
    loginMeta: "So automations run before you open Threadline. Adds a login item; turning this off removes it.",
    awake: "Keep the Mac awake",
    awakeMeta: "So agents keep working when you step away. The screen can still turn off.",
    awakeNow: "Keeping the Mac awake now.",
    on: "Always",
    whileAgents: "While agents work",
    off: "Off",
    openIn: "Open feature folders in",
    openInMeta: "The app behind Open in at the top of each feature and in ⌘K.",
    loading: "Looking for editors…",
    noEditors: "No editor or terminal app found. Folders open in Finder.",
    parallel: "Agents at once",
    parallelMeta: "Per repository. Worker features past this wait and start when an agent finishes.",
    sleep: "Hibernate agents and dev servers idle for",
    sleepMeta: "Agent terminals and previews idle this long stop to free memory. Opening one, or sending it a message, picks its session up again.",
    never: "Never",
    hour: "1 h",
    min: "{n} min",
  },
  ko: {
    title: "이 Mac",
    login: "로그인 시 백그라운드 서비스 시작",
    loginMeta: "Threadline을 열기 전에도 자동화가 돌아요. 로그인 항목을 추가하고, 끄면 지워요.",
    awake: "잠자기 방지",
    awakeMeta: "자리를 비워도 에이전트가 계속 일해요. 화면은 꺼질 수 있어요.",
    awakeNow: "지금 잠자기를 막고 있어요.",
    on: "항상",
    whileAgents: "에이전트 작업 중에만",
    off: "끄기",
    openIn: "기능 폴더를 열 앱",
    openInMeta: "각 기능 위쪽의 열기 버튼과 ⌘K에서 써요.",
    loading: "편집기 찾는 중…",
    noEditors: "편집기나 터미널 앱을 찾지 못했어요. 폴더는 Finder로 열어요.",
    parallel: "동시 작업 에이전트 수",
    parallelMeta: "저장소마다 적용돼요. 넘친 워커 기능은 기다렸다가 에이전트가 끝나면 시작해요.",
    sleep: "쉬는 에이전트와 개발 서버 절전",
    sleepMeta: "이만큼 쉰 에이전트 터미널과 미리보기를 절전해 메모리를 비워요. 열거나 메시지를 보내면 세션을 이어서 다시 깨어나요.",
    never: "안 함",
    hour: "1시간",
    min: "{n}분",
  },
};

export function MachineSection() {
  const t = useT(text);
  const machine = useMachine();
  const save = useSetMachine();
  const apps = useOpenApps();
  const preferred = useOpenInPref((s) => s.app);
  const setApp = useOpenInPref((s) => s.setApp);
  const prefs = machine.data?.prefs;
  const installed = apps.data ?? [];
  const chosen = pickApp(installed, preferred);
  const onlyFinder = installed.every((a) => a === "finder");

  return (
    <section className={styles.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {(machine.error || save.error) && <Notice onDismiss={() => save.reset()}>{(save.error ?? machine.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("login")}</span>
            <span className={styles.rowMetaWrap}>{t("loginMeta")}</span>
          </span>
          <button
            role="switch"
            aria-checked={prefs?.start_at_login ?? false}
            aria-label={t("login")}
            className={prefs?.start_at_login ? styles.switchOn : styles.switch}
            disabled={!prefs || save.isPending}
            onClick={() => prefs && save.mutate({ ...prefs, start_at_login: !prefs.start_at_login })}
          />
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("awake")}</span>
            <span className={styles.rowMetaWrap}>{machine.data?.awake ? t("awakeNow") : t("awakeMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("awake")}>
            {(["on", "while_agents", "off"] as KeepAwake[]).map((k) => (
              <button
                key={k}
                role="radio"
                aria-checked={prefs?.keep_awake === k}
                className={prefs?.keep_awake === k ? styles.segOn : styles.seg}
                disabled={!prefs || save.isPending}
                onClick={() => prefs && save.mutate({ ...prefs, keep_awake: k })}
              >
                {k === "on" ? t("on") : k === "while_agents" ? t("whileAgents") : t("off")}
              </button>
            ))}
          </span>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("openIn")}</span>
            <span className={styles.rowMetaWrap}>{apps.isLoading ? t("loading") : onlyFinder ? t("noEditors") : t("openInMeta")}</span>
          </span>
          {!apps.isLoading && installed.length > 1 && (
            <select className={styles.select} value={chosen} aria-label={t("openIn")} onChange={(e) => setApp(e.target.value as OpenApp)}>
              {installed.map((a) => (
                <option key={a} value={a}>
                  {APP_LABELS[a]}
                </option>
              ))}
            </select>
          )}
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("parallel")}</span>
            <span className={styles.rowMetaWrap}>{t("parallelMeta")}</span>
          </span>
          <select
            className={styles.select}
            value={prefs?.parallel_agents ?? 3}
            aria-label={t("parallel")}
            disabled={!prefs || save.isPending}
            onChange={(e) => prefs && save.mutate({ ...prefs, parallel_agents: Number(e.target.value) })}
          >
            {[1, 2, 3, 4, 5, 6, 8, 10].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("sleep")}</span>
            <span className={styles.rowMetaWrap}>{t("sleepMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("sleep")}>
            {SLEEP_CHOICES.map((m) => (
              <button
                key={m}
                role="radio"
                aria-checked={prefs?.sleep_after_min === m}
                className={prefs?.sleep_after_min === m ? styles.segOn : styles.seg}
                disabled={!prefs || save.isPending}
                onClick={() => prefs && save.mutate({ ...prefs, sleep_after_min: m })}
              >
                {m === 0 ? t("never") : m === 60 ? t("hour") : t("min", { n: m })}
              </button>
            ))}
          </span>
        </div>
      </div>
      <MemorySection />
    </section>
  );
}
