import { call, onDaemonEvent, type AccountView, type DaemonEvent } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Accounts.module.css";

const text: Dict<"title" | "help" | "starting" | "signedIn" | "ended" | "restart" | "terminalApp" | "cancel" | "done" | "lost"> = {
  en: {
    title: "Sign in to {agent}",
    help: "Follow the steps below. Your browser opens for the sign-in; Threadline never sees your password.",
    starting: "Starting…",
    signedIn: "Signed in as {email}",
    ended: "The sign-in ended before an account was signed in.",
    restart: "Start again",
    terminalApp: "Use Terminal instead",
    cancel: "Cancel",
    done: "Done",
    lost: "Lost the sign-in terminal: {error}",
  },
  ko: {
    title: "{agent} 로그인",
    help: "아래 안내대로 진행 · 로그인은 브라우저에서, 비밀번호는 Threadline에 안 남음",
    starting: "시작하는 중…",
    signedIn: "{email}(으)로 로그인됨",
    ended: "로그인 전에 종료됨",
    restart: "다시 시작",
    terminalApp: "터미널 앱에서 하기",
    cancel: "취소",
    done: "완료",
    lost: "로그인 터미널 연결 끊김: {error}",
  },
};

function cssVar(name: string, fallback: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

function decode(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

type State = { kind: "starting" } | { kind: "running" } | { kind: "ended" } | { kind: "lost"; error: string };

/** The agent's own sign-in for one account, running in a terminal inside the app. */
export function SignInSheet({ account, agentLabel, onClose, onTerminalApp }: { account: AccountView; agentLabel: string; onClose: (cancelled: boolean) => void; onTerminalApp: () => void }) {
  const t = useT(text);
  const dialog = useRef<HTMLDialogElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const paneRef = useRef<string | null>(null);
  const restartRef = useRef<() => void>(() => undefined);
  const titleId = useId();
  const [state, setState] = useState<State>({ kind: "starting" });
  const signedIn = !account.pending && !!account.email;

  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const begin = (): (() => void) => {
      const xterm = new Terminal({
        fontFamily: `${cssVar("--tl-mono", "ui-monospace, Menlo, monospace")}, "Apple SD Gothic Neo"`,
        fontSize: 12,
        lineHeight: 1.25,
        scrollback: 2000,
        theme: { background: cssVar("--tl-term-bg", "#15141b"), foreground: cssVar("--tl-term-ink", "#e6e4ee"), cursor: cssVar("--tl-term-ink", "#e6e4ee") },
        linkHandler: { activate: (_e, uri) => void openUrl(uri).catch(() => undefined) },
      });
      const fitter = new FitAddon();
      xterm.loadAddon(fitter);
      xterm.loadAddon(new WebLinksAddon((_e, uri) => void openUrl(uri).catch(() => undefined)));
      xterm.open(el);
      let disposed = false;
      let shown = 0;
      let pending = "";
      let busy = false;

      const flush = async () => {
        if (busy || !paneRef.current) return;
        busy = true;
        while (pending && paneRef.current) {
          const data = pending;
          pending = "";
          await call("accounts.pane_write", { pane: paneRef.current, data }).catch((e: Error) => setState({ kind: "lost", error: e.message }));
        }
        busy = false;
      };
      const load = async (restart: boolean) => {
        if (el.clientWidth > 0) fitter.fit();
        try {
          const res = await call("accounts.pane", { agent: account.agent, id: account.id, cols: xterm.cols, rows: xterm.rows, restart });
          if (disposed) return;
          paneRef.current = res.pane;
          xterm.reset();
          xterm.write(decode(res.attached.data));
          shown = res.attached.end;
          setState(res.attached.running ? { kind: "running" } : { kind: "ended" });
          xterm.focus();
        } catch (e) {
          if (!disposed) setState({ kind: "lost", error: (e as Error).message });
        }
      };
      restartRef.current = () => {
        setState({ kind: "starting" });
        void load(true);
      };
      const listening = onDaemonEvent((msg: DaemonEvent) => {
        if (disposed || !paneRef.current) return;
        if (msg.kind === "term_exit" && msg.pane === paneRef.current) setState({ kind: "ended" });
        if (msg.kind !== "term_data" || msg.pane !== paneRef.current) return;
        const bytes = decode(msg.data);
        if (msg.at > shown) return void load(false);
        const end = msg.at + bytes.length;
        if (end <= shown) return;
        xterm.write(bytes.subarray(shown - msg.at));
        shown = end;
      });
      const typed = xterm.onData((data) => {
        pending += data;
        void flush();
      });
      const refit = () => {
        if (disposed || el.clientWidth === 0) return;
        const before = { cols: xterm.cols, rows: xterm.rows };
        fitter.fit();
        if (paneRef.current && (before.cols !== xterm.cols || before.rows !== xterm.rows)) {
          void call("accounts.pane_resize", { pane: paneRef.current, cols: xterm.cols, rows: xterm.rows }).catch(() => undefined);
        }
      };
      const observer = new ResizeObserver(refit);
      observer.observe(el);
      void load(false).then(() => requestAnimationFrame(refit));
      return () => {
        disposed = true;
        observer.disconnect();
        typed.dispose();
        void listening.then((stop) => stop());
        xterm.dispose();
        if (paneRef.current) void call("accounts.pane_close", { pane: paneRef.current }).catch(() => undefined);
      };
    };
    let stop: (() => void) | null = null;
    let cancelled = false;
    // Cells are measured when the terminal opens, so the web mono font has to be there first or the last column runs off.
    const fonts = document.fonts ? document.fonts.load('12px "JetBrains Mono Variable"').catch(() => undefined) : Promise.resolve();
    void fonts.then(() => {
      if (!cancelled) stop = begin();
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [account.agent, account.id]);

  return (
    <dialog ref={dialog} className={styles.sheet} aria-labelledby={titleId} onClose={() => onClose(!signedIn)}>
      <h2 id={titleId} className={styles.sheetTitle}>
        {t("title", { agent: agentLabel })}
      </h2>
      <p className={styles.sheetHelp}>{t("help")}</p>
      <div className={styles.sheetTerm}>
        <div ref={host} className={styles.sheetXterm} data-selectable />
        {state.kind === "starting" && <span className={styles.sheetOverlay}>{t("starting")}</span>}
      </div>
      <div className={styles.sheetFoot}>
        <span className={signedIn ? styles.sheetOk : styles.sheetNote} role="status">
          {signedIn ? t("signedIn", { email: account.email ?? "" }) : state.kind === "ended" ? t("ended") : state.kind === "lost" ? t("lost", { error: state.error }) : ""}
        </span>
        {!signedIn && (state.kind === "ended" || state.kind === "lost") && <Button onClick={() => restartRef.current()}>{t("restart")}</Button>}
        {!signedIn && (
          <Button kind="ghost" onClick={onTerminalApp}>
            {t("terminalApp")}
          </Button>
        )}
        {signedIn ? (
          <Button kind="primary" onClick={() => dialog.current?.close()} autoFocus>
            {t("done")}
          </Button>
        ) : (
          <Button onClick={() => dialog.current?.close()}>{t("cancel")}</Button>
        )}
      </div>
    </dialog>
  );
}
