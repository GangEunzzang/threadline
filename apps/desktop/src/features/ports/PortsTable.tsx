import type { PortConflict, PortItem, PortStarter } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useStopPort } from "./api";
import { address, conflictShape, partyName, rowKey, spansRepos, uptime } from "./model";
import styles from "./Ports.module.css";

const text: Dict<
  | PortStarter | "port" | "address" | "process" | "startedBy" | "pid" | "up" | "everyInterface" | "thisMacOnly" | "openPane" | "openBrowser" | "copy" | "copied" | "stop"
  | "stopTitle" | "stopBody" | "stopOwner" | "stopFor" | "bothListen" | "refused" | "previewSet" | "more" | "folderTitle" | "startedWith"
> = {
  en: {
    agent: "Agent run",
    agent_pane: "Agent terminal",
    terminal: "Terminal",
    preview: "Preview",
    command: "Command",
    journey: "Journey run",
    folder: "Feature folder",
    port: "Port",
    address: "Address",
    process: "Process",
    startedBy: "Started by",
    pid: "PID",
    up: "Up",
    everyInterface: "Listens on every network interface",
    thisMacOnly: "Listens on this Mac only",
    openPane: "Open {url} in the Browser pane",
    openBrowser: "Open {url} in your browser",
    copy: "Copy {url}",
    copied: "Copied",
    stop: "Stop {process} on port {port}",
    stopTitle: "Stop {process} on port {port}?",
    stopBody: "{process} (pid {pid}) is listening on port {port}. It will be asked to quit, and ended if it doesn’t.",
    stopOwner: "It is the feature’s {what}, which stops with it.",
    stopFor: "Started for {feature}.",
    bothListen: "{a} and {b} both listen on port {port}, on different addresses. localhost may reach either one.",
    refused: "{b} couldn’t start on port {port}: {a} is listening on it.",
    previewSet: "{b}’s preview is set to port {port}, where {a} is listening, so it shows {a}’s app.",
    more: " {n} more want it too.",
    folderTitle: "Runs in the feature’s folder; what started it has ended or was outside Threadline",
    startedWith: "{kind} · {label}",
  },
  ko: {
    agent: "에이전트 실행",
    agent_pane: "에이전트 터미널",
    terminal: "터미널",
    preview: "미리보기",
    command: "명령",
    journey: "여정 실행",
    folder: "기능 폴더",
    port: "포트",
    address: "주소",
    process: "프로세스",
    startedBy: "시작한 곳",
    pid: "PID",
    up: "가동",
    everyInterface: "모든 네트워크 인터페이스에서 수신",
    thisMacOnly: "이 Mac에서만 수신",
    openPane: "{url} 브라우저 패널에서 열기",
    openBrowser: "{url} 내 브라우저에서 열기",
    copy: "{url} 복사",
    copied: "복사됨",
    stop: "{port}번 포트의 {process} 중지",
    stopTitle: "{port}번 포트의 {process} 중지?",
    stopBody: "{process}(pid {pid})이(가) {port}번 포트에서 수신 중 · 종료를 요청하고, 응답이 없으면 강제 종료",
    stopOwner: "이 기능의 {what}이며 함께 중지돼요.",
    stopFor: "{feature}에서 시작됨",
    bothListen: "{a}와(과) {b}이(가) 서로 다른 주소로 {port}번 포트에서 수신 중 · localhost는 어느 쪽으로든 연결될 수 있음",
    refused: "{b}이(가) {port}번 포트에서 시작하지 못함 · {a}이(가) 수신 중",
    previewSet: "{b}의 미리보기 주소가 {port}번 포트인데 {a}이(가) 수신 중 · {a}의 앱이 표시됨",
    more: " 그 외 {n}개 기능도 사용하려 함",
    folderTitle: "기능 폴더에서 실행 중 · 시작한 프로세스가 끝났거나 Threadline 밖에서 시작됨",
    startedWith: "{kind} · {label}",
  },
};

/** One quiet line per port two features want. */
export function Conflicts({ conflicts }: { conflicts: PortConflict[] }) {
  const t = useT(text);
  const lines = conflicts.flatMap((c) => {
    const shape = conflictShape(c);
    if (!shape) return [];
    const repos = spansRepos(c);
    const vars = { a: partyName(shape.holder, repos), b: partyName(shape.other, repos), port: c.port };
    const line = t(shape.kind === "both" ? "bothListen" : shape.kind === "refused" ? "refused" : "previewSet", vars);
    return [{ port: c.port, line: shape.more > 0 ? line + t("more", { n: shape.more }) : line }];
  });
  if (lines.length === 0) return null;
  return (
    <ul className={styles.conflicts}>
      {lines.map((l) => (
        <li key={l.port} className={styles.conflict} role="status">
          <span className={styles.conflictDot} aria-hidden />
          <span>{l.line}</span>
        </li>
      ))}
    </ul>
  );
}

