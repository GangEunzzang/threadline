import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useLayoutEffect, useRef } from "react";
import { Notice } from "../../shared/Notice";
import { useDraft } from "../../shared/useDraft";
import { useOpenTerminal, useProcess, useRunCommand, useStopProcess } from "./api";
import styles from "./Tools.module.css";

export function TerminalPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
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
  const where = feature.last_run ? `${feature.last_run.branch} folder` : "the repository";

  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>Terminal</h2>
          <span className={styles.sub}>Runs in {where}.</span>
        </div>
        <Button onClick={() => openTerm.mutate(false)}>Open in Terminal</Button>
        {feature.last_run?.session_id && (
          <Button onClick={() => openTerm.mutate(true)} title="Opens Terminal with this agent session, so you can keep talking to it there">
            Continue this chat in Terminal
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
        <input className={styles.cmd} value={command} onChange={(e) => setCommand(e.target.value)} placeholder="npm test" aria-label="Command" spellCheck={false} autoCorrect="off" autoCapitalize="off" />
        {p?.running ? (
          <Button type="button" icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate()}>
            Stop
          </Button>
        ) : (
          <Button type="submit" kind="primary" disabled={!command.trim() || run.isPending}>
            Run
          </Button>
        )}
      </form>
      {(run.error || openTerm.error) && <Notice onDismiss={() => (run.reset(), openTerm.reset())}>{(run.error ?? openTerm.error)?.message ?? ""}</Notice>}
      {p ? (
        <div className={styles.output}>
          <div className={styles.outputHead}>
            <code>$ {p.command}</code>
            <span className={p.running ? styles.running : p.exit_code === 0 ? styles.ok : styles.bad}>{p.running ? "Running…" : `Exited with ${p.exit_code ?? "?"}`}</span>
          </div>
          <pre ref={out} className={styles.pre} data-selectable>
            {p.output || (p.running ? "" : "No output.")}
          </pre>
        </div>
      ) : (
        <p className={styles.empty}>Run tests, start a dev server or check git here. The output stays while you switch tabs.</p>
      )}
    </div>
  );
}
