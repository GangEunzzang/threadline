import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { CriteriaList } from "../../entities/feature";
import { BlockerCards } from "../../entities/blocker";
import { FeatureScreensPanel } from "../../entities/map";
import { useT, type Dict } from "../../shared/i18n";
import { useAskForFix, useRunChecks, useSuggestedChecks, useVerify, useVerifySpec } from "./api";
import styles from "./Checks.module.css";
import { fixPrompt } from "./fixPrompt";
import { ScreenChecks } from "./ScreenChecks";

const text: Dict<
  | "command" | "runAgain" | "runChecks" | "formHelp" | "runBefore" | "runAfter" | "lastResult" | "passed" | "failed"
  | "stale" | "output" | "noOutput" | "askFix" | "fixHelp" | "specCheck" | "specHelp" | "checking" | "checkAgain"
  | "verified" | "byHand" | "byHandHelp" | "markVerified" | "empty" | "stillWorking"
> = {
  en: {
    command: "Command",
    runAgain: "Run again",
    runChecks: "Run checks",
    formHelp: "Runs in the feature’s folder, on its branch. Use a command that exits, not a server or watcher.",
    runBefore: "Running ",
    runAfter: "…",
    lastResult: "Last result",
    passed: "Passed",
    failed: "Failed",
    stale: "The code changed after this run. Run the checks again to check the latest changes.",
    output: "Output",
    noOutput: "No output.",
    askFix: "Ask the agent to fix it",
    fixHelp: "Sends the command and its output to the agent.",
    specCheck: "Check against the spec",
    specHelp: "The agent goes through each “Done when” item, reading the code and running it where useful. It doesn’t change files.",
    checking: "Checking…",
    checkAgain: "Check again",
    verified: "You marked these changes as verified.",
    byHand: "Checked it by hand?",
    byHandHelp: "If you tried the feature yourself and it works, mark it as verified to move on to Ship.",
    markVerified: "Mark as verified",
    empty: "Checks run after the agent changes something. You can run tests, a build, or any command that exits.",
    stillWorking: "The agent is still working. Run the checks when it finishes.",
  },
  ko: {
    command: "명령",
    runAgain: "다시 실행",
    runChecks: "점검 실행",
    formHelp: "기능 폴더의 브랜치에서 실행해요. 서버나 감시 모드 말고, 끝나는 명령을 쓰세요.",
    runBefore: "",
    runAfter: " 실행 중…",
    lastResult: "최근 결과",
    passed: "통과",
    failed: "실패",
    stale: "이 실행 뒤에 코드가 바뀌었어요. 최신 변경을 보려면 점검을 다시 실행하세요.",
    output: "출력",
    noOutput: "출력이 없어요.",
    askFix: "에이전트에게 고쳐 달라고 하기",
    fixHelp: "명령과 출력을 에이전트에게 보내요.",
    specCheck: "스펙대로 됐는지 점검",
    specHelp: "에이전트가 완료 조건을 하나씩 보며 코드를 읽고, 필요하면 실행해 봐요. 파일은 고치지 않아요.",
    checking: "점검 중…",
    checkAgain: "다시 점검",
    verified: "이 변경을 확인했다고 표시했어요.",
    byHand: "직접 확인했나요?",
    byHandHelp: "직접 써 보고 잘 되면, 확인했다고 표시하고 출시로 넘어가세요.",
    markVerified: "확인 완료로 표시",
    empty: "에이전트가 무언가를 바꾸면 점검할 수 있어요. 테스트, 빌드, 끝나는 명령이면 무엇이든 돼요.",
    stillWorking: "에이전트가 아직 작업 중이에요. 끝나면 점검을 실행하세요.",
  },
};

function CommandForm({ repo, feature, initial }: { repo: string; feature: FeatureView; initial: string }) {
  const t = useT(text);
  const [command, setCommand] = useState(initial);
  const run = useRunChecks(repo, feature.id);
  const checks = feature.checks;
  const failed = checks && !checks.running && checks.ok === false && !checks.stale;
  const submit = () => {
    if (command.trim() && !run.isPending) run.mutate(command);
  };
  return (
    <>
      <form
        className={styles.form}
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <label className={styles.label} htmlFor="checks-command">
          {t("command")}
        </label>
        <div className={styles.row}>
          <input
            id="checks-command"
            className={styles.input}
            value={command}
            onChange={(e) => setCommand(e.target.value)}
            placeholder="npm test"
            spellCheck={false}
            autoComplete="off"
            disabled={checks?.running}
          />
          <Button type="submit" kind={failed ? "secondary" : "primary"} disabled={!command.trim() || checks?.running || run.isPending}>
            {checks && !checks.stale ? t("runAgain") : t("runChecks")}
          </Button>
        </div>
        <p className={styles.help}>{t("formHelp")}</p>
      </form>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
    </>
  );
}

