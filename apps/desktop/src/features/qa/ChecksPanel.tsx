import type { FeatureView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useMemo, useState } from "react";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { CriteriaList, needOf } from "../../entities/feature";
import { BlockerCards } from "../../entities/blocker";
import { shortPaths } from "../../entities/source";
import { useT, type Dict } from "../../shared/i18n";
import { useAskForFix, useRunChecks, useSuggestedChecks, useVerify, useVerifySpec } from "./api";
import styles from "./Checks.module.css";
import { fixPrompt } from "./fixPrompt";
import { ScreenChecks } from "./ScreenChecks";

const text: Dict<
  | "command" | "runAgain" | "runChecks" | "formHelp" | "runBefore" | "runAfter" | "lastResult" | "passed" | "failed"
  | "stale" | "output" | "noOutput" | "askFix" | "fixHelp" | "specCheck" | "specHelp" | "checking" | "checkAgain"
  | "verified" | "byHand" | "byHandHelp" | "markVerified" | "empty" | "emptyTitle" | "stillWorking" | "stillWorkingTitle"
  | "specRun" | "cause" | "showOutput" | "hideOutput" | "linesOne" | "lines" | "earlier" | "earlierOne"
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
    noOutput: "The command printed nothing.",
    cause: "Where it failed",
    showOutput: "Show output",
    hideOutput: "Hide output",
    linesOne: "{n} line",
    lines: "{n} lines",
    earlierOne: "Show {n} earlier line",
    earlier: "Show {n} earlier lines",
    specRun: "Run the check",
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
    emptyTitle: "Nothing to check yet",
    empty: "Checks run after the agent changes something. You can run tests, a build, or any command that exits.",
    stillWorkingTitle: "The agent is still working",
    stillWorking: "Run the checks when it finishes.",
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
    noOutput: "명령이 아무것도 출력하지 않았어요.",
    cause: "실패한 곳",
    showOutput: "출력 보기",
    hideOutput: "출력 접기",
    linesOne: "{n}줄",
    lines: "{n}줄",
    earlierOne: "앞의 {n}줄 보기",
    earlier: "앞의 {n}줄 보기",
    specRun: "점검 시작",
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
    emptyTitle: "아직 점검할 변경이 없어요",
    empty: "에이전트가 무언가를 바꾸면 점검할 수 있어요. 테스트, 빌드, 끝나는 명령이면 무엇이든 돼요.",
    stillWorkingTitle: "에이전트 작업 중",
    stillWorking: "작업이 끝나면 점검을 실행하세요.",
  },
};

function CommandForm({ repo, feature, initial }: { repo: string; feature: FeatureView; initial: string }) {
  const t = useT(text);
  const next = needOf(feature)?.tab === "checks" ? needOf(feature) : null;
  const [command, setCommand] = useState(initial);
  const run = useRunChecks(repo, feature.id);
  const checks = feature.checks;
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
            autoFocus={!initial}
            spellCheck={false}
            autoComplete="off"
            disabled={checks?.running}
          />
          <Button type="submit" kind={next?.kind === "decide" ? "primary" : "secondary"} disabled={!command.trim() || checks?.running || run.isPending}>
            {checks && !checks.stale ? t("runAgain") : t("runChecks")}
          </Button>
        </div>
        <p className={styles.help}>{t("formHelp")}</p>
      </form>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
    </>
  );
}

const TAIL = 24;
const CAUSE = /(^E\s+\S.*$)|(\b[\w.]*(Error|Exception)\b:.*$)|(^FAILED\b.*$)|(\berror\b[:\s].*$)|(^\s*✗.*$)|(^not ok\b.*$)/i;

/** The line of a failed run that says what went wrong: the last one that names an error. */
function causeOf(lines: string[]): string | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i] ?? "";
    if (CAUSE.test(line)) return line.replace(/^E\s+/, "").trim();
  }
  return null;
}

