import { call, type LinearAuto, type LinearView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import styles from "./Issues.module.css";
import { doneState, picked, reviewState } from "./model";
import { text } from "./text";

const OFF: LinearAuto = { on_pr_open: false, on_merge: false };

/** The status moves Threadline may make by itself, per team: both off until switched on here, with what it has moved so far. */
export function AutoSheet({ repo, view, onChange, onClose }: { repo: string; view: LinearView; onChange: (view: LinearView) => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const set = (team: string, auto: LinearAuto) => {
    setError(null);
    call("linear.auto", { repo, team, auto }).then(onChange, (e: Error) => setError(e.message));
  };
  return (
    <dialog ref={ref} className={`${styles.sheet} ${styles.sheetWide}`} aria-labelledby={id} onClose={onClose}>
      <h2 id={id} className={styles.sheetTitle}>
        {t("autoTitle")}
      </h2>
      <p className={styles.sheetBody}>{t("autoBody")}</p>
      {view.github && <Notice tone="info">{t("autoGithub")}</Notice>}
      {picked(view).map((team) => {
        const auto = view.auto[team.id] ?? OFF;
        const review = reviewState(team);
        const done = doneState(team);
        return (
          <fieldset key={team.id} className={styles.autoTeam}>
            <legend className={styles.autoLegend}>
              <span className={styles.teamKey}>{team.key}</span>
              {team.name}
            </legend>
            <label className={styles.check}>
              <input type="checkbox" checked={auto.on_pr_open && !!review} disabled={!review} onChange={(e) => set(team.id, { ...auto, on_pr_open: e.target.checked })} />
              {t("autoOpen", { state: review?.name ?? t("noSuchState") })}
            </label>
            <label className={styles.check}>
              <input type="checkbox" checked={auto.on_merge && !!done} disabled={!done} onChange={(e) => set(team.id, { ...auto, on_merge: e.target.checked })} />
              {t("autoMerge", { state: done?.name ?? t("noSuchState") })}
            </label>
          </fieldset>
        );
      })}
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      <section className={styles.autoMoves} aria-label={t("autoRecent")}>
        <h3 className={styles.subHead}>{t("autoRecent")}</h3>
        {view.moves.length === 0 && <p className={styles.sheetNote}>{t("autoNone")}</p>}
        {view.moves.slice(0, 6).map((m) => (
          <p key={`${m.key}-${m.at_ms}`} className={styles.autoMove}>
            <span className={styles.autoMoveText}>{t("autoMoved", { key: m.key, to: m.to })}</span>
            <span className={styles.lineMeta}>{t(`sig_${m.signal}`)}</span>
            <span className={styles.commentWhen}>{ago(m.at_ms)}</span>
          </p>
        ))}
      </section>
      <div className={styles.createFoot}>
        <Button onClick={() => ref.current?.close()}>{t("close")}</Button>
      </div>
    </dialog>
  );
}