function Result({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const checks = feature.checks;
  const fix = useAskForFix(repo, feature.id);
  const again = useRunChecks(repo, feature.id);
  const [blocked, setBlocked] = useState(false);
  if (!checks) return null;
  if (checks.running) {
    return (
      <div className={styles.running} role="status">
        <span className={styles.pulse} />
        {t("runBefore")}
        <code>{checks.command}</code>
        {t("runAfter")}
      </div>
    );
  }
  const ok = checks.ok === true;
  return (
    <section className={styles.result} aria-label={t("lastResult")}>
      <div className={`${styles.verdict} ${ok ? styles.pass : styles.fail}`}>
        <Icon name={ok ? "check" : "x"} size={13} />
        <span className={styles.verdictText}>{ok ? t("passed") : t("failed")}</span>
        <span className={styles.meta}>
          {checks.command} · {duration(checks.duration_ms)} · {ago(checks.at_ms)}
        </span>
      </div>
      {checks.stale && <p className={styles.stale}>{t("stale")}</p>}
      {!ok && !checks.stale && <BlockerCards repo={repo} text={checks.output} onRetry={() => again.mutate(checks.command)} onFound={setBlocked} />}
      {checks.output ? (
        <pre className={styles.output} data-selectable tabIndex={0} aria-label={t("output")}>
          {checks.output}
        </pre>
      ) : (
        <p className={styles.help}>{t("noOutput")}</p>
      )}
      {!ok && !checks.stale && (
        <div className={styles.actions}>
          <Button kind={blocked ? "secondary" : "primary"} icon={<Icon name="agents" size={13} />} disabled={fix.isPending} onClick={() => fix.mutate(fixPrompt(checks.command, checks.output))}>
            {t("askFix")}
          </Button>
          <span className={styles.help}>{t("fixHelp")}</span>
        </div>
      )}
      {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
    </section>
  );
}

function Verify2({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const verify = useVerifySpec(repo, feature.id);
  if (feature.criteria.length === 0) return null;
  const running = feature.last_run?.running;
  return (
    <section className={styles.spec} aria-label={t("specCheck")}>
      <div className={styles.specHead}>
        <div>
          <p className={styles.manualTitle}>{t("specCheck")}</p>
          <p className={styles.help}>{t("specHelp")}</p>
        </div>
        <Button icon={<Icon name="agents" size={13} />} disabled={verify.isPending || running} onClick={() => verify.mutate(undefined)}>
          {running ? t("checking") : feature.progress?.purpose === "verify" ? t("checkAgain") : t("specCheck")}
        </Button>
      </div>
      <CriteriaList feature={feature} only="verify" />
      {verify.error && <Notice onDismiss={() => verify.reset()}>{verify.error.message}</Notice>}
    </section>
  );
}

function Verify({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const verify = useVerify(repo, feature.id);
  if (feature.qa_verified) {
    return (
      <p className={styles.verified}>
        <Icon name="check" size={12} />
        {t("verified")}
      </p>
    );
  }
  return (
    <div className={styles.manual}>
      <div>
        <p className={styles.manualTitle}>{t("byHand")}</p>
        <p className={styles.help}>{t("byHandHelp")}</p>
      </div>
      <Button kind="ghost" onClick={() => verify.mutate(undefined)} disabled={verify.isPending || feature.checks?.running}>
        {t("markVerified")}
      </Button>
      {verify.error && <Notice onDismiss={() => verify.reset()}>{verify.error.message}</Notice>}
    </div>
  );
}

export function ChecksPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const suggestion = useSuggestedChecks(repo, feature.id);
  const run = feature.last_run;
  if (!run || feature.files.length === 0) {
    return (
      <div className={styles.empty}>
        <Icon name="check" size={20} color="var(--tl-muted)" />
        <p>{t("empty")}</p>
      </div>
    );
  }
  if (run.running) {
    return (
      <div className={styles.empty}>
        <p>{t("stillWorking")}</p>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {suggestion.isSuccess && <CommandForm repo={repo} feature={feature} initial={suggestion.data ?? ""} />}
      <Result repo={repo} feature={feature} />
      <FeatureScreensPanel repo={repo} feature={feature.id} embedded />
      <ScreenChecks repo={repo} feature={feature} />
      <Verify2 repo={repo} feature={feature} />
      <Verify repo={repo} feature={feature} />
    </div>
  );
}
