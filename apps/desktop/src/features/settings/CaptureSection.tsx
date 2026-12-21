import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type CaptureSettings, type RepoInfo } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useState } from "react";
import { useCapture, useSetCapture } from "../../entities/outside";
import { size } from "../../entities/run/storage";
import { useSetAgentHooks } from "../../entities/term-agent";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago } from "../../shared/time";
import styles from "./Settings.module.css";

const text: Dict<
  | "title" | "help" | "collect" | "collectOn" | "collectOff" | "pattern" | "patternMeta" | "patternLabel" | "window" | "windowMeta" | "days" | "hooks" | "hookOn" | "hookOff" | "hookMissing" | "turnOn"
  | "read" | "readMeta" | "commits" | "commitsOne" | "prs" | "prsOne" | "saved" | "savedOne" | "sessions" | "sessionsOne" | "prompts" | "promptsOne" | "reading" | "never" | "again" | "storedTitle" | "stored1" | "stored2" | "stored3" | "stored4" | "storedNow" | "storedNone" | "forget" | "forgetTitle" | "forgetBody" | "loadFailed" | "retry"
> = {
  en: {
    title: "Work outside Threadline · {name}",
    help: "Most work happens elsewhere: Claude Code or Codex in Orca or a plain terminal. With this on, Threadline collects those sessions for this repository and its worktrees, with their commits and pull requests, and groups them into threads by issue key, branch or pull request. They show in All work marked Collected.",
    collect: "Collect work done outside Threadline",
    collectOn: "On for this repository. Turn it off any time; what was collected stays until you delete it.",
    collectOff: "Off. Nothing is collected for this repository.",
    pattern: "Issue key pattern",
    patternMeta: "A regular expression. A key such as NEX-1374 in a branch, commit or pull request title puts them in one thread.",
    patternLabel: "Issue key pattern",
    window: "Read back",
    windowMeta: "How far back git history, pull requests and saved sessions are read.",
    days: "{n} days",
    hooks: "{agent} sessions in any terminal",
    hookOn: "Reporting",
    hookOff: "Its hook isn't in yet, so only commits, pull requests and saved sessions are collected.",
    hookMissing: "Not on this Mac",
    turnOn: "Turn on",
    read: "Collected so far",
    readMeta: "{commits} · {prs} · {sessions} · read {when}",
    commits: "{n} commits",
    commitsOne: "{n} commit",
    prs: "{n} pull requests",
    prsOne: "{n} pull request",
    saved: "{n} saved sessions",
    savedOne: "{n} saved session",
    sessions: "{n} sessions",
    sessionsOne: "{n} session",
    prompts: "{n} prompts",
    promptsOne: "{n} prompt",
    reading: "Reading git history, pull requests and saved sessions…",
    never: "Nothing read yet.",
    again: "Collect again",
    storedTitle: "What is stored",
    stored1: "For each agent session: which agent, the folder and branch, when it started and ended, what you typed (in full), the files it changed and whether it was working, waiting, done or stopped with an error.",
    stored2: "From git and the GitHub CLI: commits of the days above and pull requests with their state.",
    stored3: "Sessions Claude Code and Codex already saved for this folder are read, never changed.",
    stored4: "All of it stays on this Mac, in {dir}. Nothing is uploaded and nothing is written into the repository.",
    storedNow: "{sessions} · {prompts} · {size}",
    storedNone: "Nothing stored yet.",
    forget: "Delete what was collected",
    forgetTitle: "Delete what was collected for {name}?",
    forgetBody: "The sessions and prompts stored for this repository are deleted from this Mac, and sessions saved before now aren't read again. Commits, pull requests and the agents' own session files aren't touched.",
    loadFailed: "Couldn’t read what is collected for this repository.",
    retry: "Try again",
  },
  ko: {
    title: "Threadline 밖 작업 · {name}",
    help: "작업은 대부분 다른 곳에서 해요. Orca나 일반 터미널의 Claude Code·Codex처럼요. 이걸 켜면 이 저장소와 워크트리의 세션을 커밋, PR과 함께 모아 이슈 키·브랜치·PR별 스레드로 묶어요. 전체 작업에 ‘수집됨’으로 보여요.",
    collect: "Threadline 밖에서 한 작업 모으기",
    collectOn: "이 저장소에서 켜져 있어요. 언제든 끌 수 있고, 모은 내용은 지울 때까지 남아요.",
    collectOff: "꺼져 있어요. 이 저장소에서는 아무것도 모으지 않아요.",
    pattern: "이슈 키 패턴",
    patternMeta: "정규식이에요. 브랜치, 커밋, PR 제목에 NEX-1374 같은 키가 있으면 한 스레드로 묶어요.",
    patternLabel: "이슈 키 패턴",
    window: "읽어 올 기간",
    windowMeta: "git 기록, PR, 저장된 세션을 얼마나 과거까지 읽을지 정해요.",
    days: "{n}일",
    hooks: "모든 터미널의 {agent} 세션",
    hookOn: "보고 중",
    hookOff: "훅이 아직 없어서 커밋, PR, 저장된 세션만 모아요.",
    hookMissing: "이 Mac에 없음",
    turnOn: "켜기",
    read: "지금까지 모은 것",
    readMeta: "{commits} · {prs} · {sessions} · {when} 읽음",
    commits: "커밋 {n}",
    commitsOne: "커밋 {n}",
    prs: "PR {n}",
    prsOne: "PR {n}",
    saved: "저장된 세션 {n}",
    savedOne: "저장된 세션 {n}",
    sessions: "세션 {n}",
    sessionsOne: "세션 {n}",
    prompts: "요청 {n}",
    promptsOne: "요청 {n}",
    reading: "git 기록, PR, 저장된 세션을 읽는 중…",
    never: "아직 읽은 것 없음",
    again: "다시 모으기",
    storedTitle: "저장하는 내용",
    stored1: "에이전트 세션마다: 어떤 에이전트인지, 폴더와 브랜치, 시작·종료 시각, 입력한 내용 전체, 바꾼 파일, 작업 중·대기·완료·오류 상태",
    stored2: "git과 GitHub CLI에서: 위 기간의 커밋, PR과 그 상태",
    stored3: "Claude Code와 Codex가 이 폴더에 이미 저장한 세션은 읽기만 하고 바꾸지 않아요.",
    stored4: "모두 이 Mac의 {dir}에만 저장돼요. 어디에도 올리지 않고 저장소에도 쓰지 않아요.",
    storedNow: "{sessions} · {prompts} · {size}",
    storedNone: "아직 저장한 것 없음",
    forget: "모은 내용 지우기",
    forgetTitle: "{name}에서 모은 내용을 지울까요?",
    forgetBody: "이 저장소의 세션과 요청 기록을 이 Mac에서 지우고, 지금까지 저장된 세션은 다시 읽지 않아요. 커밋, PR, 에이전트의 세션 파일은 그대로예요.",
    loadFailed: "이 저장소에서 모은 내용을 읽지 못했어요.",
    retry: "다시 시도",
  },
};

