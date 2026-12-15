import type { RunBatch, RunScope } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./RunAll.module.css";
import { testedCode } from "./tested";

const text: Dict<
  | "runAll" | "runFailing" | "runStale" | "more" | "progress" | "failedSoFar" | "stop" | "stopping" | "watch" | "runningOne" | "starting"
  | "done" | "stoppedAfter" | "skipped" | "failing" | "dismiss" | "again" | "runAllHint" | "runFailingHint" | "runStaleHint" | "summary"
  | "blocked" | "blockedMark" | "healed" | "paused" | "tested" | "testedDirty"
> = {
  en: {
    runAll: "Run all",
    runFailing: "Run failing",
    runStale: "Run out-of-date",
    runAllHint: "Every screen with a journey command",
    runFailingHint: "Screens whose last run failed",
    runStaleHint: "Not run yet, or changed since their last run",
    more: "More ways to run",
    progress: "Running {n} of {total} · {screen}",
    failedSoFar: " · {n} failed so far",
    stop: "Stop",
    stopping: "Stopping…",
    watch: "Watch",
    runningOne: "Running · {screen}",
    starting: "Starting…",
    done: "Ran {total} screens · {passed} passed · {failed} failed",
    stoppedAfter: "Stopped after {done} of {total} screens · {passed} passed · {failed} failed",
    skipped: " · {n} skipped",
    failing: "Failing",
    dismiss: "Dismiss",
    again: "Run failing again",
    summary: "Run all result",
    tested: "Tested {code}",
    testedDirty: "Tested {code} + uncommitted changes",
    blocked: " · {n} blocked by the Mac",
    blockedMark: "Blocked by the Mac",
    healed: "{n} ran again after the Mac was fixed",
    paused: "Paused at {screen} · getting the Mac ready",
  },
  ko: {
    runAll: "전체 실행",
    runFailing: "실패한 화면만 실행",
    runStale: "바뀐 화면만 실행",
    runAllHint: "사용 흐름 명령이 있는 모든 화면",
    runFailingHint: "마지막 실행이 실패한 화면",
    runStaleHint: "아직 안 돌렸거나 마지막 실행 뒤 바뀐 화면",
    more: "다른 실행 방법",
    progress: "{total}개 중 {n}번째 실행 중 · {screen}",
    failedSoFar: " · 지금까지 실패 {n}",
    stop: "멈추기",
    stopping: "멈추는 중…",
    watch: "보기",
    runningOne: "실행 중 · {screen}",
    starting: "시작하는 중…",
    done: "화면 {total}개 실행 · 통과 {passed} · 실패 {failed}",
    stoppedAfter: "{total}개 중 {done}개에서 멈춤 · 통과 {passed} · 실패 {failed}",
    skipped: " · 건너뜀 {n}",
    failing: "실패",
    dismiss: "닫기",
    again: "실패한 화면 다시 실행",
    summary: "전체 실행 결과",
    tested: "점검한 코드 {code}",
    testedDirty: "점검한 코드 {code} + 커밋 안 한 변경",
    blocked: " · Mac 환경 문제 {n}",
    blockedMark: "Mac 환경 문제",
    healed: "Mac 문제 해결 후 다시 실행 {n}",
    paused: "{screen}에서 일시정지 · Mac 준비 중",
  },
};

const count = (b: RunBatch, o: string) => b.items.filter((i) => i.outcome === o).length;

