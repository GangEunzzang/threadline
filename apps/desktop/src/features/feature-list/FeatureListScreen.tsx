import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { call, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd, StatusIcon } from "@threadline/ui";
import { GROUP_LABEL, headline, isUnread, needOf, statusOf, useInbox, usePins, type Need } from "../../entities/feature";
import { useGuide } from "../../shared/guide";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useTrySample } from "../../shared/useTrySample";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./FeatureList.module.css";

const text: Dict<
  | "features" | "newFeature" | "newFeatureTitle" | "emptyTitle" | "emptyBody" | "orPress" | "trySample" | "settingUp"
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
    trySample: "try a sample project",
    settingUp: "Setting up the sample…",
    needOne: " feature needs you",
    needMany: " features need you",
    working: "Agents are working on {n}",
    nothing: "Nothing needs you",
    summary: "{active} in progress · {working} working · {shipped} shipped",
    others: "Others in progress",
    inProgress: "In progress",
    shipped: "Shipped",
    all: "All",
    noneWaiting: "Everything in progress is waiting on you, above.",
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
    emptyBody: "만들 걸 적고 스펙을 승인하면, 에이전트가 자기 브랜치에서 만들어요.",
    orPress: "또는",
    trySample: "샘플 프로젝트로 해 보기",
    settingUp: "샘플을 준비하는 중…",
    needOne: "개 기능이 나를 기다려요",
    needMany: "개 기능이 나를 기다려요",
    working: "에이전트가 {n}개를 작업하고 있어요",
    nothing: "기다리는 일이 없어요",
    summary: "진행 중 {active} · 작업 중 {working} · 출시 {shipped}",
    others: "나머지 진행 중",
    inProgress: "진행 중",
    shipped: "출시됨",
    all: "전체",
    noneWaiting: "진행 중인 기능은 모두 위에서 나를 기다리고 있어요.",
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

function Stacked({ f }: { f: FeatureView }) {
  const t = useT(text);
  if (!f.stacked_on) return null;
  return (
    <span className={styles.stacked}>
      {" · "}
      <Icon name="stack" size={11} />
      {t("stackedOn", { id: f.stacked_on })}
    </span>
  );
}

function NeedRow({ repo, f, need, pinned, onPin }: { repo: string; f: FeatureView; need: Need } & Pin) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const show = useGuide((s) => s.show);
  const unread = useInbox((s) => isUnread(s.reads, repo, f, need));
  const markUnread = useInbox((s) => s.markUnread);
  const open = () => {
    go({ name: "feature", id: f.id });
    show(need.tab);
  };
  const status = statusOf(f);
  return (
    <div className={styles.row}>
      <span className={unread ? styles.unreadDot : styles.readDot} role="img" aria-label={unread ? t("unread") : undefined} aria-hidden={!unread} />
      <StatusIcon state={need.kind === "failed" ? "failed" : "needs_you"} progress={status.progress} />
      <span className={styles.id}>{f.id}</span>
      <button className={styles.rowText} data-row onClick={open}>
        <span className={`${styles.name} ${unread ? styles.nameUnread : ""}`}>
          {f.title}
          <Stacked f={f} />
        </span>
        <span className={styles.stage}>{need.text}</span>
      </button>
      <span className={styles.hoverCell}>
        {!unread && (
          <button className={styles.markUnread} title={t("markUnreadTitle", { id: f.id })} onClick={() => markUnread(repo, f.id)}>
            {t("markUnread")}
          </button>
        )}
        <PinToggle f={f} pinned={pinned} onPin={onPin} />
      </span>
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
      <span className={styles.actionCell}>
        <Button kind={need.kind === "failed" ? "primary" : "secondary"} onClick={open}>
          {need.action}
        </Button>
      </span>
    </div>
  );
}

function Row({ f, pinned, onPin }: { f: FeatureView } & Pin) {
  const go = useRoute((s) => s.go);
  const t = useT(text);
  const line = headline(f);
  const status = statusOf(f);
  const running = f.last_run?.running || f.checks?.running;
  return (
    <div className={styles.row}>
      <span className={styles.readDot} aria-hidden />
      <StatusIcon state={status.state} progress={status.progress} />
      <span className={styles.id}>{f.id}</span>
      <button className={styles.rowText} data-row onClick={() => go({ name: "feature", id: f.id })}>
        <span className={styles.name}>
          {f.title}
          <Stacked f={f} />
        </span>
        <span className={styles.stage}>{line.text}</span>
      </button>
      <span className={styles.hoverCell}>
        {running && (
          <span className={styles.agent}>
            <span className={styles.pulse} />
            {t("workingBadge")}
          </span>
        )}
        <PinToggle f={f} pinned={pinned} onPin={onPin} />
      </span>
      <span className={styles.when}>{relativeTime(f.updated_ms)}</span>
    </div>
  );
}

