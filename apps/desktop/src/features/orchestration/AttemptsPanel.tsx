import type { AttemptGroupView, AttemptView, FeatureId, ReviewView } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { agentName } from "../../shared/agentName";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { resetTime } from "../../shared/time";
import { useAttemptDiff, useAttempts, useCompareAttempts, usePickAttempt } from "./attemptsApi";
import { allSettled, canKeep, checksTone, diffLines, openGroup, recommended, taskLine } from "./attemptsModel";
import styles from "./Attempts.module.css";

type Key =
  | "title" | "ways" | "working" | "done" | "failed" | "compare" | "comparing" | "recommends" | "noPick" | "fullReply" | "dropAll" | "keep" | "keepThis"
  | "diff" | "hideDiff" | "changes" | "noChanges" | "filesOne" | "filesMany" | "checks" | "checksPassed" | "checksFailed" | "checksRunning" | "checksNone"
  | "recommended" | "starting" | "noReply" | "limited" | "open" | "keepTitle" | "keepBody" | "keepFolder" | "dropTitle" | "dropBody" | "dropAction"
  | "kept" | "keptFolder" | "earlier" | "round" | "roundKept" | "roundDropped" | "diffOf" | "diffLoading" | "folderGone" | "loading" | "waitAll" | "attempts";

const text: Dict<Key> = {
  en: {
    title: "Attempts",
    attempts: "Attempts",
    ways: "{n} ways",
    working: "{n} working",
    done: "{n} done",
    failed: "{n} failed",
    compare: "Compare with an agent",
    comparing: "{agent} is comparing the attempts…",
    recommends: "{agent} recommends {id}",
    noPick: "{agent} couldn’t pick one.",
    fullReply: "Full reply",
    dropAll: "Drop all",
    keep: "Keep {id}",
    keepThis: "Keep this",
    diff: "Diff",
    hideDiff: "Hide diff",
    changes: "Changes",
    noChanges: "No changes",
    filesOne: "{n} file · +{added} −{removed}",
    filesMany: "{n} files · +{added} −{removed}",
    checks: "Checks",
    checksPassed: "Passed",
    checksFailed: "Failed",
    checksRunning: "Running",
    checksNone: "Not run",
    recommended: "Recommended",
    starting: "Starting…",
    noReply: "No reply yet.",
    limited: "At its plan limit · resets {time}",
    open: "Open {id}",
    keepTitle: "Keep {id}?",
    keepBody: "Its changes go into this feature’s folder. The other attempts’ folders are removed; their branches and chats stay.",
    keepFolder: "Also keep the folder of {id} ({agent})",
    dropTitle: "Drop all attempts?",
    dropBody: "Nothing comes into this feature. The attempts’ folders are removed; their branches and chats stay.",
    dropAction: "Drop attempts",
    kept: "Kept",
    keptFolder: "Folder kept",
    earlier: "Earlier attempts",
    round: "Round {n}",
    roundKept: "Kept {id} ({agent}) out of {n}",
    roundDropped: "Dropped all {n}",
    diffOf: "{id} · {agent}",
    diffLoading: "Loading the diff…",
    folderGone: "Folder removed",
    loading: "Loading attempts…",
    waitAll: "Compare once every attempt has finished.",
  },
  ko: {
    title: "시도",
    attempts: "시도",
    ways: "{n}가지 방법",
    working: "작업 중 {n}",
    done: "완료 {n}",
    failed: "실패 {n}",
    compare: "에이전트에게 비교 맡기기",
    comparing: "{agent}이(가) 시도를 비교하는 중…",
    recommends: "{agent} 추천: {id}",
    noPick: "{agent}이(가) 하나를 고르지 못했어요.",
    fullReply: "전체 답변",
    dropAll: "모두 버리기",
    keep: "{id} 남기기",
    keepThis: "이걸로 남기기",
    diff: "변경",
    hideDiff: "변경 닫기",
    changes: "변경",
    noChanges: "변경 없음",
    filesOne: "파일 {n}개 · +{added} −{removed}",
    filesMany: "파일 {n}개 · +{added} −{removed}",
    checks: "점검",
    checksPassed: "통과",
    checksFailed: "실패",
    checksRunning: "실행 중",
    checksNone: "실행 안 함",
    recommended: "추천",
    starting: "시작하는 중…",
    noReply: "아직 답 없음",
    limited: "사용 한도 도달 · {time} 초기화",
    open: "{id} 열기",
    keepTitle: "{id}을(를) 남길까요?",
    keepBody: "이 시도의 변경이 이 기능 폴더로 들어와요. 다른 시도의 폴더는 지우고, 브랜치와 대화는 남겨요.",
    keepFolder: "{id} ({agent}) 폴더도 남기기",
    dropTitle: "시도를 모두 버릴까요?",
    dropBody: "이 기능에는 아무것도 들어오지 않아요. 시도 폴더는 지우고, 브랜치와 대화는 남겨요.",
    dropAction: "시도 버리기",
    kept: "남김",
    keptFolder: "폴더 보관",
    earlier: "이전 시도",
    round: "{n}회차",
    roundKept: "{n}개 중 {id} ({agent}) 남김",
    roundDropped: "{n}개 모두 버림",
    diffOf: "{id} · {agent}",
    diffLoading: "변경 불러오는 중…",
    folderGone: "폴더 지움",
    loading: "시도 불러오는 중…",
    waitAll: "모든 시도가 끝나면 비교할 수 있어요.",
  },
};

