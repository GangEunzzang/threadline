import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useStartPreview, usePreview, useStopProcess } from "./api";
import styles from "./Tools.module.css";

export function PreviewPanel({ repo, feature, onSetup }: { repo: string; feature: FeatureView; onSetup: () => void }) {
  const preview = usePreview(repo, feature.id);
  const start = useStartPreview(repo, feature.id);
  const stop = useStopProcess(repo, feature.id, "preview");
  const [reload, setReload] = useState(0);
  const [showLog, setShowLog] = useState(false);
  const v = preview.data;
  const running = !!v?.process?.running;

  if (v && !v.configured) {
    return (
      <div className={styles.panel}>
        <div className={styles.emptyCard}>
          <h2 className={styles.title}>Set up a preview</h2>
          <p className={styles.sub}>Add the command that starts your app (for example <code>npm run dev</code>) and its address in Repository setup. Threadline runs it in this feature’s folder, so you see the agent’s changes.</p>
          <Button kind="primary" onClick={onSetup}>
            Open Repository setup
          </Button>
        </div>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>Preview</h2>
          <span className={styles.sub}>
            {running ? "Running" : "Stopped"} · <code>{v?.command}</code>
          </span>
        </div>
        {running && (
          <>
            <Button kind="ghost" onClick={() => setShowLog(!showLog)}>
              {showLog ? "Hide log" : "Log"}
            </Button>
            <Button kind="ghost" onClick={() => setReload((n) => n + 1)}>
              Reload
            </Button>
            <Button kind="ghost" onClick={() => v && void openUrl(v.url)}>
              Open in browser
            </Button>
            <Button icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate()}>
              Stop
            </Button>
          </>
        )}
        {!running && (
          <Button kind="primary" onClick={() => start.mutate()} disabled={start.isPending || !v}>
            Start preview
          </Button>
        )}
      </div>
      {start.error && <Notice onDismiss={() => start.reset()}>{start.error.message}</Notice>}
      {v?.process && !running && v.process.output && (
        <pre className={styles.pre} data-selectable>
          {v.process.output.slice(-4000)}
        </pre>
      )}
      {running && showLog && (
        <pre className={`${styles.pre} ${styles.log}`} data-selectable>
          {v?.process?.output.slice(-4000)}
        </pre>
      )}
      {running && v && !v.ready && (
        <p className={styles.empty} role="status">
          Starting… waiting for {v.url} to answer.
        </p>
      )}
      {running && v?.ready && <iframe key={reload} className={styles.frame} src={v.url} title={`Preview of ${feature.title}`} />}
      {!running && !v?.process && <p className={styles.empty}>Runs your app from {feature.last_run ? "this feature’s branch" : "the repository"} at {v?.url}.</p>}
    </div>
  );
}
