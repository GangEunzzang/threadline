import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type TidyProposal, type TidyView } from "@threadline/api-client";
import { Button, Icon, StateCard, type IconName } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ago } from "../../shared/time";
import { grouped, reviewState, type TidyOp } from "./model";
import styles from "./Tidy.module.css";

type Key =
  | "tidy" | "tidying" | "one" | "many" | "title" | "help" | "map" | "domains" | "docs" | "accept" | "reject" | "acceptAll" | "close" | "again" | "looking" | "lookingLong"
  | "emptyTitle" | "emptyBody" | "neverTitle" | "neverBody" | "start" | "failedTitle" | "retry" | "noAgentTitle" | "noAgentBody" | "openAgents" | "noMapTitle" | "noMapBody" | "openMap"
  | "applied" | "appliedSkipped" | "ran" | "moving" | TidyOp;

const text: Dict<Key> = {
  en: {
    tidy: "Tidy",
    tidying: "Tidying…",
    one: "1 suggestion",
    many: "{n} suggestions",
    title: "Tidy suggestions",
    help: "Proposed by the agent after reading the map, the docs and the code. Nothing changes until you accept; accepted changes are committed.",
    map: "Map",
    docs: "Docs",
    accept: "Accept",
    reject: "Reject",
    acceptAll: "Accept all",
    close: "Close",
    again: "Look again",
    looking: "Reading the map and docs…",
    lookingLong: "The agent reads the code behind them; this takes a minute or two.",
    emptyTitle: "Nothing to tidy",
    emptyBody: "Names and groups look right. New screens and docs are looked over by themselves.",
    neverTitle: "Tidy the map and docs",
    neverBody: "The agent proposes better names, nests detail screens, merges areas and fixes doc types. You accept or reject each one.",
    start: "Find clean-ups",
    failedTitle: "No suggestions this time",
    retry: "Try again",
    noAgentTitle: "No agent to tidy with",
    noAgentBody: "Install Claude Code or Codex and sign in once. Tidying runs it read-only on this repository.",
    openAgents: "Set up an agent",
    noMapTitle: "No map yet",
    noMapBody: "Draft the map first; then its names and groups can be tidied too.",
    openMap: "Draft the map",
    applied: "Applied {n} and committed them.",
    appliedSkipped: "Applied {n}; {skipped} no longer fit and were left out.",
    ran: "Looked {when}",
    moving: "Moves {names}",
    rename_screen: "Rename screen",
    rename_area: "Rename area",
    move_screen: "Move screen",
    nest_screen: "Nest screen",
    merge_areas: "Merge areas",
    split_area: "Split area",
    retype_doc: "Change type",
    mark_duplicate: "Mark as copy",
    move_doc: "Move to area",
    obsolete_doc: "Mark obsolete",
    repurpose_doc: "Change purpose",
    domains: "Domains",
    rename_domain: "Rename domain",
    move_domain: "Move to area",
    merge_domains: "Merge domains",
    split_domain: "Split domain",
  },
  ko: {
    tidy: "정리",
    tidying: "정리하는 중…",
    one: "제안 1개",
    many: "제안 {n}개",
    title: "정리 제안",
    help: "에이전트가 지도·문서·코드를 읽고 낸 제안. 수락하기 전에는 아무것도 바뀌지 않고, 수락한 변경은 커밋",
    map: "지도",
    docs: "문서",
    accept: "수락",
    reject: "거절",
    acceptAll: "모두 수락",
    close: "닫기",
    again: "다시 보기",
    looking: "지도와 문서 읽는 중…",
    lookingLong: "에이전트가 뒤의 코드까지 읽어서 1~2분 걸려요.",
    emptyTitle: "정리할 곳 없음",
    emptyBody: "이름과 묶음이 괜찮아요. 새 화면과 문서는 알아서 다시 살펴봐요.",
    neverTitle: "지도와 문서 정리",
    neverBody: "에이전트가 더 나은 이름, 상세 화면 묶기, 영역 합치기, 문서 종류 바로잡기를 제안해요. 하나씩 수락하거나 거절",
    start: "정리할 곳 찾기",
    failedTitle: "이번에는 제안 없음",
    retry: "다시 시도",
    noAgentTitle: "정리할 에이전트 없음",
    noAgentBody: "Claude Code나 Codex를 설치하고 한 번 로그인해 주세요. 정리는 이 저장소에서 읽기 전용으로 실행",
    openAgents: "에이전트 설정",
    noMapTitle: "아직 지도 없음",
    noMapBody: "먼저 지도를 만들면 이름과 묶음도 정리할 수 있어요.",
    openMap: "지도 만들기",
    applied: "{n}개를 반영하고 커밋했어요.",
    appliedSkipped: "{n}개 반영, {skipped}개는 더 이상 맞지 않아 뺐어요.",
    ran: "{when} 살펴봄",
    moving: "{names} 이동",
    rename_screen: "화면 이름 변경",
    rename_area: "영역 이름 변경",
    move_screen: "화면 이동",
    nest_screen: "상세 화면으로 묶기",
    merge_areas: "영역 합치기",
    split_area: "영역 나누기",
    retype_doc: "종류 변경",
    mark_duplicate: "사본 표시",
    move_doc: "영역으로 이동",
    obsolete_doc: "더 이상 맞지 않음 표시",
    repurpose_doc: "목적 변경",
    domains: "도메인",
    rename_domain: "도메인 이름 변경",
    move_domain: "영역으로 이동",
    merge_domains: "도메인 합치기",
    split_domain: "도메인 나누기",
  },
};

