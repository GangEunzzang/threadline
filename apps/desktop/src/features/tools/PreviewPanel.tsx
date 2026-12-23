import { call, type FeatureView, type NoteAnchor } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState } from "react";
import { NoteComposer, NoteLayer, NotesPanel, pinList, placeIn, readAnchor, useAnnotating, useAppNotes, useNoteAction } from "../../entities/app-note";
import { elementLabel, useComposerRefs, type ElementRef } from "../../shared/composerRefs";
import { showKeys, useBinding } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { BlockerCards } from "../../entities/blocker";
import { useT, type Dict } from "../../shared/i18n";
import { useStartPreview, usePreview, useSendToAgent, useStopProcess } from "./api";
import { addEntry, customSize, errorsMessage, FIT, PRESETS, readConsole, readLocation, rotate, toApp, toProxy, type ConsoleEntry, type Viewport } from "./browser";
import { ConsolePanel } from "./ConsolePanel";
import { FeatureEnv } from "./FeatureEnv";
import { crop, cropRect, readPicked, shotSize, type Picked } from "./pick";
import { ProfileMenu } from "./ProfileMenu";
import styles from "./Tools.module.css";

const text: Dict<
  | "setupTitle" | "setupBefore" | "setupAfter" | "openSetup" | "preview" | "running" | "stopped" | "hideLog" | "log" | "sub" | "offTitle" | "then" | "thenPick" | "thenNote" | "thenErrors"
  | "reload" | "openBrowser" | "stop" | "start" | "waiting" | "frameTitle" | "runsFromBranch" | "runsFromRepo"
  | "pick" | "picking" | "pickHint" | "capturing" | "added" | "noShot" | "noPicker"
  | "back" | "forward" | "address" | "otherSite" | "viewport" | "phone" | "tablet" | "desktop" | "fit" | "custom" | "width" | "height" | "rotate"
  | "console" | "consoleErrors" | "devtools" | "noDevtools" | "errorsIntro" | "sent" | "annotate" | "annotateStop" | "annotateTitle" | "annotateHint"
