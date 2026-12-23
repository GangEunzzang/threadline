import { useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type BrowserFrame, type BrowserLogEntry, type FeatureView, type NoteAnchor } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useCallback, useEffect, useRef, useState, type FormEvent, type KeyboardEvent, type MouseEvent, type WheelEvent } from "react";
import { NoteComposer, NoteLayer, NotesPanel, placeIn, useAnnotating, useAppNotes, useNoteAction, type Pin } from "../../entities/app-note";
import { BlockerCards } from "../../entities/blocker";
import { useT, type Dict } from "../../shared/i18n";
import { useImageDesign } from "../../shared/imageDesign";
import { imageDesignText } from "../../shared/imageDesignText";
import { showKeys, useBinding } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { nextFrame, sendInput, useAgentBrowser, useBrowserControl, useBrowserRun, usePreviewCookies } from "./api";
import { clock, driver, keyInput, pageName, ratio, recent, toPage, verb, type LogVerb } from "./model";
import { DialogCard, Downloads, SetupBar } from "./SetupBar";
import styles from "./AgentBrowser.module.css";

const text: Dict<
  | "title" | "engine" | "agentDriving" | "youDriving" | "idle" | "takeOver" | "handBack" | "back" | "forward" | "reload" | "address" | "close"
  | "pictureLabel" | "waitingPicture" | "activity" | "noActivity" | "agent" | "you" | "failed" | "errors" | "tabs" | "tab"
  | "notOpenTitle" | "notOpenBody" | "openPreview" | "openAddress" | "open" | "notRunningTitle" | "notRunningBody" | "startAndOpen" | "starting"
  | "noPreviewTitle" | "noPreviewBody" | "openSetup" | "youHint" | "annotate" | "annotateStop" | "annotateTitle" | "annotateHint" | "needAddress"
> = {
  en: {
    title: "Browser",
    engine: "A windowless browser you share with agents",
    agentDriving: "Agent is driving",
    youDriving: "You’re driving",
    idle: "Agents can drive this browser",
    takeOver: "Take over",
    handBack: "Hand back",
    back: "Back",
    forward: "Forward",
    reload: "Reload",
    address: "Address",
    close: "Close browser",
    pictureLabel: "The page in the browser. Click or type here to take over.",
    waitingPicture: "Waiting for the first picture…",
    activity: "Activity",
    noActivity: "Nothing yet. What you and agents do here shows up as it happens.",
    agent: "Agent",
    you: "You",
    failed: "Failed",
    errors: "{n} console errors",
    tabs: "Tabs",
    tab: "Tab {n}: {title}",
    notOpenTitle: "No page open",
    notOpenBody: "When an agent opens a page, you watch it here. Take over at any time.",
    openPreview: "Open the preview",
    openAddress: "Open an address",
    open: "Open",
    notRunningTitle: "Your app isn’t running",
    notRunningBody: "Start the preview so you and agents can use the app in this browser.",
    startAndOpen: "Start preview and open",
    starting: "Starting the preview…",
    noPreviewTitle: "No preview set up",
    noPreviewBody: "Add the command that starts your app in Repository setup, and the browser opens it by default. Or open any address.",
    openSetup: "Open Repository setup",
    youHint: "You’re in control. Agents can still read the page; hand it back when you’re done.",
    annotate: "Annotate",
    annotateStop: "Stop annotating",
    annotateTitle: "Pin notes to elements of the page for the agent",
    annotateHint: "Click an element to pin a note to it. Whoever is driving keeps driving. Esc to stop.",
    needAddress: "Type an address first",
  },
  ko: {
    title: "브라우저",
    engine: "에이전트와 같이 쓰는 창 없는 브라우저",
    agentDriving: "에이전트가 조작 중",
    youDriving: "직접 조작 중",
    idle: "에이전트가 조작할 수 있어요",
    takeOver: "넘겨받기",
    handBack: "돌려주기",
    back: "뒤로",
    forward: "앞으로",
    reload: "새로고침",
    address: "주소",
    close: "브라우저 닫기",
    pictureLabel: "브라우저 속 페이지. 누르거나 입력하면 넘겨받아요.",
    waitingPicture: "첫 화면을 기다리는 중…",
    activity: "활동",
    noActivity: "아직 없어요. 에이전트와 내가 한 일이 여기에 쌓여요.",
    agent: "에이전트",
    you: "나",
    failed: "실패",
    errors: "콘솔 오류 {n}개",
    tabs: "탭",
    tab: "탭 {n}: {title}",
    notOpenTitle: "열린 페이지가 없어요",
    notOpenBody: "에이전트가 페이지를 열면 여기서 지켜볼 수 있어요. 언제든 넘겨받을 수 있어요.",
    openPreview: "미리보기 열기",
    openAddress: "주소 열기",
    open: "열기",
    notRunningTitle: "앱이 실행 중이 아니에요",
    notRunningBody: "미리보기를 시작하면 나와 에이전트가 이 브라우저에서 앱을 쓸 수 있어요.",
    startAndOpen: "미리보기 시작하고 열기",
    starting: "미리보기 시작하는 중…",
    noPreviewTitle: "미리보기 설정이 없어요",
    noPreviewBody: "저장소 설정에 앱을 띄우는 명령을 넣으면 브라우저가 기본으로 열어요. 아니면 아무 주소나 열 수 있어요.",
    openSetup: "저장소 설정 열기",
    youHint: "직접 조작 중이에요. 에이전트는 페이지를 읽을 수만 있어요. 다 했으면 돌려주세요.",
    annotate: "메모",
    annotateStop: "메모 그만",
    annotateTitle: "페이지 요소에 에이전트에게 줄 메모 남기기",
    annotateHint: "요소를 눌러 메모를 남기세요. 조작 중인 쪽은 그대로 조작해요. Esc로 그만두기.",
    needAddress: "주소를 먼저 입력해 주세요",
  },
};