type Tab = "active" | "shipped" | "all";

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
  const sample = useTrySample();
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const pins = usePins(repo.path);
  const pin = (f: FeatureView): Pin => ({ pinned: pins.isPinned(f.id), onPin: () => pins.toggle(f.id) });
  const all = features.data ?? [];
  const [tab, setTab] = useState<Tab>("active");
  const rowsRef = useRowKeys();
  const needs = all.flatMap((f) => {
    const need = needOf(f);
    return need ? [{ f, need }] : [];
  });
  const order = { failed: 0, approve: 1, decide: 2, ready: 3 } as const;
  needs.sort((a, b) => order[a.need.kind] - order[b.need.kind] || b.f.updated_ms - a.f.updated_ms);
  const working = all.filter((f) => f.last_run?.running || f.checks?.running).length;
  const shipped = all.filter((f) => f.group === "shipped");
  const waiting = new Set(needs.map((n) => n.f.id));
  const list = tab === "all" ? all : tab === "shipped" ? shipped : all.filter((f) => f.group !== "shipped" && !waiting.has(f.id));

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("features") }]}
        right={
          all.length > 0 && (
            <Button kind="primary" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })} title={t("newFeatureTitle")}>
              {t("newFeature")}
            </Button>
          )
        }
      />
      <div ref={rowsRef} className={`${screenStyles.body} ${styles.page}`}>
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
          <div className={styles.empty}>
            <span className={styles.emptyIcon}>
              <Icon name="plus" size={22} />
            </span>
            <p className={styles.emptyTitle}>{t("emptyTitle")}</p>
            <span>{t("emptyBody")}</span>
            <Button kind="primary" size="large" onClick={() => go({ name: "new" })}>
              {t("newFeature")}
            </Button>
            <span className={styles.hint}>
              {t("orPress")} <Kbd>⌘N</Kbd> ·{" "}
              <button className={styles.inlineLink} onClick={() => sample.mutate()} disabled={sample.isPending}>
                {sample.isPending ? t("settingUp") : t("trySample")}
              </button>
            </span>
            {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}
          </div>
        )}
        {all.length > 0 && (
          <>
            <section className={styles.hero} aria-label={t("features")}>
              <h1 className={styles.heroTitle}>
                {needs.length > 0 ? (
                  <>
                    <span className={styles.heroNum}>{needs.length}</span>
                    {t.plural(needs.length, "needOne", "needMany")}
                  </>
                ) : working > 0 ? (
                  <>{t("working", { n: working })}</>
                ) : (
                  <>{t("nothing")}</>
                )}
              </h1>
              <p className={styles.heroSub}>
                {t("summary", { active: all.length - shipped.length, working, shipped: shipped.length })}
              </p>
            </section>
            {needs.length > 0 && (
              <section className={styles.listSection} aria-label={t("nothing")}>
                <div className={styles.listHead}>
                  <h2 className={styles.sectionTitle}>
                    {GROUP_LABEL.needs_you} <span className={styles.groupCount}>{needs.length}</span>
                  </h2>
                </div>
                <div className={styles.card}>
                  {needs.map(({ f, need }) => (
                    <NeedRow key={f.id} repo={repo.path} f={f} need={need} {...pin(f)} />
                  ))}
                </div>
              </section>
            )}
            <section className={styles.listSection} aria-label={t("all")}>
              <div className={styles.listHead}>
                <h2 className={styles.sectionTitle}>
                  {t("features")} <span className={styles.groupCount}>{list.length}</span>
                </h2>
                <div className={styles.pills} role="tablist" aria-label={t("waitingLabel")}>
                  {(
                    [
                      ["active", needs.length > 0 ? t("others") : t("inProgress")],
                      ["shipped", t("shipped")],
                      ["all", t("all")],
                    ] as const
                  ).map(([id, label]) => (
                    <button key={id} role="tab" aria-selected={tab === id} className={tab === id ? styles.pillOn : styles.pill} onClick={() => setTab(id)}>
                      {label}
                    </button>
                  ))}
                </div>
              </div>
              <div className={styles.card}>
                {list.length === 0 && <p className={styles.noneInTab}>{tab === "active" && needs.length > 0 ? t("noneWaiting") : t("noneYet")}</p>}
                {list.map((f) => (
                  <Row key={f.id} f={f} {...pin(f)} />
                ))}
              </div>
            </section>
          </>
        )}
      </div>
    </>
  );
}
