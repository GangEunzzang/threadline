import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useLayoutEffect, useRef } from "react";
import { Notice } from "../../shared/Notice";
import { useDraft } from "../../shared/useDraft";
import { useT, type Dict } from "../../shared/i18n";
import { useOpenTerminal, useProcess, useRunCommand, useStopProcess } from "./api";
import styles from "./Tools.module.css";

const text: Dict<
  | "terminal" | "runsInFolder" | "runsInRepo" | "openTerminal" | "continueTitle" | "continue" | "command" | "stop" | "run"
  | "running" | "exited" | "noOutput" | "empty"
> = {
  en: {
    terminal: "Terminal",
    runsInFolder: "Runs in {branch} folder.",
    runsInRepo: "Runs in the repository.",
    openTerminal: "Open in Terminal",
    continueTitle: "Opens Terminal with this agent session, so you can keep talking to it there",
    continue: "Continue this chat in Terminal",
    command: "Command",
    stop: "Stop",
    run: "Run",
    running: "Running…",
    exited: "Exited with {code}",
    noOutput: "No output.",
    empty: "Run tests, start a dev server or check git here. The output stays while you switch tabs.",
  },
  ko: {
    terminal: "터미널",
    runsInFolder: "{branch} 기능 폴더에서 실행해요.",
    runsInRepo: "저장소에서 실행해요.",
    openTerminal: "터미널에서 열기",
    continueTitle: "이 에이전트 세션으로 터미널을 열어, 거기서 대화를 이어 갈 수 있어요",
    continue: "터미널에서 대화 이어 가기",
    command: "명령",
    stop: "중지",
    run: "실행",
    running: "실행 중…",
    exited: "종료 코드 {code}",
    noOutput: "출력이 없어요.",
    empty: "여기서 테스트를 돌리거나 개발 서버를 띄우거나 git을 확인해요. 탭을 바꿔도 출력은 남아 있어요.",
  },
};

export function TerminalPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const proc = useProcess(repo, feature.id, "terminal");
  const run = useRunCommand(repo, feature.id);
  const stop = useStopProcess(repo, feature.id, "terminal");
  const openTerm = useOpenTerminal(repo, feature.id);
  const [command, setCommand, clear] = useDraft(`term:${repo}:${feature.id}`);
  const out = useRef<HTMLPreElement>(null);
  const p = proc.data;
  useLayoutEffect(() => {
    if (out.current) out.current.scrollTop = out.current.scrollHeight;
  }, [p?.output]);

  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>{t("terminal")}</h2>
          <span className={styles.sub}>{feature.last_run ? t("runsInFolder", { branch: feature.last_run.branch }) : t("runsInRepo")}</span>
        </div>
        <Button onClick={() => openTerm.mutate(false)}>{t("openTerminal")}</Button>
        {feature.last_run?.session_id && (
          <Button onClick={() => openTerm.mutate(true)} title={t("continueTitle")}>
            {t("continue")}
          </Button>
        )}
      </div>
      <form
        className={styles.prompt}
        onSubmit={(e) => {
          e.preventDefault();
          if (command.trim()) run.mutate(command, { onSuccess: () => clear() });
        }}
      >
        <span className={styles.dollar} aria-hidden>
          $
        </span>
        <input className={styles.cmd} value={command} onChange={(e) => setCommand(e.target.value)} placeholder="npm test" aria-label={t("command")} spellCheck={false} autoCorrect="off" autoCapitalize="off" />
        {p?.running ? (
          <Button type="button" icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate()}>
            {t("stop")}
          </Button>
        ) : (
          <Button type="submit" kind="primary" disabled={!command.trim() || run.isPending}>
            {t("run")}
          </Button>
        )}
      </form>
      {(run.error || openTerm.error) && <Notice onDismiss={() => (run.reset(), openTerm.reset())}>{(run.error ?? openTerm.error)?.message ?? ""}</Notice>}
      {p ? (
        <div className={styles.output}>
          <div className={styles.outputHead}>
            <code>$ {p.command}</code>
            <span className={p.running ? styles.running : p.exit_code === 0 ? styles.ok : styles.bad}>{p.running ? t("running") : t("exited", { code: p.exit_code ?? "?" })}</span>
          </div>
          <pre ref={out} className={styles.pre} data-selectable>
            {p.output || (p.running ? "" : t("noOutput"))}
          </pre>
        </div>
      ) : (
        <p className={styles.empty}>{t("empty")}</p>
      )}
    </div>
  );
}