const verbs: Dict<LogVerb> = {
  en: {
    open: "Opened",
    goto: "Went to",
    back: "Went back",
    forward: "Went forward",
    reload: "Reloaded",
    click: "Clicked",
    hover: "Hovered",
    type: "Typed into",
    fill: "Filled",
    select: "Selected in",
    press: "Pressed",
    scroll: "Scrolled",
    screenshot: "Took a screenshot",
    wait: "Waited for",
    tab_new: "Opened a tab",
    tab_switch: "Switched to",
    tab_close: "Closed",
    eval: "Ran JavaScript",
    close: "Closed the browser",
    input: "Used the page:",
    take_over: "Took over",
    hand_back: "Handed back to agents",
    dblclick: "Double-clicked",
    check: "Checked",
    uncheck: "Unchecked",
    focus: "Focused",
    clear: "Cleared",
    drag: "Dragged",
    upload: "Uploaded to",
    download: "Downloaded",
    highlight: "Highlighted",
    mouse: "Mouse",
    device: "Emulated",
    offline: "Offline:",
    media: "Set",
    headers: "Set headers:",
    credentials: "Set the HTTP sign-in",
    clipboard: "Used the clipboard",
    dialog: "Answered",
    storage: "Used storage:",
    profile: "Profile:",
    other: "Did",
  },
  ko: {
    open: "열기",
    goto: "이동",
    back: "뒤로",
    forward: "앞으로",
    reload: "새로고침",
    click: "클릭",
    hover: "올려 두기",
    type: "입력",
    fill: "채우기",
    select: "선택",
    press: "키 누름",
    scroll: "스크롤",
    screenshot: "스크린샷",
    wait: "기다림",
    tab_new: "새 탭",
    tab_switch: "탭 전환",
    tab_close: "탭 닫기",
    eval: "JavaScript 실행",
    close: "브라우저 닫기",
    input: "직접 조작:",
    take_over: "넘겨받음",
    hand_back: "에이전트에게 돌려줌",
    dblclick: "더블클릭",
    check: "체크",
    uncheck: "체크 해제",
    focus: "포커스",
    clear: "비움",
    drag: "끌어 놓기",
    upload: "파일 올림",
    download: "다운로드",
    highlight: "강조",
    mouse: "마우스",
    device: "기기 흉내",
    offline: "오프라인:",
    media: "설정",
    headers: "헤더 설정:",
    credentials: "HTTP 로그인 설정",
    clipboard: "클립보드",
    dialog: "대화상자 응답",
    storage: "저장소:",
    profile: "프로필:",
    other: "실행",
  },
};

