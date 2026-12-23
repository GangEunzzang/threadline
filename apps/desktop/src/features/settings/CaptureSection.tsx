import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type CaptureSettings, type RepoInfo } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useState } from "react";
import { storedParts, useCapture, useSetCapture } from "../../entities/outside";
import { size } from "../../entities/run/storage";
import { planAgentHooks, useHookConsent, useHookTrust, useSetAgentHooks } from "../../entities/term-agent";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago } from "../../shared/time";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";
import { Path } from "../../shared/ui";

const text: Dict<
  | "title" | "help" | "collect" | "collectOn" | "collectOff" | "pattern" | "patternMeta" | "patternLabel" | "prefixes" | "prefixesMeta" | "prefixesAny" | "why" | "whyOne" | "without" | "window" | "windowMeta" | "days" | "hooks" | "hookOn" | "hookOff" | "hookUntrusted" | "hookMissing" | "turnOn"
  | "copyFolder" | "read" | "readMeta" | "commits" | "commitsOne" | "prs" | "prsOne" | "saved" | "savedOne" | "sessions" | "sessionsOne" | "prompts" | "promptsOne" | "reading" | "never" | "again" | "storedTitle" | "stored1" | "stored2" | "stored3" | "stored4" | "storedNow" | "storedNone" | "forget" | "forgetTitle" | "forgetBody" | "loadFailed" | "retry"
