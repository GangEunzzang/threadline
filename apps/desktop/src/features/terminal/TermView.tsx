import { onDaemonStatus, type FeatureId, type SplitDir, type TermAgentState } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { FitAddon } from "@xterm/addon-fit";
import { ImageAddon } from "@xterm/addon-image";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { WebglAddon } from "@xterm/addon-webgl";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import "./wide.css";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { TermAgentDot } from "../../entities/term-agent";
import { useT, type Dict } from "../../shared/i18n";
import { useTermFont, useTermGpu } from "../../shared/termFont";
import { attach, resize } from "./api";
import type { Side } from "./layout";
import { findPaths, inFolder, searchPattern } from "./links";
import { register } from "./panes";
import { decode, fresh, restoredBlock, subscribe, writer, type PaneEvent } from "./stream";
import styles from "./Terminal.module.css";

const text: Dict<
  | "splitRight" | "splitDown" | "close" | "exited" | "exitedCode" | "restart" | "find" | "prev" | "next" | "closeFind" | "noMatches"
  | "matches" | "starting" | "lost" | "restored" | "asleep" | "asleepTitle" | "wake"
  | "zoom" | "unzoom" | "rename" | "renameHint" | "toChat" | "regex" | "matchCase" | "badPattern" | "closePane"
> = {
  en: {
    splitRight: "Split right (⌘D)",
    splitDown: "Split down (⇧⌘D)",
    close: "Close pane",
    closePane: "Close pane (⇧⌘W)",
    zoom: "Zoom pane (⇧⌘↵)",
    unzoom: "Show all panes (⇧⌘↵)",
    rename: "Pane name",
    renameHint: "Double-click to rename",
    toChat: "Send selection to chat (⇧⌘L)",
    regex: "Regular expression",
    matchCase: "Match case",
    badPattern: "Not a valid pattern",
    exited: "Ended",
    exitedCode: "Ended with {code}",
    restart: "Restart",
    find: "Find in output",
    prev: "Previous match",
    next: "Next match",
    closeFind: "Close find",
    noMatches: "No matches",
    matches: "{n} of {total}",
    starting: "Starting…",
    lost: "Lost this terminal: {error}",
    restored: "Restored from before restart",
    asleep: "Hibernated",
    asleepTitle: "Stopped while idle to save memory. Wake picks the session back up.",
    wake: "Wake",
  },
  ko: {
    splitRight: "오른쪽으로 나누기 (⌘D)",
    splitDown: "아래로 나누기 (⇧⌘D)",
    close: "창 닫기",
    closePane: "창 닫기 (⇧⌘W)",
    zoom: "창 크게 보기 (⇧⌘↵)",
    unzoom: "모든 창 보기 (⇧⌘↵)",
    rename: "창 이름",
    renameHint: "두 번 클릭해 이름 바꾸기",
    toChat: "선택 영역을 채팅으로 보내기 (⇧⌘L)",
    regex: "정규식",
    matchCase: "대소문자 구분",
    badPattern: "올바르지 않은 패턴",
    exited: "종료됨",
    exitedCode: "종료 코드 {code}",
    restart: "다시 시작",
    find: "출력에서 찾기",
    prev: "이전 결과",
    next: "다음 결과",
    closeFind: "찾기 닫기",
    noMatches: "결과 없음",
    matches: "{n} / {total}",
    starting: "시작하는 중…",
    lost: "터미널 연결 끊김: {error}",
    restored: "재시작 전 출력",
    asleep: "절전",
    asleepTitle: "쉬는 동안 메모리 절약으로 멈춤 · 깨우면 세션 이어서 진행",
    wake: "깨우기",
  },
};

const WIDE_FACES = [
  { family: "Threadline Term Hangul", sample: "한" },
  { family: "Threadline Term CJK", sample: "中" },
];
let wideLoaded: Promise<unknown> | null = null;

/** The faces of wide.css, loaded once. */
function wideFaces(): Promise<unknown> {
  wideLoaded ??= typeof document !== "undefined" && document.fonts ? Promise.all(WIDE_FACES.map((f) => document.fonts.load(`13px "${f.family}"`, f.sample).catch(() => undefined))) : Promise.resolve();
  return wideLoaded;
}

