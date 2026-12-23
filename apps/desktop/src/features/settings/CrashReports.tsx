import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type CrashPart, type CrashReport, type CrashSource, type Scrubbed } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { ago } from "../../shared/time";
import { CappedList, Path } from "../../shared/ui";
import { freezeOf, groupCrashes, type CrashGroup } from "./crashGroups";
import { SectionTitle } from "./SectionTitle";
import styles from "./Settings.module.css";

const text: Dict<
  | "title" | "help" | "none" | "daemon" | "app" | "shell" | "contains" | "removed" | "nothingRemoved"
  | "times" | "last" | "longest" | "froze" | "frozeFor" | "reloaded" | "clear" | "clearTitle" | "clearBody" | "clearLabel" | "each" | "count" | "countOne" | "where"
  | "stopped_daemon" | "stopped_shell" | "stopped_app" | "erred_daemon" | "erred_shell" | "erred_app" | "technical" | "showTechnical"
  | "message" | "trace" | "version" | "system" | "paths" | "repos" | "emails" | "tokens" | "pathsOne" | "reposOne" | "emailsOne" | "tokensOne" | "show" | "hide" | "send" | "sendTitle" | "remove" | "dnt" | "showLabel" | "panic" | "error" | "hang"
> = {
  en: {
    title: "Crash reports",
    stopped_daemon: "The background service stopped",
    stopped_shell: "The app stopped",
    stopped_app: "The window stopped",
    erred_daemon: "The background service hit an error",
    erred_shell: "The app hit an error",
    erred_app: "The window hit an error",
    technical: "Technical detail",
    showTechnical: "Show the technical detail",
    help: "Kept on this Mac only. Nothing is sent unless you press Report, which opens a GitHub issue for you to review first.",
    where: "Folder",
    times: "{n} times",
    last: "last {when}",
    longest: "longest {n} s",
    froze: "The window stopped responding",
    frozeFor: "The window stopped responding for {n} s",
    reloaded: "The window stopped responding and was reloaded after {n} s",
    clear: "Clear all",
    clearTitle: "Delete all {n} reports?",
    clearBody: "Every crash, error and freeze report kept on this Mac is deleted. Nothing was sent anywhere, and this can’t be undone.",
    clearLabel: "Delete these {n} reports",
    each: "Each time",
    count: "{n} reports",
    countOne: "1 report",
    none: "No crash reports.",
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
    stopped_daemon: "백그라운드 서비스가 멈췄어요",
    stopped_shell: "앱이 멈췄어요",
    stopped_app: "창이 멈췄어요",
    erred_daemon: "백그라운드 서비스에서 오류가 났어요",
    erred_shell: "앱에서 오류가 났어요",
    erred_app: "창에서 오류가 났어요",
    technical: "기술 정보",
    showTechnical: "기술 정보 보기",
    title: "크래시 보고",
    help: "이 Mac에만 남아요. 보고를 누르면 GitHub 이슈 작성 화면이 열리고, 직접 제출해야 보내져요.",
    where: "폴더",
    times: "{n}회",
    last: "마지막 {when}",
    longest: "가장 길게 {n}초",
    froze: "창이 응답하지 않았어요",
    frozeFor: "창이 {n}초 동안 응답하지 않았어요",
    reloaded: "창이 응답하지 않아 {n}초 뒤 다시 불러왔어요",
    clear: "모두 지우기",
    clearTitle: "보고 {n}건을 모두 지울까요?",
    clearBody: "이 Mac에 남아 있는 크래시, 오류, 멈춤 보고를 모두 지워요. 어디로도 보낸 적이 없고, 지우면 되돌릴 수 없어요.",
    clearLabel: "이 보고 {n}건 지우기",
    each: "발생할 때마다",
    count: "보고 {n}건",
    countOne: "보고 1건",
    none: "크래시 보고가 없어요.",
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

const SHOWN = 8;

type Tx = ReturnType<typeof useT<keyof (typeof text)["en"]>>;

/** What happened, in the interface language. The program's own message is never the title: it is quoted under it. */
function summaryOf(report: CrashReport, t: Tx): string {
  const freeze = report.kind === "hang" ? freezeOf(report.summary) : null;
  if (!freeze) return t(`${report.kind === "error" ? "erred" : "stopped"}_${report.source}`);
  if (freeze.secs === null) return t("froze");
  return t(freeze.reloaded ? "reloaded" : "frozeFor", { n: freeze.secs });
}

/** The program's own words, as quoted material: one folded line that opens in place. */
function Technical({ text: quoted }: { text: string }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.quote}>
      <button type="button" className={styles.quoteHead} aria-expanded={open} aria-label={t("showTechnical")} onClick={() => setOpen(!open)}>
        <span className={styles.quoteChevron} data-open={open || undefined}>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.quoteLabel}>{t("technical")}</span>
      </button>
      {open && (
        <pre className={styles.quoteBody} data-selectable>
          {quoted}
        </pre>
      )}
    </div>
  );
}