> = {
  en: {
    setupTitle: "No preview set up",
    setupBefore: "Add the command that starts your app (for example ",
    setupAfter: ") and its address in Repository setup. Threadline runs it in this feature’s folder, so you see the agent’s changes.",
    sub: "Your app, run from this feature’s folder",
    offTitle: "Your app isn’t running",
    then: "Once it runs",
    thenPick: "Pick an element on the page and talk about it in the chat",
    thenNote: "Pin notes to the page for the agent",
    thenErrors: "Send console errors to the agent",
    openSetup: "Open Repository setup",
    preview: "Preview",
    running: "Running",
    stopped: "Stopped",
    hideLog: "Hide log",
    log: "Log",
    reload: "Reload",
    openBrowser: "Open in browser",
    stop: "Stop",
    start: "Start preview",
    waiting: "Starting… waiting for {url} to answer.",
    frameTitle: "Preview of {title}",
    runsFromBranch: "Runs your app from this feature’s branch at {url}.",
    runsFromRepo: "Runs your app from the repository at {url}.",
    pick: "Pick an element",
    picking: "Stop picking",
    pickHint: "Click an element in the preview to talk about it. Esc to stop.",
    capturing: "Capturing {label}…",
    added: "Added to the chat: {label}",
    noShot: "Added {label} to the chat without a screenshot: {error}",
    noPicker: "Picking needs a preview address that starts with http:// or https://.",
    back: "Back",
    forward: "Forward",
    address: "Address",
    otherSite: "The preview shows only {origin}. Open other sites in your browser.",
    viewport: "Viewport",
    phone: "Phone",
    tablet: "Tablet",
    desktop: "Desktop",
    fit: "Fit",
    custom: "Custom",
    width: "Width",
    height: "Height",
    rotate: "Rotate",
    console: "Console",
    consoleErrors: "Console, {n} errors",
    devtools: "Developer tools",
    noDevtools: "Developer tools couldn’t open: {error}",
    errorsIntro: "Fix these errors from the preview at",
    sent: "Sent {n} errors to the agent.",
    annotate: "Annotate",
    annotateStop: "Stop annotating",
    annotateTitle: "Pin notes to elements of your app for the agent",
    annotateHint: "Click an element to pin a note to it. Esc to stop.",
  },
  ko: {
    setupTitle: "미리보기 설정이 없어요",
    setupBefore: "저장소 설정에 앱을 띄우는 명령(예: ",
    setupAfter: ")과 주소를 넣어 주세요. 이 기능 폴더에서 실행해서 에이전트가 바꾼 결과를 바로 볼 수 있어요.",
    sub: "이 기능 폴더에서 띄운 내 앱",
    offTitle: "앱이 실행 중이 아니에요",
    then: "실행하면 할 수 있는 일",
    thenPick: "화면의 요소를 골라 채팅에서 얘기하기",
    thenNote: "화면에 에이전트에게 줄 메모 남기기",
    thenErrors: "콘솔 오류를 에이전트에게 보내기",
    openSetup: "저장소 설정 열기",
    preview: "미리보기",
    running: "실행 중",
    stopped: "멈춤",
    hideLog: "로그 숨기기",
    log: "로그",
    reload: "새로고침",
    openBrowser: "브라우저에서 열기",
    stop: "중지",
    start: "미리보기 시작",
    waiting: "시작하는 중… {url} 응답을 기다리고 있어요.",
    frameTitle: "{title} 미리보기",
    runsFromBranch: "이 기능의 브랜치에서 앱을 {url}(으)로 띄워요.",
    runsFromRepo: "저장소에서 앱을 {url}(으)로 띄워요.",
    pick: "요소 고르기",
    picking: "고르기 그만",
    pickHint: "미리보기에서 얘기할 요소를 누르세요. Esc로 그만두기.",
    capturing: "{label} 캡처하는 중…",
    added: "채팅에 넣었어요: {label}",
    noShot: "스크린샷 없이 {label}을(를) 채팅에 넣었어요: {error}",
    noPicker: "요소 고르기는 http:// 또는 https:// 미리보기 주소에서 돼요.",
    back: "뒤로",
    forward: "앞으로",
    address: "주소",
    otherSite: "미리보기는 {origin}만 보여 줘요. 다른 사이트는 브라우저에서 열어 주세요.",
    viewport: "화면 크기",
    phone: "휴대폰",
    tablet: "태블릿",
    desktop: "데스크톱",
    fit: "맞춤",
    custom: "직접 입력",
    width: "너비",
    height: "높이",
    rotate: "회전",
    console: "콘솔",
    consoleErrors: "콘솔, 오류 {n}개",
    devtools: "개발자 도구",
    noDevtools: "개발자 도구를 열지 못했어요: {error}",
    errorsIntro: "미리보기에서 난 오류 수정 요청:",
    sent: "에이전트에게 오류 {n}개를 보냈어요.",
    annotate: "메모",
    annotateStop: "메모 그만",
    annotateTitle: "앱의 요소에 에이전트에게 줄 메모 남기기",
    annotateHint: "요소를 눌러 메모를 남기세요. Esc로 그만두기.",
  },
};

function originOf(url: string) {
  try {
    return new URL(url).origin;
  } catch {
    return url;
  }
}

function hostOf(url: string) {
  try {
    return new URL(url).hostname;
  } catch {
    return url;
  }
}

