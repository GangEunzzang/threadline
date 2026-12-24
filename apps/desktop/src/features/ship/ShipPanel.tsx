import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type ShipOptions } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Icon, StateCard } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { ago } from "../../shared/time";
import { useT, type Dict } from "../../shared/i18n";
import { useEffect, useState, type ReactNode } from "react";
import { useDraft, usePrStatus, useShip, useShipOptions } from "./api";
import { Checklist, checklist, failedScreens } from "./Checklist";
import { PrPanel } from "./PrPanel";
import { RestMerge } from "./RestMerge";
import { keys } from "../../shared/queryKeys";
import { Timeline } from "./Timeline";
import { StackCard } from "./StackCard";
import { Threads } from "./Threads";
import { DocsCheckCard } from "../../entities/docs-check";
import { ImpactCard } from "../../entities/api-links";
import { HOST_LABEL } from "../../shared/hosts";
import { ServiceConnect, useConnections } from "../../shared/connect/Connect";
import { useRecordOnMac } from "../../shared/recordPlace";
import { Truncate } from "../../shared/ui";
import styles from "./Ship.module.css";

const text: Dict<
  | "shipped" | "mergedInto" | "prAgainst" | "mergeCommit" | "nothingPushed" | "pushed" | "openPr" | "reopensPr" | "reopens"
  | "shipping" | "prText" | "title" | "description" | "prTitle" | "prDescription" | "drafted" | "branch" | "changes"
  | "filesOne" | "files" | "stale" | "mergeTitle" | "mergeAction" | "mergeBody" | "updatePr" | "openPrTitle" | "pushChanges"
  | "openPrAction" | "updateBody" | "openBody" | "stillWorking" | "nothingYet" | "screensWarn"
  | "mergedOnGithub" | "readingBranch" | "mergedAt" | "prClosed" | "closedBody" | "asDraft" | "prOpenTitle"
  | "confirmTitle" | "confirmBody" | "noOrigin" | "signInFirst" | "publish" | "publishing" | "publishHelp" | "orAdd" | "remoteUrl" | "addRemote" | "adding" | "shipAnyway"
  | "othersOnly" | "othersBody" | "othersMerged" | "nothingYetTitle" | "stillWorkingTitle" | "failedOne" | "failedMany" | "confirmFailed"
  | "publishTitle" | "publishAction" | "publishAccount" | "publishAccountCli" | "publishRepo" | "publishVisibility" | "publishPrivate" | "publishPushes" | "publishBody" | "publishRecordHere" | "publishFold"
