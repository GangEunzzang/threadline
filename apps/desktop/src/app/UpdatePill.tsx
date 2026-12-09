import { Button } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT } from "../shared/i18n";
import { noteLines, startUpdates, useUpdate } from "../shared/update";
import { errorKeys, updateText } from "../shared/updateText";
import styles from "./Shell.module.css";

export function UpdatePill() {
  const t = useT(updateText);
  const { version, prefs, phase, info, blocker, step, install, restart, cancelWait, dismiss } = useUpdate();
  const [open, setOpen] = useState(false);
  const act = (fn: () => unknown) => () => {
    setOpen(false);
    void fn();
  };
  const wrap = useRef<HTMLDivElement>(null);
  useEffect(() => startUpdates(), []);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  if (phase === "idle" || phase === "checking" || (phase === "available" && !info?.available)) return null;

  if (phase === "downloading" || phase === "restarting") {
    const building = step?.kind === "build" || step?.kind === "fetch";
    const percent = step?.kind === "download" ? step.percent : null;
    const label = phase === "restarting" || step?.kind === "restart" ? t("pillRestarting") : building ? t("pillBuilding") : t("pillDownloading");
    return (
      <div className={styles.updateWrap}>
        <div className={styles.pill} role="status">
          <span className={styles.pillDot} />
          <span className={styles.pillText}>{label}</span>
          {phase === "downloading" && (
            <>
              {percent === null ? (
                <span className={styles.pillBar} role="progressbar" aria-label={label}>
                  <span className={styles.pillBarBusy} />
                </span>
              ) : (
                <progress className={styles.pillProgress} max={100} value={percent} aria-label={label} />
              )}
              {percent !== null && <span className={styles.pillPercent}>{percent}%</span>}
            </>
          )}
        </div>
      </div>
    );
  }

  if (phase === "ready") {
    return (
      <div className={styles.updateWrap}>
        <button className={`${styles.pill} ${styles.pillReady}`} onClick={() => void restart()}>
          <span className={styles.pillDot} />
          <span className={styles.pillText}>{t("pillReady")}</span>
        </button>
      </div>
    );
  }

  const fromSource = info?.from_source ?? false;
  const label =
    phase === "waiting" && blocker?.kind === "busy"
      ? t.plural(blocker.running, "pillWaitingOne", "pillWaiting")
      : phase === "error"
        ? t("pillError")
        : fromSource
          ? t("pillSource", { n: info?.behind ?? 0 })
          : t("pillAvailable", { version: info?.version ?? "" });
  const tone = phase === "waiting" ? styles.pillWait : phase === "error" ? styles.pillBad : "";

  return (
    <div className={styles.updateWrap} ref={wrap}>
      {open && (phase === "available" || phase === "waiting" || phase === "error") && (
        <div className={styles.updatePop} role="dialog" aria-label={t("updates")}>
          {phase === "waiting" && blocker?.kind === "busy" && (
            <>
              <p className={styles.popTitle}>{t.plural(blocker.running, "waitTitleOne", "waitTitle")}</p>
              <p className={styles.popMeta}>{t("waitMeta")}</p>
              <div className={styles.popActions}>
                <Button kind="ghost" onClick={act(cancelWait)}>{t("notThisTime")}</Button>
              </div>
            </>
          )}
          {phase === "error" && (
            <>
              <p className={`${styles.popTitle} ${styles.popBad}`}>{t(errorKeys(blocker)[0])}</p>
              <p className={styles.popMeta}>{t(errorKeys(blocker)[1])}</p>
              <div className={styles.popActions}>
                <Button kind="ghost" onClick={act(dismiss)}>{t("close")}</Button>
                <Button kind="primary" onClick={act(install)}>{t("retry")}</Button>
              </div>
            </>
          )}
          {phase === "available" && info && (
            <>
              <p className={styles.popTitle}>{fromSource ? t("sourceTitle", { n: info.behind }) : t("readyTitle", { version: info.version })}</p>
              <p className={styles.popMeta}>{fromSource ? info.current ? `${info.current} → ${info.version}` : info.version : t("now", { version, channel: t(prefs.channel) })}</p>
              {noteLines(info.notes).length > 0 && (
                <ul className={styles.popNotes}>
                  {noteLines(info.notes).map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
              )}
              <div className={styles.popActions}>
                <Button kind="ghost" onClick={() => setOpen(false)}>{t("later")}</Button>
                <Button kind="primary" onClick={act(install)}>{fromSource ? t("buildRestart") : t("restartToUpdate")}</Button>
              </div>
            </>
          )}
        </div>
      )}
      <button className={`${styles.pill} ${tone}`} onClick={() => setOpen(!open)} aria-expanded={open} aria-haspopup="dialog">
        <span className={styles.pillDot} />
        <span className={styles.pillText}>{label}</span>
      </button>
    </div>
  );
}
