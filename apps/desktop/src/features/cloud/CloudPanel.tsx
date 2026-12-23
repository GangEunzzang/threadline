import type { CloudProvider, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { BlockerCards, providerProbe } from "../../entities/blocker";
import { useCloudActions, useProviders } from "./api";
import { CloudStatus } from "./CloudBar";
import { dollars, IDLE_CHOICES, sortProviders } from "./model";
import styles from "./Cloud.module.css";

const text: Dict<
  | "kicker" | "where" | "thisMac" | "thisMacNote" | "free" | "perHour" | "billed" | "untested" | "untestedTitle" | "idle" | "min" | "hour"
  | "cancel" | "start" | "starting" | "loading" | "failedToList" | "retry" | "fix" | "kickerOn" | "steps" | "shell" | "openShell" | "install"
  | "remove" | "note" | "copy" | "copied" | "checkAgain" | "title" | "sub" | "subOn" | "pickFirst" | "waitRun"
> = {
  en: {
    kicker: "Run on a cloud machine",
    where: "Where should this feature run?",
    thisMac: "This Mac",
    thisMacNote: "The feature folder on this Mac",
    free: "free",
    perHour: "about {cost} an hour",
    billed: "billed by the provider",
    untested: "Not tried yet",
    untestedTitle: "Threadline drives this provider’s CLI as its docs describe, but it hasn’t been tried end to end.",
    idle: "Stop when idle for",
    min: "{n} min",
    hour: "1 h",
    cancel: "Cancel",
    start: "Start in the cloud",
    starting: "Starting…",
    loading: "Looking for Docker, gh and other CLIs…",
    failedToList: "Couldn’t check the providers.",
    retry: "Try again",
    fix: "Run in Terminal:",
    kickerOn: "Cloud machine",
    steps: "Last step",
    shell: "Shell on the machine",
    openShell: "Open in Terminal",
    install: "Install {bin} there",
    remove: "Remove",
    note: "Each message copies the feature folder up first; what the agent changes comes back when its run ends. The agent signs in there with ANTHROPIC_API_KEY or OPENAI_API_KEY, or in the machine’s shell.",
    copy: "Copy",
    copied: "Copied",
    checkAgain: "Check again",
    title: "Cloud",
    sub: "Run this feature’s agent on another machine",
    subOn: "This feature’s agent runs on another machine",
    pickFirst: "Pick a cloud machine first",
    waitRun: "Wait for the agent’s run to finish",
  },
  ko: {
    kicker: "클라우드 머신에서 실행",
    where: "이 기능을 어디에서 실행할까요?",
    thisMac: "이 Mac",
    thisMacNote: "이 Mac의 기능 폴더",
    free: "무료",
    perHour: "시간당 약 {cost}",
    billed: "제공자 요금",
    untested: "아직 안 써 봄",
    untestedTitle: "문서대로 CLI를 호출하지만 처음부터 끝까지 써 보지는 않았어요.",
    idle: "쉬면 멈추기",
    min: "{n}분",
    hour: "1시간",
    cancel: "취소",
    start: "클라우드에서 시작",
    starting: "시작하는 중…",
    loading: "Docker, gh 등 CLI를 찾는 중…",
    failedToList: "제공자를 확인하지 못했어요.",
    retry: "다시 시도",
    fix: "터미널에서 실행:",
    kickerOn: "클라우드 머신",
    steps: "마지막 단계",
    shell: "머신 셸",
    openShell: "터미널에서 열기",
    install: "거기에 {bin} 설치",
    remove: "지우기",
    note: "메시지를 보낼 때마다 기능 폴더를 먼저 올리고, 실행이 끝나면 에이전트가 바꾼 내용을 가져와요. 에이전트는 ANTHROPIC_API_KEY·OPENAI_API_KEY나 머신 셸에서 로그인해요.",
    copy: "복사",
    copied: "복사함",
    checkAgain: "다시 확인",
    title: "클라우드",
    sub: "이 기능의 에이전트를 다른 머신에서 실행해요",
    subOn: "이 기능의 에이전트가 다른 머신에서 실행 중이에요",
    pickFirst: "클라우드 머신을 먼저 골라 주세요",
    waitRun: "에이전트 실행이 끝난 뒤에 시작할 수 있어요",
  },
};

function Fix({ command }: { command: string }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  return (
    <span className={styles.fix}>
      {t("fix")} <code className={styles.code}>{command}</code>
      <Button
        kind="ghost"
        onClick={() => {
          void navigator.clipboard.writeText(command);
          setCopied(true);
        }}
      >
        {copied ? t("copied") : t("copy")}
      </Button>
    </span>
  );
}

function Option({ repo, p, on, pick, recheck }: { repo: string; p: CloudProvider; on: boolean; pick: () => void; recheck: () => void }) {
  const t = useT(text);
  const probe = providerProbe(p);
  const price = p.free ? t("free") : p.cost_per_hour != null ? t("perHour", { cost: dollars(p.cost_per_hour) }) : t("billed");
  return (
    <li className={on ? styles.optionOn : p.ready ? styles.option : styles.optionOff}>
      <button className={styles.optionButton} role="radio" aria-checked={on} disabled={!p.ready} onClick={pick}>
        <span className={styles.optionIcon}>
          <Icon name="cloud" size={14} />
        </span>
        <span className={styles.optionText}>
          <span className={styles.optionName}>
            {p.label}
            {!p.tested && (
              <span className={styles.badge} title={t("untestedTitle")}>
                {t("untested")}
              </span>
            )}
          </span>
          <span className={styles.optionNote}>{p.ready || probe ? p.machine : p.reason}</span>
        </span>
        <span className={styles.price}>{price}</span>
      </button>
      {probe ? (
        <span className={styles.blocker}>
          <BlockerCards repo={repo} probes={[probe]} onRetry={recheck} retryLabel={t("checkAgain")} quiet={{ icon: "settings", tone: () => "you" }} />
        </span>
      ) : (
        !p.ready && p.fix && <Fix command={p.fix} />
      )}
    </li>
  );
}

function Picker({ repo, feature, onClose }: { repo: string; feature: FeatureView; onClose: () => void }) {
  const t = useT(text);
  const providers = useProviders(repo, true);
  const actions = useCloudActions(repo, feature.id);
  const [picked, setPicked] = useState<string | null>(null);
  const [idle, setIdle] = useState<number>(20);
  const list = sortProviders(providers.data ?? []);
  const busy = !!feature.last_run?.running;
  return (
    <div className={styles.card}>
      <h3 className={styles.title}>{t("where")}</h3>
      <ul className={styles.options} role="radiogroup" aria-label={t("where")}>
        <li className={picked == null ? styles.optionOn : styles.option}>
          <button className={styles.optionButton} role="radio" aria-checked={picked == null} onClick={() => setPicked(null)}>
            <span className={styles.optionIcon}>
              <Icon name="folder" size={14} />
            </span>
            <span className={styles.optionText}>
              <span className={styles.optionName}>{t("thisMac")}</span>
              <span className={styles.optionNote}>{t("thisMacNote")}</span>
            </span>
            <span className={styles.price}>{t("free")}</span>
          </button>
        </li>
        {providers.isPending && (
          <li className={styles.loading} role="status">
            <span className={styles.pulse} />
            {t("loading")}
          </li>
        )}
        {list.map((p) => (
          <Option key={p.id} repo={repo} p={p} on={picked === p.id} pick={() => setPicked(p.id)} recheck={() => void providers.refetch()} />
        ))}
      </ul>
      {providers.isError && (
        <span className={styles.row}>
          <Notice>{t("failedToList")}</Notice>
          <Button onClick={() => void providers.refetch()}>{t("retry")}</Button>
        </span>
      )}
      <div className={styles.idleRow}>
        <span>{t("idle")}</span>
        <span className={styles.segments} role="radiogroup" aria-label={t("idle")}>
          {IDLE_CHOICES.map((n) => (
            <button key={n} role="radio" aria-checked={idle === n} className={idle === n ? styles.segmentOn : styles.segment} onClick={() => setIdle(n)}>
              {n === 60 ? t("hour") : t("min", { n })}
            </button>
          ))}
        </span>
      </div>
      <p className={styles.note}>{t("note")}</p>
      {actions.start.error && <Notice>{actions.start.error.message}</Notice>}
      <div className={styles.actions}>
        <Button kind="ghost" onClick={onClose}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          icon={<Icon name="cloud" size={14} />}
          disabled={picked == null || busy || actions.start.isPending}
          title={picked == null ? t("pickFirst") : busy ? t("waitRun") : undefined}
          onClick={() => picked && actions.start.mutate({ provider: picked, idleMin: idle })}
        >
          {actions.start.isPending ? t("starting") : t("start")}
        </Button>
      </div>
    </div>
  );
}

function Machine({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const c = feature.cloud!;
  const actions = useCloudActions(repo, feature.id);
  const agent = feature.last_run?.agent ?? "claude_code";
  const bin = agent === "codex" ? "codex" : "claude";
  const error = actions.shell.error ?? actions.install.error ?? actions.remove.error;
  return (
    <div className={styles.card}>
      <CloudStatus repo={repo} feature={feature} />
      {c.step && (
        <p className={styles.step}>
          <span className={styles.muted}>{t("steps")} · </span>
          {c.step}
        </p>
      )}
      {c.state === "ready" && c.shell && (
        <div className={styles.shellRow}>
          <span className={styles.muted}>{t("shell")}</span>
          <code className={styles.code}>{c.shell}</code>
          <span className={styles.actionsLeft}>
            <Button onClick={() => actions.shell.mutate()}>{t("openShell")}</Button>
            <Button kind="ghost" disabled={actions.install.isPending} onClick={() => actions.install.mutate(agent)}>
              {t("install", { bin })}
            </Button>
          </span>
        </div>
      )}
      {c.state === "failed" && (
        <span className={styles.actionsLeft}>
          <Button kind="danger" disabled={actions.remove.isPending} onClick={() => actions.remove.mutate()}>
            {t("remove")}
          </Button>
        </span>
      )}
      {error && <Notice>{error.message}</Notice>}
      <p className={styles.note}>{t("note")}</p>
    </div>
  );
}

/** The Cloud panel: pick where the feature runs, or manage the machine it runs on. */
export function CloudPanel({ repo, feature, onClose }: { repo: string; feature: FeatureView; onClose: () => void }) {
  const t = useT(text);
  return (
    <section className={styles.panel} aria-label={feature.cloud ? t("kickerOn") : t("kicker")}>
      <div className={styles.head}>
        <h2 className={styles.paneTitle}>{t("title")}</h2>
        <span className={styles.sub}>{feature.cloud ? t("subOn") : t("sub")}</span>
      </div>
      {feature.cloud ? <Machine repo={repo} feature={feature} /> : <Picker repo={repo} feature={feature} onClose={onClose} />}
    </section>
  );
}