function cssVar(name: string, fallback: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

function theme() {
  return {
    background: cssVar("--tl-term-bg", "#15141b"),
    foreground: cssVar("--tl-term-ink", "#e6e4ee"),
    cursor: cssVar("--tl-term-ink", "#e6e4ee"),
    cursorAccent: cssVar("--tl-term-bg", "#15141b"),
    selectionBackground: cssVar("--tl-term-line", "#2a2833"),
    selectionInactiveBackground: cssVar("--tl-term-line", "#2a2833"),
    green: cssVar("--tl-term-ok", "#2bd6a6"),
    red: cssVar("--tl-term-bad", "#ff6b6f"),
    blue: cssVar("--tl-term-run", "#9d86ff"),
    brightBlack: cssVar("--tl-term-muted", "#b9b6c4"),
  };
}

type State = { kind: "starting" } | { kind: "running" } | { kind: "exited"; code: number | null; asleep?: boolean } | { kind: "lost"; error: string };

export type PaneStatus = { state: TermAgentState; label: string; title: string };

type Props = {
  repo: string;
  feature: FeatureId;
  pane: string;
  title: string;
  /** The name the person gave the pane, when they did. */
  named: string | null;
  agent: boolean;
  focused: boolean;
  visible: boolean;
  /** The feature folder, to tell which printed paths are files in it. */
  folder: string | null;
  status: PaneStatus | null;
  zoomed: boolean;
  canZoom: boolean;
  onFocus: () => void;
  onSplit: (dir: SplitDir) => void;
  onClose: () => void;
  onRunning: (running: boolean) => void;
  onTitle: (title: string) => void;
  onZoom: () => void;
  onRename: (title: string) => void;
  onNavigate: (side: Side) => void;
  onOpenFile: (path: string, line: number | null) => void;
  onOpenUrl: (url: string) => void;
  onToChat: (text: string) => void;
  onCommands: () => void;
};

const ARROWS: Record<string, Side> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

export function TermView(props: Props) {
  const { repo, feature, pane, title, named, agent, focused, visible, status, zoomed, canZoom, onFocus, onSplit, onClose, onZoom, onRename } = props;
  const t = useT(text);
  const host = useRef<HTMLDivElement>(null);
  const term = useRef<Terminal | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const search = useRef<SearchAddon | null>(null);
  const findInput = useRef<HTMLInputElement>(null);
  const restartRef = useRef<() => void>(() => undefined);
  const restoredLabel = t("restored");
  const handlers = useRef({ ...props, restoredLabel });
  useLayoutEffect(() => {
    handlers.current = { ...props, restoredLabel };
  });
  const fontSize = useTermFont((s) => s.size);
  const gpu = useTermGpu((s) => s.gpu);
  const [state, setState] = useState<State>({ kind: "starting" });
  const [finding, setFinding] = useState(false);
  const [query, setQuery] = useState("");
  const [regex, setRegex] = useState(false);
  const [matchCase, setMatchCase] = useState(false);
  const [results, setResults] = useState<{ index: number; count: number } | null>(null);
  const [selected, setSelected] = useState(false);
  const [naming, setNaming] = useState<string | null>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const xterm = new Terminal({
      fontFamily: `${WIDE_FACES.map((f) => `"${f.family}"`).join(", ")}, ${cssVar("--tl-mono", "ui-monospace, Menlo, monospace")}, "Symbols Nerd Font Mono", "MesloLGS NF", "Apple SD Gothic Neo"`,
      fontSize: useTermFont.getState().size,
      lineHeight: 1.25,
      cursorBlink: false,
      scrollback: 10000,
      allowProposedApi: true,
      macOptionClickForcesSelection: true,
      theme: theme(),
      linkHandler: { activate: (_e, uri) => handlers.current.onOpenUrl(uri) },
    });
    const fitter = new FitAddon();
    const finder = new SearchAddon();
    xterm.loadAddon(fitter);
    xterm.loadAddon(finder);
    xterm.loadAddon(new Unicode11Addon());
    xterm.unicode.activeVersion = "11";
    xterm.loadAddon(new WebLinksAddon((_e, uri) => handlers.current.onOpenUrl(uri)));
    xterm.open(el);
    // A canvas draws with a face only once it has loaded; the first wide letters would keep the old size in the glyph cache.
    void wideFaces().then(() => {
      if (term.current === xterm) xterm.clearTextureAtlas();
    });
    el.dataset.renderer = "dom";
    if (useTermGpu.getState().gpu) {
      try {
        const webgl = new WebglAddon();
        webgl.onContextLoss(() => {
          webgl.dispose();
          el.dataset.renderer = "dom";
        });
        xterm.loadAddon(webgl);
        el.dataset.renderer = "webgl";
      } catch {
        el.dataset.renderer = "dom";
      }
    }
    try {
      xterm.loadAddon(new ImageAddon({ storageLimit: 64, pixelLimit: 8_000_000 }));
    } catch {
      /* pictures stay as text; everything else works */
    }
    const paths = xterm.registerLinkProvider({
      provideLinks(y, done) {
        const row = xterm.buffer.active.getLine(y - 1)?.translateToString(true) ?? "";
        const links = findPaths(row).flatMap((m) => {
          const path = inFolder(m.path, handlers.current.folder);
          if (!path) return [];
          return [{ range: { start: { x: m.start + 1, y }, end: { x: m.end, y } }, text: row.slice(m.start, m.end), activate: () => handlers.current.onOpenFile(path, m.line) }];
        });
        done(links.length ? links : undefined);
      },
    });
    const picked = xterm.onSelectionChange(() => setSelected(xterm.hasSelection()));
    term.current = xterm;
    fit.current = fitter;
    search.current = finder;
    const found = finder.onDidChangeResults((r) => setResults(r.resultCount > 0 ? { index: r.resultIndex, count: r.resultCount } : { index: -1, count: 0 }));

    let disposed = false;
    let shown = 0;
    let attached = false;
    let early: PaneEvent[] = [];
    let size = { cols: 0, rows: 0 };
    const send = writer(repo, pane, (e) => setState({ kind: "lost", error: e.message }));
    let ready = () => {};

    const fitNow = () => {
      if (disposed || el.clientWidth === 0 || el.clientHeight === 0) return;
      fitter.fit();
      if (attached && (xterm.cols !== size.cols || xterm.rows !== size.rows)) {
        size = { cols: xterm.cols, rows: xterm.rows };
        void resize(repo, pane, xterm.cols, xterm.rows);
      }
    };

    const apply = (e: PaneEvent) => {
      if (e.kind === "exit") {
        setState({ kind: "exited", code: e.code, asleep: e.asleep });
        handlers.current.onRunning(false);
        return;
      }
      const next = fresh(shown, e.at, e.bytes);
      if (next.gap) {
        void load(false);
        return;
      }
      if (next.bytes) {
        xterm.write(next.bytes);
        shown += next.bytes.length;
      }
    };

    const load = async (restart: boolean) => {
      attached = false;
      early = [];
      fitNow();
      try {
        const res = await attach(repo, feature, pane, xterm.cols, xterm.rows, restart);
        if (disposed) return;
        xterm.reset();
        if (res.restored) xterm.write(restoredBlock(res.restored, handlers.current.restoredLabel));
        xterm.write(decode(res.data));
        shown = res.end;
        size = { cols: xterm.cols, rows: xterm.rows };
        attached = true;
        const queued = early;
        early = [];
        queued.forEach(apply);
        setState(res.running ? { kind: "running" } : { kind: "exited", code: res.exit_code });
        handlers.current.onRunning(res.running);
        if (res.running) {
          ready();
          ready = register(pane, send);
        }
      } catch (e) {
        if (!disposed) setState({ kind: "lost", error: (e as Error).message });
      }
    };
    restartRef.current = () => {
      setState({ kind: "starting" });
      void load(true).then(() => xterm.focus());
    };

    const unsubscribe = subscribe(pane, (e) => (attached ? apply(e) : early.push(e)));
    let offline = false;
    const status = onDaemonStatus((s) => {
      if (!s.connected) offline = true;
      else if (offline) {
        offline = false;
        void load(false);
      }
    });
    const typed = xterm.onData(send);
    const binary = xterm.onBinary(send);
    const titled = xterm.onTitleChange((s) => handlers.current.onTitle(s));
    xterm.textarea?.addEventListener("focus", () => handlers.current.onFocus());
    xterm.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown" || !e.metaKey) return true;
      const h = handlers.current;
      const take = (run: () => void) => {
        e.preventDefault();
        e.stopPropagation();
        run();
        return false;
      };
      const side = ARROWS[e.code];
      if (e.altKey) return side ? take(() => h.onNavigate(side)) : true;
      if (e.shiftKey) {
        if (e.code === "KeyD") return take(() => h.onSplit("down"));
        if (e.code === "Enter") return take(() => h.onZoom());
        if (e.code === "KeyW") return take(() => h.onClose());
        if (e.code === "KeyP") return take(() => h.onCommands());
        if (e.code === "KeyL") return take(() => xterm.hasSelection() && h.onToChat(xterm.getSelection()));
        return true;
      }
      if (e.code === "KeyF")
        return take(() => {
          setFinding(true);
          requestAnimationFrame(() => findInput.current?.select());
        });
      if (e.code === "KeyD") return take(() => h.onSplit("right"));
      if (e.code === "KeyK") return take(() => xterm.clear());
      if (e.code === "KeyC" && xterm.hasSelection()) {
        void navigator.clipboard.writeText(xterm.getSelection()).catch(() => undefined);
        return false;
      }
      return true;
    });

    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fitNow);
    });
    observer.observe(el);
    void load(false);

    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      observer.disconnect();
      unsubscribe();
      ready();
      paths.dispose();
      picked.dispose();
      void status.then((stop) => stop());
      typed.dispose();
      binary.dispose();
      titled.dispose();
      found.dispose();
      xterm.dispose();
      term.current = null;
    };
  }, [repo, feature, pane, gpu]);

  useEffect(() => {
    const xterm = term.current;
    if (!xterm || xterm.options.fontSize === fontSize) return;
    xterm.options.fontSize = fontSize;
    requestAnimationFrame(() => fit.current?.fit());
  }, [fontSize]);

  useEffect(() => {
    if (focused && visible) term.current?.focus();
  }, [focused, visible]);

  const pattern = searchPattern(query, regex);
  const find = (back: boolean, text = query, incremental = false) => {
    const wanted = searchPattern(text, regex);
    if (!wanted) return;
    const opts = {
      regex,
      caseSensitive: matchCase,
      incremental,
      decorations: {
        matchOverviewRuler: cssVar("--tl-term-muted", "#b9b6c4"),
        activeMatchColorOverviewRuler: cssVar("--tl-term-run", "#9d86ff"),
        matchBackground: cssVar("--tl-term-line", "#2a2833"),
        activeMatchBackground: cssVar("--tl-term-run", "#9d86ff"),
      },
    };
    try {
      if (back) search.current?.findPrevious(wanted, opts);
      else search.current?.findNext(wanted, opts);
    } catch {
      setResults({ index: -1, count: 0 });
    }
  };
  const closeFind = () => {
    setFinding(false);
    setResults(null);
    search.current?.clearDecorations();
    term.current?.focus();
  };
  const commitName = () => {
    if (naming !== null && naming.trim() !== (named ?? "")) onRename(naming);
    setNaming(null);
  };
  const toChat = () => {
    const picked = term.current?.getSelection();
    if (picked) props.onToChat(picked);
  };

  return (
    <div className={`${styles.pane} ${focused ? styles.paneOn : ""}`} data-pane={pane} onMouseDown={onFocus}>
      <div className={styles.paneHead}>
        {status ? <TermAgentDot state={status.state} /> : <span className={`${styles.dot} ${state.kind === "running" ? (agent ? styles.dotAgent : styles.dotLive) : ""}`} aria-hidden />}
        {naming !== null ? (
          <input
            className={styles.nameInput}
            value={naming}
            autoFocus
            maxLength={60}
            aria-label={t("rename")}
            spellCheck={false}
            onChange={(e) => setNaming(e.target.value)}
            onBlur={commitName}
            onKeyDown={(e) => {
              if (e.nativeEvent.isComposing) return;
              if (e.key === "Enter") commitName();
              if (e.key === "Escape") setNaming(null);
            }}
          />
        ) : (
          <span className={styles.paneTitle} title={`${title}\n${t("renameHint")}`} onDoubleClick={() => setNaming(named ?? "")}>
            {title}
          </span>
        )}
        {status && (
          <span className={styles.paneState} title={status.title}>
            {status.label}
          </span>
        )}
        {selected && (
          <button className={styles.iconBtn} title={t("toChat")} aria-label={t("toChat")} onClick={toChat}>
            <Icon name="comment" size={13} />
          </button>
        )}
        <button className={styles.iconBtn} title={t("find")} aria-label={t("find")} onClick={() => setFinding(true)}>
          <Icon name="search" size={13} />
        </button>
        {canZoom && (
          <button className={styles.iconBtn} title={zoomed ? t("unzoom") : t("zoom")} aria-label={zoomed ? t("unzoom") : t("zoom")} aria-pressed={zoomed} onClick={onZoom}>
            <Icon name={zoomed ? "collapse" : "expand"} size={13} />
          </button>
        )}
        <button className={`${styles.iconBtn} ${styles.wideOnly}`} title={t("splitRight")} aria-label={t("splitRight")} onClick={() => onSplit("right")}>
          <Icon name="splitRight" size={13} />
        </button>
        <button className={`${styles.iconBtn} ${styles.wideOnly}`} title={t("splitDown")} aria-label={t("splitDown")} onClick={() => onSplit("down")}>
          <Icon name="splitDown" size={13} />
        </button>
        <button className={styles.iconBtn} title={t("closePane")} aria-label={t("close")} onClick={onClose}>
          <Icon name="x" size={13} />
        </button>
      </div>
      {finding && (
        <form
          className={styles.find}
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            find(false);
          }}
        >
          <input
            ref={findInput}
            className={styles.findInput}
            value={query}
            autoFocus
            placeholder={t("find")}
            aria-label={t("find")}
            aria-invalid={pattern === null}
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              if (!e.target.value) {
                setResults(null);
                search.current?.clearDecorations();
              } else find(false, e.target.value, true);
            }}
            onKeyDown={(e) => {
              if (e.nativeEvent.isComposing) return;
              if (e.key === "Escape") closeFind();
              if (e.key === "Enter") {
                e.preventDefault();
                find(e.shiftKey);
              }
            }}
          />
          {query && (pattern === null || results) && (
            <span className={styles.findCount} role="status">
              {pattern === null ? t("badPattern") : results!.count === 0 ? t("noMatches") : t("matches", { n: results!.index + 1, total: results!.count })}
            </span>
          )}
          <button type="button" className={`${styles.findToggle} ${matchCase ? styles.findToggleOn : ""}`} title={t("matchCase")} aria-label={t("matchCase")} aria-pressed={matchCase} onClick={() => setMatchCase(!matchCase)}>
            Aa
          </button>
          <button type="button" className={`${styles.findToggle} ${regex ? styles.findToggleOn : ""}`} title={t("regex")} aria-label={t("regex")} aria-pressed={regex} onClick={() => setRegex(!regex)}>
            .*
          </button>
          <button type="button" className={styles.iconBtn} title={t("prev")} aria-label={t("prev")} onClick={() => find(true)}>
            <Icon name="up" size={13} />
          </button>
          <button type="submit" className={styles.iconBtn} title={t("next")} aria-label={t("next")}>
            <Icon name="down" size={13} />
          </button>
          <button type="button" className={styles.iconBtn} title={t("closeFind")} aria-label={t("closeFind")} onClick={closeFind}>
            <Icon name="x" size={13} />
          </button>
        </form>
      )}
      <div className={styles.screen}>
        <div ref={host} className={styles.xterm} data-selectable />
        {state.kind === "starting" && <span className={styles.overlay}>{t("starting")}</span>}
      </div>
      {(state.kind === "exited" || state.kind === "lost") && (
        <div className={styles.ended} role="status">
          <span className={styles.endedText} title={state.kind === "exited" && state.asleep ? t("asleepTitle") : undefined}>
            {state.kind === "lost"
              ? t("lost", { error: state.error })
              : state.asleep
                ? t("asleep")
                : state.code === null || state.code === 0
                  ? t("exited")
                  : t("exitedCode", { code: state.code })}
          </span>
          <Button kind="primary" onClick={() => restartRef.current()}>
            {state.kind === "exited" && state.asleep ? t("wake") : t("restart")}
          </Button>
          <Button onClick={onClose}>{t("close")}</Button>
        </div>
      )}
    </div>
  );
}