const opIcon: Record<TidyOp, IconName> = {
  rename_screen: "edit",
  rename_area: "edit",
  move_screen: "send",
  nest_screen: "features",
  merge_areas: "stack",
  split_area: "splitRight",
  retype_doc: "docs",
  mark_duplicate: "files",
  move_doc: "folder",
  obsolete_doc: "clock",
  repurpose_doc: "bookmark",
  rename_domain: "edit",
  move_domain: "folder",
  merge_domains: "stack",
  split_domain: "splitRight",
};

export function useTidy(repo: string) {
  return useQuery({
    queryKey: keys.tidy(repo),
    queryFn: () => call("tidy.get", { repo }),
    refetchInterval: (q) => (q.state.data?.running ? 1500 : 15_000),
  });
}

function useTidyActions(repo: string) {
  const client = useQueryClient();
  const put = (v: TidyView) => client.setQueryData(keys.tidy(repo), v);
  const changed = () => {
    void client.invalidateQueries({ queryKey: ["map", repo] });
    void client.invalidateQueries({ queryKey: keys.docs(repo) });
  };
  return {
    run: useMutation({ mutationFn: () => call("tidy.run", { repo }), onSuccess: put }),
    accept: useMutation({
      mutationFn: (ids: string[]) => call("tidy.accept", { repo, ids }),
      onSuccess: (r) => {
        put(r.view);
        changed();
      },
    }),
    reject: useMutation({ mutationFn: (ids: string[]) => call("tidy.reject", { repo, ids }), onSuccess: put }),
  };
}

/** The header tool that opens the review, with the count of suggestions waiting. */
export function TidyButton({ repo, onOpen }: { repo: string; onOpen: () => void }) {
  const t = useT(text);
  const v = useTidy(repo).data;
  const n = v?.proposals.length ?? 0;
  return (
    <Button kind="ghost" icon={n > 0 ? undefined : <Icon name="tidy" size={14} />} onClick={onOpen} aria-label={n > 0 ? `${t("tidy")} · ${t.plural(n, "one", "many")}` : t("tidy")}>
      {n > 0 ? (
        <span className={styles.count}>
          <span className={styles.countDot} aria-hidden />
          {t.plural(n, "one", "many")}
        </span>
      ) : v?.running ? (
        t("tidying")
      ) : (
        t("tidy")
      )}
    </Button>
  );
}

function Row({ p, busy, onAccept, onReject }: { p: TidyProposal; busy: boolean; onAccept: () => void; onReject: () => void }) {
  const t = useT(text);
  const op = p.change.op;
  return (
    <li className={styles.row}>
      <span className={styles.rowIcon} aria-hidden>
        <Icon name={opIcon[op]} size={14} />
      </span>
      <div className={styles.rowText}>
        <div className={styles.rowHead}>
          <span className={styles.op}>{t(op)}</span>
          <span className={styles.subject} title={p.subject}>
            {p.subject}
          </span>
          {"path" in p.change && (
            <span className={styles.path} title={p.change.path}>
              {p.change.path}
            </span>
          )}
        </div>
        <div className={styles.change}>
          <span className={styles.before} title={p.before}>
            {p.before}
          </span>
          <Icon name="send" size={12} />
          <span className={styles.after} title={p.after}>
            {p.after}
          </span>
        </div>
        {p.also.length > 0 && (op === "split_area" || op === "split_domain" || op === "merge_domains") && <div className={styles.reason}>{t("moving", { names: p.also.join(", ") })}</div>}
        {p.reason && <div className={styles.reason}>{p.reason}</div>}
      </div>
      <span className={styles.rowActions}>
        <Button kind="ghost" disabled={busy} onClick={onReject} aria-label={`${t("reject")}: ${t(op)} ${p.subject}`}>
          {t("reject")}
        </Button>
        <Button disabled={busy} onClick={onAccept} aria-label={`${t("accept")}: ${t(op)} ${p.subject}`}>
          {t("accept")}
        </Button>
      </span>
    </li>
  );
}

function Skeleton() {
  return (
    <ul className={styles.list} aria-hidden>
      {[0, 1, 2].map((i) => (
        <li key={i} className={styles.row}>
          <span className={styles.rowIcon} />
          <div className={styles.rowText}>
            <span className={styles.bar} />
            <span className={`${styles.bar} ${styles.barShort}`} />
          </div>
        </li>
      ))}
    </ul>
  );
}