/** Run all, with Run failing and Run out-of-date one click away. */
export function RunAllButton({ onRun, busy, failing }: { onRun: (s: RunScope) => void; busy: boolean; failing: number }) {
  const t = useT(text);
  const [menu, setMenu] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!menu) return;
    const away = (e: MouseEvent) => !wrap.current?.contains(e.target as Node) && setMenu(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMenu(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);
  const pick = (s: RunScope) => {
    setMenu(false);
    onRun(s);
  };
  return (
    <div className={styles.wrap} ref={wrap}>
      <span className={styles.split}>
        <Button kind="primary" className={styles.main} icon={<Icon name="play" size={13} />} disabled={busy} onClick={() => onRun("all")}>
          {t("runAll")}
        </Button>
        <Button kind="primary" className={styles.chev} aria-label={t("more")} aria-haspopup="menu" aria-expanded={menu} disabled={busy} onClick={() => setMenu(!menu)}>
          <Icon name="down" size={12} />
        </Button>
      </span>
      {menu && (
        <div className={styles.menu} role="menu" aria-label={t("more")}>
          {(
            [
              ["all", "runAll", "runAllHint"],
              ["failing", "runFailing", "runFailingHint"],
              ["stale", "runStale", "runStaleHint"],
            ] as const
          ).map(([scope, label, hint]) => (
            <button key={scope} role="menuitem" className={styles.item} disabled={scope === "failing" && failing === 0} onClick={() => pick(scope)}>
              <span className={styles.itemLabel}>
                {t(label)}
                {scope === "failing" && failing > 0 && <span className={styles.count}>{failing}</span>}
              </span>
              <span className={styles.itemHint}>{t(hint)}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** What is running now, in the header: Run all's progress with Stop, or one run; Watch opens the run panel on it. */
export function RunningPill({ batch, screen, step, watching, onWatch, onStop, stopping, paused = false }: { batch: RunBatch | null; screen: string; step: string | null; watching: boolean; onWatch: () => void; onStop: () => void; stopping: boolean; paused?: boolean }) {
  const t = useT(text);
  const failed = batch ? count(batch, "failed") : 0;
  const label = paused ? t("paused", { screen }) : batch ? t("progress", { n: Math.min(batch.items.length, batch.items.filter((i) => i.outcome).length + 1), total: batch.items.length, screen }) + (failed > 0 ? t("failedSoFar", { n: failed }) : "") : t("runningOne", { screen });
  return (
    <span className={styles.pill} role="status" aria-live="polite">
      <span className={`${styles.dot} ${paused ? styles.dotPaused : ""}`} aria-hidden />
      <span className={styles.pillText} title={step ?? undefined}>
        {label}
      </span>
      {batch && (
        <span className={styles.meter} aria-hidden>
          <span className={styles.meterFill} ref={(el) => el?.style.setProperty("--done", String(batch.items.filter((i) => i.outcome).length / Math.max(1, batch.items.length)))} />
        </span>
      )}
      {!watching && (
        <button className={styles.pillAction} onClick={onWatch}>
          {t("watch")}
        </button>
      )}
      {batch && (
        <button className={styles.pillAction} disabled={stopping} onClick={onStop}>
          {stopping ? t("stopping") : t("stop")}
        </button>
      )}
    </span>
  );
}

/** How a finished Run all went, with a link to each failing run. */
export function BatchSummary({ batch, onWatch, onDismiss, onAgain }: { batch: RunBatch; onWatch: (screen: string, run: string | null) => void; onDismiss: () => void; onAgain: () => void }) {
  const t = useT(text);
  const passed = count(batch, "passed");
  const failed = count(batch, "failed");
  const skipped = count(batch, "skipped");
  const blocked = count(batch, "blocked");
  const healed = batch.items.filter((i) => i.env && (i.outcome === "passed" || i.outcome === "failed")).length;
  const done = batch.items.filter((i) => i.outcome === "passed" || i.outcome === "failed").length;
  const line = (batch.stopped ? t("stoppedAfter", { done, total: batch.items.length, passed, failed }) : t("done", { total: batch.items.length, passed, failed })) + (blocked ? t("blocked", { n: blocked }) : "") + (skipped ? t("skipped", { n: skipped }) : "");
  const failing = batch.items.filter((i) => i.outcome === "failed" || i.outcome === "blocked");
  const bad = failed + blocked > 0;
  const tone = bad ? styles.bad : passed > 0 ? styles.good : styles.idle;
  return (
    <section className={`${styles.summary} ${tone}`} aria-label={t("summary")}>
      <div className={styles.summaryHead}>
        <span className={styles.summaryIcon} aria-hidden>
          <Icon name={bad ? "x" : passed > 0 ? "check" : "minus"} size={13} />
        </span>
        <span className={styles.summaryLine}>{line}</span>
        {bad && (
          <Button kind="secondary" icon={<Icon name="reload" size={13} />} onClick={onAgain}>
            {t("again")}
          </Button>
        )}
        <Button kind="ghost" aria-label={t("dismiss")} onClick={onDismiss}>
          <Icon name="x" size={13} />
        </Button>
      </div>
      {batch.tested && (
        <p className={styles.tested} title={batch.tested.commit}>
          {t(batch.tested.dirty ? "testedDirty" : "tested", { code: testedCode(batch.tested) })}
        </p>
      )}
      {failing.length > 0 && (
        <ul className={styles.failList} aria-label={t("failing")}>
          {failing.map((i) => (
            <li key={i.screen}>
              <button className={styles.failItem} onClick={() => onWatch(i.screen, i.run)}>
                <span className={styles.failMark} aria-hidden>
                  <Icon name="x" size={10} />
                </span>
                <span className={styles.failName}>{i.name}</span>
                {i.outcome === "blocked" && (
                  <span className={styles.failWhy} title={i.env ?? undefined}>
                    {t("blockedMark")}
                    {i.env ? ` · ${i.env}` : ""}
                  </span>
                )}
                <span className={styles.failWatch}>{t("watch")}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {healed > 0 && <p className={styles.healed}>{t("healed", { n: healed })}</p>}
    </section>
  );
}
