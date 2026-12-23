import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type WorkFile } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useMemo, useState } from "react";
import { shortPaths } from "../../entities/source";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { Truncate } from "../../shared/ui";
import { useCommitAction, useCommitDiff, useCommitStatus } from "./api";
import { partPatch, splitPatch, type Hunk } from "./commitModel";
import styles from "./Commit.module.css";

const text: Dict<
  | "branch" | "folder" | "basedOn" | "checksOut" | "everything" | "checkingOut" | "loading" | "clean" | "cleanSub" | "nothing" | "nothingSub" | "moreFiles" | "fewerFiles" | "stageAll" | "unstageAll" | "stageLabel" | "partly"
  | "part" | "partLabel" | "wholeFile" | "more" | "message" | "messagePh" | "write" | "writing" | "amend" | "amendPushed"
  | "commitOne" | "commit" | "commitNone" | "commitAllOne" | "commitAll" | "amendButton" | "committing" | "done" | "amended" | "added" | "modified" | "deleted" | "partsLoading" | "working" | "hint"
> = {
  en: {
    branch: "Branch",
    folder: "Folder",
    basedOn: "Based on",
    checksOut: "Checks out",
    everything: "Check out everything",
    checkingOut: "Checking out…",
    loading: "Reading the feature folder…",
    clean: "Nothing to commit",
    cleanSub: "Every change in the feature folder is committed. Ship takes it from here.",
    nothing: "Nothing changed yet",
    nothingSub: "Once the agent changes a file, you can commit it here in parts.",
    moreFiles: "Show all {n} files",
    fewerFiles: "Show fewer files",
    stageAll: "Stage all",
    unstageAll: "Unstage all",
    stageLabel: "Include {path} in the commit",
    partly: "Some parts",
    part: "Part {n} · {title}",
    partLabel: "Include part {n} of {path}",
    wholeFile: "New and deleted files go in whole.",
    more: "{n} more lines",
    message: "Message",
    messagePh: "What this commit does. Leave it empty to have it written for you.",
    write: "Write it for me",
    writing: "Writing…",
    amend: "Amend the last commit",
    amendPushed: "Already pushed",
    commitOne: "Commit {n} file",
    commitNone: "Commit",
    commitAllOne: "Commit the {n} file",
    commitAll: "Commit all {n} files",
    commit: "Commit {n} files",
    amendButton: "Amend commit",
    committing: "Committing…",
    done: "Committed {sha} · {subject}",
    amended: "Amended {sha} · {subject}",
    added: "Added",
    modified: "Changed",
    deleted: "Deleted",
    partsLoading: "Loading the parts…",
    working: "The agent is working. Commit when it finishes.",
    hint: "Ship commits whatever is left.",
  },
  ko: {
    branch: "브랜치",
    folder: "기능 폴더",
    basedOn: "기준 커밋",
    checksOut: "체크아웃",
    everything: "전체 체크아웃",
    checkingOut: "체크아웃하는 중…",
    loading: "기능 폴더 읽는 중…",
    clean: "커밋할 변경이 없어요",
    cleanSub: "기능 폴더의 변경이 모두 커밋됐어요. 출시 단계에서 이어 가세요.",
    nothing: "아직 바뀐 파일이 없어요",
    nothingSub: "에이전트가 파일을 바꾸면 여기서 나눠 커밋할 수 있어요.",
    moreFiles: "파일 {n}개 모두 보기",
    fewerFiles: "줄여서 보기",
    stageAll: "모두 담기",
    unstageAll: "모두 빼기",
    stageLabel: "{path} 커밋에 담기",
    partly: "일부만",
    part: "{n}번째 부분 · {title}",
    partLabel: "{path}의 {n}번째 부분 담기",
    wholeFile: "새 파일과 지운 파일은 통째로 담겨요.",
    more: "{n}줄 더 있음",
    message: "메시지",
    messagePh: "이 커밋이 하는 일 · 비우면 자동 작성",
    write: "대신 써 주기",
    writing: "쓰는 중…",
    amend: "마지막 커밋 고치기",
    amendPushed: "이미 푸시됨",
    commitOne: "파일 {n}개 커밋",
    commitNone: "커밋",
    commitAllOne: "파일 {n}개 커밋",
    commitAll: "파일 {n}개 모두 커밋",
    commit: "파일 {n}개 커밋",
    amendButton: "커밋 고치기",
    committing: "커밋하는 중…",
    done: "커밋함 · {sha} · {subject}",
    amended: "커밋 고침 · {sha} · {subject}",
    added: "추가",
    modified: "수정",
    deleted: "삭제",
    partsLoading: "부분 불러오는 중…",
    working: "에이전트가 작업 중이에요. 끝나면 커밋할 수 있어요.",
    hint: "남은 변경은 출시할 때 함께 커밋돼요.",
  },
};

