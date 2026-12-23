import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { call, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd, StateCard, StatusIcon } from "@threadline/ui";
import { GROUP_LABEL, headline, isUnread, rowsOf, statusOf, useInbox, usePins, waitsOnYou, type WorkRow } from "../../entities/feature";
import { useTermAgents } from "../../entities/term-agent";
import { useGuide } from "../../shared/guide";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { KeysHint, Page, PageTitle, Segmented, Truncate } from "../../shared/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./FeatureList.module.css";

const text: Dict<
  | "features" | "newFeature" | "newFeatureTitle" | "emptyTitle" | "emptyBody" | "orPress" | "fromIssue"
  | "needOne" | "needMany" | "working" | "nothing" | "summary" | "others" | "inProgress" | "shipped" | "all"
  | "noneWaiting" | "noneYet" | "workingBadge" | "waitingLabel" | "pin" | "unpin" | "pinFailed" | "markUnread" | "markUnreadTitle" | "unread" | "stackedOn"
> = {
  en: {
    features: "Features",
    newFeature: "New feature",
    newFeatureTitle: "New feature (⌘N)",
    emptyTitle: "Start your first feature",
    emptyBody: "Describe it, approve the spec, and an agent builds it on its own branch.",
    orPress: "or press",
    fromIssue: "start from an issue",
    needOne: "{n} feature needs you",
    needMany: "{n} features need you",
    working: "Agents are working on {n}",
    nothing: "Nothing needs you",
    summary: "{active} in progress · {working} with an agent running · {shipped} shipped",
    others: "Others in progress",
    inProgress: "In progress",
    shipped: "Shipped",
    all: "All",
    noneWaiting: "Nothing waits on you.",
    noneYet: "Nothing here yet.",
    workingBadge: "Working",
    waitingLabel: "Filter features",
    pin: "Pin {id} to the sidebar",
    unpin: "Unpin {id} from the sidebar",
    pinFailed: "Couldn’t save pins. Try again.",
    markUnread: "Mark unread",
    markUnreadTitle: "Mark {id} unread",
    unread: "Unread",
    stackedOn: "on {id}",
  },
  ko: {
    features: "기능",
    newFeature: "새 기능",
    newFeatureTitle: "새 기능 (⌘N)",
    emptyTitle: "첫 기능을 시작해 보세요",
    emptyBody: "만들 것을 적고 스펙을 승인하면 에이전트가 자기 브랜치에서 만들어요.",
    orPress: "또는",
    fromIssue: "이슈에서 시작",
    needOne: "기능 {n}개가 나를 기다려요",
    needMany: "기능 {n}개가 나를 기다려요",
    working: "에이전트가 {n}개를 작업하고 있어요",
    nothing: "기다리는 일이 없어요",
    summary: "진행 중 {active} · 에이전트 실행 중 {working} · 출시됨 {shipped}",
    others: "나머지 진행 중",
    inProgress: "진행 중",
    shipped: "출시됨",
    all: "전체",
    noneWaiting: "나를 기다리는 기능이 없어요.",
    noneYet: "아직 없어요.",
    workingBadge: "작업 중",
    waitingLabel: "기능 걸러 보기",
    pin: "{id} 사이드바에 고정",
    unpin: "{id} 사이드바 고정 해제",
    pinFailed: "고정 목록을 저장하지 못했어요.",
    markUnread: "읽지 않음으로 표시",
    markUnreadTitle: "{id} 읽지 않음으로 표시",
    unread: "읽지 않음",
    stackedOn: "{id} 위",
  },
};



type Pin = { pinned: boolean; onPin: () => void };

function PinToggle({ f, pinned, onPin }: { f: FeatureView } & Pin) {
  const t = useT(text);
  const label = t(pinned ? "unpin" : "pin", { id: f.id });
  return (
    <button className={pinned ? styles.pinOn : styles.pin} aria-pressed={pinned} aria-label={label} title={label} onClick={onPin}>
      <Icon name="pin" size={14} />
    </button>
  );
}

/** One row for every feature, in every tab, so the columns line up: unread, status, id, title, what happens next, pin, age, the next step. */
function Row({ row, pinned, onPin }: { row: WorkRow } & Pin) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const show = useGuide((s) => s.show);
  const { f } = row;
  const need = waitsOnYou(row) ? row.need : null;
  const unread = useInbox((s) => !!need && isUnread(s.reads, row.repo.path, f, need));
  const markUnread = useInbox((s) => s.markUnread);
  const open = () => {
    go({ name: "feature", id: f.id });
    if (need) show(need.tab);
  };
  const status = statusOf(f);
  const running = f.last_run?.running || f.checks?.running;
  const next = need?.text ?? headline(f).text;
  const title = f.stacked_on ? `${f.title} · ${t("stackedOn", { id: f.stacked_on })}` : f.title;
  return (
    <div className={styles.row}>
      {need && !unread ? (
        <button className={styles.readMark} aria-label={t("markUnreadTitle", { id: f.id })} title={t("markUnread")} onClick={() => markUnread(row.repo.path, f.id)} />
      ) : (
        <span className={unread ? styles.unreadDot : styles.readDot} role="img" aria-label={unread ? t("unread") : undefined} aria-hidden={!unread} />
      )}
      <StatusIcon state={need?.kind === "failed" ? "failed" : need ? "needs_you" : status.state} progress={status.progress} />
      <span className={styles.id}>{f.id}</span>
      <button className={styles.rowText} data-row onClick={open}>
        <Truncate className={`${styles.name} ${unread ? styles.nameUnread : ""}`} title={title}>
          {f.title}
          {f.stacked_on && (
            <span className={styles.stacked}>
              {" · "}
              <Icon name="stack" size={11} />
              {t("stackedOn", { id: f.stacked_on })}
            </span>
          )}
        </Truncate>
        <span className={styles.stage} title={next}>
          {running && <span className={styles.pulse} role="img" aria-label={t("workingBadge")} />}
          <span className={styles.stageText}>{next}</span>
        </span>
      </button>
      <PinToggle f={f} pinned={pinned} onPin={onPin} />
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
      <span className={styles.actionCell}>{need && <Button onClick={open}>{need.action}</Button>}</span>
    </div>
  );
}

