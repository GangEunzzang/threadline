import { useMutation } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type FeatureView, type Finished } from "@threadline/api-client";
import { Button, Icon, StateCard, StatusIcon } from "@threadline/ui";
import { useEffect, useState, type KeyboardEvent } from "react";
import { needOf, runEndOf, runEndText, workFailed, type NeedTab } from "../../entities/feature";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { KeysHint, Page, PageTitle, Segmented, Toolbar, Truncate } from "../../shared/ui";
import { useAllFeatures, useDoneItems } from "./data";
import { collapseDone, doneKey, doneUnits, entryKeys, isUnreadEntry, sortDone, useDoneInbox, type DoneEntry, type DoneItem } from "./model";
import { moveFocus, useOpenFeature, useSlow } from "./WorkScreen";
import styles from "./Work.module.css";

const text: Dict<
  | "failedSub" | "times" | "timesTitle"
  | "oneByOneN" | "oneByOne1" | "sub1" | "title" | "newOne" | "newMany" | "caughtUp" | "sub" | "show" | "unread" | "all" | "markAll" | "select" | "selectAll" | "selected"
  | "openPrs" | "ship" | "review" | "archive" | "clear" | "markUnread" | "open" | "openPr" | "archived" | "undo"
  | "build_ok" | "design_ok" | "design_bad" | "checks_ok" | "checks_bad" | "pr_opened" | "merged" | "pr_checks_ok" | "pr_checks_bad" | "map_run_ok" | "map_run_bad"
  | "into" | "options" | "failing" | "emptyTitle" | "emptyBody" | "allWork" | "noneNew" | "showAll" | "loadFailed" | "retry" | "slow" | "keys" | "shipFailed" | "shipBlocked" | "repoMap" | "oneByOne"
> = {
  en: {
    title: "Done",
    failedSub: "{n} failed.",
    times: "×{n}",
    timesTitle: "Happened {n} times; the latest is shown",
    newOne: "{n} finished since you last looked",
    newMany: "{n} finished since you last looked",
    caughtUp: "All caught up",
    sub: "Builds, checks, pull requests and map runs from the last two weeks, across {n} repositories",
    sub1: "Builds, checks, pull requests and map runs from the last two weeks",
    show: "Show",
    unread: "New",
    all: "All",
    markAll: "Mark all reviewed",
    select: "Select {what}",
    selectAll: "Select all",
    selected: "{n} selected",
    openPrs: "Open PRs",
    ship: "Ship",
    review: "Mark reviewed",
    archive: "Archive",
    clear: "Clear selection",
    markUnread: "Mark unread",
    open: "Open",
    openPr: "Open PR",
    archived: "Archived {n}",
    undo: "Undo",
    build_ok: "Build done",
    design_ok: "Designs ready",
    design_bad: "No designs",
    checks_ok: "Checks passed",
    checks_bad: "Checks failed",
    pr_opened: "PR opened",
    merged: "Merged",
    pr_checks_ok: "CI passed",
    pr_checks_bad: "CI failed",
    map_run_ok: "Map run passed",
    map_run_bad: "Map run failed",
    into: "into {target}",
    options: "{n} options",
    failing: "Failing: {names}",
    emptyTitle: "Nothing finished yet",
    emptyBody: "Finished builds, checks, pull requests and map runs from every repository land here.",
    allWork: "See all work",
    noneNew: "Nothing new since you last looked.",
    showAll: "Show all",
    loadFailed: "Couldn’t load {repo}: {error}",
    retry: "Try again",
    slow: "Waiting for the background service to read every repository…",
    keys: "↑↓ move · Enter open · X select",
    shipFailed: "{id}: {error}",
    shipBlocked: "{id} can’t open a pull request: {reason}",
    repoMap: "Map",
    oneByOne: "Review one by one",
    oneByOneN: "Review one by one · {n} features",
    oneByOne1: "Review one by one · 1 feature",
  },
  ko: {
    title: "끝난 작업",
    failedSub: "{n}개는 실패했어요.",
    times: "×{n}",
    timesTitle: "{n}번 있었고, 가장 최근 것을 보여 줘요",
    newOne: "마지막 확인 이후 끝난 작업 {n}개",
    newMany: "마지막 확인 이후 끝난 작업 {n}개",
    caughtUp: "모두 확인했어요",
    sub: "저장소 {n}개에서 최근 2주 동안 끝난 빌드, 점검, PR, 지도 실행이에요",
    sub1: "최근 2주 동안 끝난 빌드, 점검, PR, 지도 실행이에요",
    show: "보기",
    unread: "새 항목",
    all: "전체",
    markAll: "모두 확인함",
    select: "{what} 선택",
    selectAll: "전체 선택",
    selected: "{n}개 선택",
    openPrs: "PR 열기",
    ship: "출시",
    review: "확인함으로 표시",
    archive: "보관",
    clear: "선택 해제",
    markUnread: "읽지 않음으로 표시",
    open: "열기",
    openPr: "PR 열기",
    archived: "{n}개 보관함",
    undo: "되돌리기",
    build_ok: "빌드 완료",
    design_ok: "시안 도착",
    design_bad: "시안 없음",
    checks_ok: "점검 통과",
    checks_bad: "점검 실패",
    pr_opened: "PR 열림",
    merged: "병합됨",
    pr_checks_ok: "CI 통과",
    pr_checks_bad: "CI 실패",
    map_run_ok: "지도 실행 통과",
    map_run_bad: "지도 실행 실패",
    into: "{target}에 병합",
    options: "시안 {n}개",
    failing: "실패: {names}",
    emptyTitle: "끝난 작업이 없어요",
    emptyBody: "모든 저장소의 빌드, 점검, PR, 지도 실행 결과가 여기에 모여요.",
    allWork: "전체 작업 보기",
    noneNew: "마지막 확인 이후 새 항목이 없어요.",
    showAll: "전체 보기",
    loadFailed: "{repo}을(를) 불러오지 못했어요: {error}",
    retry: "다시 시도",
    slow: "백그라운드 서비스가 저장소를 읽는 중…",
    keys: "↑↓ 이동 · Enter 열기 · X 선택",
    shipFailed: "{id}: {error}",
    shipBlocked: "{id} PR을 열 수 없어요: {reason}",
    repoMap: "지도",
    oneByOne: "하나씩 검토",
    oneByOneN: "하나씩 검토 · 기능 {n}개",
    oneByOne1: "하나씩 검토 · 기능 1개",
  },
};