> = {
  en: {
    shipAnyway: "Ship anyway (logged)",
    shipped: "Shipped",
    mergedInto: "Merged into {target}",
    prAgainst: "Pull request opened against {target}",
    mergeCommit: "Merge commit",
    nothingPushed: " · {ago}. Nothing was pushed.",
    pushed: "Pushed {ago}. Once it’s reviewed, merge it here or on {host}.",
    openPr: "Open the pull request",
    reopensPr: "If the agent changes the code again, Ship opens up again and pushes to the same pull request.",
    reopens: "If the agent changes the code again, Ship opens up again.",
    shipping: "Shipping…",
    prText: "Pull request text",
    title: "Title",
    description: "Description",
    prTitle: "Pull request title",
    prDescription: "Pull request description",
    drafted: "Drafted from the agent’s summary, the done-when progress, decisions and checks. {id} is added to the title, and the spec is linked from the description.",
    branch: "Branch",
    changes: "Changes",
    filesOne: "{n} file",
    files: "{n} files",
    stale: "You shipped an earlier version. Ship again to include the latest changes.",
    mergeTitle: "Merge on this machine",
    mergeAction: "Merge into {target}",
    mergeBody: "Commits the changes on this branch and merges them into {target} in this repository. Nothing is pushed.",
    updatePr: "Update the pull request",
    openPrTitle: "Open a pull request",
    pushChanges: "Push changes",
    openPrAction: "Open pull request",
    updateBody: "Commits the new changes on this branch and pushes them to the open pull request.",
    openBody: "Commits and pushes this branch to origin, then opens a pull request against {target}.",
    readingBranch: "Reading the branch…",
    stillWorkingTitle: "The agent is still working",
    stillWorking: "You can ship when it finishes.",
    othersOnly: "Pull requests open in the other repositories",
    othersMerged: "Merged in the other repositories",
    othersBody: "This repository had no changes, so it has no pull request.",
    nothingYetTitle: "Nothing to ship yet",
    nothingYet: "Ship opens once the agent has changed something.",
    failedOne: "{n} check before merging hasn’t passed. You can still merge.",
    failedMany: "{n} checks before merging haven’t passed. You can still merge.",
    confirmFailed: "{n} of the checks before merging haven’t passed.",
    screensWarn: "The screen check failed on {names}. You can still ship.",
    mergedOnGithub: "Merged into {target} on {host}",
    mergedAt: "Merged {ago}. The feature is shipped.",
    prClosed: "Pull request closed without merging",
    closedBody: "Open a new pull request below, or reopen this one on {host}.",
    asDraft: "Open as a draft",
    prOpenTitle: "Pull request open against {target}",
    confirmTitle: "Merge this branch into {target}?",
    confirmBody: "Commits the changes and merges them into {target} on this machine. A merge can’t be undone from here.",
    noOrigin: "This repository has no origin to push to yet.",
    signInFirst: "Publishing needs the GitHub CLI signed in. Sign in, then press Publish to GitHub again.",
    publish: "Publish to GitHub",
    publishing: "Publishing…",
    publishHelp: "Makes a private repository named {name} with the GitHub CLI and pushes {target}.",
    publishTitle: "Publish {name} to GitHub?",
    publishAction: "Publish privately",
    publishAccount: "Account",
    publishAccountCli: "The account the GitHub CLI is signed in to",
    publishRepo: "Repository",
    publishVisibility: "Visibility",
    publishPrivate: "Private",
    publishPushes: "Pushes",
    publishBody: "This makes a new repository on GitHub and sets it as origin here. The code on {target} leaves this Mac.",
    publishRecordHere: "The Threadline record stays on this Mac and isn’t pushed.",
    publishFold: "Put this repository on GitHub or add a remote",
    orAdd: "Or add one you already have",
    remoteUrl: "Repository address",
    addRemote: "Add remote",
    adding: "Adding…",
  },
  ko: {
    shipAnyway: "그래도 출시 (기록됨)",
    shipped: "출시함",
    mergedInto: "{target}에 병합했어요",
    prAgainst: "{target} 대상으로 PR을 열었어요",
    mergeCommit: "병합 커밋",
    nothingPushed: " · {ago}. 푸시는 하지 않았어요.",
    pushed: "{ago} 푸시했어요. 리뷰가 끝나면 여기나 {host}에서 병합하세요.",
    openPr: "PR 열기",
    reopensPr: "에이전트가 코드를 다시 바꾸면 출시가 다시 열리고, 같은 PR에 푸시해요.",
    reopens: "에이전트가 코드를 다시 바꾸면 출시가 다시 열려요.",
    shipping: "출시하는 중…",
    prText: "PR 내용",
    title: "제목",
    description: "설명",
    prTitle: "PR 제목",
    prDescription: "PR 설명",
    drafted: "에이전트 요약, 완료 조건 진행, 결정 사항, 점검 결과로 초안을 썼어요. 제목에 {id}이(가) 붙고, 설명에 스펙 링크가 들어가요.",
    branch: "브랜치",
    changes: "변경",
    filesOne: "파일 {n}개",
    files: "파일 {n}개",
    stale: "이전 버전을 출시했어요. 최신 변경을 넣으려면 다시 출시하세요.",
    mergeTitle: "이 컴퓨터에서 병합",
    mergeAction: "{target}에 병합",
    mergeBody: "이 브랜치의 변경을 커밋하고 이 저장소의 {target}에 병합해요. 푸시는 하지 않아요.",
    updatePr: "PR 갱신",
    openPrTitle: "PR 열기",
    pushChanges: "변경 푸시",
    openPrAction: "PR 열기",
    updateBody: "이 브랜치의 새 변경을 커밋하고 열린 PR에 푸시해요.",
    openBody: "이 브랜치를 커밋해 origin에 푸시한 뒤, {target} 대상으로 PR을 열어요.",
    readingBranch: "브랜치를 읽는 중…",
    stillWorkingTitle: "에이전트가 작업하고 있어요",
    stillWorking: "작업이 끝나면 출시할 수 있어요.",
    othersOnly: "다른 저장소에 PR을 열었어요",
    othersMerged: "다른 저장소에서 병합했어요",
    othersBody: "이 저장소는 바뀐 게 없어서 PR을 열지 않았어요.",
    nothingYetTitle: "아직 출시할 변경이 없어요",
    nothingYet: "에이전트가 무언가를 바꾸면 출시가 열려요.",
    failedOne: "병합 전 확인 {n}개가 아직 통과하지 못했어요. 그래도 병합할 수 있어요.",
    failedMany: "병합 전 확인 {n}개가 아직 통과하지 못했어요. 그래도 병합할 수 있어요.",
    confirmFailed: "병합 전 확인 {n}개가 아직 통과하지 못했어요.",
    screensWarn: "{names} 화면 점검에 실패했어요. 출시는 할 수 있어요.",
    mergedOnGithub: "{host}에서 {target}에 병합했어요",
    mergedAt: "{ago} 병합했어요. 출시를 마쳤어요.",
    prClosed: "PR이 병합되지 않고 닫혔어요",
    closedBody: "아래에서 새 PR을 열거나, {host}에서 이 PR을 다시 열어 주세요.",
    asDraft: "초안으로 열기",
    prOpenTitle: "{target} 대상 PR 열림",
    confirmTitle: "이 브랜치를 {target}에 병합할까요?",
    confirmBody: "변경을 커밋하고 이 컴퓨터에서 {target}에 병합해요. 병합은 여기서 되돌릴 수 없어요.",
    noOrigin: "이 저장소에는 아직 푸시할 origin 원격이 없어요.",
    signInFirst: "GitHub에 올리려면 GitHub CLI 로그인이 필요해요. 로그인한 뒤 GitHub에 올리기를 다시 눌러 주세요.",
    publish: "GitHub에 올리기",
    publishing: "올리는 중…",
    publishHelp: "GitHub CLI로 {name} 비공개 저장소를 만들고 {target} 브랜치를 푸시해요.",
    publishTitle: "{name} 저장소를 GitHub에 올릴까요?",
    publishAction: "비공개로 올리기",
    publishAccount: "계정",
    publishAccountCli: "GitHub CLI에 로그인된 계정",
    publishRepo: "저장소",
    publishVisibility: "공개 범위",
    publishPrivate: "비공개",
    publishPushes: "푸시",
    publishBody: "GitHub에 새 저장소를 만들고 여기의 origin으로 설정해요. {target}의 코드가 이 Mac 밖으로 나가요.",
    publishRecordHere: "Threadline 기록은 이 Mac에 남고 푸시되지 않아요.",
    publishFold: "이 저장소를 GitHub에 올리거나 원격 추가",
    orAdd: "이미 있는 저장소 연결",
    remoteUrl: "저장소 주소",
    addRemote: "원격 추가",
    adding: "추가하는 중…",
  },
};