const STATE: Dict<AttemptView["state"]> = {
  en: { queued: "Queued", waiting: "Waiting", working: "Working", needs_you: "Needs you", paused: "Paused", done: "Done", failed: "Failed" },
  ko: { queued: "대기", waiting: "기다리는 중", working: "작업 중", needs_you: "내 차례", paused: "일시 정지", done: "완료", failed: "실패" },
};

function tone(state: AttemptView["state"]): "run" | "you" | "ok" | "bad" | "idle" {
  if (state === "working") return "run";
  if (state === "needs_you" || state === "paused") return "you";
  if (state === "done") return "ok";
  if (state === "failed") return "bad";
  return "idle";
}

function State({ state }: { state: AttemptView["state"] }) {
  const s = useT(STATE);
  return (
    <span className={`${styles.state} ${styles[`state_${tone(state)}`]}`}>
      <span className={state === "working" ? styles.pulse : styles.dot} aria-hidden />
      {s(state)}
    </span>
  );
}

function Checks({ a }: { a: AttemptView }) {
  const t = useT(text);
  const c = checksTone(a);
  const word = c === "ok" ? t("checksPassed") : c === "bad" ? t("checksFailed") : c === "run" ? t("checksRunning") : t("checksNone");
  return (
    <span className={styles.factValue} title={a.checks?.command}>
      <span className={`${styles.dot} ${styles[`check_${c}`]}`} aria-hidden />
      {word}
      {a.checks && <span className={styles.command}>{a.checks.command}</span>}
    </span>
  );
}