/** A run's output behind a fold, the end of it first: it grows in place and never scrolls inside the page. */
function Output({ lines, startOpen }: { lines: string[]; startOpen: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(startOpen);
  const [all, setAll] = useState(false);
  const hidden = all || lines.length <= TAIL + 6 ? 0 : lines.length - TAIL;
  return (
    <div className={styles.outputBox}>
      <button className={styles.outputToggle} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={styles.chevron}>
          <Icon name="down" size={12} />
        </span>
        {open ? t("hideOutput") : t("showOutput")}
        <span className={styles.outputCount}>{t.plural(lines.length, "linesOne", "lines")}</span>
      </button>
      {open && hidden > 0 && (
        <button className={styles.outputMore} onClick={() => setAll(true)}>
          {t.plural(hidden, "earlierOne", "earlier")}
        </button>
      )}
      {open && (
        <pre className={styles.output} data-selectable tabIndex={0} aria-label={t("output")}>
          {lines.slice(hidden).join("\n")}
        </pre>
      )}
    </div>
  );
}

function Result({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const next = needOf(feature)?.tab === "checks" ? needOf(feature) : null;
  const checks = feature.checks;
  const fix = useAskForFix(repo, feature.id);
  const again = useRunChecks(repo, feature.id);
  const roots = useMemo(() => [feature.last_run?.worktree, repo], [feature.last_run?.worktree, repo]);
  const output = checks?.output ?? "";
  const lines = useMemo(() => (output ? shortPaths(output.replace(/\s+$/, ""), roots).split("\n") : []), [output, roots]);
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
  const cause = ok ? null : causeOf(lines);
  return (
    <section className={styles.result} aria-label={t("lastResult")}>
      <div className={`${styles.verdict} ${ok ? styles.pass : styles.fail}`}>
        <Icon name={ok ? "check" : "x"} size={13} />
        <span className={styles.verdictText}>{ok ? t("passed") : t("failed")}</span>
        <code className={styles.command} title={checks.command}>
          {checks.command}
        </code>
        <span className={styles.meta}>
          {duration(checks.duration_ms)} · {ago(checks.at_ms)}
        </span>
      </div>
      {checks.stale && <p className={styles.stale}>{t("stale")}</p>}
      {!ok && !checks.stale && <BlockerCards repo={repo} text={checks.output} feature={feature.id} onRetry={() => again.mutate(checks.command)} />}
      {cause && (
        <p className={styles.cause}>
          <span className={styles.causeLabel}>{t("cause")}</span>
          <code className={styles.causeText} data-selectable title={cause}>
            {cause}
          </code>
        </p>
      )}
      {!ok && !checks.stale && (
        <div className={styles.actions}>
          <Button kind={next?.kind === "failed" ? "primary" : "secondary"} icon={<Icon name="agents" size={13} />} disabled={fix.isPending} onClick={() => fix.mutate(fixPrompt(checks.command, checks.output))}>
            {t("askFix")}
          </Button>
          <span className={styles.help}>{t("fixHelp")}</span>
        </div>
      )}
      {lines.length > 0 ? <Output key={checks.at_ms} lines={lines} startOpen={!ok && !cause} /> : <p className={styles.help}>{t("noOutput")}</p>}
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
          {running ? t("checking") : feature.progress?.purpose === "verify" ? t("checkAgain") : t("specRun")}
        </Button>
      </div>
      <CriteriaList feature={feature} expects="verify" />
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
      <Button icon={<Icon name="check" size={13} />} onClick={() => verify.mutate(undefined)} disabled={verify.isPending || feature.checks?.running}>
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
      <div className={styles.panel}>
        <StateCard icon="check" title={t("emptyTitle")}>
          {t("empty")}
        </StateCard>
      </div>
    );
  }
  if (run.running) {
    return (
      <div className={styles.panel}>
        <StateCard icon="agents" title={t("stillWorkingTitle")} role="status">
          {t("stillWorking")}
        </StateCard>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {suggestion.isSuccess && <CommandForm repo={repo} feature={feature} initial={suggestion.data ?? ""} />}
      <Result repo={repo} feature={feature} />
      <Verify repo={repo} feature={feature} />
      <ScreenChecks repo={repo} feature={feature} />
      <Verify2 repo={repo} feature={feature} />
    </div>
  );
}
