import type { DesignRound, DesignVariant, FeatureView, PinView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useComposerRefs } from "../../shared/composerRefs";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { useAllowCommands } from "../../shared/useAllowCommands";
import { useAddPin, useDesignHtml, useLiveVariants, useResolvePin, useSendPins } from "./api";
import { bestColumns, fit, framePos, numbered, openPins, toFrame, zoomAt, type View } from "./canvasModel";
import styles from "./Canvas.module.css";

const text: Dict<
  | "canvas" | "zoomIn" | "zoomOut" | "fit" | "zoom" | "addPin" | "pinning" | "pinHint" | "sendPins" | "sendPinsOne" | "openPins" | "openPinsOne"
  | "talk" | "talkTitle" | "open" | "approved" | "revising" | "drafting" | "option" | "history" | "current" | "viewing" | "backToCurrent"
  | "pinPlaceholder" | "save" | "cancel" | "resolve" | "you" | "agent" | "pinsTitle" | "noPins" | "showResolved" | "hideResolved"
  | "resolved" | "sent" | "pinLabel" | "loading" | "canvasHelp" | "newPin" | "covers" | "selectHint" | "edit" | "editTitle"
> = {
  en: {
    canvas: "Design options",
    zoomIn: "Zoom in",
    zoomOut: "Zoom out",
    fit: "Fit",
    zoom: "Zoom {n}%",
    addPin: "Add pin",
    pinning: "Click an option to pin",
    pinHint: "Click a spot on an option to leave a comment there. Esc to stop.",
    sendPins: "Send {n} pins",
    sendPinsOne: "Send {n} pin",
    openPins: "{n} pins to send",
    openPinsOne: "{n} pin to send",
    talk: "Talk about it",
    talkTitle: "Your next chat message revises only this option",
    open: "Open",
    approved: "Approved",
    revising: "Revising",
    drafting: "Drafting",
    option: "Option {letter}",
    history: "Versions of {key}",
    current: "v{n} · now",
    viewing: "Showing v{n}. Pins and approval use the latest version.",
    backToCurrent: "Back to latest",
    pinPlaceholder: "What should change here?",
    save: "Pin it",
    cancel: "Cancel",
    resolve: "Resolve",
    you: "You",
    agent: "Agent",
    pinsTitle: "Pins",
    noPins: "No pins yet. Turn on Add pin and click a spot on an option.",
    showResolved: "Show resolved ({n})",
    hideResolved: "Hide resolved",
    resolved: "Resolved",
    sent: "Sent",
    pinLabel: "Pin {key}{n}: {text}",
    loading: "Loading…",
    canvasHelp: "Drag or scroll to move. ⌘ + scroll or + and − to zoom. 0 fits all options.",
    newPin: "New pin on {key}",
    covers: "Shows {n}/{total}",
    selectHint: "Click an option to talk about it, edit it or see its versions",
    edit: "Edit",
    editTitle: "Change this design by hand",
  },
  ko: {
    canvas: "디자인 시안",
    zoomIn: "확대",
    zoomOut: "축소",
    fit: "맞춤",
    zoom: "배율 {n}%",
    addPin: "핀 추가",
    pinning: "시안을 눌러 핀 꽂기",
    pinHint: "시안에서 의견을 남길 곳을 누르세요. Esc로 그만두기.",
    sendPins: "핀 {n}개 보내기",
    sendPinsOne: "핀 {n}개 보내기",
    openPins: "보낼 핀 {n}개",
    openPinsOne: "보낼 핀 {n}개",
    talk: "이 시안 얘기하기",
    talkTitle: "다음 채팅 메시지는 이 시안만 고쳐요",
    open: "열기",
    approved: "승인됨",
    revising: "고치는 중",
    drafting: "그리는 중",
    option: "시안 {letter}",
    history: "{key} 버전",
    current: "v{n} · 최신",
    viewing: "v{n}을 보는 중. 핀과 승인은 최신 버전 기준.",
    backToCurrent: "최신으로",
    pinPlaceholder: "여기서 무엇을 바꿀까요?",
    save: "핀 꽂기",
    cancel: "취소",
    resolve: "해결",
    you: "나",
    agent: "에이전트",
    pinsTitle: "핀",
    noPins: "아직 핀이 없어요. 핀 추가를 켜고 시안을 누르세요.",
    showResolved: "해결한 핀 보기 ({n})",
    hideResolved: "해결한 핀 숨기기",
    resolved: "해결됨",
    sent: "보냄",
    pinLabel: "핀 {key}{n}: {text}",
    loading: "불러오는 중…",
    canvasHelp: "끌거나 스크롤해서 이동. ⌘ + 스크롤 또는 +, −로 확대·축소. 0은 전체 맞춤.",
    newPin: "{key}의 새 핀",
    covers: "완료 조건 {n}/{total}",
    selectHint: "시안을 눌러 얘기하거나 편집하거나 버전 보기",
    edit: "편집",
    editTitle: "이 디자인을 직접 고치기",
  },
};

