import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type FeatureView, type ReviewPack } from "@threadline/api-client";
import { Button, Icon, Kbd, StateCard, StatusIcon } from "@threadline/ui";
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { doneWhenOf, statusOf } from "../../entities/feature";
import { CodeChanged, ScreensChanged, useCodeChangedTitle } from "../../entities/map";
import { RunReplay } from "../../entities/run";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { InlineMarkdown, Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime, ago } from "../../shared/time";
import { Page, Segmented, Truncate } from "../../shared/ui";
import { useAllFeatures, useDoneItems } from "./data";
import { collapseDone, doneKey, doneUnits, isUnreadDone, isUnreadEntry, sortDone, useDoneInbox, type DoneItem } from "./model";
import { afterPack, approveKind, besidePack, packsOf, type Pack } from "./packs";
import { useOpenFeature } from "./WorkScreen";
import styles from "./Review.module.css";

const text: Dict<
  | "units" | "crit_done" | "crit_partial" | "crit_open" | "done" | "title" | "toReview" | "all" | "show" | "select" | "selectAll" | "selected" | "approveN" | "clear" | "approve" | "approveShip" | "sendBack"
  | "asked" | "changes" | "filesOne" | "filesMany" | "root" | "screens" | "noScreens" | "noMap" | "replay" | "noReplay" | "checks" | "pr"
  | "checksNone" | "checksRunning" | "checksPassed" | "checksFailed" | "checksStale" | "screenChecks" | "ciFailing" | "prOpen" | "prMerged" | "prClosed" | "noPr" | "noPrReady"
  | "openPr" | "openFeature" | "reviewed" | "noteLabel" | "notePlaceholder" | "send" | "sending" | "cancel" | "sentBack" | "approved" | "shipped" | "keys"
  | "emptyTitle" | "emptyBody" | "allCaught" | "showAll" | "backToDone" | "loading" | "shipBlocked" | "failed" | "slow" | "from"
