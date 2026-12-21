import type { CiCheck, CiSent, LogExcerpt, PrWatch } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Ci.module.css";
import { useCiText } from "./CiMark";
import { useCiDetail, useSendCi } from "./api";

const text: Dict<
  | "label" | "open" | "s_pass" | "s_fail" | "s_pending" | "s_skipped" | "log" | "showPassed" | "showPassedOne" | "hidePassed" | "lastLines" | "failedTests" | "reading" | "noLog" | "logMissing"
  | "sendHelp" | "send" | "sending" | "copy" | "copied" | "sentFeature" | "sentTerminal" | "sentCopy" | "sendAgain" | "logOf"
> = {
  en: {
    label: "Checks on #{n}",
    open: "Open",
    s_pass: "Passed",
    s_fail: "Failed",
    s_pending: "Running",
    s_skipped: "Skipped",
    log: "Log",
    showPassed: "Show {n} that passed or were skipped",
    showPassedOne: "Show {n} that passed or was skipped",
    hidePassed: "Hide the ones that passed",
    lastLines: "last {shown} of {total} lines",
    failedTests: "Failed tests",
    reading: "Reading the failing job’s log…",
    noLog: "This check has no log Threadline can read. Open it for details.",
    logMissing: "A log couldn’t be read: {why}",
    sendHelp: "The failing step, the failed tests and these lines go to the session working on this branch, so it fixes from the remote log instead of rerunning the suite.",
    send: "Send to the session",
    sending: "Sending…",
    copy: "Copy prompt",
    copied: "Copied",
    sentFeature: "Sent to {feature}’s agent.",
    sentTerminal: "Typed into {agent} in {feature}’s terminal.",
    sentCopy: "No session of this branch runs in Threadline, so the prompt was copied. Paste it there; `threadline ci {n}` prints the same log.",
    sendAgain: "Send again",
    logOf: "Log of {job}",
  },
  ko: {
    label: "#{n} 점검",
    open: "열기",
    s_pass: "통과",
    s_fail: "실패",
    s_pending: "실행 중",
    s_skipped: "건너뜀",
    log: "로그",
    showPassed: "통과·건너뜀 {n}개 보기",
    showPassedOne: "통과·건너뜀 {n}개 보기",
    hidePassed: "통과한 점검 숨기기",
    lastLines: "{total}줄 중 마지막 {shown}줄",
    failedTests: "실패한 테스트",
    reading: "실패한 작업의 로그를 읽는 중…",
    noLog: "Threadline이 읽을 수 있는 로그가 없는 점검이에요. 열어서 확인해 주세요.",
    logMissing: "로그를 읽지 못했어요: {why}",
    sendHelp: "실패한 단계, 실패한 테스트, 이 로그를 이 브랜치의 세션에 보내요. 로컬에서 전체를 다시 돌리지 않고 원격 로그로 고칠 수 있어요.",
    send: "세션에 보내기",
    sending: "보내는 중…",
    copy: "프롬프트 복사",
    copied: "복사됨",
    sentFeature: "{feature}의 에이전트에게 보냈어요.",
    sentTerminal: "{feature} 터미널의 {agent}에 입력했어요.",
    sentCopy: "이 브랜치의 세션이 Threadline에서 돌고 있지 않아 프롬프트를 복사했어요. 그 세션에 붙여 넣으세요. `threadline ci {n}`도 같은 로그를 보여 줘요.",
    sendAgain: "다시 보내기",
    logOf: "{job} 로그",
  },
};

const ICON = { fail: "x", pass: "check", pending: "clock", skipped: "minus" } as const;

function CheckRow({ check, step }: { check: CiCheck; step?: string | null }) {
  const t = useT(text);
  return (
    <li className={styles.check}>
      <span className={`${styles.checkIcon} ${styles[`icon_${check.state}`] ?? ""}`}>
        <Icon name={ICON[check.state]} size={12} />
      </span>
      <span className={styles.checkName} title={check.name}>
        {check.name}
      </span>
      <span className={styles.checkState}>{t(`s_${check.state}`)}</span>
      <span className={styles.checkNote} title={step ?? check.summary ?? ""}>
        {step ?? (check.state === "fail" ? check.summary : "") ?? ""}
      </span>
      {check.url && (
        <a className={styles.link} href={check.url} target="_blank" rel="noreferrer" aria-label={`${t("log")}: ${check.name}`}>
          {t("log")}
          <Icon name="popOut" size={11} />
        </a>
      )}
    </li>
  );
}