function Shipped({ feature, host }: { feature: FeatureView; host: string }) {
  const t = useT(text);
  const s = feature.shipped;
  if (!s || s.stale) return null;
  const pr = s.method === "pull_request";
  const merged = pr && s.merged_ms != null;
  if (pr && !s.url) {
    return (
      <section className={merged ? styles.shipped : styles.prOpen} aria-label={t("shipped")}>
        <p className={merged ? styles.shippedTitle : styles.openTitle}>{t(merged ? "othersMerged" : "othersOnly")}</p>
        <p className={styles.help}>{t("othersBody")}</p>
      </section>
    );
  }
  if (pr && s.closed && !merged) {
    return (
      <section className={styles.prOpen} aria-label={t("shipped")}>
        <p className={styles.closedTitle}>{t("prClosed")}</p>
        <p className={styles.help}>{t("closedBody", { host })}</p>
      </section>
    );
  }
  return (
    <section className={pr && !merged ? styles.prOpen : styles.shipped} aria-label={t("shipped")}>
      <p className={pr && !merged ? styles.openTitle : styles.shippedTitle}>
        {(!pr || merged) && <Icon name="check" size={14} />}
        {!pr ? t("mergedInto", { target: s.target }) : merged ? t("mergedOnGithub", { target: s.target, host }) : t("prOpenTitle", { target: s.target })}
      </p>
      <p className={styles.help}>
        {!pr ? (
          <>
            {t("mergeCommit")} <code data-selectable>{s.commit.slice(0, 7)}</code>
            {t("nothingPushed", { ago: ago(s.at_ms) })}
          </>
        ) : merged ? (
          <>{t("mergedAt", { ago: ago(s.merged_ms!) })}</>
        ) : (
          <>{t("pushed", { ago: ago(s.at_ms), host })}</>
        )}
      </p>
      {s.url && (
        <span>
          <Button icon={<Icon name="branch" size={13} />} onClick={() => void openUrl(s.url!)}>
            {t("openPr")}
          </Button>
        </span>
      )}
      <p className={styles.help}>{t(s.url && !merged ? "reopensPr" : "reopens")}</p>
    </section>
  );
}