> = {
  en: {
    units: "{runs} finished in {features} features",
    crit_done: "Met",
    crit_partial: "Partly",
    crit_open: "Not yet",
    done: "Done",
    title: "Review",
    toReview: "To review",
    all: "All",
    show: "Show",
    select: "Select {what}",
    selectAll: "Select all",
    selected: "{n} selected",
    approveN: "Approve {n}",
    clear: "Clear",
    approve: "Approve",
    approveShip: "Approve and open PR",
    sendBack: "Send back",
    asked: "What was asked",
    changes: "Changes",
    filesOne: "{n} file",
    filesMany: "{n} files",
    root: "Top folder",
    screens: "Screens this changed",
    noScreens: "It changes no screen on the map.",
    noMap: "There’s no map, so the screens it changed aren’t known.",
    replay: "Latest run",
    noReplay: "No run of its screens yet. Run its screen checks to record one.",
    checks: "Checks",
    pr: "Pull request",
    checksNone: "Checks not run",
    checksRunning: "Checks running",
    checksPassed: "Checks passed",
    checksFailed: "Checks failed",
    checksStale: "Checks out of date",
    screenChecks: "Screen checks {passed}/{total}",
    ciFailing: "CI failing: {names}",
    prOpen: "Open",
    prMerged: "Merged",
    prClosed: "Closed",
    noPr: "No pull request",
    noPrReady: "No pull request yet: Approve opens one",
    openPr: "Open PR",
    openFeature: "Open feature",
    reviewed: "Reviewed",
    noteLabel: "What should the agent change?",
    notePlaceholder: "Say what to fix. Enter sends, Shift+Enter for a new line.",
    send: "Send back",
    sending: "Sending…",
    cancel: "Cancel",
    sentBack: "Sent {id} back to the agent",
    approved: "Marked {n} reviewed",
    shipped: "Opened {n} pull requests",
    keys: "J K move · A approve · R send back · X select",
    emptyTitle: "Nothing to review",
    emptyBody: "Finished features land here, one page each, from every repository.",
    allCaught: "All caught up. Finished work you already reviewed is under All.",
    showAll: "Show all",
    backToDone: "Back to Done",
    loading: "Putting the pack together…",
    shipBlocked: "{id} can’t open a pull request: {reason}",
    failed: "{id}: {error}",
    slow: "Waiting for the background service to read every repository…",
    from: "{repo} · finished {when}",
  },
  ko: {
    units: "끝난 작업 {runs}개 · 기능 {features}개",
    crit_done: "충족",
    crit_partial: "일부",
    crit_open: "아직",
    done: "끝난 작업",
    title: "검토",
    toReview: "검토할 기능",
    all: "전체",
    show: "보기",
    select: "{what} 선택",
    selectAll: "전체 선택",
    selected: "{n}개 선택",
    approveN: "{n}개 승인",
    clear: "해제",
    approve: "승인",
    approveShip: "승인하고 PR 열기",
    sendBack: "돌려보내기",
    asked: "요청한 것",
    changes: "변경",
    filesOne: "파일 {n}개",
    filesMany: "파일 {n}개",
    root: "최상위 폴더",
    screens: "바꾼 화면",
    noScreens: "지도에 있는 화면은 바꾸지 않았어요.",
    noMap: "지도가 없어서 바꾼 화면을 알 수 없어요.",
    replay: "최근 실행",
    noReplay: "아직 화면 실행 기록이 없어요. 화면 점검을 실행하면 남아요.",
    checks: "점검",
    pr: "PR",
    checksNone: "점검 안 함",
    checksRunning: "점검 중",
    checksPassed: "점검 통과",
    checksFailed: "점검 실패",
    checksStale: "점검 오래됨",
    screenChecks: "화면 점검 {passed}/{total}",
    ciFailing: "CI 실패: {names}",
    prOpen: "열림",
    prMerged: "병합됨",
    prClosed: "닫힘",
    noPr: "PR 없음",
    noPrReady: "아직 PR 없음: 승인하면 열려요",
    openPr: "PR 열기",
    openFeature: "기능 열기",
    reviewed: "확인함",
    noteLabel: "에이전트가 무엇을 고쳐야 하나요?",
    notePlaceholder: "고칠 점 입력. Enter로 보내기, Shift+Enter로 줄 바꿈",
    send: "돌려보내기",
    sending: "보내는 중…",
    cancel: "취소",
    sentBack: "{id}을(를) 에이전트에게 돌려보냄",
    approved: "{n}개 확인함으로 표시",
    shipped: "PR {n}개 열림",
    keys: "J K 이동 · A 승인 · R 돌려보내기 · X 선택",
    emptyTitle: "검토할 기능이 없어요",
    emptyBody: "모든 저장소에서 끝난 기능이 한 장씩 여기에 모여요.",
    allCaught: "모두 검토했어요. 이미 본 작업은 전체에 있어요.",
    showAll: "전체 보기",
    backToDone: "끝난 작업으로 돌아가기",
    loading: "검토 자료 모으는 중…",
    shipBlocked: "{id} PR을 열 수 없어요: {reason}",
    failed: "{id}: {error}",
    slow: "백그라운드 서비스가 저장소를 읽는 중…",
    from: "{repo} · {when} 끝남",
  },
};

type Show = "unread" | "all";

const typing = (el: EventTarget | null) => el instanceof HTMLElement && (el.matches("input, textarea, select, [contenteditable=true]") || !!el.closest("dialog[open]"));

type Tone = "ok" | "bad" | "accent" | "you" | "none";

function checksOf(f: FeatureView): { tone: Tone; key: "checksNone" | "checksRunning" | "checksStale" | "checksPassed" | "checksFailed" } {
  const c = f.checks;
  if (!c) return { tone: "none", key: "checksNone" };
  if (c.running) return { tone: "accent", key: "checksRunning" };
  if (c.stale) return { tone: "none", key: "checksStale" };
  return c.ok ? { tone: "ok", key: "checksPassed" } : { tone: "bad", key: "checksFailed" };
}

function Dot({ tone }: { tone: Tone }) {
  return <span className={`${styles.dot} ${styles[`dot_${tone}`]}`} aria-hidden />;
}

function Section({ title, meta, children }: { title: string; meta?: string; children: ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <h2 className={styles.sectionTitle}>
        {title}
        {meta && <span className={styles.sectionMeta}>{meta}</span>}
      </h2>
      {children}
    </section>
  );
}