type Frame = { kind: "variant"; v: DesignVariant } | { kind: "pending"; letter: string };
type Draft = { key: string; x: number; y: number; place: Place };

const POP_W = 260;
const POP_GAP = 20;

type Place = { x: number; below: boolean };

/** Beside the pin where the canvas has room, otherwise under it, kept inside the canvas. */
function placePop(clientX: number, el: Element): Place {
  const box = el.closest("[role=region]")?.getBoundingClientRect();
  if (!box) return { x: POP_GAP, below: false };
  if (clientX + POP_GAP + POP_W <= box.right - 8) return { x: POP_GAP, below: false };
  if (clientX - POP_GAP - POP_W >= box.left + 8) return { x: -POP_GAP - POP_W, below: false };
  return { x: Math.max(box.left + 8 - clientX, Math.min(-POP_W / 2, box.right - 8 - POP_W - clientX)), below: true };
}

const setVars = (vars: Record<string, string>) => (el: HTMLElement | null) => {
  if (el) for (const [k, v] of Object.entries(vars)) el.style.setProperty(k, v);
};

function Page({ repo, feature, path, title }: { repo: string; feature: FeatureView; path: string; title: string }) {
  const t = useT(text);
  const html = useDesignHtml(repo, feature.id, path, feature.updated_ms);
  if (html.error) return <p className={styles.pageNote}>{html.error.message}</p>;
  if (html.data == null) return <p className={styles.pageNote}>{t("loading")}</p>;
  return <iframe className={styles.iframe} srcDoc={html.data} sandbox="" title={title} tabIndex={-1} />;
}

function PinMarker({ pin, open, onToggle, onResolve, busy }: { pin: PinView & { n: number }; open: boolean; onToggle: () => void; onResolve: () => void; busy: boolean }) {
  const t = useT(text);
  const [place, setPlace] = useState<Place>({ x: POP_GAP, below: false });
  return (
    <div className={styles.pinAt} ref={setVars({ "--px": `${pin.x}px`, "--py": `${pin.y}px` })}>
      <button
        className={`${styles.pin} ${pin.by === "agent" ? styles.pinAgent : ""} ${pin.sent ? styles.pinSent : ""}`}
        aria-expanded={open}
        aria-label={t("pinLabel", { key: pin.key, n: pin.n, text: pin.text })}
        onClick={(e) => {
          e.stopPropagation();
          setPlace(placePop(e.clientX, e.currentTarget));
          onToggle();
        }}
        onPointerDown={(e) => e.stopPropagation()}
      >
        {pin.n}
      </button>
      {open && (
        <div className={`${styles.pop} ${place.below ? styles.popBelow : ""}`} ref={setVars({ "--pop-x": `${place.x}px` })} onPointerDown={(e) => e.stopPropagation()} onClick={(e) => e.stopPropagation()}>
          <span className={styles.popWho}>
            {pin.by === "agent" ? t("agent") : t("you")}
            {pin.sent && ` · ${t("sent")}`}
          </span>
          <p className={styles.popText} data-selectable>
            {pin.text}
          </p>
          <Button kind="ghost" icon={<Icon name="check" size={12} />} disabled={busy} onClick={onResolve}>
            {t("resolve")}
          </Button>
        </div>
      )}
    </div>
  );
}

