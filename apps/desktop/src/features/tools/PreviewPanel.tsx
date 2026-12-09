import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState } from "react";
import { elementLabel, useComposerRefs, type ElementRef } from "../../shared/composerRefs";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useStartPreview, usePreview, useStopProcess } from "./api";
import { crop, cropRect, readPicked, shotSize, type Picked } from "./pick";
import styles from "./Tools.module.css";

const text: Dict<
  | "setupTitle" | "setupBefore" | "setupAfter" | "openSetup" | "preview" | "running" | "stopped" | "hideLog" | "log"
  | "reload" | "openBrowser" | "stop" | "start" | "waiting" | "frameTitle" | "runsFromBranch" | "runsFromRepo"
  | "pick" | "picking" | "pickHint" | "capturing" | "added" | "noShot" | "noPicker"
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
    pick: "Pick an element",
    picking: "Stop picking",
    pickHint: "Click an element in the preview to talk about it. Esc to stop.",
    capturing: "Capturing {label}…",
    added: "Added to the chat: {label}",
    noShot: "Added {label} to the chat without a screenshot: {error}",
    noPicker: "Picking needs a preview address that starts with http:// or https://.",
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
    pick: "요소 고르기",
    picking: "고르기 그만",
    pickHint: "미리보기에서 얘기할 요소를 누르세요. Esc로 그만두기.",
    capturing: "{label} 캡처하는 중…",
    added: "채팅에 넣었어요: {label}",
    noShot: "스크린샷 없이 {label}을 채팅에 넣었어요: {error}",
    noPicker: "요소 고르기는 http:// 또는 https:// 미리보기 주소에서 돼요.",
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
  const frame = useRef<HTMLIFrameElement>(null);
  const [picking, setPicking] = useState(false);
  const [pickNote, setPickNote] = useState<{ tone: "info" | "error"; text: string } | null>(null);
  const addRef = useComposerRefs((s) => s.add);
  const src = v?.picker ?? v?.url ?? "";
  const pickerOrigin = v?.picker ? new URL(v.picker).origin : null;

  const woke = useRef(false);
  useEffect(() => {
    if (!v?.asleep || running || woke.current) return;
    woke.current = true;
    start.mutate();
  }, [v?.asleep, running, start]);

  const tell = (on: boolean) => {
    if (pickerOrigin) frame.current?.contentWindow?.postMessage({ threadline: "pick", on }, pickerOrigin);
  };

  const onPicked = async (p: Picked) => {
    const label = elementLabel({ selector: p.selector, tag: p.tag, text: p.text } as ElementRef);
    setPicking(false);
    setPickNote({ tone: "info", text: t("capturing", { label }) });
    const url = pickerOrigin && v ? p.url.replace(pickerOrigin, new URL(v.url).origin) : p.url;
    const ref: ElementRef = { kind: "element", id: `el-${Date.now()}`, selector: p.selector, tag: p.tag, text: p.text, box: p.box, viewport: p.viewport, url, shot: null };
    const freshShot = async () => {
      const size = shotSize(p);
      const full = await call("preview.pick_shot", { repo, id: feature.id, url, width: size.width, height: size.height });
      return crop(full, cropRect(p, { width: size.width, height: size.height }));
    };
    try {
      const cut = p.png ?? (await freshShot());
      ref.shot = await call("preview.save_pick", { repo, id: feature.id, png_base64: cut });
      setPickNote({ tone: "info", text: t("added", { label }) });
    } catch (e) {
      setPickNote({ tone: "error", text: t("noShot", { label, error: e instanceof Error ? e.message : String(e) }) });
    }
    addRef(feature.id, ref);
    document.getElementById("composer")?.focus();
  };

  useEffect(() => {
    const listen = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const data = e.data as { threadline?: string } | null;
      if (data?.threadline === "pick-cancel") setPicking(false);
      else if (data?.threadline === "ready" && picking) tell(true);
      else {
        const p = readPicked(e.data);
        if (p) void onPicked(p);
      }
    };
    window.addEventListener("message", listen);
    return () => window.removeEventListener("message", listen);
  });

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
            {v?.ready && (
              <Button
                kind={picking ? "primary" : "secondary"}
                aria-pressed={picking}
                disabled={!v.picker}
                title={v.picker ? undefined : t("noPicker")}
                icon={<Icon name="search" size={12} />}
                onClick={() => {
                  tell(!picking);
                  setPicking(!picking);
                  setPickNote(null);
                }}
              >
                {picking ? t("picking") : t("pick")}
              </Button>
            )}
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
      {picking && (
        <p className={styles.pickHint} role="status">
          {t("pickHint")}
        </p>
      )}
      {pickNote && (
        <Notice tone={pickNote.tone} onDismiss={() => setPickNote(null)}>
          {pickNote.text}
        </Notice>
      )}
      {running && v?.ready && (
        <iframe ref={frame} key={reload} className={`${styles.frame} ${picking ? styles.framePicking : ""}`} src={src} title={t("frameTitle", { title: feature.title })} />
      )}
      {!running && !v?.process && <p className={styles.empty}>{t(feature.last_run ? "runsFromBranch" : "runsFromRepo", { url: v?.url ?? "" })}</p>}
    </div>
  );
}
