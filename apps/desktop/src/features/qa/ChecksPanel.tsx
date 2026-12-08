import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { ago, duration } from "../../shared/time";
import { CriteriaList } from "../../entities/feature";
import { useAskForFix, useRunChecks, useSuggestedChecks, useVerify, useVerifySpec } from "./api";
import styles from "./Checks.module.css";
import { fixPrompt } from "./fixPrompt";

function CommandForm({ repo, feature, initial }: { repo: string; feature: FeatureView; initial: string }) {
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
          Command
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
            {checks && !checks.stale ? "Run again" : "Run checks"}
          </Button>
        </div>
        <p className={styles.help}>Runs in the feature’s folder, on its branch. Use a command that exits, not a server or watcher.</p>
      </form>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
    </>
  );
}

function Result({ repo, feature }: { repo: string; feature: FeatureView }) {
  const checks = feature.checks;
  const fix = useAskForFix(repo, feature.id);
  if (!checks) return null;
  if (checks.running) {
    return (
      <div className={styles.running} role="status">
        <span className={styles.pulse} />
        Running <code>{checks.command}</code>…
      </div>
    );
  }
  const ok = checks.ok === true;
  return (
    <section className={styles.result} aria-label="Last result">
      <div className={`${styles.verdict} ${ok ? styles.pass : styles.fail}`}>
        <Icon name={ok ? "check" : "x"} size={13} />
        <span className={styles.verdictText}>{ok ? "Passed" : "Failed"}</span>
        <span className={styles.meta}>
          {checks.command} · {duration(checks.duration_ms)} · {ago(checks.at_ms)}
        </span>
      </div>
      {checks.stale && <p className={styles.stale}>The code changed after this run. Run the checks again to check the latest changes.</p>}
      {checks.output ? (
        <pre className={styles.output} data-selectable tabIndex={0} aria-label="Output">
          {checks.output}
        </pre>
      ) : (
        <p className={styles.help}>No output.</p>
      )}
      {!ok && !checks.stale && (
        <div className={styles.actions}>
          <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={fix.isPending} onClick={() => fix.mutate(fixPrompt(checks.command, checks.output))}>
            Ask the agent to fix it
          </Button>
          <span className={styles.help}>Sends the command and its output to the agent.</span>
        </div>
      )}
      {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
    </section>
  );
}

function Verify2({ repo, feature }: { repo: string; feature: FeatureView }) {
  const verify = useVerifySpec(repo, feature.id);
  if (feature.criteria.length === 0) return null;
  const running = feature.last_run?.running;
  return (
    <section className={styles.spec} aria-label="Check against the spec">
      <div className={styles.specHead}>
        <div>
          <p className={styles.manualTitle}>Check against the spec</p>
          <p className={styles.help}>The agent goes through each “Done when” item, reading the code and running it where useful. It doesn’t change files.</p>
        </div>
        <Button icon={<Icon name="agents" size={13} />} disabled={verify.isPending || running} onClick={() => verify.mutate(undefined)}>
          {running ? "Checking…" : feature.progress?.purpose === "verify" ? "Check again" : "Check against the spec"}
        </Button>
      </div>
      <CriteriaList feature={feature} only="verify" />
      {verify.error && <Notice onDismiss={() => verify.reset()}>{verify.error.message}</Notice>}
    </section>
  );
}

function Verify({ repo, feature }: { repo: string; feature: FeatureView }) {
  const verify = useVerify(repo, feature.id);
  if (feature.qa_verified) {
    return (
      <p className={styles.verified}>
        <Icon name="check" size={12} />
        You marked these changes as verified.
      </p>
    );
  }
  return (
    <div className={styles.manual}>
      <div>
        <p className={styles.manualTitle}>Checked it by hand?</p>
        <p className={styles.help}>If you tried the feature yourself and it works, mark it as verified to move on to Ship.</p>
      </div>
      <Button kind="ghost" onClick={() => verify.mutate(undefined)} disabled={verify.isPending || feature.checks?.running}>
        Mark as verified
      </Button>
      {verify.error && <Notice onDismiss={() => verify.reset()}>{verify.error.message}</Notice>}
    </div>
  );
}

export function ChecksPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const suggestion = useSuggestedChecks(repo, feature.id);
  const run = feature.last_run;
  if (!run || feature.files.length === 0) {
    return (
      <div className={styles.empty}>
        <Icon name="check" size={20} color="var(--tl-muted)" />
        <p>Checks run after the agent changes something. You can run tests, a build, or any command that exits.</p>
      </div>
    );
  }
  if (run.running) {
    return (
      <div className={styles.empty}>
        <p>The agent is still working. Run the checks when it finishes.</p>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      {suggestion.isSuccess && <CommandForm repo={repo} feature={feature} initial={suggestion.data ?? ""} />}
      <Result repo={repo} feature={feature} />
      <Verify2 repo={repo} feature={feature} />
      <Verify repo={repo} feature={feature} />
    </div>
  );
}