function useFrames(repo: string, id: string, on: boolean) {
  const [frame, setFrame] = useState<BrowserFrame | null>(null);
  useEffect(() => {
    if (!on) return;
    let stop = false;
    let seq = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = async () => {
      try {
        const f = await nextFrame(repo, id, seq);
        if (stop) return;
        if (f) {
          seq = f.seq;
          setFrame(f);
        }
      } catch {
        // The browser closed between polls; the state query shows that.
      }
      if (!stop) timer = setTimeout(() => void tick(), 180);
    };
    void tick();
    return () => {
      stop = true;
      if (timer) clearTimeout(timer);
    };
  }, [repo, id, on]);
  return on ? frame : null;
}

function LogRow({ e }: { e: BrowserLogEntry }) {
  const t = useT(text);
  const v = useT(verbs);
  return (
    <li className={styles.row}>
      <span className={styles.time}>{clock(e.at_ms)}</span>
      <span className={e.by === "agent" ? styles.byAgent : styles.byYou}>{e.by === "agent" ? t("agent") : t("you")}</span>
      <span className={styles.what}>
        {v(verb(e))}
        {e.target && <span className={styles.target}> {e.target}</span>}
        {e.detail && <span className={styles.detail}> · {e.detail}</span>}
      </span>
      {!e.ok && (
        <span className={styles.failed} title={t("failed")} aria-label={t("failed")}>
          <Icon name="x" size={12} />
        </span>
      )}
    </li>
  );
}

function AddressForm({ initial, onOpen, busy, label }: { initial: string; onOpen: (url: string) => void; busy: boolean; label: string }) {
  const t = useT(text);
  const [url, setUrl] = useState(initial);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (url.trim()) onOpen(url.trim());
  };
  return (
    <form className={styles.openForm} onSubmit={submit}>
      <input className={styles.url} value={url} placeholder="localhost:3000" aria-label={t("address")} spellCheck={false} onChange={(e) => setUrl(e.target.value)} />
      <Button type="submit" disabled={busy || !url.trim()} title={url.trim() ? undefined : t("needAddress")}>
        {label}
      </Button>
    </form>
  );
}