function Group({ group, onDelete, deleting }: { group: CrashGroup; onDelete: (ids: string[]) => void; deleting: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const report = group.latest;
  const many = group.reports.length > 1;
  const removed = (["paths", "repos", "emails", "tokens"] as (keyof Scrubbed)[]).filter((k) => report.removed[k] > 0).map((k) => t.plural(report.removed[k], `${k}One` as `${typeof k}One`, k));
  const freeze = report.kind === "hang" && freezeOf(report.summary);
  const title = many && freeze ? t("froze") : summaryOf(report, t);
  const facts = [t(SOURCE_KEY[report.source]), many ? t("times", { n: group.reports.length }) : null, many ? t("last", { when: ago(report.at_ms) }) : ago(report.at_ms), many && group.longest !== null ? t("longest", { n: group.longest }) : null].filter(Boolean);
  return (
    <div className={styles.block} data-crash-group={group.key}>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle} data-crash-title>
            {title}
          </span>
          <span className={styles.rowMeta}>{facts.join(" · ")}</span>
        </span>
        <Button kind="ghost" aria-expanded={open} aria-label={t("showLabel")} onClick={() => setOpen(!open)}>
          {open ? t("hide") : t("show")}
        </Button>
        {report.issue_url && (
          <Button title={t("sendTitle")} onClick={() => void openUrl(report.issue_url!)}>
            {t("send")}
          </Button>
        )}
        <Button kind="ghost" disabled={deleting} aria-label={many ? t("clearLabel", { n: group.reports.length }) : undefined} onClick={() => onDelete(group.reports.map((r) => r.id))}>
          {t("remove")}
        </Button>
      </div>
      {!freeze && <Technical text={report.summary} />}
      {open && (
        <div className={styles.crashOpen}>
          <p className={styles.help}>{t("contains", { parts: report.contains.map((p) => t(PART_KEY[p])).join(", ") })}</p>
          <p className={styles.help}>{removed.length > 0 ? t("removed", { parts: removed.join(", ") }) : t("nothingRemoved")}</p>
          <pre className={styles.report} data-selectable>
            {report.body}
          </pre>
          {many && (
            <>
              <p className={styles.subTitle}>{t("each")}</p>
              <CappedList
                items={group.reports}
                limit={5}
                step={20}
                className={styles.crashTimes}
                render={(r) => (
                  <li key={r.id} className={styles.crashTime}>
                    <span className={freezeOf(r.summary) ? undefined : styles.mono}>{freezeOf(r.summary) ? summaryOf(r, t) : r.summary}</span>
                    <span className={styles.rowMeta}>{ago(r.at_ms)}</span>
                  </li>
                )}
              />
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** Settings → Diagnostics: crashes, errors and freezes kept on this Mac, the same report shown once with a count. */
export function CrashReports() {
  const t = useT(text);
  const client = useQueryClient();
  const list = useQuery({ queryKey: keys.crashes, queryFn: () => call("crash.list") });
  const remove = useMutation({
    mutationFn: async (ids: string[]) => {
      for (const id of ids) await call("crash.delete", { id });
    },
    onSettled: () => void client.invalidateQueries({ queryKey: keys.crashes }),
  });
  const clear = useMutation({ mutationFn: () => call("crash.clear"), onSettled: () => void client.invalidateQueries({ queryKey: keys.crashes }) });
  const [asking, setAsking] = useState(false);
  const reports = list.data?.reports;
  const groups = useMemo(() => groupCrashes(reports ?? []), [reports]);
  const total = reports?.length ?? 0;
  return (
    <section className={styles.section} aria-label={t("title")}>
      <SectionTitle
        aside={
          total > 0 && (
            <span className={styles.inline}>
              <span className={styles.rowMeta} role="status">
                {t.plural(total, "countOne", "count")}
              </span>
              <Button disabled={clear.isPending} onClick={() => setAsking(true)}>
                {t("clear")}
              </Button>
            </span>
          )
        }
      >
        {t("title")}
      </SectionTitle>
      {(list.error || remove.error || clear.error) && <Notice onDismiss={() => (remove.reset(), clear.reset())}>{(list.error ?? remove.error ?? clear.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        {list.isPending && <div className={styles.skeleton} aria-hidden />}
        {list.isSuccess && total === 0 && <p className={styles.none}>{t("none")}</p>}
        <CappedList items={groups} limit={SHOWN} as="div" label={t("title")} render={(g) => <Group key={g.key} group={g} deleting={remove.isPending} onDelete={(ids) => remove.mutate(ids)} />} />
      </div>
      <p className={styles.help}>
        {t("help")}
        {list.data && !list.data.can_send && ` ${t("dnt")}`}
      </p>
      {list.data && (
        <p className={styles.where}>
          <span>{t("where")}</span>
          <Path value={list.data.folder} />
        </p>
      )}
      {asking && (
        <ConfirmDialog title={t("clearTitle", { n: total })} action={t("clear")} danger busy={clear.isPending} onConfirm={() => clear.mutate(undefined, { onSuccess: () => setAsking(false) })} onClose={() => setAsking(false)}>
          {t("clearBody")}
        </ConfirmDialog>
      )}
    </section>
  );
}