function PinForm({ draft, busy, onSave, onCancel }: { draft: Draft; busy: boolean; onSave: (text: string) => void; onCancel: () => void }) {
  const t = useT(text);
  const [value, setValue] = useState("");
  return (
    <div className={styles.pinAt} ref={setVars({ "--px": `${draft.x}px`, "--py": `${draft.y}px` })}>
      <span className={`${styles.pin} ${styles.pinDraft}`} aria-hidden>
        +
      </span>
      <form
        className={`${styles.pop} ${draft.place.below ? styles.popBelow : ""}`}
        ref={setVars({ "--pop-x": `${draft.place.x}px` })}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => e.stopPropagation()}
        onSubmit={(e) => {
          e.preventDefault();
          if (value.trim()) onSave(value);
        }}
      >
        <label className="tl-sr-only" htmlFor="pin-text">
          {t("newPin", { key: draft.key })}
        </label>
        <textarea
          id="pin-text"
          className={styles.popInput}
          rows={3}
          autoFocus
          value={value}
          placeholder={t("pinPlaceholder")}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") onCancel();
            else if (isSendKey(e)) {
              e.preventDefault();
              if (value.trim()) onSave(value);
            }
          }}
        />
        <span className={styles.popActions}>
          <Button kind="ghost" onClick={onCancel}>
            {t("cancel")}
          </Button>
          <Button kind="primary" type="submit" disabled={busy || !value.trim()}>
            {t("save")}
          </Button>
        </span>
      </form>
    </div>
  );
}