export function PreviewPanel({ repo, feature, onSetup }: { repo: string; feature: FeatureView; onSetup: () => void }) {
  const t = useT(text);
  const preview = usePreview(repo, feature.id);
  const start = useStartPreview(repo, feature.id);
  const stop = useStopProcess(repo, feature.id, "preview");
  const send = useSendToAgent(repo, feature.id);
  const [reload, setReload] = useState(0);
  const [showLog, setShowLog] = useState(false);
  const [blocked, setBlocked] = useState(false);
  const v = preview.data;
  const running = !!v?.process?.running;
  const frame = useRef<HTMLIFrameElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [picking, setPicking] = useState(false);
  const [pickNote, setPickNote] = useState<{ tone: "info" | "error"; text: string } | null>(null);
  const addRef = useComposerRefs((s) => s.add);
  const [page, setPage] = useState<string | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [nav, setNav] = useState<string | null>(null);
  const [viewport, setViewport] = useState<Viewport>(FIT);
  const [custom, setCustom] = useState({ width: "1024", height: "768" });
  const [entries, setEntries] = useState<ConsoleEntry[]>([]);
  const [showConsole, setShowConsole] = useState(false);
  const [annotating, setAnnotating] = useAnnotating(feature.id);
  const [noting, setNoting] = useState<{ token: string; anchor: NoteAnchor } | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const shots = useRef(new Map<string, string | null>());
  const notes = useAppNotes(repo, feature.id);
  const noteAction = useNoteAction(repo, feature.id);
  const annotateKeys = showKeys(useBinding("annotate"));
  const proxy = v?.picker ?? null;
  const base = proxy ?? v?.url ?? "";
  const src = (nav && v ? toProxy(nav, base, v.url) : null) ?? base;
  const address = draft ?? page ?? v?.url ?? "";
  const pickerOrigin = proxy ? new URL(proxy).origin : null;
  const errors = entries.filter((e) => e.level === "error").length;

  const woke = useRef(false);
  useEffect(() => {
    if (!v?.asleep || running || woke.current) return;
    woke.current = true;
    start.mutate();
  }, [v?.asleep, running, start]);

  useEffect(() => {
    const el = stage.current;
    if (!el) return;
    el.style.setProperty("--tl-preview-w", `${viewport.width}px`);
    el.style.setProperty("--tl-preview-h", `${viewport.height}px`);
  }, [viewport, running, v?.ready]);

  const tell = (msg: Record<string, unknown>) => {
    if (pickerOrigin) frame.current?.contentWindow?.postMessage(msg, pickerOrigin);
  };

  const noteMode = annotating && running && !!v?.ready && !!v?.picker;
  const pinsText = JSON.stringify(pinList(notes.data?.notes ?? []));
  useEffect(() => {
    tell({ threadline: "notes", list: JSON.parse(pinsText) });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pinsText, pickerOrigin]);
  const [wasNoteMode, setWasNoteMode] = useState(noteMode);
  if (wasNoteMode !== noteMode) {
    setWasNoteMode(noteMode);
    if (noteMode) setPicking(false);
    else setNoting(null);
  }
  useEffect(() => {
    tell({ threadline: "pick", on: noteMode, note: noteMode });
    if (!noteMode) tell({ threadline: "note-hold", on: false });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [noteMode]);

  const noteShot = async (token: string, a: NoteAnchor): Promise<string | null> => {
    for (let waited = 0; waited < 4500 && !shots.current.has(token); waited += 100) await new Promise((r) => setTimeout(r, 100));
    const own = shots.current.get(token);
    shots.current.delete(token);
    if (own) return own;
    const p: Picked = { selector: a.selector, tag: a.tag, text: a.text, box: a.rect, scroll: { x: a.scroll_x, y: a.scroll_y }, viewport: { width: a.viewport_width, height: a.viewport_height }, url: a.url, png: null };
    try {
      const size = shotSize(p);
      const full = await call("preview.pick_shot", { repo, id: feature.id, url: a.url, width: size.width, height: size.height });
      return await crop(full, cropRect(p, { width: size.width, height: size.height }));
    } catch {
      return null;
    }
  };
  const endNote = () => {
    setNoting(null);
    tell({ threadline: "note-hold", on: false });
    if (noteMode) tell({ threadline: "pick", on: true, note: true });
  };
  const addNote = async (words: string) => {
    if (!noting || !v) return;
    const url = pickerOrigin ? noting.anchor.url.replace(pickerOrigin, new URL(v.url).origin) : noting.anchor.url;
    const anchor = { ...noting.anchor, url };
    const png = await noteShot(noting.token, anchor);
    noteAction.mutate(
      { do: "add", note: { text: words, anchor, surface: "preview", png_base64: png } },
      {
        onSuccess: (view) => {
          setSelected(view.notes[view.notes.length - 1]?.id ?? null);
          endNote();
        },
      },
    );
  };

  const onPicked = async (p: Picked) => {
    const label = elementLabel({ selector: p.selector, tag: p.tag, text: p.text } as ElementRef);
    setPicking(false);
    setPickNote({ tone: "info", text: t("capturing", { label }) });
    const url = pickerOrigin && v ? p.url.replace(pickerOrigin, new URL(v.url).origin) : p.url;
    const ref: ElementRef = { kind: "element", id: `el-${Date.now()}`, selector: p.selector, tag: p.tag, text: p.text, box: p.box, viewport: p.viewport, url, shot: null };
    const freshShot = async () => {
      const size = shotSize(p);
      const full = await call("preview.pick_shot", { repo, id: feature.id, url, width: size.width, height: size.height });
      return crop(full, cropRect(p, { width: size.width, height: size.height }));
    };
    try {
      const cut = p.png ?? (await freshShot());
      ref.shot = await call("preview.save_pick", { repo, id: feature.id, png_base64: cut });
      setPickNote({ tone: "info", text: t("added", { label }) });
    } catch (e) {
      setPickNote({ tone: "error", text: t("noShot", { label, error: e instanceof Error ? e.message : String(e) }) });
    }
    addRef(feature.id, ref);
    document.getElementById("composer")?.focus();
  };

  useEffect(() => {
    const listen = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const data = e.data as { threadline?: string } | null;
      const line = readConsole(e.data);
      if (line) {
        setEntries((list) => addEntry(list, line));
        return;
      }
      const at = readLocation(e.data);
      if (at && proxy && v) setPage(toApp(at, proxy, v.url));
      const picked = readAnchor(e.data);
      const more = e.data as { token?: unknown; png?: unknown; rect?: NoteAnchor["rect"] | null } | null;
      if (picked) setNoting(picked);
      else if (data?.threadline === "note-shot" && typeof more?.token === "string") shots.current.set(more.token, typeof more.png === "string" ? more.png.replace(/^data:image\/png;base64,/, "") : null);
      else if (data?.threadline === "note-held") {
        const rect = more?.rect;
        setNoting((n) => (n && rect ? { ...n, anchor: { ...n.anchor, rect } } : null));
      } else if (data?.threadline === "pick-cancel") {
        setPicking(false);
        setAnnotating(false);
      } else if (data?.threadline === "ready") {
        tell({ threadline: "notes", list: JSON.parse(pinsText) });
        if (noteMode) tell({ threadline: "pick", on: true, note: true });
        else if (picking) tell({ threadline: "pick", on: true });
      } else {
        const p = readPicked(e.data);
        if (p) void onPicked(p);
      }
    };
    window.addEventListener("message", listen);
    return () => window.removeEventListener("message", listen);
  });

  const go = () => {
    if (!v) return;
    const next = toProxy(address, base, v.url);
    if (!next) {
      setPickNote({ tone: "error", text: t("otherSite", { origin: originOf(v.url) }) });
      return;
    }
    setDraft(null);
    if (next === src) setReload((n) => n + 1);
    else setNav(toApp(next, base, v.url));
  };

  const openDevtools = () => {
    invoke("open_devtools").catch((e: unknown) => setPickNote({ tone: "error", text: t("noDevtools", { error: e instanceof Error ? e.message : String(e) }) }));
  };

  const sendErrors = () => {
    const n = entries.filter((e) => e.level === "error").length;
    send.mutate(errorsMessage(entries, page ?? v?.url ?? "", t("errorsIntro")), { onSuccess: () => setPickNote({ tone: "info", text: t("sent", { n }) }) });
  };

  const uses = (
    <section className={styles.uses} aria-label={t("then")}>
      <h3 className={styles.usesTitle}>{t("then")}</h3>
      <ul className={styles.usesList}>
        {([["search", "thenPick"], ["comment", "thenNote"], ["terminal", "thenErrors"]] as const).map(([icon, key]) => (
          <li key={key} className={styles.use}>
            <Icon name={icon} size={14} />
            {t(key)}
          </li>
        ))}
      </ul>
    </section>
  );
  if (v && !v.configured) {
    return (
      <div className={styles.panel}>
        <div className={styles.head}>
          <div className={styles.headText}>
            <h2 className={styles.title}>{t("preview")}</h2>
            <span className={styles.sub}>{t("sub")}</span>
          </div>
        </div>
        <div className={styles.idle}>
          <StateCard
            icon="play"
            title={t("setupTitle")}
            actions={
              <Button kind="primary" onClick={onSetup}>
                {t("openSetup")}
              </Button>
            }
          >
            {t("setupBefore")}
            <code className={styles.inlineCode}>npm run dev</code>
            {t("setupAfter")}
          </StateCard>
          {uses}
        </div>
      </div>
    );
  }
  const fresh = !running && !v?.process;
  const hasNotes = annotating || (notes.data?.notes.length ?? 0) > 0;
  const notingAt = noting ? placeIn(noting.anchor.rect, { width: noting.anchor.viewport_width, height: noting.anchor.viewport_height }) : null;
  const presetLabel = (id: Viewport["id"]) => (id === "phone" ? t("phone") : id === "tablet" ? t("tablet") : t("desktop"));
  const live = running && !!v?.ready;
  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.headText}>
          <h2 className={styles.title}>{t("preview")}</h2>
          <span className={styles.sub} title={v?.command}>
            {running ? t("running") : t("stopped")} · <code>{v?.command}</code>
          </span>
        </div>
        <FeatureEnv repo={repo} id={feature.id} onSetup={onSetup} />
        {running && (
          <>
            <Button kind="ghost" onClick={() => setShowLog(!showLog)}>
              {showLog ? t("hideLog") : t("log")}
            </Button>
            <Button kind="ghost" className={styles.iconOnly} aria-label={t("openBrowser")} title={t("openBrowser")} icon={<Icon name="popOut" size={14} />} onClick={() => v && void openUrl(page ?? v.url)} />
            <Button icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate()}>
              {t("stop")}
            </Button>
          </>
        )}
        {!running && !fresh && (
          <Button kind={blocked ? "secondary" : "primary"} onClick={() => start.mutate()} disabled={start.isPending || !v}>
            {t("start")}
          </Button>
        )}
      </div>
      {live && v && (
        <div className={styles.toolbar}>
          <span className={styles.navGroup}>
            <button type="button" className={styles.tool} aria-label={t("back")} title={t("back")} onClick={() => tell({ threadline: "nav", go: -1 })}>
              <Icon name="back" size={14} />
            </button>
            <button type="button" className={styles.tool} aria-label={t("forward")} title={t("forward")} onClick={() => tell({ threadline: "nav", go: 1 })}>
              <Icon name="chev" size={14} />
            </button>
            <button type="button" className={styles.tool} aria-label={t("reload")} title={t("reload")} onClick={() => {
                if (pickerOrigin) tell({ threadline: "nav", reload: true });
                else setReload((n) => n + 1);
              }}>
              <Icon name="reload" size={14} />
            </button>
          </span>
          <form
            className={styles.urlForm}
            onSubmit={(e) => {
              e.preventDefault();
              go();
            }}
          >
            <input
              className={styles.url}
              value={address}
              onFocus={() => setDraft(address)}
              onBlur={() => setDraft(null)}
              onChange={(e) => setDraft(e.target.value)}
              spellCheck={false}
              aria-label={t("address")}
            />
          </form>
          <span className={styles.break} />
          <span className={styles.segment} role="radiogroup" aria-label={t("viewport")}>
            {PRESETS.map((p) => (
              <button
                key={p.id}
                type="button"
                role="radio"
                aria-checked={viewport.id === p.id}
                title={presetLabel(p.id)}
                className={viewport.id === p.id ? styles.segOn : styles.seg}
                onClick={() => setViewport(viewport.id === p.id ? viewport : p)}
              >
                {p.width}
              </button>
            ))}
            <button type="button" role="radio" aria-checked={viewport.id === "fit"} className={viewport.id === "fit" ? styles.segOn : styles.seg} onClick={() => setViewport(FIT)}>
              {t("fit")}
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={viewport.id === "custom"}
              className={viewport.id === "custom" ? styles.segOn : styles.seg}
              onClick={() => setViewport(customSize(custom.width, custom.height) ?? FIT)}
            >
              {t("custom")}
            </button>
          </span>
          {viewport.id === "custom" && (
            <span className={styles.size}>
              <input
                className={styles.num}
                inputMode="numeric"
                value={custom.width}
                aria-label={t("width")}
                onChange={(e) => setCustom({ ...custom, width: e.target.value })}
                onBlur={() => setViewport(customSize(custom.width, custom.height) ?? viewport)}
              />
              ×
              <input
                className={styles.num}
                inputMode="numeric"
                value={custom.height}
                aria-label={t("height")}
                onChange={(e) => setCustom({ ...custom, height: e.target.value })}
                onBlur={() => setViewport(customSize(custom.width, custom.height) ?? viewport)}
              />
            </span>
          )}
          <button
            type="button"
            className={styles.tool}
            aria-label={t("rotate")}
            title={t("rotate")}
            disabled={viewport.id === "fit"}
            onClick={() => {
              const next = rotate(viewport);
              setViewport(next);
              if (next.id === "custom") setCustom({ width: String(next.width), height: String(next.height) });
            }}
          >
            <Icon name="rotate" size={14} />
          </button>
          <span className={styles.grow} />
          <ProfileMenu repo={repo} id={feature.id} site={hostOf(v.url)} onSwitch={() => setNav(page)} />
          <Button
            kind={annotating ? "primary" : "ghost"}
            aria-pressed={annotating}
            disabled={!v.picker}
            title={v.picker ? (annotateKeys ? `${t("annotateTitle")} (${annotateKeys})` : t("annotateTitle")) : t("noPicker")}
            icon={<Icon name="comment" size={12} />}
            onClick={() => {
              setAnnotating(!annotating);
              setPickNote(null);
            }}
          >
            {annotating ? t("annotateStop") : t("annotate")}
          </Button>
          <Button
            kind={picking ? "primary" : "ghost"}
            aria-pressed={picking}
            disabled={!v.picker}
            title={v.picker ? t("pick") : t("noPicker")}
            icon={<Icon name="search" size={12} />}
            onClick={() => {
              if (annotating) setAnnotating(false);
              tell({ threadline: "pick", on: !picking });
              setPicking(!picking);
              setPickNote(null);
            }}
          >
            {picking ? t("picking") : t("pick")}
          </Button>
          <button
            type="button"
            className={`${styles.consoleToggle} ${showConsole ? styles.consoleOn : ""}`}
            aria-pressed={showConsole}
            aria-label={errors ? t("consoleErrors", { n: errors }) : t("console")}
            onClick={() => setShowConsole(!showConsole)}
          >
            <Icon name="terminal" size={12} />
            {t("console")}
            {errors > 0 && <span className={styles.errorBadge}>{errors}</span>}
          </button>
          <button type="button" className={styles.tool} aria-label={t("devtools")} title={t("devtools")} onClick={openDevtools}>
            <Icon name="docs" size={14} />
          </button>
        </div>
      )}
      {start.error && <Notice onDismiss={() => start.reset()}>{start.error.message}</Notice>}
      {v?.process && !running && v.process.exit_code !== 0 && v.process.output && <BlockerCards repo={repo} text={v.process.output} onRetry={() => start.mutate()} onFound={setBlocked} />}
      {v?.process && !running && v.process.output && (
        <pre className={styles.pre} data-selectable>
          {v.process.output.slice(-4000)}
        </pre>
      )}
      {running && showLog && (
        <pre className={`${styles.pre} ${styles.log}`} data-selectable>
          {v?.process?.output.slice(-4000)}
        </pre>
      )}
      {running && v && !v.ready && (
        <p className={styles.empty} role="status">
          {t("waiting", { url: v.url })}
        </p>
      )}
      {picking && (
        <p className={styles.pickHint} role="status">
          {t("pickHint")}
        </p>
      )}
      {pickNote && (
        <Notice tone={pickNote.tone} onDismiss={() => setPickNote(null)}>
          {pickNote.text}
        </Notice>
      )}
      {noteMode && (
        <p className={styles.pickHint} role="status">
          {t("annotateHint")}
        </p>
      )}
      {noteAction.error && noteAction.variables?.do === "add" && <Notice onDismiss={() => noteAction.reset()}>{noteAction.error.message}</Notice>}
      {live && (
        <div className={hasNotes ? styles.work : styles.workAlone}>
          <div ref={stage} className={`${styles.stage} ${viewport.id === "fit" ? styles.stageFit : ""}`}>
            <div className={viewport.id === "fit" ? styles.frameBox : styles.frameBoxSized}>
              <iframe ref={frame} key={reload} className={`${styles.frame} ${picking || noteMode ? styles.framePicking : ""}`} src={src} title={t("frameTitle", { title: feature.title })} />
              {noting && notingAt && (
                <NoteLayer page={{ width: noting.anchor.viewport_width, height: noting.anchor.viewport_height }}>
                  <NoteComposer anchor={noting.anchor} at={notingAt} busy={noteAction.isPending} onAdd={(words) => void addNote(words)} onCancel={endNote} />
                </NoteLayer>
              )}
            </div>
          </div>
          {hasNotes && <NotesPanel repo={repo} id={feature.id} annotating={annotating} selected={selected} onSelect={setSelected} page={page ?? v?.url ?? null} />}
        </div>
      )}
      {live && showConsole && (
        <ConsolePanel entries={entries} onClear={() => setEntries([])} onSend={sendErrors} sending={send.isPending} error={send.error?.message ?? null} onDismissError={() => send.reset()} />
      )}
      {fresh && v && (
        <div className={styles.idle}>
          <StateCard
            icon="play"
            title={t("offTitle")}
            actions={
              <Button kind="primary" onClick={() => start.mutate()} disabled={start.isPending}>
                {t("start")}
              </Button>
            }
          >
            {t(feature.last_run ? "runsFromBranch" : "runsFromRepo", { url: v.url })}
          </StateCard>
          {uses}
        </div>
      )}
    </div>
  );
}
