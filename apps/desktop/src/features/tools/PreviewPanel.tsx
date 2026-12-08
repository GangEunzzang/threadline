import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useStartPreview, usePreview, useStopProcess } from "./api";
import styles from "./Tools.module.css";

const text: Dict<
  | "setupTitle" | "setupBefore" | "setupAfter" | "openSetup" | "preview" | "running" | "stopped" | "hideLog" | "log"
  | "reload" | "openBrowser" | "stop" | "start" | "waiting" | "frameTitle" | "runsFromBranch" | "runsFromRepo"
> = {
  en: {
    setupTitle: "Set up a preview",
    setupBefore: "Add the command that starts your app (for example ",
    setupAfter: ") and its address in Repository setup. Threadline runs it in this feature’s folder, so you see the agent’s changes.",
    openSetup: "Open Repository setup",
    preview: "Preview",
    running: "Running",
    stopped: "Stopped",
    hideLog: "Hide log",
    log: "Log",
    reload: "Reload",
    openBrowser: "Open in browser",
    stop: "Stop",
    start: "Start preview",
    waiting: "Starting… waiting for {url} to answer.",
    frameTitle: "Preview of {title}",
    runsFromBranch: "Runs your app from this feature’s branch at {url}.",
    runsFromRepo: "Runs your app from the repository at {url}.",
  },
  ko: {
    setupTitle: "미리보기 설정",
    setupBefore: "저장소 설정에 앱을 띄우는 명령(예: ",
    setupAfter: ")과 주소를 넣어 주세요. Threadline이 이 기능 폴더에서 실행하니, 에이전트가 바꾼 결과를 바로 볼 수 있어요.",
    openSetup: "저장소 설정 열기",
    preview: "미리보기",
    running: "실행 중",
    stopped: "멈춤",
    hideLog: "로그 숨기기",
    log: "로그",
    reload: "새로고침",
    openBrowser: "브라우저에서 열기",
    stop: "중지",
    start: "미리보기 시작",
    waiting: "시작하는 중… {url} 응답을 기다리고 있어요.",
    frameTitle: "{title} 미리보기",
    runsFromBranch: "이 기능의 브랜치에서 앱을 {url}로 띄워요.",
    runsFromRepo: "저장소에서 앱을 {url}로 띄워요.",
  },
};

export function PreviewPanel({ repo, feature, onSetup }: { repo: string; feature: FeatureView; onSetup: () => void }) {
  const t = useT(text);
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
          <h2 className={styles.title}>{t("setupTitle")}</h2>
          <p className={styles.sub}>
            {t("setupBefore")}
            <code>npm run dev</code>
            {t("setupAfter")}
          </p>
          <Button kind="primary" onClick={onSetup}>
            {t("openSetup")}
          </Button>
        </div>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>{t("preview")}</h2>
          <span className={styles.sub}>
            {running ? t("running") : t("stopped")} · <code>{v?.command}</code>
          </span>
        </div>
        {running && (
          <>
            <Button kind="ghost" onClick={() => setShowLog(!showLog)}>
              {showLog ? t("hideLog") : t("log")}
            </Button>
            <Button kind="ghost" onClick={() => setReload((n) => n + 1)}>
              {t("reload")}
            </Button>
            <Button kind="ghost" onClick={() => v && void openUrl(v.url)}>
              {t("openBrowser")}
            </Button>
            <Button icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate()}>
              {t("stop")}
            </Button>
          </>
        )}
        {!running && (
          <Button kind="primary" onClick={() => start.mutate()} disabled={start.isPending || !v}>
            {t("start")}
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
          {t("waiting", { url: v.url })}
        </p>
      )}
      {running && v?.ready && <iframe key={reload} className={styles.frame} src={v.url} title={t("frameTitle", { title: feature.title })} />}
      {!running && !v?.process && <p className={styles.empty}>{t(feature.last_run ? "runsFromBranch" : "runsFromRepo", { url: v?.url ?? "" })}</p>}
    </div>
  );
}