/** One review of every clean-up the agent proposed for the map and docs, grouped, each with why and what changes. */
export function TidyReview({ repo, from, onClose }: { repo: string; from: "map" | "docs"; onClose: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const tidy = useTidy(repo);
  const actions = useTidyActions(repo);
  const [long, setLong] = useState(false);
  const v = tidy.data;
  const state = reviewState(v);
  const busy = actions.accept.isPending || actions.reject.isPending;
  const noAgent = v !== undefined && !v.agent_ready;
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  useEffect(() => {
    if (state !== "running") return;
    const timer = setTimeout(() => setLong(true), 2000);
    return () => {
      clearTimeout(timer);
      setLong(false);
    };
  }, [state]);
  const all = v?.proposals ?? [];
  const done = actions.accept.data;
  const error = actions.run.error ?? actions.accept.error ?? actions.reject.error ?? tidy.error;
  const again = () => {
    actions.accept.reset();
    actions.run.mutate();
  };
  const leave = (to: "agents" | "map") => {
    ref.current?.close();
    go({ name: to });
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby={id}>
      <header className={styles.head}>
        <span className={styles.headText}>
          <h2 id={id} className={styles.title}>
            {t("title")}
          </h2>
          <p className={styles.help}>{t("help")}</p>
        </span>
        <Button kind="ghost" aria-label={t("close")} title={t("close")} icon={<Icon name="x" size={14} />} onClick={() => ref.current?.close()} />
      </header>
      <div className={styles.body}>
        {error && <Notice onDismiss={() => [actions.run, actions.accept, actions.reject].forEach((m) => m.reset())}>{error.message}</Notice>}
        {done && !busy && (
          <p className={styles.done} role="status">
            <Icon name="check" size={12} />
            {done.skipped > 0 ? t("appliedSkipped", { n: done.applied, skipped: done.skipped }) : t("applied", { n: done.applied })}
          </p>
        )}
        {noAgent && state !== "list" && (
          <StateCard size="inline" icon="agents" tone="you" title={t("noAgentTitle")} actions={<Button kind="primary" onClick={() => leave("agents")}>{t("openAgents")}</Button>}>
            {t("noAgentBody")}
          </StateCard>
        )}
        {!noAgent && state === "never" && (
          <StateCard size="inline" icon="tidy" title={t("neverTitle")} actions={<Button kind="primary" disabled={actions.run.isPending} onClick={again}>{t("start")}</Button>}>
            {t("neverBody")}
          </StateCard>
        )}
        {(state === "loading" || state === "running") && (
          <div className={styles.waiting} role="status">
            <p className={styles.waitLine}>
              <span className={styles.spin} aria-hidden />
              {t("looking")}
            </p>
            {long && <p className={styles.waitHint}>{t("lookingLong")}</p>}
            <Skeleton />
          </div>
        )}
        {state === "failed" && !noAgent && (
          <StateCard size="inline" icon="alert" tone="bad" title={t("failedTitle")} actions={<Button disabled={actions.run.isPending} onClick={again}>{t("retry")}</Button>}>
            {v?.note}
          </StateCard>
        )}
        {state === "empty" && !noAgent && (
          <StateCard size="inline" icon="check" tone="ok" title={t("emptyTitle")}>
            {t("emptyBody")}
          </StateCard>
        )}
        {v && !v.has_map && from === "docs" && (
          <StateCard size="inline" icon="globe" title={t("noMapTitle")} actions={<Button onClick={() => leave("map")}>{t("openMap")}</Button>}>
            {t("noMapBody")}
          </StateCard>
        )}
        {grouped(all).map((g) => (
          <section key={g.group} className={styles.group} aria-label={t(g.group)}>
            <h3 className={styles.groupHead}>
              {t(g.group)}
              <span className={styles.groupCount}>{g.items.length}</span>
            </h3>
            <ul className={styles.list}>
              {g.items.map((p) => (
                <Row key={p.id} p={p} busy={busy} onAccept={() => actions.accept.mutate([p.id])} onReject={() => actions.reject.mutate([p.id])} />
              ))}
            </ul>
          </section>
        ))}
      </div>
      <footer className={styles.foot}>
        <span className={styles.footNote}>{v?.ran_ms ? t("ran", { when: ago(v.ran_ms) }) : ""}</span>
        {(state === "list" || state === "empty" || state === "failed") && !noAgent && (
          <Button kind="ghost" icon={<Icon name="reload" size={14} />} disabled={actions.run.isPending || v?.running} onClick={again}>
            {v?.running ? t("tidying") : t("again")}
          </Button>
        )}
        {all.length > 0 ? (
          <Button kind="primary" disabled={busy} onClick={() => actions.accept.mutate(all.map((p) => p.id))}>
            {t("acceptAll")}
          </Button>
        ) : (
          <Button onClick={() => ref.current?.close()}>{t("close")}</Button>
        )}
      </footer>
    </dialog>
  );
}
