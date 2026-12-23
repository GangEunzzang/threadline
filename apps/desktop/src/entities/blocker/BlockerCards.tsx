import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type Blocker, type BlockerFix, type BlockerView, type Probe } from "@threadline/api-client";
import { Button, Icon, StateCard, type IconName } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict, type T } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { phase, seconds, shows, type Phase } from "./model";
import styles from "./Blocker.module.css";

type Key =
  | "runs" | "opens" | "notNow" | "copy" | "copied" | "tryAgain" | "failed" | "stuck" | "output" | "runAgain" | "runningAgain" | "auto"
  | "startingDocker" | "installing" | "startingSim" | "startingEmu" | "stopping" | "startingHelper" | "working" | "creatingAvd"
  | "dockerOn" | "simOn" | "emuOn" | "cliOn" | "portFree" | "helperOn" | "fixed" | "sdkOn" | "avdOn";

const text: Dict<Key> = {
  en: {
    runs: "Runs",
    opens: "Opens {app}",
    notNow: "Not now",
    copy: "Copy",
    copied: "Copied",
    tryAgain: "Try again",
    failed: "That didn’t work.",
    stuck: "Still not ready after {s} s.",
    output: "Output",
    runAgain: "Run again",
    runningAgain: "Running again…",
    auto: "Always start Docker when a run here needs it",
    startingDocker: "Starting Docker… {s} s",
    installing: "Installing… {s} s",
    startingSim: "Starting the simulator… {s} s",
    startingEmu: "Starting the emulator… {s} s",
    stopping: "Stopping it… {s} s",
    startingHelper: "Starting the helper… {s} s",
    working: "Working on it… {s} s",
    creatingAvd: "Creating the virtual device… {s} s",
    dockerOn: "Docker is running",
    simOn: "The simulator is on",
    emuOn: "The emulator is on",
    cliOn: "`{name}` is installed",
    portFree: "Port {port} is free",
    helperOn: "The helper is running",
    fixed: "Fixed",
    sdkOn: "The Android SDK is installed",
    avdOn: "The virtual device is ready",
  },
  ko: {
    runs: "실행",
    opens: "{app} 열기",
    notNow: "나중에",
    copy: "복사",
    copied: "복사함",
    tryAgain: "다시 시도",
    failed: "해결하지 못했어요.",
    stuck: "{s}초가 지나도 준비되지 않았어요.",
    output: "출력",
    runAgain: "다시 실행",
    runningAgain: "다시 실행하는 중…",
    auto: "이 저장소에서 필요하면 Docker 자동으로 켜기",
    startingDocker: "Docker 켜는 중… {s}초",
    installing: "설치 중… {s}초",
    startingSim: "시뮬레이터 켜는 중… {s}초",
    startingEmu: "에뮬레이터 켜는 중… {s}초",
    stopping: "멈추는 중… {s}초",
    startingHelper: "도우미 켜는 중… {s}초",
    working: "해결 중… {s}초",
    creatingAvd: "가상 기기 만드는 중… {s}초",
    dockerOn: "Docker가 켜졌어요",
    simOn: "시뮬레이터가 켜졌어요",
    emuOn: "에뮬레이터가 켜졌어요",
    cliOn: "`{name}`이(가) 준비됐어요",
    portFree: "{port}번 포트가 비었어요",
    helperOn: "도우미가 켜졌어요",
    fixed: "해결됐어요",
    sdkOn: "Android SDK를 설치했어요",
    avdOn: "가상 기기가 준비됐어요",
  },
};

function progressKey(v: BlockerView): Key {
  const p = v.blocker.probe;
  if (!p) return v.fixing?.command.includes("install") ? "installing" : "working";
  if (p.kind === "docker") return v.state.kind === "missing" ? "installing" : "startingDocker";
  if (p.kind === "simulator") return "startingSim";
  if (p.kind === "emulator") return "startingEmu";
  if (p.kind === "cli" || p.kind === "android_sdk" || p.kind === "android_tool") return "installing";
  if (p.kind === "avd") return "creatingAvd";
  if (p.kind === "port") return "stopping";
  return "startingHelper";
}

function clearedTitle(t: T<Key>, v: BlockerView): string {
  const p = v.blocker.probe;
  if (!p) return t("fixed");
  if (p.kind === "docker") return t("dockerOn");
  if (p.kind === "simulator") return t("simOn");
  if (p.kind === "emulator") return t("emuOn");
  if (p.kind === "cli" || p.kind === "android_tool") return t("cliOn", { name: p.name });
  if (p.kind === "android_sdk") return t("sdkOn");
  if (p.kind === "avd") return t("avdOn");
  if (p.kind === "port") return t("portFree", { port: p.port });
  return t("helperOn");
}

/** One way out named for a person: what it starts, a line about it, and the verb on its button. */
export type FixChoice = { name: string; meta?: string; action: string };

/** Draws a card as a normal state instead of a warning: a neutral surface, no main button, commands only as tooltips. */
export type QuietLook = {
  icon: IconName;
  /** `you` for something missing, `neutral` for a state nothing is wrong with. */
  tone?: (b: Blocker) => "neutral" | "you";
  /** Fixes that are a pick among equals become rows; the others stay buttons. */
  choice?: (fix: BlockerFix, b: Blocker) => FixChoice | null;
};