function Option({
  title,
  action,
  body,
  blocked,
  caution,
  busy,
  disabled,
  onClick,
  children,
}: {
  children?: ReactNode;
  disabled?: boolean;
  title: string;
  action: string;
  body: string;
  blocked: string | null;
  /** Something that hasn't passed but doesn't stop the action. */
  caution?: string | null;
  busy: boolean;
  onClick: () => void;
}) {
  const t = useT(text);
  return (
    <div className={styles.option}>
      <div className={styles.optionText}>
        <p className={styles.optionTitle}>{title}</p>
        <p className={styles.help}>{body}</p>
        {blocked ? <p className={styles.blocked}>{blocked}</p> : caution ? <p className={styles.blocked}>{caution}</p> : null}
      </div>
      <div className={styles.optionAction}>
        <Button disabled={!!blocked || busy || disabled} onClick={onClick}>
          {busy ? t("shipping") : action}
        </Button>
      </div>
      {children && <div className={styles.optionMore}>{children}</div>}
    </div>
  );
}

function PrText({ feature, title, body, setTitle, setBody }: { feature: FeatureView; title: string; body: string; setTitle: (t: string) => void; setBody: (b: string) => void }) {
  const t = useT(text);
  return (
    <details className={styles.prText}>
      <summary className={styles.fold}>
        <span className={styles.chevron}>
          <Icon name="down" size={12} />
        </span>
        {t("prText")}
      </summary>
      <label className={styles.field}>
        <span>{t("title")}</span>
        <input className={styles.input} value={title} onChange={(e) => setTitle(e.target.value)} aria-label={t("prTitle")} />
      </label>
      <label className={styles.field}>
        <span>{t("description")}</span>
        <textarea className={styles.textarea} value={body} rows={10} onChange={(e) => setBody(e.target.value)} aria-label={t("prDescription")} />
      </label>
      <p className={styles.help}>
        {t("drafted", { id: feature.id })}
      </p>
    </details>
  );
}