export function PortsHead() {
  const t = useT(text);
  return (
    <div className={styles.head} aria-hidden>
      <span className={styles.port}>{t("port")}</span>
      <span className={styles.address}>{t("address")}</span>
      <span className={styles.process}>{t("process")}</span>
      <span className={styles.by}>{t("startedBy")}</span>
      <span className={styles.pid}>{t("pid")}</span>
      <span className={styles.up}>{t("up")}</span>
      <span className={styles.actions} />
    </div>
  );
}

/** The rows of one feature. `onOpenPane` is given where the feature's Browser pane is at hand. */
export function PortRows({ items, onOpenPane }: { items: PortItem[]; onOpenPane?: (item: PortItem) => void }) {
  const t = useT(text);
  const stop = useStopPort();
  const [stopping, setStopping] = useState<PortItem | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(null), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = (i: PortItem) => {
    void navigator.clipboard.writeText(i.url).then(() => setCopied(rowKey(i)), () => undefined);
  };
  return (
    <>
      {stop.error && <Notice onDismiss={() => stop.reset()}>{stop.error.message}</Notice>}
      {items.map((i) => {
        const key = rowKey(i);
        const by = t(i.started_by);
        return (
          <div key={key} className={styles.row} data-port={i.port}>
            <span className={styles.port}>{i.port}</span>
            <span className={styles.address} title={i.host === "*" ? t("everyInterface") : t("thisMacOnly")}>
              {address(i)}
            </span>
            <span className={styles.process} title={i.command || i.process}>
              {i.command || i.process}
            </span>
            <span className={styles.by} title={i.started_by === "folder" ? t("folderTitle") : i.starter ? t("startedWith", { kind: by, label: i.starter }) : by}>
              {by}
            </span>
            <span className={styles.pid}>{i.pid}</span>
            <span className={styles.up}>{uptime(i.uptime_s)}</span>
            <span className={styles.actions}>
              {onOpenPane && (
                <button className={styles.act} aria-label={t("openPane", { url: i.url })} title={t("openPane", { url: i.url })} onClick={() => onOpenPane(i)}>
                  <Icon name="pointer" size={14} />
                </button>
              )}
              <button className={styles.act} aria-label={t("openBrowser", { url: i.url })} title={t("openBrowser", { url: i.url })} onClick={() => void openUrl(i.url)}>
                <Icon name="popOut" size={14} />
              </button>
              <button className={styles.act} aria-label={t("copy", { url: i.url })} title={copied === key ? t("copied") : t("copy", { url: i.url })} onClick={() => copy(i)}>
                <Icon name={copied === key ? "check" : "copy"} size={14} />
              </button>
              <button className={styles.act} aria-label={t("stop", { process: i.process, port: i.port })} title={t("stop", { process: i.process, port: i.port })} onClick={() => setStopping(i)}>
                <Icon name="stop" size={12} />
              </button>
            </span>
          </div>
        );
      })}
      {stopping && (
        <ConfirmDialog
          title={t("stopTitle", { process: stopping.process, port: stopping.port })}
          action={t("stop", { process: stopping.process, port: stopping.port })}
          danger
          busy={stop.isPending}
          onClose={() => setStopping(null)}
          onConfirm={() => {
            stop.mutate(stopping);
            setStopping(null);
          }}
        >
          <p className={styles.confirmLine}>{t("stopBody", { process: stopping.process, pid: stopping.pid, port: stopping.port })}</p>
          <p className={styles.confirmLine}>
            {stopping.owner ? t("stopOwner", { what: t(stopping.started_by).toLowerCase() }) : ""} {stopping.feature ? t("stopFor", { feature: stopping.title ? `${stopping.feature} · ${stopping.title}` : stopping.feature }) : ""}
          </p>
          <code className={styles.confirmCommand}>{stopping.command}</code>
        </ConfirmDialog>
      )}
    </>
  );
}

export function PortsSkeleton() {
  return (
    <>
      {[0, 1].map((i) => (
        <div key={i} className={styles.row} aria-hidden>
          <span className={`${styles.bar} ${styles.barShort}`} />
          <span className={styles.bar} />
        </div>
      ))}
    </>
  );
}