type Show = "unread" | "all";

const TAB: Record<Finished["kind"], NeedTab> = { build: "changes", design: "design", checks: "checks", pr_opened: "ship", merged: "ship", pr_checks: "ship", map_run: "checks" };

function useWhat() {
  const t = useT(text);
  return (item: Finished) => {
    const ok = item.ok ? "ok" : "bad";
    switch (item.kind) {
      case "pr_opened":
        return t("pr_opened");
      case "merged":
        return t("merged");
      case "build":
        return item.ok ? t("build_ok") : runEndText(buildEnd(item), "build");
      default:
        return t(`${item.kind}_${ok}`);
    }
  };
}

/** Why a build that is not ok ended; unknown when the run recorded no reason. */
function buildEnd(item: Finished) {
  const end = runEndOf(item);
  return end && end !== "finished" ? end : "unknown";
}

function useDetail() {
  const t = useT(text);
  return (item: Finished) => {
    if ((item.kind === "merged" || item.kind === "pr_opened") && item.detail) return t("into", { target: item.detail });
    if (item.kind === "design" && item.ok) return t("options", { n: item.detail });
    if (item.kind === "pr_checks" && !item.ok && item.detail) return t("failing", { names: item.detail });
    if (item.kind === "map_run") return item.detail;
    return "";
  };
}

type RowProps = { d: DoneEntry; unread: boolean; selected: boolean; onSelect: () => void; onOpen: () => void; onUnread: () => void };

function Row({ d, unread, selected, onSelect, onOpen, onUnread }: RowProps) {
  const t = useT(text);
  const what = useWhat();
  const detail = useDetail()(d.item);
  const { item } = d;
  const name = item.feature ? `${item.feature} · ${item.title}` : item.title;
  const keyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (e.key.toLowerCase() === "x" && !e.metaKey && !e.ctrlKey) {
      e.preventDefault();
      onSelect();
    }
  };
  return (
    <div className={`${styles.doneRow} ${selected ? styles.doneRowOn : ""}`}>
      <input type="checkbox" className={styles.check} checked={selected} onChange={onSelect} aria-label={t("select", { what: name })} />
      <span className={unread ? styles.unreadDot : styles.readDot} role="img" aria-label={unread ? t("unread") : undefined} aria-hidden={!unread} />
      <button className={styles.doneOpen} data-nav onClick={onOpen} onKeyDown={keyDown} aria-label={`${what(item)}: ${name}`}>
        <StatusIcon state={item.ok ? "done" : workFailed(item) ? "failed" : "needs_you"} progress={1} />
        <span className={styles.id}>{item.feature ?? t("repoMap")}</span>
        <Truncate className={`${styles.name} ${unread ? styles.nameUnread : ""}`}>{item.title}</Truncate>
        {d.same.length > 0 && (
          <span className={styles.times} title={t("timesTitle", { n: d.same.length + 1 })}>
            {t("times", { n: d.same.length + 1 })}
          </span>
        )}
        {detail && (
          <span className={styles.detail} title={detail}>
            {detail}
          </span>
        )}
        <span className={styles.what}>{what(item)}</span>
        <span className={styles.repo} title={d.repo.name}>
          {d.repo.name}
        </span>
        <span className={styles.when}>{relativeTime(item.at_ms)}</span>
      </button>
      <span className={styles.actionCell}>
        {!unread && (
          <button className={styles.ghostSmall} onClick={onUnread}>
            {t("markUnread")}
          </button>
        )}
        {item.url ? (
          <Button kind="ghost" onClick={() => void openUrl(item.url ?? "")} icon={<Icon name="release" size={12} />}>
            {t("openPr")}
          </Button>
        ) : (
          <Button kind="ghost" onClick={onOpen}>
            {t("open")}
          </Button>
        )}
      </span>
    </div>
  );
}