function Log({ log }: { log: LogExcerpt }) {
  const t = useT(text);
  return (
    <>
      <div className={styles.logHead}>
        <span className={styles.logJob}>{log.job}</span>
        {log.step && (
          <span className={styles.logStep} title={log.step}>
            {log.step}
          </span>
        )}
        <span className={styles.logCount}>{t("lastLines", { shown: log.lines.length, total: log.total_lines })}</span>
      </div>
      {log.tests.length > 0 && (
        <ul className={styles.tests} aria-label={t("failedTests")}>
          {log.tests.map((name) => (
            <li key={name} className={styles.test} title={name}>
              <span className={`${styles.dot} ${styles.dot_failed}`} aria-hidden />
              <span className={styles.testName}>{name}</span>
            </li>
          ))}
        </ul>
      )}
      {log.lines.length > 0 && (
        <pre className={styles.lines} tabIndex={0} aria-label={t("logOf", { job: log.job })}>
          {log.lines.join("\n")}
        </pre>
      )}
    </>
  );
}

function sentText(t: ReturnType<typeof useT<keyof (typeof text)["en"]>>, sent: CiSent, n: number): string {
  if (sent.how === "feature") return t("sentFeature", { feature: sent.feature ?? "" });
  if (sent.how === "terminal") return t("sentTerminal", { feature: sent.feature ?? "", agent: agentName(sent.agent ?? "") });
  return t("sentCopy", { n });
}

/** One pull request's checks: the failing and running ones, what the failing job's log says, and a way to send that to the session that can fix it. */
export function PrChecks({ repo, pr }: { repo: string; pr: PrWatch }) {
  const t = useT(text);
  const words = useCiText();
  const [all, setAll] = useState(false);
  const [copied, setCopied] = useState(false);
  const failed = pr.state === "failed";
  const detail = useCiDetail(repo, pr, failed);
  const send = useSendCi(repo);
  const quiet = pr.checks.filter((c) => c.state === "pass" || c.state === "skipped");
  const loud = pr.checks.filter((c) => c.state === "fail" || c.state === "pending");
  const shown = all || loud.length === 0 ? pr.checks : loud;
  const logs = detail.data?.logs ?? [];
  const stepOf = (name: string) => logs.find((l) => l.job === name)?.step;
  const prompt = detail.data?.prompt ?? "";
  const copy = (value: string) => void navigator.clipboard?.writeText(value).then(() => setCopied(true), () => undefined);
  const deliver = () =>
    send.mutate(pr.number, {
      onSuccess: (sent) => {
        if (sent.how === "copy") copy(sent.prompt);
      },
    });
  const unread = failed && detail.data && logs.length === 0 && !detail.data.log_note;
  return (
    <div className={styles.card} role="group" aria-label={t("label", { n: pr.number })}>
      <div className={styles.head}>
        <span className={styles.headState}>
          <span className={`${styles.dot} ${styles[`dot_${pr.state}`] ?? ""}`} aria-hidden />
          {words(pr, false)}
        </span>
        <span className={styles.headTitle}>
          <span className={styles.number}>#{pr.number}</span>
          <span className={styles.title} title={pr.title}>
            {pr.title}
          </span>
        </span>
        <span className={`${styles.meta} ${styles.sha}`} title={pr.head}>
          {pr.head.slice(0, 8)}
        </span>
        <a className={styles.link} href={pr.url} target="_blank" rel="noreferrer">
          {t("open")}
          <Icon name="popOut" size={11} />
        </a>
      </div>
      {shown.length > 0 && (
        <ul className={styles.checks}>
          {shown.map((c) => (
            <CheckRow key={c.name} check={c} step={c.state === "fail" ? stepOf(c.name) : null} />
          ))}
        </ul>
      )}
      {loud.length > 0 && quiet.length > 0 && (
        <button className={styles.more} onClick={() => setAll((v) => !v)} aria-expanded={all}>
          {all ? t("hidePassed") : t.plural(quiet.length, "showPassedOne", "showPassed")}
        </button>
      )}
      {failed && (
        <div className={styles.log} aria-busy={detail.isPending}>
          {detail.isPending && (
            <>
              <div className={styles.skeleton} />
              <p className={styles.note}>{t("reading")}</p>
            </>
          )}
          {detail.error && <Notice>{detail.error.message}</Notice>}
          {logs.map((log) => (
            <Log key={log.job} log={log} />
          ))}
          {detail.data?.log_note && <p className={styles.note}>{t("logMissing", { why: detail.data.log_note })}</p>}
          {unread && <p className={styles.note}>{t("noLog")}</p>}
        </div>
      )}
      {failed && prompt && (
        <div className={styles.actions}>
          {send.data ? (
            <span className={`${styles.actionsText} ${styles.sent}`} role="status">
              <span className={styles.sentIcon}>
                <Icon name="check" size={12} />
              </span>
              {sentText(t, send.data, pr.number)}
            </span>
          ) : (
            <span className={styles.actionsText}>{t("sendHelp")}</span>
          )}
          <Button kind="ghost" icon={<Icon name="copy" size={14} />} onClick={() => copy(prompt)}>
            {copied ? t("copied") : t("copy")}
          </Button>
          <Button icon={<Icon name="send" size={14} />} disabled={send.isPending} onClick={deliver}>
            {send.isPending ? t("sending") : send.data ? t("sendAgain") : t("send")}
          </Button>
        </div>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
    </div>
  );
}