> = {
  en: {
    title: "Work outside Threadline",
    help: "Most work happens elsewhere: Claude Code or Codex in Orca or a plain terminal. With this on, Threadline collects those sessions for this repository and its worktrees, with their commits and pull requests, and groups them into threads by issue key, branch or pull request. They show in All work marked Collected.",
    collect: "Collect work done outside Threadline",
    collectOn: "On for this repository. Turn it off any time; what was collected stays until you delete it.",
    collectOff: "Off. Nothing is collected for this repository.",
    pattern: "Issue key pattern",
    patternMeta: "A regular expression. A key such as ENG-482 in a branch, commit or pull request title puts them in one thread.",
    patternLabel: "Issue key pattern",
    prefixes: "Project prefixes",
    prefixesMeta: "Only keys that start with these count, such as ENG, PAY. Empty: any prefix, and a title with two keys goes to the one in brackets, else the prefix this repository uses most.",
    prefixesAny: "Any",
    why: "To collect Claude Code and Codex sessions from any terminal, a small hook in the agent’s own settings reports to Threadline. It only reports for repositories where collecting is on. This is what goes in:",
    whyOne: "A small hook in the agent’s own settings reports its sessions to Threadline, only for repositories where collecting is on. This is what goes in:",
    without: "Collect without hooks",
    window: "Read back",
    windowMeta: "How far back git history, pull requests and saved sessions are read.",
    days: "{n} days",
    hooks: "{agent} sessions in any terminal",
    hookOn: "Reporting",
    hookOff: "Its hook isn't in yet, so only commits, pull requests and saved sessions are collected.",
    hookUntrusted: "Its hook is in, but Codex won’t run it until it trusts it, so only commits, pull requests and saved sessions are collected.",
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
    copyFolder: "Copy the folder’s path",
    stored4: "All of it stays in a folder on this Mac. Nothing is uploaded and nothing is written into the repository.",
    storedNow: "{parts} · {size}",
    storedNone: "Nothing stored yet.",
    forget: "Delete what was collected",
    forgetTitle: "Delete what was collected for {name}?",
    forgetBody: "The sessions, prompts and the copy of the history kept for this repository are deleted from this Mac, and sessions saved before now aren't read again. The repository's commits and pull requests and the agents' own session files aren't touched; while collecting is on, the history is read again.",
    loadFailed: "Couldn’t read what is collected for this repository.",
    retry: "Try again",
  },
  ko: {
    title: "Threadline 밖 작업",
    help: "작업은 대부분 다른 곳에서 해요. Orca나 일반 터미널의 Claude Code·Codex처럼요. 이걸 켜면 이 저장소와 워크트리의 세션을 커밋, PR과 함께 모아 이슈 키·브랜치·PR별 스레드로 묶어요. 전체 작업에 ‘수집됨’으로 보여요.",
    collect: "Threadline 밖에서 한 작업 모으기",
    collectOn: "이 저장소에서 켜져 있어요. 언제든 끌 수 있고, 모은 내용은 지울 때까지 남아요.",
    collectOff: "꺼져 있어요. 이 저장소에서는 아무것도 모으지 않아요.",
    pattern: "이슈 키 패턴",
    patternMeta: "정규식이에요. 브랜치, 커밋, PR 제목에 ENG-482 같은 키가 있으면 한 스레드로 묶어요.",
    patternLabel: "이슈 키 패턴",
    prefixes: "프로젝트 접두사",
    prefixesMeta: "ENG, PAY처럼 이 접두사로 시작하는 키만 세요. 비워 두면 모든 접두사를 보고, 제목에 키가 둘이면 괄호 안의 키, 그다음 이 저장소에서 가장 많이 쓰는 접두사를 골라요.",
    prefixesAny: "모두",
    why: "어느 터미널에서든 Claude Code·Codex 세션을 모으려면 에이전트 설정의 작은 훅이 Threadline에 알려야 해요. 모으기를 켠 저장소에서만 보고해요. 들어가는 내용은 이래요.",
    whyOne: "에이전트 설정의 작은 훅이 세션을 Threadline에 알려요. 모으기를 켠 저장소에서만 보고해요. 들어가는 내용은 이래요.",
    without: "훅 없이 모으기",
    window: "읽어 올 기간",
    windowMeta: "git 기록, PR, 저장된 세션을 얼마나 과거까지 읽을지 정해요.",
    days: "{n}일",
    hooks: "모든 터미널의 {agent} 세션",
    hookOn: "보고 중",
    hookOff: "훅이 아직 없어서 커밋, PR, 저장된 세션만 모아요.",
    hookUntrusted: "훅은 들어 있지만 Codex가 신뢰하기 전에는 실행하지 않아서 커밋, PR, 저장된 세션만 모아요.",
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
    stored1: "에이전트 세션마다 어떤 에이전트인지, 폴더와 브랜치, 시작·종료 시각, 입력한 내용 전체, 바꾼 파일, 작업 중·대기·완료·오류 상태를 저장해요.",
    stored2: "git과 GitHub CLI에서는 위 기간의 커밋, PR과 그 상태를 읽어요.",
    stored3: "Claude Code와 Codex가 이 폴더에 이미 저장한 세션은 읽기만 하고 바꾸지 않아요.",
    copyFolder: "폴더 경로 복사",
    stored4: "모두 이 Mac의 폴더 하나에만 저장돼요. 어디에도 올리지 않고 저장소에도 쓰지 않아요.",
    storedNow: "{parts} · {size}",
    storedNone: "아직 저장한 것 없음",
    forget: "모은 내용 지우기",
    forgetTitle: "{name}에서 모은 내용을 지울까요?",
    forgetBody: "이 저장소의 세션, 요청 기록, 읽어 둔 기록 사본을 이 Mac에서 지우고, 지금까지 저장된 세션은 다시 읽지 않아요. 저장소의 커밋과 PR, 에이전트의 세션 파일은 그대로이고, 모으기가 켜져 있으면 기록은 다시 읽어요.",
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
  const consent = useHookConsent();
  const trust = useHookTrust();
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
  const set = (patch: Partial<CaptureSettings>) => v && save.mutate({ ...v.settings, ...patch }, { onSuccess: () => setDraft((now) => (now === draft ? null : now)) });
  const turnOn = () =>
    v &&
    void consent.ask({
      plan: () => planAgentHooks().catch(() => null),
      why: t("why"),
      run: (given) => save.mutateAsync({ ...v.settings, on: true, consent: given }),
      other: { label: t("without"), run: () => save.mutateAsync({ ...v.settings, on: true }) },
    });
  const hookOn = (agent: string) => void consent.ask({ plan: () => planAgentHooks([agent]), why: t("whyOne"), run: (given) => hooks.mutateAsync({ on: true, agents: [agent], consent: given }).then(() => capture.refetch()) });
  const [prefixDraft, setPrefixDraft] = useState<string | null>(null);
  const prefixes = prefixDraft ?? (v?.settings.issue_prefixes ?? []).join(", ");
  const commitPrefixes = () => {
    const next = (prefixDraft ?? "").split(/[\s,]+/).filter(Boolean);
    if (v && prefixDraft !== null && next.join(",").toUpperCase() !== (v.settings.issue_prefixes ?? []).join(",")) save.mutate({ ...v.settings, issue_prefixes: next }, { onSuccess: () => setPrefixDraft((now) => (now === prefixDraft ? null : now)) });
    else setPrefixDraft(null);
  };
  const stored = v ? storedParts(v) : null;
  const commitPattern = () => {
    if (v && draft !== null && draft.trim() !== v.settings.issue_pattern) set({ issue_pattern: draft });
    else setDraft(null);
  };
  const on = v?.settings.on ?? false;
  const error = save.error ?? again.error ?? forget.error ?? hooks.error ?? consent.error ?? trust.error;
  const windows = v && !WINDOWS.includes(v.settings.backfill_days) ? [...WINDOWS, v.settings.backfill_days].sort((a, b) => a - b) : WINDOWS;

  return (
    <section className={styles.section} aria-labelledby="capture-title">
      <SectionTitle id="capture-title">{t("title")}</SectionTitle>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={() => (save.reset(), again.reset(), forget.reset(), hooks.reset(), consent.reset(), trust.reset())}>{error.message}</Notice>}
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
            <button role="switch" aria-checked={on} aria-label={t("collect")} disabled={save.isPending || consent.busy} className={on ? styles.switchOn : styles.switch} onClick={() => (on ? set({ on: false }) : turnOn())} />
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
                <span className={styles.rowTitle}>{t("prefixes")}</span>
                <span className={styles.rowMetaWrap}>{t("prefixesMeta")}</span>
              </span>
              <input
                className={styles.code}
                value={prefixes}
                placeholder={t("prefixesAny")}
                onChange={(e) => setPrefixDraft(e.target.value)}
                onBlur={commitPrefixes}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
                }}
                spellCheck={false}
                aria-label={t("prefixes")}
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
                  {!a.ready && <span className={a.untrusted ? `${styles.rowMetaWrap} ${styles.rowBad}` : styles.rowMetaWrap}>{t(a.untrusted ? "hookUntrusted" : a.found ? "hookOff" : "hookMissing")}</span>}
                </span>
                {a.untrusted && trust.button}
                {!a.ready && a.found && !a.untrusted && (
                  <Button disabled={hooks.isPending || consent.busy} onClick={() => hookOn(a.agent)}>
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
                  {stored
                    ? t("storedNow", {
                        parts: [
                          stored.commits > 0 && t.plural(stored.commits, "commitsOne", "commits"),
                          stored.prs > 0 && t.plural(stored.prs, "prsOne", "prs"),
                          stored.sessions > 0 && t.plural(stored.sessions, "sessionsOne", "sessions"),
                          stored.prompts > 0 && t.plural(stored.prompts, "promptsOne", "prompts"),
                        ]
                          .filter(Boolean)
                          .join(" · "),
                        size: size(v.stored.bytes),
                      })
                    : t("storedNone")}
                </span>
              </span>
              {stored && (
                <Button onClick={() => setAsking(true)}>
                  {t("forget")}
                </Button>
              )}
            </div>
            <ul className={styles.notes}>
              <li>{t("stored1")}</li>
              <li>{t("stored2")}</li>
              <li>{t("stored3")}</li>
              <li>
                {t("stored4")} <Path value={v.stored.dir} label={t("copyFolder")} />
              </li>
            </ul>
          </div>
        )}
      </div>
      {consent.dialog}
      {asking && (
        <ConfirmDialog title={t("forgetTitle", { name: repo.name })} action={t("forget")} danger busy={forget.isPending} onConfirm={() => forget.mutate()} onClose={() => setAsking(false)}>
          {t("forgetBody")}
        </ConfirmDialog>
      )}
    </section>
  );
}