type Tab = "needs" | "active" | "shipped" | "all";

const typing = (el: Element | null) => !!el && (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement || (el as HTMLElement).isContentEditable);

/** ↑↓ (or J and K) move between rows and Enter opens one, as in every list. */
function useRowKeys() {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || typing(document.activeElement) || document.querySelector("dialog[open]")) return;
      const step = e.key === "ArrowDown" || e.code === "KeyJ" ? 1 : e.key === "ArrowUp" || e.code === "KeyK" ? -1 : 0;
      const rows = [...(ref.current?.querySelectorAll<HTMLButtonElement>("[data-row]") ?? [])];
      if (!step || !rows.length) return;
      e.preventDefault();
      const at = rows.indexOf(document.activeElement as HTMLButtonElement);
      const next = at < 0 ? (step > 0 ? 0 : rows.length - 1) : Math.min(rows.length - 1, Math.max(0, at + step));
      rows[next]?.focus();
      rows[next]?.scrollIntoView({ block: "nearest" });
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  return ref;
}

export function FeatureListScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const terminals = useTermAgents().data;
  const pins = usePins(repo.path);
  const pin = (f: FeatureView): Pin => ({ pinned: pins.isPinned(f.id), onPin: () => pins.toggle(f.id) });
  const all = rowsOf(repo, features.data ?? [], terminals);
  const [picked, setTab] = useState<Tab | null>(null);
  const rowsRef = useRowKeys();
  const order = { failed: 0, approve: 1, decide: 2, ready: 3 } as const;
  const needs = all.filter(waitsOnYou).sort((a, b) => order[a.need?.kind ?? "ready"] - order[b.need?.kind ?? "ready"] || b.f.updated_ms - a.f.updated_ms);
  const working = all.filter((r) => r.f.last_run?.running || r.f.checks?.running).length;
  const shipped = all.filter((r) => r.f.group === "shipped");
  const active = all.filter((r) => r.f.group !== "shipped");
  const tab: Tab = picked ?? (needs.length > 0 ? "needs" : "active");
  const list = tab === "needs" ? needs : tab === "all" ? all : tab === "shipped" ? shipped : active;

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("features") }]}
        primary={
          all.length > 0 && (
            <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })} title={t("newFeatureTitle")}>
              {t("newFeature")}
            </Button>
          )
        }
      />
      <div ref={rowsRef} className={screenStyles.body}>
        <Page>
          {features.error && <Notice>{features.error.message}</Notice>}
          {pins.error && <Notice onDismiss={() => pins.reset()}>{t("pinFailed")}</Notice>}
          {features.isPending && (
            <div className={styles.card}>
              {[0, 1, 2].map((i) => (
                <div key={i} className={styles.skeletonRow}>
                  <span className={styles.skeletonBar} />
                </div>
              ))}
            </div>
          )}
          {features.isSuccess && all.length === 0 && (
            <StateCard
              icon="features"
              title={t("emptyTitle")}
              actions={
                <>
                  <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
                    {t("newFeature")}
                  </Button>
                  <Button kind="ghost" onClick={() => go({ name: "new", from: "issue" })}>
                    {t("fromIssue")}
                  </Button>
                  <span className={styles.hint}>
                    {t("orPress")} <Kbd>⌘N</Kbd>
                  </span>
                </>
              }
            >
              <p>{t("emptyBody")}</p>
            </StateCard>
          )}
          {all.length > 0 && (
            <>
              <PageTitle
                title={needs.length > 0 ? t.plural(needs.length, "needOne", "needMany") : working > 0 ? t("working", { n: working }) : t("nothing")}
                sub={t("summary", { active: active.length, working, shipped: shipped.length })}
                aside={<KeysHint />}
              />
              <section className={styles.listSection} aria-label={t("features")}>
                <Segmented<Tab>
                  label={t("waitingLabel")}
                  value={tab}
                  onChange={setTab}
                  options={[
                    { value: "needs", label: GROUP_LABEL.needs_you, count: needs.length },
                    { value: "active", label: t("inProgress"), count: active.length },
                    { value: "shipped", label: t("shipped"), count: shipped.length },
                    { value: "all", label: t("all"), count: all.length },
                  ]}
                />
                <div className={styles.card}>
                  {list.length === 0 && <p className={styles.noneInTab}>{tab === "needs" ? t("noneWaiting") : t("noneYet")}</p>}
                  {list.map((r) => (
                    <Row key={r.f.id} row={r} {...pin(r.f)} />
                  ))}
                </div>
              </section>
            </>
          )}
        </Page>
      </div>
    </>
  );
}
