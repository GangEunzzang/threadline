import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type CrashPart, type CrashReport, type CrashSource, type Scrubbed } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago } from "../../shared/time";
import styles from "./Settings.module.css";

const text: Dict<
  | "title" | "help" | "none" | "loading" | "daemon" | "app" | "shell" | "contains" | "removed" | "nothingRemoved"
  | "message" | "trace" | "version" | "system" | "paths" | "repos" | "emails" | "tokens" | "pathsOne" | "reposOne" | "emailsOne" | "tokensOne" | "show" | "hide" | "send" | "sendTitle" | "remove" | "dnt" | "showLabel" | "panic" | "error" | "hang"
> = {
  en: {
    title: "Crash reports",
    help: "Kept on this Mac in {folder}. Nothing is sent unless you press Report, which opens a GitHub issue for you to review first.",
    none: "No crash reports.",
    loading: "Loading…",
    daemon: "Background service",
    app: "Window",
    shell: "App",
    contains: "Contains {parts}",
    removed: "Removed {parts}",
    nothingRemoved: "Nothing personal found",
    message: "message",
    trace: "stack trace",
    version: "app version",
    system: "macOS and chip",
    paths: "{n} home paths",
    repos: "{n} repository names",
    emails: "{n} emails",
    tokens: "{n} tokens",
    pathsOne: "1 home path",
    reposOne: "1 repository name",
    emailsOne: "1 email",
    tokensOne: "1 token",
    show: "Show",
    hide: "Hide",
    send: "Report",
    sendTitle: "Open a GitHub issue with this report",
    remove: "Delete",
    dnt: "Reporting is off because DO_NOT_TRACK is set.",
    showLabel: "Show the report that would be sent",
    panic: "Crash",
    error: "Error",
    hang: "Freeze",
  },
  ko: {
    title: "크래시 보고",
    help: "이 Mac의 {folder}에만 남아요. 보고를 누르면 GitHub 이슈 작성 화면이 열리고, 직접 제출해야 보내져요.",
    none: "크래시 보고가 없어요.",
    loading: "불러오는 중…",
    daemon: "백그라운드 서비스",
    app: "창",
    shell: "앱",
    contains: "담긴 내용: {parts}",
    removed: "지운 정보: {parts}",
    nothingRemoved: "지울 개인 정보가 없었어요",
    message: "메시지",
    trace: "스택 트레이스",
    version: "앱 버전",
    system: "macOS·칩",
    paths: "홈 경로 {n}개",
    repos: "저장소 이름 {n}개",
    emails: "이메일 {n}개",
    tokens: "토큰 {n}개",
    pathsOne: "홈 경로 1개",
    reposOne: "저장소 이름 1개",
    emailsOne: "이메일 1개",
    tokensOne: "토큰 1개",
    show: "보기",
    hide: "접기",
    send: "보고",
    sendTitle: "이 보고로 GitHub 이슈 작성",
    remove: "지우기",
    dnt: "보고가 꺼져 있어요. DO_NOT_TRACK이 설정돼 있어요.",
    showLabel: "보낼 내용 보기",
    panic: "크래시",
    error: "오류",
    hang: "멈춤",
  },
};

const PART_KEY: Record<CrashPart, "message" | "trace" | "version" | "system"> = { message: "message", trace: "trace", version: "version", system: "system" };
const SOURCE_KEY: Record<CrashSource, "daemon" | "app" | "shell"> = { daemon: "daemon", app: "app", shell: "shell" };

function Row({ report, onDelete, deleting }: { report: CrashReport; onDelete: () => void; deleting: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const removed = (["paths", "repos", "emails", "tokens"] as (keyof Scrubbed)[]).filter((k) => report.removed[k] > 0).map((k) => t.plural(report.removed[k], `${k}One` as `${typeof k}One`, k));
  return (
    <div className={styles.block}>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle} data-selectable>
            {t(report.kind)}: {report.summary}
          </span>
          <span className={styles.rowMeta}>
            {t(SOURCE_KEY[report.source])} · {ago(report.at_ms)} · {t("contains", { parts: report.contains.map((p) => t(PART_KEY[p])).join(", ") })}
          </span>
          <span className={styles.rowMeta}>{removed.length > 0 ? t("removed", { parts: removed.join(", ") }) : t("nothingRemoved")}</span>
        </span>
        <Button kind="ghost" aria-expanded={open} aria-label={t("showLabel")} onClick={() => setOpen(!open)}>
          {open ? t("hide") : t("show")}
        </Button>
        {report.issue_url && (
          <Button title={t("sendTitle")} onClick={() => void openUrl(report.issue_url!)}>
            {t("send")}
          </Button>
        )}
        <Button kind="ghost" disabled={deleting} onClick={onDelete}>
          {t("remove")}
        </Button>
      </div>
      {open && (
        <pre className={styles.report} data-selectable>
          {report.body}
        </pre>
      )}
    </div>
  );
}

export function CrashReports() {
  const t = useT(text);
  const client = useQueryClient();
  const list = useQuery({ queryKey: keys.crashes, queryFn: () => call("crash.list") });
  const remove = useMutation({ mutationFn: (id: string) => call("crash.delete", { id }), onSettled: () => void client.invalidateQueries({ queryKey: keys.crashes }) });
  const reports = list.data?.reports ?? [];
  return (
    <>
      <div className={styles.sectionHead}>
        <h3 className={styles.subTitle}>{t("title")}</h3>
      </div>
      {list.data && <p className={styles.help}>{t("help", { folder: list.data.folder })}</p>}
      {list.data && !list.data.can_send && <p className={styles.help}>{t("dnt")}</p>}
      {(list.error || remove.error) && <Notice onDismiss={() => remove.reset()}>{(list.error ?? remove.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        {list.isPending && <p className={styles.none}>{t("loading")}</p>}
        {list.isSuccess && reports.length === 0 && <p className={styles.none}>{t("none")}</p>}
        {reports.map((r) => (
          <Row key={r.id} report={r} deleting={remove.isPending && remove.variables === r.id} onDelete={() => remove.mutate(r.id)} />
        ))}
      </div>
    </>
  );
}