function Card({ a, pick, best, showing, onDiff, onKeep }: { a: AttemptView; pick: boolean; best: boolean; showing: boolean; onDiff: () => void; onKeep: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const line = a.state === "paused" && a.limited_until != null ? t("limited", { time: resetTime(a.limited_until) }) : (a.question ?? a.said ?? (a.state === "working" || a.state === "waiting" || a.state === "queued" ? t("starting") : t("noReply")));
  return (
    <article className={`${styles.card} ${best ? styles.cardBest : ""} ${a.winner ? styles.cardWinner : ""}`} aria-label={`${agentName(a.agent)} · ${a.id}`}>
      {best && !a.winner && (
        <span className={styles.flag}>
          <Icon name="check" size={12} />
          {t("recommended")}
        </span>
      )}
      <div className={styles.cardHead}>
        <Icon name="agents" size={14} />
        <span className={styles.agent}>{agentName(a.agent)}</span>
        {a.model && <span className={styles.model}>{a.model}</span>}
        <span className={styles.grow} />
        {a.winner ? <Badge tone="ok">{t("kept")}</Badge> : <State state={a.state} />}
      </div>
      <p className={styles.said} title={line}>
        {line}
      </p>
      <dl className={styles.facts}>
        <div className={styles.fact}>
          <dt>{t("changes")}</dt>
          <dd className={styles.factValue}>{a.files.length === 0 ? t("noChanges") : t.plural(a.files.length, "filesOne", "filesMany", { added: a.added, removed: a.removed })}</dd>
        </div>
        <div className={styles.fact}>
          <dt>{t("checks")}</dt>
          <dd>
            <Checks a={a} />
          </dd>
        </div>
      </dl>
      <div className={styles.cardFoot}>
        <button className={styles.id} title={t("open", { id: a.id })} onClick={() => go({ name: "feature", id: a.id })}>
          {a.id}
        </button>
        {!a.folder_exists && a.folder && <span className={styles.gone}>{a.kept ? t("keptFolder") : t("folderGone")}</span>}
        {a.folder_exists && a.kept && !a.winner && <span className={styles.gone}>{t("keptFolder")}</span>}
        <span className={styles.grow} />
        {a.folder_exists && a.files.length > 0 && (
          <Button kind="ghost" aria-pressed={showing} onClick={onDiff}>
            {showing ? t("hideDiff") : t("diff")}
          </Button>
        )}
        {pick && (
          <Button kind={best ? "primary" : "secondary"} disabled={!canKeep(a)} onClick={onKeep}>
            {t("keepThis")}
          </Button>
        )}
      </div>
    </article>
  );
}

function Review({ review, group }: { review: ReviewView; group: AttemptGroupView }) {
  const t = useT(text);
  const who = agentName(review.agent ?? "claude_code");
  const running = review.state === "working" || review.state === "waiting" || review.state === "queued";
  const rec = review.recommendation;
  const pickAgent = rec ? group.attempts.find((a) => a.id === rec.pick)?.agent : undefined;
  return (
    <section className={styles.review} aria-label={t("compare")} aria-live="polite">
      {running ? (
        <p className={styles.reviewHead}>
          <span className={styles.pulse} aria-hidden />
          {t("comparing", { agent: who })}
        </p>
      ) : rec ? (
        <>
          <p className={styles.reviewHead}>
            <Icon name="check" size={12} />
            {t("recommends", { agent: who, id: `${rec.pick}${pickAgent ? ` · ${agentName(pickAgent)}` : ""}` })}
          </p>
          {rec.reasons.length > 0 && (
            <ul className={styles.reasons}>
              {rec.reasons.map((r) => (
                <li key={r}>{r}</li>
              ))}
            </ul>
          )}
        </>
      ) : (
        <p className={styles.reviewHead}>{t("noPick", { agent: who })}</p>
      )}
      {!running && review.said && (
        <details className={styles.reply}>
          <summary>{t("fullReply")}</summary>
          <p data-selectable>{review.said}</p>
        </details>
      )}
    </section>
  );
}

function Diff({ repo, lead, a, version, onClose }: { repo: string; lead: FeatureId; a: AttemptView; version: number; onClose: () => void }) {
  const t = useT(text);
  const diff = useAttemptDiff(repo, lead, a.id, version);
  return (
    <section className={styles.diff} aria-label={t("diffOf", { id: a.id, agent: agentName(a.agent) })}>
      <div className={styles.diffHead}>
        <span className={styles.diffTitle}>{t("diffOf", { id: a.id, agent: agentName(a.agent) })}</span>
        <span className={styles.meta}>{t.plural(a.files.length, "filesOne", "filesMany", { added: a.added, removed: a.removed })}</span>
        <span className={styles.grow} />
        <Button kind="ghost" aria-label={t("hideDiff")} icon={<Icon name="x" size={12} />} onClick={onClose} />
      </div>
      {diff.error && <Notice>{diff.error.message}</Notice>}
      {diff.isPending && <p className={styles.meta}>{t("diffLoading")}</p>}
      {diff.data != null && (
        <pre className={styles.patch} data-selectable>
          {diffLines(diff.data).map((l, i) => (
            <span key={i} className={styles[`line_${l.kind}`]}>
              {l.text}
              {"\n"}
            </span>
          ))}
        </pre>
      )}
    </section>
  );
}

function KeepOthers({ others, keep, setKeep }: { others: AttemptView[]; keep: string[]; setKeep: (k: string[]) => void }) {
  const t = useT(text);
  return (
    <ul className={styles.keepList}>
      {others.map((o) => (
        <li key={o.id}>
          <label className={styles.check}>
            <input type="checkbox" checked={keep.includes(o.id)} onChange={(e) => setKeep(e.target.checked ? [...keep, o.id] : keep.filter((k) => k !== o.id))} />
            {t("keepFolder", { id: o.id, agent: agentName(o.agent) })}
          </label>
        </li>
      ))}
    </ul>
  );
}

function OpenGroup({ repo, lead, group }: { repo: string; lead: FeatureId; group: AttemptGroupView }) {
  const t = useT(text);
  const compare = useCompareAttempts(repo, lead);
  const pick = usePickAttempt(repo, lead);
  const [shown, setShown] = useState<FeatureId | null>(null);
  const [choosing, setChoosing] = useState<AttemptView | "drop" | null>(null);
  const [keep, setKeep] = useState<string[]>([]);
  const best = recommended(group);
  const settled = allSettled(group);
  const reviewing = group.review && (group.review.state === "working" || group.review.state === "waiting");
  const count = (s: AttemptView["state"][]) => group.attempts.filter((a) => s.includes(a.state)).length;
  const working = count(["working", "waiting", "queued"]);
  const done = count(["done"]);
  const failed = count(["failed"]);
  const diffOf = group.attempts.find((a) => a.id === shown);
  const version = diffOf ? diffOf.added * 31 + diffOf.removed + diffOf.files.length : 0;
  const others = choosing && choosing !== "drop" ? group.attempts.filter((a) => a.id !== choosing.id) : group.attempts;
  const error = compare.error ?? pick.error;
  return (
    <section className={styles.panel} aria-label={t("title")}>
      <div className={styles.head}>
        <h2 className={styles.title}>{t("title")}</h2>
        <span className={styles.summary}>
          {[t("ways", { n: group.attempts.length }), working > 0 && t("working", { n: working }), done > 0 && t("done", { n: done }), failed > 0 && t("failed", { n: failed })].filter(Boolean).join(" · ")}
        </span>
        <span className={styles.grow} />
        <Button icon={<Icon name="agents" size={14} />} disabled={!settled || !!reviewing || compare.isPending} title={settled ? undefined : t("waitAll")} onClick={() => compare.mutate(undefined)}>
          {t("compare")}
        </Button>
        <Button kind="ghost" onClick={() => setChoosing("drop")}>
          {t("dropAll")}
        </Button>
      </div>
      <p className={styles.task} title={group.task}>
        {taskLine(group.task)}
      </p>
      {error && (
        <Notice
          onDismiss={() => {
            compare.reset();
            pick.reset();
          }}
        >
          {error.message}
        </Notice>
      )}
      {group.review && <Review review={group.review} group={group} />}
      <div className={styles.grid} data-count={group.attempts.length}>
        {group.attempts.map((a) => (
          <Card
            key={a.id}
            a={a}
            pick
            best={best === a.id}
            showing={shown === a.id}
            onDiff={() => setShown(shown === a.id ? null : a.id)}
            onKeep={() => {
              setKeep([]);
              setChoosing(a);
            }}
          />
        ))}
      </div>
      {diffOf && <Diff repo={repo} lead={lead} a={diffOf} version={version} onClose={() => setShown(null)} />}
      {choosing && (
        <ConfirmDialog
          title={choosing === "drop" ? t("dropTitle") : t("keepTitle", { id: `${choosing.id} · ${agentName(choosing.agent)}` })}
          action={choosing === "drop" ? t("dropAction") : t("keep", { id: choosing.id })}
          danger={choosing === "drop"}
          busy={pick.isPending}
          onClose={() => setChoosing(null)}
          onConfirm={() => pick.mutate({ winner: choosing === "drop" ? undefined : choosing.id, keep }, { onSuccess: () => setChoosing(null), onError: () => setChoosing(null) })}
        >
          <p>{choosing === "drop" ? t("dropBody") : t("keepBody")}</p>
          <KeepOthers others={others.filter((o) => o.folder_exists)} keep={keep} setKeep={setKeep} />
        </ConfirmDialog>
      )}
    </section>
  );
}

function Earlier({ groups }: { groups: AttemptGroupView[] }) {
  const t = useT(text);
  return (
    <section className={styles.earlier} aria-label={t("earlier")}>
      <h3 className={styles.earlierTitle}>{t("earlier")}</h3>
      <ul className={styles.earlierList}>
        {groups.map((g) => {
          const w = g.attempts.find((a) => a.id === g.winner);
          return (
            <li key={g.group} className={styles.earlierRow}>
              <span className={styles.earlierName}>{t("round", { n: g.group })}</span>
              <span className={styles.earlierTask} title={g.task}>
                {taskLine(g.task)}
              </span>
              <span className={styles.meta}>{w ? t("roundKept", { id: w.id, agent: agentName(w.agent), n: g.attempts.length }) : t("roundDropped", { n: g.attempts.length })}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** The open attempts side by side to keep one, and (with `history`) the earlier rounds. */
export function AttemptsPanel({ repo, lead, history = false }: { repo: string; lead: FeatureId; history?: boolean }) {
  const t = useT(text);
  const attempts = useAttempts(repo, lead);
  const groups = attempts.data?.groups ?? [];
  const open = openGroup(groups);
  const closed = groups.filter((g) => g.closed);
  if (attempts.error) return <Notice>{attempts.error.message}</Notice>;
  if (!attempts.data) {
    return (
      <div className={styles.skeleton} aria-busy="true" aria-label={t("loading")}>
        <span className={styles.skCard} />
        <span className={styles.skCard} />
      </div>
    );
  }
  if (!open && (!history || closed.length === 0)) return null;
  return (
    <div className={styles.stack}>
      {open && <OpenGroup repo={repo} lead={lead} group={open} />}
      {history && closed.length > 0 && <Earlier groups={closed} />}
    </div>
  );
}

/** The feature has attempts waiting for a pick. */
export function useOpenAttempts(repo: string, lead: FeatureId): boolean {
  const attempts = useAttempts(repo, lead);
  return !!openGroup(attempts.data?.groups);
}