const LETTER = { added: "A", modified: "M", deleted: "D" } as const;
const PREVIEW = 12;
const FILES_SHOWN = 20;

function PartLines({ hunk }: { hunk: Hunk }) {
  const t = useT(text);
  const shown = hunk.lines.slice(0, PREVIEW);
  return (
    <div className={styles.code}>
      {shown.map((l, i) => {
        const kind = l.startsWith("+") ? styles.add : l.startsWith("-") ? styles.del : "";
        return (
          <div key={i} className={`${styles.codeLine} ${kind}`}>
            <span className={styles.codeMark}>{l[0] === "-" ? "−" : l[0] === "+" ? "+" : ""}</span>
            <span className={styles.codeText}>{l.slice(1) || " "}</span>
          </div>
        );
      })}
      {hunk.lines.length > PREVIEW && <div className={styles.more}>{t("more", { n: hunk.lines.length - PREVIEW })}</div>}
    </div>
  );
}

function Parts({ repo, feature, file, onPart, busy }: { repo: string; feature: FeatureView; file: WorkFile; onPart: (patch: string, unstage: boolean) => void; busy: boolean }) {
  const t = useT(text);
  const wholeOnly = file.kind !== "modified";
  const staged = useCommitDiff(repo, feature.id, file.path, true, !wholeOnly && !!file.staged);
  const unstaged = useCommitDiff(repo, feature.id, file.path, false, !wholeOnly && !!file.unstaged);
  if (wholeOnly) return <p className={styles.note}>{t("wholeFile")}</p>;
  if ((file.staged && staged.isLoading) || (file.unstaged && unstaged.isLoading)) return <p className={styles.note}>{t("partsLoading")}</p>;
  const error = staged.error ?? unstaged.error;
  if (error) return <Notice>{error.message}</Notice>;
  const sides = [
    { split: splitPatch(staged.data ?? ""), staged: true },
    { split: splitPatch(unstaged.data ?? ""), staged: false },
  ];
  const parts = sides
    .flatMap(({ split, staged: on }) => split.hunks.map((hunk, i) => ({ hunk, on, patch: partPatch(split, i), line: Number(/\+(\d+)/.exec(hunk.text)?.[1] ?? 0) })))
    .sort((a, b) => a.line - b.line);
  return (
    <div className={styles.parts}>
      {parts.map((p, i) => (
        <div key={`${p.on}-${p.line}-${i}`} className={styles.part}>
          <label className={styles.partHead}>
            <input
              type="checkbox"
              checked={p.on}
              disabled={busy || !p.patch}
              aria-label={t("partLabel", { n: i + 1, path: file.path })}
              onChange={() => p.patch && onPart(p.patch, p.on)}
            />
            {t("part", { n: i + 1, title: p.hunk.title })}
          </label>
          <div className={p.on ? "" : styles.dim}>
            <PartLines hunk={p.hunk} />
          </div>
        </div>
      ))}
    </div>
  );
}

const partsCount = (f: WorkFile) => (f.staged && f.unstaged ? "partial" : f.staged ? "all" : "none");

