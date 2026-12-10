import { onDaemonStatus, type FeatureId, type SplitDir } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useTermFont } from "../../shared/termFont";
import { attach, resize } from "./api";
import { decode, fresh, restoredBlock, subscribe, writer, type PaneEvent } from "./stream";
import styles from "./Terminal.module.css";

const text: Dict<
  | "splitRight" | "splitDown" | "close" | "exited" | "exitedCode" | "restart" | "find" | "prev" | "next" | "closeFind" | "noMatches"
  | "matches" | "starting" | "lost" | "restored" | "asleep" | "asleepTitle" | "wake"
> = {
  en: {
    splitRight: "Split right (⌘D)",
    splitDown: "Split down (⇧⌘D)",
    close: "Close pane",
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

type Props = {
  repo: string;
  feature: FeatureId;
  pane: string;
  title: string;
  agent: boolean;
  focused: boolean;
  visible: boolean;
  onFocus: () => void;
  onSplit: (dir: SplitDir) => void;
  onClose: () => void;
  onRunning: (running: boolean) => void;
  onTitle: (title: string) => void;
};

export function TermView({ repo, feature, pane, title, agent, focused, visible, onFocus, onSplit, onClose, onRunning, onTitle }: Props) {
  const t = useT(text);
  const host = useRef<HTMLDivElement>(null);
  const term = useRef<Terminal | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const search = useRef<SearchAddon | null>(null);
  const findInput = useRef<HTMLInputElement>(null);
  const restartRef = useRef<() => void>(() => undefined);
  const restoredLabel = t("restored");
  const handlers = useRef({ onFocus, onSplit, onRunning, onTitle, restoredLabel });
  useLayoutEffect(() => {
    handlers.current = { onFocus, onSplit, onRunning, onTitle, restoredLabel };
  });
  const fontSize = useTermFont((s) => s.size);
  const [state, setState] = useState<State>({ kind: "starting" });
  const [finding, setFinding] = useState(false);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<{ index: number; count: number } | null>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const xterm = new Terminal({
      fontFamily: `${cssVar("--tl-mono", "ui-monospace, Menlo, monospace")}, "Symbols Nerd Font Mono", "MesloLGS NF", "Apple SD Gothic Neo"`,
      fontSize: useTermFont.getState().size,
      lineHeight: 1.25,
      cursorBlink: false,
      scrollback: 10000,
      allowProposedApi: true,
      macOptionClickForcesSelection: true,
      theme: theme(),
      linkHandler: { activate: (_e, uri) => void openUrl(uri).catch(() => undefined) },
    });
    const fitter = new FitAddon();
    const finder = new SearchAddon();
    xterm.loadAddon(fitter);
    xterm.loadAddon(finder);
    xterm.loadAddon(new Unicode11Addon());
    xterm.unicode.activeVersion = "11";
    xterm.loadAddon(new WebLinksAddon((_e, uri) => void openUrl(uri).catch(() => undefined)));
    xterm.open(el);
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
      const key = e.key.toLowerCase();
      if (key === "f") {
        e.preventDefault();
        setFinding(true);
        requestAnimationFrame(() => findInput.current?.select());
        return false;
      }
      if (key === "d") {
        e.preventDefault();
        handlers.current.onSplit(e.shiftKey ? "down" : "right");
        return false;
      }
      if (key === "k") {
        e.preventDefault();
        xterm.clear();
        return false;
      }
      if (key === "c" && xterm.hasSelection()) {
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
      void status.then((stop) => stop());
      typed.dispose();
      binary.dispose();
      titled.dispose();
      found.dispose();
      xterm.dispose();
      term.current = null;
    };
  }, [repo, feature, pane]);

  useEffect(() => {
    const xterm = term.current;
    if (!xterm || xterm.options.fontSize === fontSize) return;
    xterm.options.fontSize = fontSize;
    requestAnimationFrame(() => fit.current?.fit());
  }, [fontSize]);

  useEffect(() => {
    if (focused && visible) term.current?.focus();
  }, [focused, visible]);

  const find = (back: boolean) => {
    if (!query) return;
    const opts = {
      decorations: {
        matchOverviewRuler: cssVar("--tl-term-muted", "#b9b6c4"),
        activeMatchColorOverviewRuler: cssVar("--tl-term-run", "#9d86ff"),
        matchBackground: cssVar("--tl-term-line", "#2a2833"),
        activeMatchBackground: cssVar("--tl-term-run", "#9d86ff"),
      },
    };
    if (back) search.current?.findPrevious(query, opts);
    else search.current?.findNext(query, opts);
  };
  const closeFind = () => {
    setFinding(false);
    setResults(null);
    search.current?.clearDecorations();
    term.current?.focus();
  };

  return (
    <div className={`${styles.pane} ${focused ? styles.paneOn : ""}`} onMouseDown={onFocus}>
      <div className={styles.paneHead}>
        <span className={`${styles.dot} ${state.kind === "running" ? (agent ? styles.dotAgent : styles.dotLive) : ""}`} aria-hidden />
        <span className={styles.paneTitle} title={title}>
          {title}
        </span>
        <button className={styles.iconBtn} title={t("find")} aria-label={t("find")} onClick={() => setFinding(true)}>
          <Icon name="search" size={13} />
        </button>
        <button className={styles.iconBtn} title={t("splitRight")} aria-label={t("splitRight")} onClick={() => onSplit("right")}>
          <Icon name="splitRight" size={13} />
        </button>
        <button className={styles.iconBtn} title={t("splitDown")} aria-label={t("splitDown")} onClick={() => onSplit("down")}>
          <Icon name="splitDown" size={13} />
        </button>
        <button className={styles.iconBtn} title={t("close")} aria-label={t("close")} onClick={onClose}>
          <Icon name="x" size={13} />
        </button>
      </div>
      {finding && (
        <form
          className={styles.find}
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
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              if (!e.target.value) {
                setResults(null);
                search.current?.clearDecorations();
              }
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") closeFind();
              if (e.key === "Enter") {
                e.preventDefault();
                find(e.shiftKey);
              }
            }}
          />
          {results && <span className={styles.findCount}>{results.count === 0 ? t("noMatches") : t("matches", { n: results.index + 1, total: results.count })}</span>}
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