function PackBody({ pack, data, onSendBack, onApprove, busy, ship }: { pack: Pack; data: ReviewPack; onSendBack: () => void; onApprove: () => void; busy: boolean; ship: boolean }) {
  const t = useT(text);
  const open = useOpenFeature();
  const codeTitle = useCodeChangedTitle();
  const noScreens = data.screens.kind === "backend" && data.screens.screens.length === 0;
  const f = data.feature;
  const added = f.files.reduce((n, x) => n + x.added, 0);
  const removed = f.files.reduce((n, x) => n + x.removed, 0);
  const most = Math.max(1, ...data.areas.map((a) => a.added + a.removed));
  const checks = checksOf(f);
  const screenRuns = f.screen_checks.filter((s) => !s.stale);
  const pr = f.shipped?.url ? f.shipped : null;
  const prState = pr ? (pr.merged_ms != null ? "prMerged" : pr.closed ? "prClosed" : "prOpen") : null;
  const prNumber = pr?.url?.match(/\/(?:pull|merge_requests)\/(\d+)/)?.[1];
  const failing = statusOf(f).state === "failed" || checks.tone === "bad" || screenRuns.some((run) => !run.passed) || (pr?.failing.length ?? 0) > 0;
  return (
    <article className={styles.pack} aria-label={`${f.id} · ${f.title}`}>
      <header className={styles.packHead}>
        <div className={styles.packTitleBox}>
          <span className={styles.packKicker}>
            <span className={styles.mono}>{f.id}</span>
            <span>{t("from", { repo: pack.repo.name, when: ago(pack.at_ms) })}</span>
            {!pack.unread && (
              <span className={styles.reviewed}>
                <Icon name="check" size={12} />
                {t("reviewed")}
              </span>
            )}
          </span>
          <h1 className={styles.packTitle}>{f.title}</h1>
        </div>
        <div className={styles.packActions}>
          <Button kind="ghost" onClick={() => open(pack.repo, f.id)}>
            {t("openFeature")}
          </Button>
          <Button kind={failing ? "primary" : "secondary"} onClick={onSendBack} disabled={busy}>
            {t("sendBack")}
            <Kbd>R</Kbd>
          </Button>
          <Button kind={failing ? "secondary" : "primary"} onClick={onApprove} disabled={busy}>
            {ship ? t("approveShip") : t("approve")}
            <Kbd>A</Kbd>
          </Button>
        </div>
      </header>

      <div className={styles.facts}>
        <span className={styles.fact}>
          <Dot tone={checks.tone} />
          {t(checks.key)}
        </span>
        {screenRuns.length > 0 && (
          <span className={styles.fact}>
            <Dot tone={screenRuns.every((s) => s.passed) ? "ok" : "bad"} />
            {t("screenChecks", { passed: screenRuns.filter((s) => s.passed).length, total: screenRuns.length })}
          </span>
        )}
        {pr && pr.failing.length > 0 && (
          <span className={styles.fact} title={pr.failing.join(", ")}>
            <Dot tone="bad" />
            {t("ciFailing", { names: pr.failing.join(", ") })}
          </span>
        )}
        <span className={styles.fact}>
          {pr && prState ? (
            <>
              <Dot tone={prState === "prMerged" ? "ok" : prState === "prClosed" ? "none" : "accent"} />
              {t("pr")} {prNumber ? `#${prNumber}` : ""} · {t(prState)}
              <Button kind="ghost" icon={<Icon name="release" size={12} />} onClick={() => void openUrl(pr.url ?? "")}>
                {t("openPr")}
              </Button>
            </>
          ) : (
            <>
              <Dot tone="none" />
              {ship ? t("noPrReady") : t("noPr")}
            </>
          )}
        </span>
      </div>

      <Section title={t("asked")}>
        <div className={styles.asked}>
          <Markdown text={data.asked} />
        </div>
        {doneWhenOf(f).total > 0 && (
          <ul className={styles.criteria}>
            {doneWhenOf(f).items.map((item) => (
              <li key={item.id} className={styles.criterion}>
                <span className={styles.criterionState}>
                  <Dot tone={item.status === "done" ? "ok" : item.status === "partial" ? "you" : "none"} />
                  {t(item.status === "done" ? "crit_done" : item.status === "partial" ? "crit_partial" : "crit_open")}
                </span>
                <InlineMarkdown text={item.text} />
              </li>
            ))}
          </ul>
        )}
      </Section>

      <Section title={t("changes")} meta={`${t.plural(f.files.length, "filesOne", "filesMany", { n: f.files.length })} · +${added} −${removed}`}>
        <ul className={styles.areas}>
          {data.areas.map((a) => (
            <li key={a.area} className={styles.area} ref={(el) => el?.style.setProperty("--share", String((a.added + a.removed) / most))}>
              <span className={styles.areaName} title={a.area || t("root")}>
                {a.area || t("root")}
              </span>
              <span className={styles.areaFiles}>{t.plural(a.files, "filesOne", "filesMany", { n: a.files })}</span>
              <span className={styles.areaBar} aria-hidden />
              <span className={a.added ? styles.add : styles.zero}>+{a.added}</span>
              <span className={a.removed ? styles.del : styles.zero}>−{a.removed}</span>
            </li>
          ))}
        </ul>
      </Section>

      <Section title={noScreens ? codeTitle : t("screens")}>
        {noScreens ? (
          <CodeChanged domains={data.screens.domains} bare />
        ) : !data.screens.map_exists ? (
          <p className={styles.muted}>{t("noMap")}</p>
        ) : data.screens.screens.length === 0 ? (
          <p className={styles.muted}>{t("noScreens")}</p>
        ) : (
          <ScreensChanged repo={pack.repo.path} feature={f.id} screens={data.screens.screens} bare />
        )}
      </Section>

      <Section title={t("replay")} meta={data.replay ? `${data.replay.screen} · ${ago(data.replay.started_ms)}` : undefined}>
        {data.replay ? <RunReplay key={data.replay.id} repo={pack.repo.path} run={data.replay} /> : <p className={styles.muted}>{t("noReplay")}</p>}
      </Section>
    </article>
  );
}