export function Canvas({ repo, feature, round, locked, onOpen, onEdit }: { repo: string; feature: FeatureView; round: DesignRound; locked: boolean; onOpen: (v: DesignVariant) => void; onEdit?: (v: DesignVariant) => void }) {
  const t = useT(text);
  const live = useLiveVariants(repo, feature.id, round.round, round.running);
  const variants = round.running ? (live.data ?? []) : round.variants;
  const pending = round.running ? Math.max(0, 3 - variants.length) : 0;
  const frames: Frame[] = [
    ...variants.map((v) => ({ kind: "variant" as const, v })),
    ...Array.from({ length: pending }, (_, i) => ({ kind: "pending" as const, letter: String.fromCharCode(65 + variants.length + i) })),
  ];
  const approved = feature.design?.approved?.path;
  const pins = feature.design?.pins ?? [];
  const toSend = openPins(pins, round.round);
  const resolvedCount = pins.filter((p) => p.round === round.round && p.resolved).length;
  const busyRun = !!feature.last_run?.running;
  const newest = [...(feature.design?.rounds ?? [])].reverse().find((r) => r.variants.length > 0)?.round;

  const viewport = useRef<HTMLDivElement>(null);
  const world = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<View>({ x: 0, y: 0, z: 0.2 });
  const [cols, setCols] = useState(3);
  const [selected, setSelected] = useState<string | null>(null);
  const touched = useRef(false);
  const [pinning, setPinning] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [openPin, setOpenPin] = useState<string | null>(null);
  const [showResolved, setShowResolved] = useState(false);
  const [history, setHistory] = useState<Record<string, number | null>>({});
  const addRef = useComposerRefs((s) => s.add);
  const target = useComposerRefs((s) => s.byFeature[feature.id]?.find((r) => r.kind === "variant"));
  const addPin = useAddPin(repo, feature.id);
  const resolvePin = useResolvePin(repo, feature.id);
  const sendPins = useSendPins(repo, feature.id);
  const [allowCommands] = useAllowCommands();

  const refit = useCallback(() => {
    const el = viewport.current;
    if (!el) return;
    const c = bestColumns(frames.length, el.clientWidth, el.clientHeight);
    setCols(c);
    setView(fit(frames.length, el.clientWidth, el.clientHeight, c));
  }, [frames.length]);

  useLayoutEffect(() => {
    touched.current = false;
    refit();
  }, [refit, round.round]);

  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      if (!touched.current) refit();
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [refit]);

  useLayoutEffect(() => {
    const el = world.current;
    if (!el) return;
    el.style.setProperty("--cx", `${view.x}px`);
    el.style.setProperty("--cy", `${view.y}px`);
    el.style.setProperty("--z", String(view.z));
  }, [view]);

  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if ((e.target as HTMLElement).closest("textarea, [data-scrolls]")) return;
      e.preventDefault();
      touched.current = true;
      const r = el.getBoundingClientRect();
      if (e.ctrlKey || e.metaKey) setView((v) => zoomAt(v, Math.exp(-Math.max(-40, Math.min(40, e.deltaY)) * 0.01), e.clientX - r.left, e.clientY - r.top));
      else setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const zoomBy = (factor: number) => {
    const el = viewport.current;
    if (!el) return;
    touched.current = true;
    setView((v) => zoomAt(v, factor, el.clientWidth / 2, el.clientHeight / 2));
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button, textarea, select, form, a")) return;
    const start = { x: e.clientX, y: e.clientY, view };
    let moved = false;
    const move = (ev: PointerEvent) => {
      const dx = ev.clientX - start.x;
      const dy = ev.clientY - start.y;
      if (!moved && Math.hypot(dx, dy) < 4) return;
      moved = true;
      touched.current = true;
      viewport.current?.classList.add(styles.dragging ?? "");
      setView({ ...start.view, x: start.view.x + dx, y: start.view.y + dy });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      viewport.current?.classList.remove(styles.dragging ?? "");
      if (moved) {
        const swallow = (ev: MouseEvent) => (ev.stopPropagation(), ev.preventDefault());
        window.addEventListener("click", swallow, { capture: true, once: true });
        setTimeout(() => window.removeEventListener("click", swallow, { capture: true }), 0);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const onKey = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("textarea, input, select")) return;
    const step = 60;
    if (e.key === "+" || e.key === "=") zoomBy(1.25);
    else if (e.key === "-" || e.key === "_") zoomBy(0.8);
    else if (e.key === "0") {
      touched.current = false;
      refit();
    } else if (e.key === "Escape") {
      setPinning(false);
      setDraft(null);
      setOpenPin(null);
      setSelected(null);
    }
    else if (e.key.startsWith("Arrow")) {
      touched.current = true;
      const dx = e.key === "ArrowLeft" ? step : e.key === "ArrowRight" ? -step : 0;
      const dy = e.key === "ArrowUp" ? step : e.key === "ArrowDown" ? -step : 0;
      setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
    } else return;
    e.preventDefault();
  };

  const place = (i: number) => {
    const p = framePos(i, cols);
    return setVars({ "--left": `${p.left}px`, "--top": `${p.top}px` });
  };
  const sel = variants.find((v) => v.key === selected);
  const selVersions = sel ? round.versions.filter((x) => x.key === sel.key) : [];
  const selLatest = selVersions.length > 0 ? selVersions[selVersions.length - 1]!.revision : 1;
  const selShown = sel ? (history[sel.key] ?? selLatest) : selLatest;

  const talk = (v: DesignVariant) => {
    addRef(feature.id, { kind: "variant", id: `variant-${round.round}-${v.key}`, round: round.round, key: v.key, title: v.title });
    document.getElementById("composer")?.focus();
  };

  const error = addPin.error ?? resolvePin.error ?? sendPins.error;
  const roundPins = pins.filter((p) => p.round === round.round);
  const listed = roundPins.filter((p) => showResolved || !p.resolved);

  return (
    <div className={styles.wrap}>
      <div className={styles.bar}>
        <span className={styles.zoomGroup} role="group" aria-label={t("zoom", { n: Math.round(view.z * 100) })}>
          <button className={styles.tool} onClick={() => zoomBy(0.8)} aria-label={t("zoomOut")} title={t("zoomOut")}>
            −
          </button>
          <span className={styles.zoomValue} aria-live="polite">
            {Math.round(view.z * 100)}%
          </span>
          <button className={styles.tool} onClick={() => zoomBy(1.25)} aria-label={t("zoomIn")} title={t("zoomIn")}>
            <Icon name="plus" size={12} />
          </button>
          <button
            className={styles.toolText}
            onClick={() => {
              touched.current = false;
              refit();
            }}
          >
            {t("fit")}
          </button>
        </span>
        {!round.running && variants.length > 0 && (
          <button className={pinning ? styles.toggleOn : styles.toggle} aria-pressed={pinning} onClick={() => (setPinning(!pinning), setDraft(null))}>
            <span className={styles.pinDot} aria-hidden />
            {pinning ? t("pinning") : t("addPin")}
          </button>
        )}
        {sel && (
          <span className={styles.selection} role="group" aria-label={sel.title}>
            <span className={styles.selTitle} title={sel.title}>
              {sel.title}
            </span>
            {selVersions.length > 0 && (
              <select
                className={styles.versions}
                aria-label={t("history", { key: sel.key })}
                value={selShown}
                onChange={(e) => setHistory({ ...history, [sel.key]: Number(e.target.value) })}
              >
                {[...selVersions].reverse().map((x) => (
                  <option key={x.revision} value={x.revision}>
                    {x.revision === selLatest ? t("current", { n: x.revision }) : `v${x.revision}`}
                  </option>
                ))}
              </select>
            )}
            {!locked && !round.running && (
              <Button kind={target?.kind === "variant" && target.key === sel.key && target.round === round.round ? "primary" : "secondary"} title={t("talkTitle")} onClick={() => talk(sel)}>
                {t("talk")}
              </Button>
            )}
            {onEdit && !sel.route && !round.running && round.revising !== sel.key && selShown === selLatest && (
              <Button kind="ghost" title={t("editTitle")} icon={<Icon name="edit" size={13} />} onClick={() => onEdit(sel)}>
                {t("edit")}
              </Button>
            )}
            <Button kind="ghost" onClick={() => onOpen(sel)}>
              {t("open")}
            </Button>
          </span>
        )}
        {!sel && !round.running && variants.length > 0 && <span className={styles.selectHint}>{t("selectHint")}</span>}
        <span className={styles.spacer} />
        {toSend.length > 0 && (
          <>
            <span className={styles.count}>{t.plural(toSend.length, "openPinsOne", "openPins", { n: toSend.length })}</span>
            {!locked && newest === round.round && (
              <Button kind="primary" icon={<Icon name="send" size={12} />} disabled={busyRun || sendPins.isPending} onClick={() => sendPins.mutate(allowCommands)}>
                {t.plural(toSend.length, "sendPinsOne", "sendPins", { n: toSend.length })}
              </Button>
            )}
          </>
        )}
      </div>
      {pinning && <p className={styles.hint}>{t("pinHint")}</p>}
      {sel && selShown !== selLatest && (
        <div className={styles.viewing} role="status">
          <span>{t("viewing", { n: selShown })}</span>
          <Button kind="ghost" onClick={() => setHistory({ ...history, [sel.key]: null })}>
            {t("backToCurrent")}
          </Button>
        </div>
      )}
      {error && <Notice onDismiss={() => (addPin.reset(), resolvePin.reset(), sendPins.reset())}>{error.message}</Notice>}

      <div
        ref={viewport}
        className={`${styles.viewport} ${pinning ? styles.viewportPinning : ""}`}
        tabIndex={0}
        role="region"
        aria-label={t("canvas")}
        aria-describedby="canvas-help"
        onPointerDown={onPointerDown}
        onKeyDown={onKey}
      >
        <span id="canvas-help" className="tl-sr-only">
          {t("canvasHelp")}
        </span>
        <div ref={world} className={styles.world}>
          {frames.map((f, i) => {
            if (f.kind === "pending") {
              return (
                <div key={`p${f.letter}`} className={styles.frame} ref={place(i)}>
                  <div className={styles.head}>
                    <span className={styles.title}>{t("option", { letter: f.letter })}</span>
                    <span className={styles.drafting}>
                      <span className={styles.pulse} /> {t("drafting")}
                    </span>
                  </div>
                  <div className={`${styles.page} ${styles.pagePending}`} aria-hidden />
                </div>
              );
            }
            const v = f.v;
            const versions = round.versions.filter((x) => x.key === v.key);
            const latest = versions.length > 0 ? versions[versions.length - 1]!.revision : 1;
            const shown = history[v.key] ?? null;
            const old = shown != null && shown !== latest ? versions.find((x) => x.revision === shown) : undefined;
            const revising = round.revising === v.key;
            const isTarget = target?.kind === "variant" && target.round === round.round && target.key === v.key;
            const marks = numbered(pins, round.round, v.key).filter((p) => !p.resolved);
            return (
              <div
                key={v.key}
                className={`${styles.frame} ${isTarget ? styles.frameTarget : ""} ${approved === v.path ? styles.frameApproved : ""} ${selected === v.key ? styles.frameSelected : ""} ${draft?.key === v.key || marks.some((p) => p.id === openPin) ? styles.frameRaised : ""}`}
                ref={place(i)}
              >
                <div className={styles.head}>
                  <span className={styles.title} title={v.title}>
                    {v.title}
                  </span>
                  {feature.criteria.length > 0 && v.covers.length > 0 && (
                    <span
                      className={v.covers.length < feature.criteria.length ? styles.coversMiss : styles.covers}
                      title={feature.criteria.map((c, n) => `${v.covers.includes(n + 1) ? "✓" : "–"} ${c}`).join("\n")}
                    >
                      {t("covers", { n: v.covers.filter((n) => n >= 1 && n <= feature.criteria.length).length, total: feature.criteria.length })}
                    </span>
                  )}
                  {approved === v.path && (
                    <span className={styles.ok}>
                      <Icon name="check" size={12} /> {t("approved")}
                    </span>
                  )}
                  {revising && (
                    <span className={styles.drafting}>
                      <span className={styles.pulse} /> {t("revising")}
                    </span>
                  )}
                  {old && <span className={styles.oldTag}>v{old.revision}</span>}
                </div>
                <div className={`${styles.page} ${revising ? styles.pageBusy : ""}`}>
                  <Page repo={repo} feature={feature} path={old ? old.variant.path : v.path} title={v.title} />
                  <div
                    className={styles.hit}
                    onDoubleClick={() => !pinning && onOpen(v)}
                    onClick={(e) => {
                      setOpenPin(null);
                      if (!pinning) setSelected(v.key);
                      if (!pinning || old) return;
                      const at = toFrame(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect());
                      setDraft({ key: v.key, ...at, place: placePop(e.clientX, e.currentTarget) });
                    }}
                  />
                </div>
                <div className={styles.overlay}>
                  {!old &&
                    marks.map((p) => (
                      <PinMarker
                        key={p.id}
                        pin={p}
                        open={openPin === p.id}
                        busy={resolvePin.isPending}
                        onToggle={() => setOpenPin(openPin === p.id ? null : p.id)}
                        onResolve={() => resolvePin.mutate(p.id, { onSuccess: () => setOpenPin(null) })}
                      />
                    ))}
                  {draft?.key === v.key && !old && (
                    <PinForm
                      draft={draft}
                      busy={addPin.isPending}
                      onCancel={() => setDraft(null)}
                      onSave={(words) => addPin.mutate({ round: round.round, key: v.key, x: draft.x, y: draft.y, text: words }, { onSuccess: () => setDraft(null) })}
                    />
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {!round.running && variants.length > 0 && (
        <section className={styles.pins} aria-label={t("pinsTitle")}>
          <h3 className={styles.pinsTitle}>{t("pinsTitle")}</h3>
          {roundPins.length === 0 && <p className={styles.pinsEmpty}>{t("noPins")}</p>}
          <ol className={styles.pinList}>
            {listed.map((p) => {
              const n = numbered(pins, round.round, p.key).find((x) => x.id === p.id)?.n ?? 0;
              return (
                <li key={p.id} className={`${styles.pinRow} ${p.resolved ? styles.pinRowDone : ""}`}>
                  <button className={`${styles.pinTag} ${p.by === "agent" ? styles.pinTagAgent : ""}`} onClick={() => setOpenPin(p.resolved ? null : p.id)}>
                    {p.key}
                    {n}
                  </button>
                  <span className={styles.pinText} title={p.text}>
                    {p.text}
                  </span>
                  <span className={styles.pinMeta}>
                    {p.by === "agent" ? t("agent") : t("you")}
                    {p.resolved ? ` · ${t("resolved")}` : p.sent ? ` · ${t("sent")}` : ""}
                  </span>
                  {!p.resolved && (
                    <Button kind="ghost" disabled={resolvePin.isPending} onClick={() => resolvePin.mutate(p.id)}>
                      {t("resolve")}
                    </Button>
                  )}
                </li>
              );
            })}
          </ol>
          {resolvedCount > 0 && (
            <button className={styles.more} onClick={() => setShowResolved(!showResolved)}>
              {showResolved ? t("hideResolved") : t("showResolved", { n: resolvedCount })}
            </button>
          )}
        </section>
      )}
    </div>
  );
}