export function AgentBrowserPanel({ repo, feature, onSetup }: { repo: string; feature: FeatureView; onSetup: () => void }) {
  const t = useT(text);
  const state = useAgentBrowser(repo, feature.id);
  const run = useBrowserRun(repo, feature.id);
  const control = useBrowserControl(repo, feature.id);
  const previewCookies = usePreviewCookies(repo, feature.id);
  const s = state.data;
  const frame = useFrames(repo, feature.id, !!s?.open);
  const stageRatio = ratio(frame, { width: s?.width ?? 1280, height: s?.height ?? 800 });
  const stageRef = useCallback((el: HTMLDivElement | null) => el?.style.setProperty("--ratio", String(stageRatio)), [stageRatio]);
  const [draft, setDraft] = useState<string | null>(null);
  const [inputError, setInputError] = useState<string | null>(null);
  const st = useT(imageDesignText);
  const openImage = useImageDesign((s) => s.open);
  const client = useQueryClient();
  const [annotating, setAnnotating] = useAnnotating(feature.id);
  const [hover, setHover] = useState<NoteAnchor | null>(null);
  const [noting, setNoting] = useState<NoteAnchor | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const notes = useAppNotes(repo, feature.id);
  const noteAction = useNoteAction(repo, feature.id);
  const annotateKeys = showKeys(useBinding("annotate"));
  const open = (notes.data?.notes ?? []).filter((n) => n.resolved_ms === null);
  const pinsOn = !!s?.open && open.length > 0;
  const pins = useQuery({ queryKey: keys.browserPins(repo, feature.id), queryFn: () => call("agent_browser.pins", { repo, id: feature.id }), enabled: pinsOn, refetchInterval: 1500 });
  const probing = useRef(false);
  const wanted = useRef<{ x: number; y: number } | null>(null);
  const live = annotating && !!s?.open;

  const [wasLive, setWasLive] = useState(live);
  if (wasLive !== live) {
    setWasLive(live);
    if (!live) {
      setHover(null);
      setNoting(null);
    }
  }
  useEffect(() => {
    if (!live) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      setAnnotating(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [live, setAnnotating]);

  if (!s) return <div className={styles.panel} />;
  const who = driver(s);
  const busy = run.isPending;
  const setup = (
    <SetupBar
      setup={s.setup}
      open={s.open}
      busy={busy}
      run={(cmd, then) => run.mutate(cmd, { onSuccess: () => then?.() })}
      onPreviewCookies={(on) => previewCookies.mutate(on)}
    />
  );

  const input = (i: Parameters<typeof sendInput>[2]) => {
    sendInput(repo, feature.id, i).then(
      () => setInputError(null),
      (e: unknown) => setInputError(e instanceof Error ? e.message : String(e)),
    );
  };
  const onClick = (e: MouseEvent<HTMLImageElement>) => {
    const p = toPage(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), { width: frame?.width ?? s.width, height: frame?.height ?? s.height });
    if (p) input({ kind: "click", ...p });
    e.currentTarget.focus();
  };
  const onWheel = (e: WheelEvent<HTMLImageElement>) => {
    const p = toPage(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), { width: frame?.width ?? s.width, height: frame?.height ?? s.height });
    if (p) input({ kind: "wheel", x: p.x, y: p.y, dx: e.deltaX, dy: e.deltaY });
  };
  const onKey = (e: KeyboardEvent<HTMLImageElement>) => {
    const k = keyInput(e);
    if (!k) return;
    e.preventDefault();
    input(k);
  };
  const page = { width: frame?.width ?? s.width, height: frame?.height ?? s.height };
  const probe = (x: number, y: number) => {
    wanted.current = { x, y };
    if (probing.current) return;
    probing.current = true;
    const next = async () => {
      while (wanted.current) {
        const at = wanted.current;
        wanted.current = null;
        try {
          setHover(await call("agent_browser.probe", { repo, id: feature.id, x: at.x, y: at.y }));
        } catch {
          setHover(null);
        }
      }
      probing.current = false;
    };
    void next();
  };
  const pick = async (x: number, y: number) => {
    wanted.current = null;
    try {
      const anchor = await call("agent_browser.probe", { repo, id: feature.id, x, y, deep: true });
      setNoting(anchor);
      setHover(anchor);
      setInputError(null);
    } catch (e) {
      setInputError(e instanceof Error ? e.message : String(e));
    }
  };
  const addNote = (text: string) => {
    if (!noting) return;
    noteAction.mutate(
      { do: "add", note: { text, anchor: noting, surface: "browser", png_base64: null } },
      {
        onSuccess: (view) => {
          setNoting(null);
          setHover(null);
          setSelected(view.notes[view.notes.length - 1]?.id ?? null);
          void client.invalidateQueries({ queryKey: keys.browserPins(repo, feature.id) });
        },
      },
    );
  };
  const shownPins: Pin[] = pinsOn ? (pins.data ?? []).flatMap((p) => (p.rect ? [{ id: p.id, rect: p.rect, sent: open.find((n) => n.id === p.id)?.sent_ms != null }] : [])) : [];
  const notingAt = noting ? placeIn(noting.rect, page) : null;
  const go = (e: FormEvent) => {
    e.preventDefault();
    if (draft?.trim()) run.mutate({ cmd: "goto", url: draft.trim() }, { onSuccess: () => setDraft(null) });
  };

  const header = (
    <div className={styles.head}>
      <div className={styles.headText}>
        <h2 className={styles.title}>{t("title")}</h2>
        <span className={styles.sub} title={s.engine || undefined}>
          {t("engine")}
        </span>
      </div>
      {s.open && (
        <div className={styles.control} role="status" aria-live="polite">
          <span className={who === "agent" ? styles.dotAgent : who === "you" ? styles.dotYou : styles.dotIdle} aria-hidden />
          <span className={who === "idle" ? styles.whoIdle : styles.who}>{who === "agent" ? t("agentDriving") : who === "you" ? t("youDriving") : t("idle")}</span>
          {who === "you" ? (
            <Button kind="ghost" onClick={() => control.mutate(false)} disabled={control.isPending}>
              {t("handBack")}
            </Button>
          ) : (
            <Button kind={who === "agent" ? "secondary" : "ghost"} onClick={() => control.mutate(true)} disabled={control.isPending}>
              {t("takeOver")}
            </Button>
          )}
        </div>
      )}
    </div>
  );

  const activity = (
    <section className={styles.activity} aria-label={t("activity")}>
      <h3 className={styles.sectionTitle}>{t("activity")}</h3>
      {s.log.length === 0 ? (
        <p className={styles.empty}>{t("noActivity")}</p>
      ) : (
        <ol className={styles.rows}>
          {recent(s.log).map((e, i) => (
            <LogRow key={`${e.at_ms}-${i}`} e={e} />
          ))}
        </ol>
      )}
    </section>
  );

  if (s.needs.length > 0) {
    return (
      <div className={styles.panel}>
        {header}
        <div className={styles.closed}>
          <BlockerCards repo={repo} needs={s.needs} onRetry={() => void state.refetch()} quiet={{ icon: "globe", tone: () => "you" }} />
        </div>
      </div>
    );
  }

  if (!s.open) {
    const openPreview = () => run.mutate({ cmd: "open", url: null });
    const openUrl = (url: string) => run.mutate({ cmd: "open", url });
    return (
      <div className={styles.panel}>
        {header}
        <div className={styles.closed}>
          {s.preview_configured && s.preview_running && (
            <StateCard icon="globe" title={t("notOpenTitle")} actions={<Button kind="primary" onClick={openPreview} disabled={busy}>{t("openPreview")}</Button>}>
              <p>{t("notOpenBody")}</p>
              <p className={styles.mono}>{s.preview_url}</p>
            </StateCard>
          )}
          {s.preview_configured && !s.preview_running && (
            <StateCard
              icon="play"
              title={t("notRunningTitle")}
              actions={
                <Button kind="primary" onClick={openPreview} disabled={busy}>
                  {busy ? t("starting") : t("startAndOpen")}
                </Button>
              }
            >
              <p>{t("notRunningBody")}</p>
              <p className={styles.mono}>{s.preview_url}</p>
            </StateCard>
          )}
          {!s.preview_configured && (
            <StateCard icon="globe" title={t("noPreviewTitle")} actions={<Button onClick={onSetup}>{t("openSetup")}</Button>}>
              <p>{t("noPreviewBody")}</p>
            </StateCard>
          )}
          <div className={styles.openRow}>
            <span className={styles.sectionTitle}>{t("openAddress")}</span>
            <AddressForm initial={s.preview_url ?? ""} onOpen={openUrl} busy={busy} label={t("open")} />
          </div>
          {setup}
          {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
        </div>
        {activity}
      </div>
    );
  }

  return (
    <div className={styles.panel}>
      {header}
      <div className={styles.toolbar}>
        <span className={styles.navGroup}>
          <button type="button" className={styles.tool} aria-label={t("back")} title={t("back")} disabled={!s.can_back || busy} onClick={() => run.mutate({ cmd: "back" })}>
            <Icon name="back" size={14} />
          </button>
          <button type="button" className={styles.tool} aria-label={t("forward")} title={t("forward")} disabled={!s.can_forward || busy} onClick={() => run.mutate({ cmd: "forward" })}>
            <Icon name="chev" size={14} />
          </button>
          <button type="button" className={styles.tool} aria-label={t("reload")} title={t("reload")} disabled={busy} onClick={() => run.mutate({ cmd: "reload" })}>
            <Icon name="reload" size={14} />
          </button>
        </span>
        <form className={styles.urlForm} onSubmit={go}>
          <input className={styles.url} value={draft ?? s.url} aria-label={t("address")} spellCheck={false} onChange={(e) => setDraft(e.target.value)} onBlur={() => draft === s.url && setDraft(null)} />
        </form>
        {s.console_errors > 0 && (
          <span className={styles.errors} title={t("errors", { n: s.console_errors })}>
            <Icon name="alert" size={12} />
            {s.console_errors}
          </span>
        )}
        <button
          type="button"
          className={styles.tool}
          aria-label={st("captureDesign")}
          title={st("captureDesignTitle")}
          disabled={!frame}
          onClick={() => frame && openImage({ image: { name: pageName(s.tabs.find((tab) => tab.active)?.title ?? "", s.url) || st("screenshot"), dataUrl: `data:image/jpeg;base64,${frame.jpeg_base64}` }, feature: feature.id })}
        >
          <Icon name="image" size={14} />
        </button>
        <Button kind={annotating ? "primary" : "ghost"} aria-pressed={annotating} title={annotateKeys ? `${t("annotateTitle")} (${annotateKeys})` : t("annotateTitle")} icon={<Icon name="comment" size={12} />} onClick={() => setAnnotating(!annotating)}>
          {annotating ? t("annotateStop") : t("annotate")}
        </Button>
        <button type="button" className={styles.tool} aria-label={t("close")} title={t("close")} onClick={() => run.mutate({ cmd: "close" })}>
          <Icon name="x" size={14} />
        </button>
      </div>
      {s.tabs.length > 1 && (
        <div className={styles.tabs} role="tablist" aria-label={t("tabs")}>
          {s.tabs.map((tab) => (
            <button
              key={tab.index}
              type="button"
              role="tab"
              aria-selected={tab.active}
              title={tab.url}
              className={tab.active ? styles.tabOn : styles.tab}
              onClick={() => !tab.active && run.mutate({ cmd: "tab_switch", index: tab.index })}
            >
              {tab.title || tab.url}
            </button>
          ))}
        </div>
      )}
      {setup}
      {who === "you" && !annotating && <p className={styles.hint}>{t("youHint")}</p>}
      {annotating && (
        <p className={styles.annotateHint} role="status">
          {t("annotateHint")}
        </p>
      )}
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {inputError && <Notice onDismiss={() => setInputError(null)}>{inputError}</Notice>}
      {noteAction.error && noteAction.variables?.do === "add" && <Notice onDismiss={() => noteAction.reset()}>{noteAction.error.message}</Notice>}
      {s.dialog && <DialogCard key={`${s.dialog.kind}-${s.dialog.message}`} dialog={s.dialog} busy={busy} run={(cmd) => run.mutate(cmd)} />}
      <div className={annotating || (notes.data?.notes.length ?? 0) > 0 ? styles.work : styles.workAlone}>
        <div ref={stageRef} className={styles.stageBox}>
          <div className={`${styles.stage} ${stageRatio < 1 ? styles.stageTall : ""} ${annotating ? styles.stageNoting : who === "agent" ? styles.stageAgent : who === "you" ? styles.stageYou : ""}`}>
            {frame ? (
              <img
                className={styles.picture}
                src={`data:image/jpeg;base64,${frame.jpeg_base64}`}
                alt={t("pictureLabel")}
                title={annotating ? undefined : t("pictureLabel")}
                tabIndex={0}
                draggable={false}
                onClick={onClick}
                onWheel={onWheel}
                onKeyDown={onKey}
              />
            ) : (
              <p className={styles.waiting} role="status">
                {t("waitingPicture")}
              </p>
            )}
          </div>
          {frame && (
            <NoteLayer
              page={page}
              hover={noting ?? (annotating ? hover : null)}
              held={!!noting}
              pins={shownPins}
              selected={selected}
              onSelect={setSelected}
              capture={annotating ? { onMove: (x, y) => !noting && probe(x, y), onLeave: () => !noting && setHover(null), onPick: (x, y) => !noting && void pick(x, y) } : undefined}
            >
              {noting && notingAt && <NoteComposer anchor={noting} at={notingAt} busy={noteAction.isPending} onAdd={addNote} onCancel={() => setNoting(null)} />}
            </NoteLayer>
          )}
        </div>
        {(annotating || (notes.data?.notes.length ?? 0) > 0) && <NotesPanel repo={repo} id={feature.id} annotating={annotating} selected={selected} onSelect={setSelected} page={s.url} />}
      </div>
      {s.downloads.length > 0 && <Downloads items={s.downloads} />}
      {activity}
    </div>
  );
}