function SendBack({ id, onSend, onCancel, pending, error }: { id: string; onSend: (note: string) => void; onCancel: () => void; pending: boolean; error: string | null }) {
  const t = useT(text);
  const [note, setNote] = useState("");
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => ref.current?.focus(), []);
  const keyDown = (e: ReactKeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    } else if (isSendKey(e) && note.trim()) {
      e.preventDefault();
      onSend(note.trim());
    }
  };
  return (
    <div className={styles.sendBack} role="group" aria-label={t("sendBack")}>
      <label className={styles.noteLabel} htmlFor={`note-${id}`}>
        {t("noteLabel")}
      </label>
      <textarea id={`note-${id}`} ref={ref} className={styles.note} rows={3} value={note} placeholder={t("notePlaceholder")} onChange={(e) => setNote(e.target.value)} onKeyDown={keyDown} />
      {error && <Notice>{error}</Notice>}
      <span className={styles.noteActions}>
        <Button kind="ghost" onClick={onCancel}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={!note.trim() || pending} onClick={() => onSend(note.trim())}>
          {pending ? t("sending") : t("send")}
        </Button>
      </span>
    </div>
  );
}

/** Finished features from every repository, one page each, to approve or send back from the keyboard. */
export function ReviewScreen() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const { loads, items } = useDoneItems();
  const features = useAllFeatures();
  const since = useDoneInbox((s) => s.since);
  const marks = useDoneInbox((s) => s.marks);
  const review = useDoneInbox((s) => s.review);
  const [show, setShow] = useState<Show>("unread");
  const unread = (d: DoneItem) => isUnreadDone({ since, marks }, doneKey(d.repo.path, d.item), d.item.at_ms);
  const all = packsOf(items, unread);
  const units = doneUnits(collapseDone(sortDone(items)).filter((e) => isUnreadEntry({ since, marks }, e)));
  const list = show === "unread" ? all.filter((p) => p.unread) : all;
  const [current, setCurrent] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [sending, setSending] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const pack = list.find((p) => p.id === current) ?? list[0] ?? null;
  const featureOf = (p: Pack) => features.find((l) => l.repo.path === p.repo.path)?.data?.find((f) => f.id === p.feature);
  const pending = loads.some((l) => l.pending && !l.error);
  const anyLoaded = loads.some((l) => l.data);

  const data = useQuery({
    queryKey: ["review-pack", pack?.repo.path, pack?.feature],
    queryFn: () => call("work.review_pack", { repo: pack?.repo.path ?? "", id: pack?.feature ?? "" }),
    enabled: !!pack,
    refetchInterval: 5000,
  });

  const leave = (gone: string[]) => {
    const next = afterPack(list, gone);
    setCurrent(next);
    setPicked((p) => new Set([...p].filter((id) => !gone.includes(id))));
  };

  const approve = useMutation({
    mutationFn: async (batch: Pack[]) => {
      const errors: string[] = [];
      for (const p of batch) {
        if (approveKind(featureOf(p)) !== "ship") continue;
        try {
          const options = await call("ship.options", { repo: p.repo.path, id: p.feature });
          if (options.pull_request_blocked) {
            errors.push(t("shipBlocked", { id: p.feature, reason: options.pull_request_blocked }));
            continue;
          }
          await call("ship.run", { repo: p.repo.path, id: p.feature, method: "pull_request", text: null });
        } catch (e) {
          errors.push(t("failed", { id: p.feature, error: e instanceof Error ? e.message : String(e) }));
        }
      }
      if (errors.length > 0) throw new Error(errors.join(" · "));
    },
    onSettled: (_d, error, batch) => {
      const ok = error ? batch.filter((p) => !error.message.includes(p.feature)) : batch;
      review(ok.flatMap((p) => p.keys));
      for (const p of batch) {
        void client.invalidateQueries({ queryKey: ["features", p.repo.path] });
        void client.invalidateQueries({ queryKey: ["work-finished", p.repo.path] });
      }
      leave(ok.map((p) => p.id));
    },
  });

  const sendBack = useMutation({
    mutationFn: ({ p, text: body }: { p: Pack; text: string }) => call("message.send", { repo: p.repo.path, id: p.feature, text: body, agent: null, allow_commands: null, attachments: [] }),
    onSuccess: (_f, { p }) => {
      review(p.keys);
      setSending(false);
      setNote(t("sentBack", { id: p.feature }));
      void client.invalidateQueries({ queryKey: ["features", p.repo.path] });
      leave([p.id]);
    },
  });

  useEffect(() => {
    if (!note) return;
    const id = setTimeout(() => setNote(null), 5000);
    return () => clearTimeout(id);
  }, [note]);

  const toggle = (id: string) =>
    setPicked((p) => {
      const next = new Set(p);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const selected = list.filter((p) => picked.has(p.id));
  const busy = approve.isPending || sendBack.isPending;

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || typing(e.target) || sending) return;
      const key = e.key.toLowerCase();
      if (key === "j" || key === "k") {
        e.preventDefault();
        setCurrent(besidePack(list, pack?.id ?? null, key === "j" ? 1 : -1));
      } else if (key === "a" && pack && !busy) {
        e.preventDefault();
        approve.mutate(selected.length > 0 ? selected : [pack]);
      } else if (key === "r" && pack && !busy) {
        e.preventDefault();
        setSending(true);
      } else if (key === "x" && pack) {
        e.preventDefault();
        toggle(pack.id);
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  });

  const rowRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    rowRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [pack?.id]);

  const empty = !pending && anyLoaded && all.length === 0;

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("done"), to: { name: "done" } }, { label: t("title") }]}
        tools={
          selected.length > 0 && (
            <>
              <span className={styles.selectedCount}>{t("selected", { n: selected.length })}</span>
              <Button kind="ghost" onClick={() => setPicked(new Set())}>
                {t("clear")}
              </Button>
              <Button icon={<Icon name="check" size={14} />} disabled={busy} onClick={() => approve.mutate(selected)}>
                {t("approveN", { n: selected.length })}
              </Button>
            </>
          )
        }
      />
      {empty ? (
        <Page>
          <StateCard icon="inbox" title={t("emptyTitle")} actions={<Button onClick={() => go({ name: "done" })}>{t("backToDone")}</Button>}>
            <p>{t("emptyBody")}</p>
          </StateCard>
        </Page>
      ) : (
        <div className={styles.layout}>
          <aside className={styles.rail} aria-label={t("title")}>
            <div className={styles.railHead}>
              <Segmented
                label={t("show")}
                value={show}
                onChange={setShow}
                options={[
                  { value: "unread", label: t("toReview"), count: all.filter((p) => p.unread).length },
                  { value: "all", label: t("all"), count: all.length },
                ]}
              />
              <input
                type="checkbox"
                className={styles.check}
                aria-label={t("selectAll")}
                checked={list.length > 0 && selected.length === list.length}
                disabled={list.length === 0}
                onChange={() => setPicked(selected.length === list.length ? new Set() : new Set(list.map((p) => p.id)))}
              />
            </div>
            {units.runs > 0 && <p className={styles.railUnits}>{t("units", units)}</p>}
            {pending && !anyLoaded && (
              <div className={styles.skeleton} aria-label={t("loading")}>
                <span className={styles.skeletonBar} />
                <span className={styles.skeletonBar} />
              </div>
            )}
            {loads
              .filter((l) => l.error)
              .map((l) => (
                <p key={l.repo.path} className={styles.muted}>
                  {l.repo.name}: {l.error?.message}
                </p>
              ))}
            {anyLoaded && list.length === 0 && (
              <p className={styles.railNone}>
                {t("allCaught")}
                <button className={styles.textLink} onClick={() => setShow("all")}>
                  {t("showAll")}
                </button>
              </p>
            )}
            <ul className={styles.packList}>
              {list.map((p) => {
                const f = featureOf(p);
                const on = p.id === pack?.id;
                return (
                  <li key={p.id} className={`${styles.packRow} ${on ? styles.packRowOn : ""}`}>
                    <input type="checkbox" className={styles.check} checked={picked.has(p.id)} onChange={() => toggle(p.id)} aria-label={t("select", { what: `${p.feature} · ${p.title}` })} />
                    <button ref={on ? rowRef : undefined} className={styles.packOpen} aria-current={on || undefined} onClick={() => setCurrent(p.id)}>
                      {f ? <StatusIcon state={statusOf(f).state} progress={statusOf(f).progress} /> : <StatusIcon state="done" progress={1} />}
                      <span className={styles.packText}>
                        <Truncate className={`${styles.packName} ${p.unread ? styles.packNameUnread : ""}`}>{p.title}</Truncate>
                        <span className={styles.packMeta}>
                          <span className={styles.mono}>{p.feature}</span> · {p.repo.name}
                        </span>
                      </span>
                      <span className={styles.packWhen}>{relativeTime(p.at_ms)}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
            <span className={styles.keys}>{t("keys")}</span>
          </aside>
          <div className={styles.main}>
            {loads.some((l) => l.pending) && !anyLoaded && <p className={styles.muted}>{t("slow")}</p>}
            {approve.error && <Notice onDismiss={() => approve.reset()}>{approve.error.message}</Notice>}
            {note && (
              <div className={styles.toast} role="status">
                {note}
              </div>
            )}
            {pack && sending && <SendBack key={pack.id} id={pack.id} pending={sendBack.isPending} error={sendBack.error?.message ?? null} onCancel={() => (setSending(false), sendBack.reset())} onSend={(body) => sendBack.mutate({ p: pack, text: body })} />}
            {pack && data.error && <Notice>{data.error.message}</Notice>}
            {pack && !data.data && !data.error && (
              <div className={styles.skeleton} aria-label={t("loading")}>
                <span className={styles.skeletonBar} />
                <span className={styles.skeletonBar} />
                <span className={styles.skeletonBar} />
              </div>
            )}
            {pack && data.data && data.data.feature.id === pack.feature && (
              <PackBody pack={pack} data={data.data} busy={busy} ship={approveKind(featureOf(pack)) === "ship"} onSendBack={() => setSending(true)} onApprove={() => approve.mutate([pack])} />
            )}
          </div>
        </div>
      )}
    </>
  );
}