function featureOf(all: { repo: string; list: FeatureView[] | undefined }[], d: DoneItem) {
  return all.find((a) => a.repo === d.repo.path)?.list?.find((f) => f.id === d.item.feature);
}

export function DoneScreen() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const current = useRoute((s) => s.repo);
  const openFeature = useOpenFeature();
  const { loads, items } = useDoneItems();
  const features = useAllFeatures().map((l) => ({ repo: l.repo.path, list: l.data }));
  const since = useDoneInbox((s) => s.since);
  const marks = useDoneInbox((s) => s.marks);
  const review = useDoneInbox((s) => s.review);
  const unreadMark = useDoneInbox((s) => s.unread);
  const archive = useDoneInbox((s) => s.archive);
  const restore = useDoneInbox((s) => s.restore);
  const reviewAll = useDoneInbox((s) => s.reviewAll);
  const [show, setShow] = useState<Show>("unread");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [undo, setUndo] = useState<string[] | null>(null);
  const sorted = collapseDone(sortDone(items));
  const keyOf = (d: DoneItem) => doneKey(d.repo.path, d.item);
  const isUnread = (d: DoneEntry) => isUnreadEntry({ since, marks }, d);
  const failed = sorted.filter((d) => isUnread(d) && workFailed(d.item)).length;
  const unreadCount = sorted.filter(isUnread).length;
  const units = doneUnits(sorted.filter(isUnread));
  const list = show === "unread" ? sorted.filter(isUnread) : sorted;
  const selected = list.filter((d) => picked.has(keyOf(d)));
  const pending = loads.some((l) => l.pending && !l.error);
  const slow = useSlow(pending);
  const anyLoaded = loads.some((l) => l.data);

  useEffect(() => {
    if (!undo) return;
    const id = setTimeout(() => setUndo(null), 6000);
    return () => clearTimeout(id);
  }, [undo]);

  const toggle = (key: string) =>
    setPicked((p) => {
      const next = new Set(p);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  const clear = () => setPicked(new Set());

  const open = (d: DoneEntry) => {
    review(entryKeys(d));
    if (d.item.feature) openFeature(d.repo, d.item.feature, TAB[d.item.kind]);
    else {
      if (d.repo.path !== current?.path) setRepo(d.repo);
      go({ name: "map" });
    }
  };

  const shippable = selected.filter((d) => {
    const f = featureOf(features, d);
    return f && needOf(f)?.kind === "ready";
  });
  const withPr = selected.filter((d) => d.item.url);
  const prUrls = [...new Set(withPr.map((d) => d.item.url ?? ""))];

  const ship = useMutation({
    mutationFn: async (batch: DoneEntry[]) => {
      const errors: string[] = [];
      for (const d of batch) {
        const id = d.item.feature ?? "";
        try {
          const options = await call("ship.options", { repo: d.repo.path, id });
          if (options.pull_request_blocked) {
            errors.push(t("shipBlocked", { id, reason: options.pull_request_blocked }));
            continue;
          }
          await call("ship.run", { repo: d.repo.path, id, method: "pull_request", text: null });
        } catch (e) {
          errors.push(t("shipFailed", { id, error: e instanceof Error ? e.message : String(e) }));
        }
      }
      if (errors.length > 0) throw new Error(errors.join(" · "));
    },
    onSettled: (_data, _error, batch) => review(batch.flatMap(entryKeys)),
  });

  const doArchive = (keys: string[]) => {
    archive(keys);
    review(keys);
    setUndo(keys);
    clear();
  };

  const empty = !pending && anyLoaded && sorted.length === 0 && !loads.some((l) => l.error);
  const sub = loads.length === 1 ? t("sub1") : t("sub", { n: loads.length });

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("title") }]}
        tools={
          sorted.length > 0 && (
            <>
              {sorted.some((d) => d.item.feature) && (
                <Button kind="ghost" icon={<Icon name="eyes" size={14} />} onClick={() => go({ name: "review" })}>
                  {units.features > 0 ? t.plural(units.features, "oneByOne1", "oneByOneN") : t("oneByOne")}
                </Button>
              )}
              <Button kind="ghost" icon={<Icon name="check" size={14} />} disabled={unreadCount === 0} onClick={() => reviewAll()}>
                {t("markAll")}
              </Button>
            </>
          )
        }
      />
      <div className={screenStyles.body}>
        <Page>
        {empty ? (
          <StateCard icon="inbox" title={t("emptyTitle")} actions={<Button onClick={() => go({ name: "work" })}>{t("allWork")}</Button>}>
            <p>{t("emptyBody")}</p>
          </StateCard>
        ) : (
          <>
            <PageTitle
              title={unreadCount > 0 ? t.plural(unreadCount, "newOne", "newMany") : t("caughtUp")}
              sub={failed > 0 ? `${t("failedSub", { n: failed })} ${sub}` : sub}
              aside={<KeysHint select />}
            />
            <Toolbar>
              <Segmented<Show>
                label={t("show")}
                value={show}
                onChange={setShow}
                options={[
                  { value: "unread", label: t("unread"), count: unreadCount },
                  { value: "all", label: t("all"), count: sorted.length },
                ]}
              />
            </Toolbar>
            {slow && <p className={styles.slow}>{t("slow")}</p>}
            {loads
              .filter((l) => l.error)
              .map((l) => (
                <Notice key={l.repo.path} action={<Button onClick={l.refetch}>{t("retry")}</Button>}>
                  {t("loadFailed", { repo: l.repo.name, error: l.error?.message ?? "" })}
                </Notice>
              ))}
            {ship.error && <Notice onDismiss={() => ship.reset()}>{ship.error.message}</Notice>}
            <div className={styles.card}>
              <div className={styles.listHead}>
                <input
                  type="checkbox"
                  className={styles.check}
                  aria-label={t("selectAll")}
                  checked={list.length > 0 && selected.length === list.length}
                  disabled={list.length === 0}
                  onChange={() => (selected.length === list.length ? clear() : setPicked(new Set(list.map(keyOf))))}
                />
                {selected.length > 0 ? (
                  <div className={styles.selection} role="toolbar" aria-label={t("selected", { n: selected.length })}>
                    <span className={styles.selectionCount}>{t("selected", { n: selected.length })}</span>
                    {prUrls.length > 0 && (
                      <Button kind="ghost" icon={<Icon name="release" size={12} />} onClick={() => prUrls.forEach((u) => void openUrl(u))}>
                        {t("openPrs")} {prUrls.length}
                      </Button>
                    )}
                    {shippable.length > 0 && (
                      <Button kind="ghost" icon={<Icon name="rocket" size={12} />} disabled={ship.isPending} onClick={() => ship.mutate(shippable)}>
                        {t("ship")} {shippable.length}
                      </Button>
                    )}
                    <Button kind="ghost" icon={<Icon name="check" size={12} />} onClick={() => (review(selected.flatMap(entryKeys)), clear())}>
                      {t("review")}
                    </Button>
                    <Button kind="ghost" icon={<Icon name="inbox" size={12} />} onClick={() => doArchive(selected.flatMap(entryKeys))}>
                      {t("archive")}
                    </Button>
                    <span className={styles.grow} />
                    <Button kind="ghost" onClick={clear}>
                      {t("clear")}
                    </Button>
                  </div>
                ) : (
                  <span>{t("selectAll")}</span>
                )}
              </div>
              {pending && !anyLoaded ? (
                [0, 1, 2].map((i) => (
                  <div key={i} className={styles.skeletonRow}>
                    <span className={`${styles.skeletonBar} ${styles.skeletonShort}`} />
                    <span className={styles.skeletonBar} />
                  </div>
                ))
              ) : list.length === 0 ? (
                <p className={styles.none}>
                  {t("noneNew")}
                  <button className={styles.textLink} onClick={() => setShow("all")}>
                    {t("showAll")}
                  </button>
                </p>
              ) : (
                <div onKeyDown={moveFocus}>
                  {list.map((d) => (
                    <Row
                      key={keyOf(d)}
                      d={d}
                      unread={isUnread(d)}
                      selected={picked.has(keyOf(d))}
                      onSelect={() => toggle(keyOf(d))}
                      onOpen={() => open(d)}
                      onUnread={() => unreadMark(keyOf(d))}
                    />
                  ))}
                </div>
              )}
            </div>
          </>
        )}
        </Page>
      </div>
      {undo && (
        <div className={styles.undo} role="status">
          {t("archived", { n: undo.length })}
          <Button kind="ghost" onClick={() => (restore(undo), setUndo(null))}>
            {t("undo")}
          </Button>
        </div>
      )}
    </>
  );
}