/** A title with `code` in backticks. */
function Words({ text }: { text: string }) {
  return (
    <>
      {text.split("`").map((part, i) => (i % 2 === 1 ? <code key={i} className={styles.inline}>{part}</code> : part))}
    </>
  );
}

function What({ fix }: { fix: BlockerFix }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  const a = fix.action;
  if (a.kind === "url") return null;
  return (
    <p className={styles.runs}>
      {a.kind === "open_app" ? t("opens", { app: a.app }) : t("runs")}
      <code className={styles.code}>{shows(a)}</code>
      {a.kind === "copy" && (
        <Button
          kind="ghost"
          onClick={() => {
            void navigator.clipboard.writeText(a.command);
            setCopied(true);
          }}
        >
          {copied ? t("copied") : t("copy")}
        </Button>
      )}
    </p>
  );
}

function Card({ repo, view, onFix, fixing, onHide, onRetry, retryLabel, quiet }: { repo: string; view: BlockerView; onFix: (i: number) => void; fixing: boolean; onHide: () => void; onRetry?: () => void; retryLabel?: string; quiet?: QuietLook }) {
  const t = useT(text);
  const client = useQueryClient();
  const [now, setNow] = useState(() => Date.now());
  const [pressed, setPressed] = useState(false);
  const retried = useRef(false);
  const autoTried = useRef(false);
  const step: Phase = phase(view, now);
  const b = view.blocker;
  const main = b.fixes[0];
  const setAuto = useMutation({
    mutationFn: (on: boolean) => call("blockers.auto", { repo, id: b.id, on }),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["blockers", repo] }),
  });

  useEffect(() => {
    if (step !== "fixing") return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [step]);

  const press = (i: number) => {
    const fix = b.fixes[i];
    if (!fix) return;
    if (fix.action.kind === "url") {
      void openUrl(fix.action.url);
      return;
    }
    if (fix.action.kind === "copy") {
      void navigator.clipboard.writeText(fix.action.command);
      return;
    }
    setPressed(true);
    onFix(i);
  };

  useEffect(() => {
    if (view.auto && step === "ask" && view.state.kind === "stopped" && main?.action.kind === "open_app" && !autoTried.current) {
      autoTried.current = true;
      setPressed(true);
      onFix(0);
    }
  }, [view.auto, step, view.state.kind, main, onFix]);

  useEffect(() => {
    if (step === "cleared" && pressed && onRetry && !retried.current) {
      retried.current = true;
      onRetry();
    }
  }, [step, pressed, onRetry]);

  const icon = step === "cleared" ? "check" : "settings";
  if (quiet && step === "ask") {
    const fixes = b.fixes.map((f, i) => ({ f, i, choice: quiet.choice?.(f, b) ?? null }));
    const rows = fixes.filter((x) => x.choice);
    const rest = fixes.filter((x) => !x.choice);
    const canAuto = b.probe?.kind === "docker" && view.state.kind !== "missing";
    return (
      <div className={styles.quietGroup}>
        <StateCard
          size="inline"
          icon={quiet.icon}
          tone={quiet.tone?.(b) ?? "neutral"}
          title={b.title.replaceAll("`", "")}
          actions={
            rest.length > 0 || canAuto ? (
              <>
                {rest.map(({ f, i }) => (
                  <Button key={`${f.label}-${i}`} disabled={fixing} title={shows(f.action)} onClick={() => press(i)}>
                    {f.label}
                  </Button>
                ))}
                {canAuto && (
                  <label className={styles.quietAuto}>
                    <input type="checkbox" checked={view.auto} disabled={setAuto.isPending} onChange={(e) => setAuto.mutate(e.target.checked)} />
                    {t("auto")}
                  </label>
                )}
              </>
            ) : undefined
          }
        >
          {b.detail}
        </StateCard>
        {rows.length > 0 && (
          <ul className={styles.choices} aria-label={b.title}>
            {rows.map(({ f, i, choice }) => (
              <li key={`${f.label}-${i}`} className={styles.choice}>
                <Icon name={quiet.icon} size={14} />
                <span className={styles.choiceName} title={choice!.name}>
                  {choice!.name}
                </span>
                <span className={styles.choiceMeta}>{choice!.meta}</span>
                <Button disabled={fixing} aria-label={f.label} title={shows(f.action)} onClick={() => press(i)}>
                  {choice!.action}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </div>
    );
  }
  return (
    <section className={`${styles.card} ${step === "cleared" ? styles.cleared : ""} ${quiet ? styles.quiet : ""}`} aria-label={b.title} role={step === "ask" ? "alert" : "status"}>
      <div className={styles.head}>
        <span className={styles.icon} aria-hidden>
          <Icon name={icon} size={14} />
        </span>
        <span className={styles.text}>
          <h4 className={styles.title}>
            <Words text={step === "cleared" ? clearedTitle(t, view) : b.title} />
          </h4>
          {step !== "cleared" && b.detail && <p className={styles.detail}>{b.detail}</p>}
        </span>
      </div>
      {step === "ask" && (
        <>
          {main && <What fix={main} />}
          <div className={styles.actions}>
            {b.fixes.map((f, i) => (
              <Button key={`${f.label}-${i}`} kind={i === 0 ? "primary" : "secondary"} disabled={fixing} onClick={() => press(i)}>
                {f.label}
              </Button>
            ))}
            <Button kind="ghost" onClick={onHide}>
              {t("notNow")}
            </Button>
          </div>
        </>
      )}
      {step === "fixing" && view.fixing && (
        <>
          <p className={styles.status} role="status">
            <span className={styles.pulse} aria-hidden />
            {t(progressKey(view), { s: seconds(view.fixing.started_ms, now) })}
          </p>
          {!quiet && (
            <p className={styles.runs}>
              <code className={styles.code}>{view.fixing.command}</code>
            </p>
          )}
        </>
      )}
      {(step === "failed" || step === "stuck") && view.fixing && (
        <>
          <p className={styles.status}>{step === "failed" ? t("failed") : t("stuck", { s: seconds(view.fixing.started_ms, now) })}</p>
          {view.fixing.output && (
            <details className={styles.output}>
              <summary>{t("output")}</summary>
              <pre data-selectable>{view.fixing.output}</pre>
            </details>
          )}
          <div className={styles.actions}>
            <Button kind={quiet ? "secondary" : "primary"} disabled={fixing} onClick={() => press(0)}>
              {t("tryAgain")}
            </Button>
            <Button kind="ghost" onClick={onHide}>
              {t("notNow")}
            </Button>
          </div>
        </>
      )}
      {step === "cleared" && onRetry && (
        <div className={styles.actions}>
          {pressed ? (
            <span className={styles.status} role="status">
              {t("runningAgain")}
            </span>
          ) : (
            <Button kind={quiet ? "secondary" : "primary"} icon={<Icon name="reload" size={13} />} onClick={onRetry}>
              {retryLabel ?? t("runAgain")}
            </Button>
          )}
        </div>
      )}
      {b.probe?.kind === "docker" && view.state.kind !== "missing" && step !== "cleared" && (
        <label className={styles.auto}>
          <input type="checkbox" checked={view.auto} disabled={setAuto.isPending} onChange={(e) => setAuto.mutate(e.target.checked)} />
          {t("auto")}
        </label>
      )}
    </section>
  );
}

/**
 * What a failure needs on this Mac, as cards that ask before fixing: Docker off, a simulator shut down, a CLI missing, a port taken.
 * `text` is the failure's output, `needs` what its manifest named, `probes` what to check besides. Nothing renders when nothing is found.
 */
export function BlockerCards({
  repo,
  text: failure = "",
  needs = [],
  probes = [],
  command,
  feature,
  onRetry,
  retryLabel,
  onFound,
  quiet,
}: {
  repo: string;
  text?: string;
  needs?: Blocker[];
  probes?: Probe[];
  /** The journey command of the run that failed, which completes a fix its harness only sketched. */
  command?: string;
  /** The feature whose checks failed, so its folder is looked at too. */
  feature?: string;
  onRetry?: () => void;
  retryLabel?: string;
  /** Told whether a card is showing, so the screen can step its own main button back. */
  onFound?: (showing: boolean) => void;
  quiet?: QuietLook;
}) {
  const client = useQueryClient();
  const [hidden, setHidden] = useState<string[]>([]);
  const key = ["blockers", repo, failure, JSON.stringify(needs), JSON.stringify(probes), command ?? "", feature ?? ""];
  const found = useQuery({
    queryKey: key,
    queryFn: () => call("blockers.find", { repo, text: failure, needs, probes, command, feature }),
    enabled: Boolean(failure.trim() || needs.length || probes.length),
    refetchInterval: (q) => {
      const views = q.state.data ?? [];
      if (views.every((v) => v.cleared)) return false;
      return views.some((v) => v.fixing) ? 1000 : 3000;
    },
  });
  const fix = useMutation({
    mutationFn: ({ blocker, i }: { blocker: Blocker; i: number }) => call("blockers.fix", { repo, blocker, fix: i }),
    onSuccess: (view) => client.setQueryData<BlockerView[]>(key, (old) => old?.map((v) => (v.blocker.id === view.blocker.id ? view : v))),
  });
  const views = (found.data ?? []).filter((v) => !hidden.includes(v.blocker.id));
  const showing = views.some((v) => !v.cleared);
  useEffect(() => onFound?.(showing), [showing, onFound]);
  useEffect(() => () => onFound?.(false), [onFound]);
  if (views.length === 0) return null;
  return (
    <div className={styles.list}>
      {views.map((v) => (
        <Card
          key={v.blocker.id}
          repo={repo}
          view={v}
          fixing={fix.isPending}
          onFix={(i) => fix.mutate({ blocker: v.blocker, i })}
          onHide={() => setHidden((h) => [...h, v.blocker.id])}
          onRetry={onRetry}
          retryLabel={retryLabel}
          quiet={quiet}
        />
      ))}
      {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
    </div>
  );
}