const WINDOWS = [7, 14, 30, 60, 90];

/** Per repository: whether work done outside Threadline is collected, how it is grouped, and exactly what is kept. */
export function CaptureSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const capture = useCapture(repo.path);
  const save = useSetCapture(repo.path);
  const hooks = useSetAgentHooks();
  const put = (view: Awaited<ReturnType<typeof call<"capture.get">>>) => {
    client.setQueryData(keys.collecting(repo.path), view);
    void client.invalidateQueries({ queryKey: keys.threads(repo.path) });
  };
  const again = useMutation({ mutationFn: () => call("capture.collect", { repo: repo.path }), onSuccess: put });
  const forget = useMutation({ mutationFn: () => call("capture.forget", { repo: repo.path }), onSuccess: put, onSettled: () => setAsking(false) });
  const [asking, setAsking] = useState(false);
  const v = capture.data;
  const [draft, setDraft] = useState<string | null>(null);
  const pattern = draft ?? v?.settings.issue_pattern ?? "";
  const set = (patch: Partial<CaptureSettings>) => v && save.mutate({ ...v.settings, ...patch }, { onSuccess: () => setDraft(null) });
  const commitPattern = () => {
    if (v && draft !== null && draft.trim() !== v.settings.issue_pattern) set({ issue_pattern: draft });
    else setDraft(null);
  };
  const on = v?.settings.on ?? false;
  const error = save.error ?? again.error ?? forget.error ?? hooks.error;
  const windows = v && !WINDOWS.includes(v.settings.backfill_days) ? [...WINDOWS, v.settings.backfill_days].sort((a, b) => a - b) : WINDOWS;

  return (
    <section className={styles.section} aria-labelledby="capture-title">
      <h2 id="capture-title" className={styles.sectionTitle}>
        {t("title", { name: repo.name })}
      </h2>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={() => (save.reset(), again.reset(), forget.reset(), hooks.reset())}>{error.message}</Notice>}
      <div className={styles.card}>
        {capture.isPending && <div className={styles.skeleton} aria-hidden />}
        {capture.error && (
          <div className={styles.row}>
            <span className={`${styles.rowText} ${styles.rowBad}`}>{t("loadFailed")}</span>
            <Button onClick={() => void capture.refetch()}>{t("retry")}</Button>
          </div>
        )}
        {v && (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("collect")}</span>
              <span className={styles.rowMetaWrap}>{t(on ? "collectOn" : "collectOff")}</span>
            </span>
            <button role="switch" aria-checked={on} aria-label={t("collect")} disabled={save.isPending} className={on ? styles.switchOn : styles.switch} onClick={() => set({ on: !on })} />
          </div>
        )}
        {v && on && (
          <>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("pattern")}</span>
                <span className={styles.rowMetaWrap}>{t("patternMeta")}</span>
              </span>
              <input
                className={styles.code}
                value={pattern}
                onChange={(e) => setDraft(e.target.value)}
                onBlur={commitPattern}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
                }}
                spellCheck={false}
                aria-label={t("patternLabel")}
              />
            </div>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("window")}</span>
                <span className={styles.rowMetaWrap}>{t("windowMeta")}</span>
              </span>
              <select className={styles.select} value={v.settings.backfill_days} onChange={(e) => set({ backfill_days: Number(e.target.value) })} aria-label={t("window")}>
                {windows.map((n) => (
                  <option key={n} value={n}>
                    {t("days", { n })}
                  </option>
                ))}
              </select>
            </div>
            {v.agents.map((a) => (
              <div key={a.agent} className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.inline}>
                    <span className={styles.rowTitle}>{t("hooks", { agent: a.name })}</span>
                    {a.ready && <Badge tone="ok">{t("hookOn")}</Badge>}
                  </span>
                  {!a.ready && <span className={styles.rowMetaWrap}>{t(a.found ? "hookOff" : "hookMissing")}</span>}
                </span>
                {!a.ready && a.found && (
                  <Button disabled={hooks.isPending} onClick={() => hooks.mutate({ on: true, agents: [a.agent] }, { onSuccess: () => void capture.refetch() })}>
                    {t("turnOn")}
                  </Button>
                )}
              </div>
            ))}
            <div className={styles.row} aria-busy={v.collecting}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("read")}</span>
                <span className={styles.rowMetaWrap}>
                  {v.collecting ? t("reading") : v.collected_ms ? t("readMeta", { commits: t.plural(v.commits, "commitsOne", "commits"), prs: t.plural(v.prs, "prsOne", "prs"), sessions: t.plural(v.transcripts, "savedOne", "saved"), when: ago(v.collected_ms) }) : t("never")}
                </span>
                {v.pr_note && !v.collecting && <span className={styles.rowMetaWrap}>{v.pr_note}</span>}
              </span>
              <Button disabled={v.collecting || again.isPending} onClick={() => again.mutate()}>
                {t("again")}
              </Button>
            </div>
          </>
        )}
        {v && (
          <div className={styles.block}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("storedTitle")}</span>
                <span className={styles.rowMetaWrap}>
                  {v.stored.sessions > 0 ? t("storedNow", { sessions: t.plural(v.stored.sessions, "sessionsOne", "sessions"), prompts: t.plural(v.stored.prompts, "promptsOne", "prompts"), size: size(v.stored.bytes) }) : t("storedNone")}
                </span>
              </span>
              {v.stored.sessions > 0 && (
                <Button onClick={() => setAsking(true)}>
                  {t("forget")}
                </Button>
              )}
            </div>
            <ul className={styles.notes}>
              <li>{t("stored1")}</li>
              <li>{t("stored2")}</li>
              <li>{t("stored3")}</li>
              <li>{t("stored4", { dir: v.stored.dir })}</li>
            </ul>
          </div>
        )}
      </div>
      {asking && (
        <ConfirmDialog title={t("forgetTitle", { name: repo.name })} action={t("forget")} danger busy={forget.isPending} onConfirm={() => forget.mutate()} onClose={() => setAsking(false)}>
          {t("forgetBody")}
        </ConfirmDialog>
      )}
    </section>
  );
}