function NoOrigin({ repo, target }: { repo: string; target: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const [url, setUrl] = useState("");
  const [asking, setAsking] = useState(false);
  const [needsSignIn, setNeedsSignIn] = useState(false);
  const add = useMutation({
    mutationFn: (address?: string) => call("repo.add_origin", { repo, url: address }),
    onSettled: () => {
      setAsking(false);
      void client.invalidateQueries({ queryKey: ["ship-options", repo] });
    },
  });
  const connections = useConnections();
  const github = connections.data?.find((c) => c.service === "github");
  const signedOut = !!github && github.state !== "connected";
  const recordHere = useRecordOnMac(repo);
  const { reset } = add;
  useEffect(() => {
    if (!signedOut) reset();
  }, [signedOut, reset]);
  const name = repo.split("/").filter(Boolean).pop() ?? "";
  const login = github?.account?.login;
  const busy = add.isPending;
  const ways = (
    <>
      <div className={styles.originRow}>
        <Button icon={<Icon name="release" size={13} />} disabled={busy || !github} onClick={() => (signedOut ? setNeedsSignIn(true) : setAsking(true))}>
          {busy && add.variables === undefined ? t("publishing") : t("publish")}
        </Button>
        <span className={styles.help}>{t("publishHelp", { name, target })}</span>
      </div>
      <span className={styles.help}>{t("orAdd")}</span>
      <form
        className={styles.originRow}
        onSubmit={(e) => {
          e.preventDefault();
          if (url.trim() && !busy) add.mutate(url.trim());
        }}
      >
        <input className={styles.input} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="git@github.com:you/repo.git" aria-label={t("remoteUrl")} spellCheck={false} autoComplete="off" />
        <Button type="submit" disabled={!url.trim() || busy}>
          {busy && add.variables !== undefined ? t("adding") : t("addRemote")}
        </Button>
      </form>
      {signedOut && (needsSignIn || (add.error && add.variables === undefined)) ? (
        <div className={styles.signIn}>
          <span className={styles.help}>{t("signInFirst")}</span>
          <ServiceConnect service="github" />
        </div>
      ) : (
        add.error && <Notice onDismiss={() => add.reset()}>{add.error.message}</Notice>
      )}
    </>
  );
  return (
    <div className={styles.origin}>
      <p className={styles.blocked}>{t("noOrigin")}</p>
      {recordHere ? (
        <details className={styles.originFold}>
          <summary className={styles.fold}>
            <span className={styles.chevron}>
              <Icon name="down" size={12} />
            </span>
            {t("publishFold")}
          </summary>
          <div className={styles.origin}>{ways}</div>
        </details>
      ) : (
        ways
      )}
      {asking && (
        <ConfirmDialog title={t("publishTitle", { name })} action={t("publishAction")} busy={busy} onConfirm={() => add.mutate(undefined)} onClose={() => setAsking(false)}>
          <dl className={styles.publishFacts}>
            <div>
              <dt>{t("publishAccount")}</dt>
              <dd>{login ? `@${login}` : t("publishAccountCli")}</dd>
            </div>
            <div>
              <dt>{t("publishRepo")}</dt>
              <dd className={styles.mono}>{login ? `${login}/${name}` : name}</dd>
            </div>
            <div>
              <dt>{t("publishVisibility")}</dt>
              <dd>{t("publishPrivate")}</dd>
            </div>
            <div>
              <dt>{t("publishPushes")}</dt>
              <dd className={styles.mono}>{target}</dd>
            </div>
          </dl>
          <p>{t("publishBody", { target })}</p>
          {recordHere && <p>{t("publishRecordHere")}</p>}
        </ConfirmDialog>
      )}
    </div>
  );
}

function Options({ repo, feature, options, failed }: { repo: string; feature: FeatureView; options: ShipOptions; failed: number }) {
  const t = useT(text);
  const ship = useShip(repo, feature.id);
  const s = feature.shipped;
  const reopen = s && s.method === "pull_request" && s.merged_ms == null && !s.closed ? s.url : null;
  const [draftPr, setDraftPr] = useState(false);
  const draft = useDraft(repo, feature.id, feature.updated_ms, !reopen);
  const [edits, setEdits] = useState<{ title?: string; body?: string }>({});
  const title = edits.title ?? draft.data?.title ?? "";
  const body = edits.body ?? draft.data?.body ?? "";
  const setTitle = (t: string) => setEdits((e) => ({ ...e, title: t }));
  const setBody = (b: string) => setEdits((e) => ({ ...e, body: b }));
  const added = feature.files.reduce((n, f) => n + f.added, 0);
  const removed = feature.files.reduce((n, f) => n + f.removed, 0);
  const busy = ship.isPending;
  const [confirming, setConfirming] = useState(false);
  return (
    <>
      <dl className={styles.summary}>
        <dt>{t("branch")}</dt>
        <dd className={styles.branchRow} data-selectable>
          <Truncate middle className={styles.branchName}>
            {options.branch}
          </Truncate>
          <span className={styles.arrow} aria-hidden>
            →
          </span>
          <span className={styles.branchTarget} title={options.target}>
            {options.target}
          </span>
        </dd>
        <dt>{t("changes")}</dt>
        <dd>
          {t.plural(feature.files.length, "filesOne", "files")} · <span className={styles.add}>+{added}</span>{" "}
          <span className={styles.del}>−{removed}</span>
        </dd>
      </dl>
      {feature.shipped?.stale && <p className={styles.notice}>{t("stale")}</p>}
      {failedScreens(feature).length > 0 && <p className={styles.notice}>{t("screensWarn", { names: failedScreens(feature).join(", ") })}</p>}
      <div className={styles.options}>
        <Option
          title={t("mergeTitle")}
          action={t("mergeAction", { target: options.target })}
          body={t("mergeBody", { target: options.target })}
          blocked={options.merge_blocked}
          caution={failed > 0 ? t.plural(failed, "failedOne", "failedMany") : null}
          busy={busy && ship.variables?.method === "merge"}
          onClick={() => setConfirming(true)}
        />
        <Option
          title={reopen ? t("updatePr") : t("openPrTitle")}
          action={reopen ? t("pushChanges") : t("openPrAction")}
          body={reopen ? t("updateBody") : t("openBody", { target: options.pr_base })}
          blocked={options.no_origin ? null : options.pull_request_blocked}
          disabled={options.no_origin}
          busy={busy && ship.variables?.method === "pull_request"}
          onClick={() => ship.mutate({ method: "pull_request", text: reopen ? undefined : { title, body }, draft: reopen ? undefined : draftPr })}
        >
          {options.no_origin && <NoOrigin repo={repo} target={options.target} />}
          {!reopen && !options.pull_request_blocked && (
            <label className={styles.check}>
              <input type="checkbox" checked={draftPr} onChange={(e) => setDraftPr(e.target.checked)} />
              {t("asDraft")}
            </label>
          )}
        </Option>
      </div>
      {!reopen && !options.pull_request_blocked && <PrText feature={feature} title={title} body={body} setTitle={setTitle} setBody={setBody} />}
      {ship.error && (
        <Notice
          onDismiss={() => ship.reset()}
          action={
            ship.error.message.startsWith("Blocked by rule") && ship.variables ? (
              <Button kind="ghost" disabled={busy} onClick={() => ship.variables && ship.mutate({ ...ship.variables, allow: ["all"] })}>
                {t("shipAnyway")}
              </Button>
            ) : undefined
          }
        >
          {ship.error.message}
        </Notice>
      )}
      {confirming && (
        <ConfirmDialog
          title={t("confirmTitle", { target: options.target })}
          action={t("mergeAction", { target: options.target })}
          busy={busy}
          onConfirm={() => ship.mutate({ method: "merge" }, { onSettled: () => setConfirming(false) })}
          onClose={() => setConfirming(false)}
        >
          <Truncate middle as="div" className={styles.confirmBranch}>
            {options.branch}
          </Truncate>
          <p>{t("confirmBody", { target: options.target })}</p>
          {failed > 0 && <p className={styles.blocked}>{t("confirmFailed", { n: failed })}</p>}
        </ConfirmDialog>
      )}
    </>
  );
}

export function ShipPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const run = feature.last_run;
  const others = useQuery({
    queryKey: keys.linked(repo, feature.id),
    queryFn: () => call("linked.status", { repo, id: feature.id }),
    enabled: feature.linked.length > 0 && feature.files.length === 0,
  });
  const changed = feature.files.length > 0 || (others.data ?? []).some((o) => o.files.length > 0);
  const ready = !!run && !run.running && changed;
  const s = feature.shipped;
  const settled = !!s && !s.stale && !(s.method === "pull_request" && s.closed && s.merged_ms == null);
  const options = useShipOptions(repo, feature.id, feature.updated_ms, ready && !settled);
  const pr = usePrStatus(repo, feature.id, feature.shipped?.url ?? null);

  if (!ready) {
    return (
      <div className={styles.panel}>
        <StateCard icon={run?.running ? "agents" : "branch"} title={t(run?.running ? "stillWorkingTitle" : "nothingYetTitle")} role={run?.running ? "status" : undefined}>
          {t(run?.running ? "stillWorking" : "nothingYet")}
        </StateCard>
      </div>
    );
  }
  const items = checklist(feature, pr.data);
  return (
    <div className={styles.panel}>
      <Shipped feature={feature} host={HOST_LABEL[pr.data?.host ?? options.data?.host ?? "github"]} />
      <StackCard repo={repo} feature={feature} />
      <PrPanel repo={repo} feature={feature} status={pr.data} loading={pr.isFetching} error={pr.error} onRefresh={() => void pr.refetch()} />
      <RestMerge repo={repo} feature={feature} />
      <Threads repo={repo} feature={feature} />
      <Checklist items={items} />
      {options.error && <Notice>{options.error.message}</Notice>}
      {options.isLoading && (
        <div className={styles.optionsLoading} role="status" aria-label={t("readingBranch")}>
          <span className={styles.bone} />
          <span className={styles.bone} />
          <span className={styles.bone} />
        </div>
      )}
      {options.data && <Options repo={repo} feature={feature} options={options.data} failed={items.filter((i) => i.ok === false).length} />}
      <DocsCheckCard repo={repo} feature={feature} />
      <ImpactCard repo={repo} of={{ id: feature.id }} stamp={feature.updated_ms} />
      <Timeline repo={repo} id={feature.id} />
    </div>
  );
}