export function CommitPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const run = feature.last_run;
  const status = useCommitStatus(repo, feature);
  const client = useQueryClient();
  const fullCheckout = useMutation({
    mutationFn: () => call("feature.partial_checkout", { repo, id: feature.id, folders: [] }),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, feature.id), view);
      void status.refetch();
    },
  });
  const [selected, setSelected] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const [amend, setAmend] = useState(false);
  const [done, setDone] = useState<string | null>(null);
  const [allFiles, setAllFiles] = useState(false);
  const stage = useCommitAction(repo, feature, (paths: string[]) => call("commit.stage", { repo, id: feature.id, paths }));
  const unstage = useCommitAction(repo, feature, (paths: string[]) => call("commit.unstage", { repo, id: feature.id, paths }));
  const part = useCommitAction(repo, feature, ({ patch, off }: { patch: string; off: boolean }) => call("commit.part", { repo, id: feature.id, patch, unstage: off }));
  const commit = useCommitAction(repo, feature, ({ text: msg, amend: a }: { text: string; amend: boolean }) => call("commit.create", { repo, id: feature.id, message: msg, amend: a }));
  const draft = useMutation({ mutationFn: () => call("commit.draft", { repo, id: feature.id }), onSuccess: (m) => setMessage(m) });

  const files = useMemo(() => status.data?.files ?? [], [status.data]);
  const head = status.data?.head ?? null;
  const stagedFiles = files.filter((f) => f.staged);
  const current = files.find((f) => f.path === selected) ?? files[0] ?? null;
  const busy = stage.isPending || unstage.isPending || part.isPending || commit.isPending || !!run?.running;
  const error = stage.error ?? unstage.error ?? part.error ?? commit.error ?? draft.error;
  const canAmend = !!head && !head.pushed && !feature.shipped;
  const amending = amend && canAmend;

  if (!run) return null;
  const untouched = feature.files.length === 0 && !head;
  const capped = files.length > FILES_SHOWN + 5 && !allFiles;
  const listed = capped ? files.slice(0, FILES_SHOWN) : files;
  const everything = !amending && stagedFiles.length === 0;
  const submit = async () => {
    if (busy || draft.isPending || (everything && files.length === 0)) return;
    try {
      if (everything) await stage.mutateAsync(files.map((f) => f.path));
      const text = message.trim() ? message : await draft.mutateAsync();
      submitWith(text);
    } catch {
      return;
    }
  };
  const submitWith = (text: string) => {
    commit.mutate(
      { text, amend: amending },
      {
        onSuccess: (s) => {
          setDone(t(amending ? "amended" : "done", { sha: s.head?.sha.slice(0, 7) ?? "", subject: s.head?.subject ?? "" }));
          setMessage("");
          setAmend(false);
        },
      },
    );
  };

  return (
    <div className={styles.panel}>
      {fullCheckout.error && <Notice onDismiss={() => fullCheckout.reset()}>{fullCheckout.error.message}</Notice>}
      <dl className={styles.meta}>
        <dt>{t("branch")}</dt>
        <dd data-selectable>
          <Truncate middle>{status.data?.branch ?? run.branch}</Truncate>
        </dd>
        <dt>{t("folder")}</dt>
        <dd data-selectable>
          <Truncate middle title={run.worktree}>
            {shortPaths(run.worktree, [repo])}
          </Truncate>
        </dd>
        <dt>{t("basedOn")}</dt>
        <dd data-selectable>{run.base.slice(0, 7)}</dd>
        {feature.partial_checkout.length > 0 && (
          <>
            <dt>{t("checksOut")}</dt>
            <dd className={styles.partial}>
              <span className={styles.partialList} data-selectable title={feature.partial_checkout.join(", ")}>
                {feature.partial_checkout.join(", ")}
              </span>
              <button className={styles.link} disabled={fullCheckout.isPending || run.running} onClick={() => fullCheckout.mutate()}>
                {fullCheckout.isPending ? t("checkingOut") : t("everything")}
              </button>
            </dd>
          </>
        )}
      </dl>
      {run.running && <p className={styles.note}>{t("working")}</p>}
      {status.error && <Notice>{status.error.message}</Notice>}
      {error && <Notice onDismiss={() => [stage, unstage, part, commit, draft].forEach((m) => m.reset())}>{error.message}</Notice>}
      {done && (
        <p className={styles.done} role="status">
          {done}
        </p>
      )}
      {status.isLoading && <p className={styles.note}>{t("loading")}</p>}
      {status.data && files.length === 0 && (
        <StateCard icon={untouched ? "branch" : "check"} tone={untouched ? "neutral" : "ok"} title={t(untouched ? "nothing" : "clean")} size="inline">
          {t(untouched ? "nothingSub" : "cleanSub")}
        </StateCard>
      )}
      {files.length === 0 && canAmend && !amending && (
        <div className={styles.amendRow}>
          <button role="switch" aria-checked={false} aria-label={t("amend")} className={styles.switch} onClick={() => setAmend(true)} />
          <span className={styles.amendLabel}>{t("amend")}</span>
          <Truncate className={styles.subject}>{`“${head.subject}”`}</Truncate>
        </div>
      )}
      {(files.length > 0 || amending) && (
        <div className={styles.compose}>
          <div className={styles.messageHead}>
            <label htmlFor="commit-message" className={styles.messageLabel}>
              {t("message")}
            </label>
            <Button kind="ghost" disabled={draft.isPending} onClick={() => draft.mutate()}>
              {draft.isPending ? t("writing") : t("write")}
            </Button>
          </div>
          <textarea
            id="commit-message"
            className={styles.message}
            rows={4}
            value={message}
            placeholder={t("messagePh")}
            onChange={(e) => setMessage(e.target.value)}
            onKeyDown={(e) => {
              if (e.nativeEvent.isComposing) return;
              if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
                e.preventDefault();
                void submit();
              }
            }}
          />
          {head && (
          <div className={styles.amendRow}>
            <button role="switch" aria-checked={amending} aria-label={t("amend")} disabled={!canAmend} className={amending ? styles.switchOn : styles.switch} onClick={() => setAmend(!amending)} />
            <span className={canAmend ? styles.amendLabel : `${styles.amendLabel} ${styles.muted}`}>{t("amend")}</span>
            <Truncate className={styles.subject}>{`“${head.subject}”${head.pushed ? ` · ${t("amendPushed")}` : ""}`}</Truncate>
          </div>
          )}
          <div className={styles.actions}>
            <span className={styles.note}>{t("hint")}</span>
            <Button disabled={busy || draft.isPending || (everything && files.length === 0)} onClick={() => void submit()}>
              {commit.isPending ? t("committing") : amending ? t("amendButton") : everything ? (files.length === 0 ? t("commitNone") : t.plural(files.length, "commitAllOne", "commitAll")) : t.plural(stagedFiles.length, "commitOne", "commit")}
            </Button>
          </div>
        </div>
      )}
      {files.length > 0 && (
        <>
          <div className={styles.listHead}>
            <span />
            <span className={styles.links}>
              <button className={styles.link} disabled={busy || files.every((f) => f.staged && !f.unstaged)} onClick={() => stage.mutate(files.map((f) => f.path))}>
                {t("stageAll")}
              </button>
              <button className={styles.link} disabled={busy || stagedFiles.length === 0} onClick={() => unstage.mutate(stagedFiles.map((f) => f.path))}>
                {t("unstageAll")}
              </button>
            </span>
          </div>
          <ul className={styles.files}>
            {listed.map((f) => {
              const state = partsCount(f);
              const counts = f.staged && f.unstaged ? { added: f.staged.added + f.unstaged.added, removed: f.staged.removed + f.unstaged.removed } : (f.staged ?? f.unstaged ?? { added: 0, removed: 0 });
              return (
                <li key={f.path} className={`${styles.file} ${current?.path === f.path ? styles.fileOn : ""}`}>
                  <input
                    type="checkbox"
                    checked={state !== "none"}
                    ref={(el) => {
                      if (el) el.indeterminate = state === "partial";
                    }}
                    disabled={busy}
                    aria-label={t("stageLabel", { path: f.path })}
                    onChange={() => (state === "all" ? unstage.mutate([f.path]) : stage.mutate([f.path]))}
                  />
                  <span className={`${styles.kind} ${styles[`kind_${f.kind}`]}`} title={t(f.kind)}>
                    {LETTER[f.kind]}
                  </span>
                  <button className={styles.path} onClick={() => setSelected(f.path)}>
                    <Truncate middle>{f.path}</Truncate>
                  </button>
                  {state === "partial" && <span className={styles.partial}>{t("partly")}</span>}
                  <span className={styles.stat}>
                    <span className={styles.plus}>+{counts.added}</span> <span className={styles.minus}>−{counts.removed}</span>
                  </span>
                </li>
              );
            })}
          </ul>
          {files.length > FILES_SHOWN + 5 && (
            <button className={styles.more} aria-expanded={allFiles} onClick={() => setAllFiles(!allFiles)}>
              <Icon name={allFiles ? "up" : "down"} size={12} />
              {allFiles ? t("fewerFiles") : t("moreFiles", { n: files.length })}
            </button>
          )}
          {current && <Parts key={current.path} repo={repo} feature={feature} file={current} busy={busy} onPart={(patch, off) => part.mutate({ patch, off })} />}
        </>
      )}
    </div>
  );
}
