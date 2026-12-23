import type { ImpactChange } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT } from "../../shared/i18n";
import { CappedList, Truncate } from "../../shared/ui";
import { useSetupDialog } from "../../shared/setupDialog";
import { useImpact, type ImpactOf } from "./api";
import styles from "./ApiLinks.module.css";
import { CallerRows } from "./CallerRows";
import { impactHeadline } from "./model";
import { linkText } from "./text";

/** `quiet`: nothing connected calls anything here, which the card says once, so the row doesn't say it again. */
function Change({ change, quiet }: { change: ImpactChange; quiet: boolean }) {
  const t = useT(linkText);
  return (
    <li className={styles.change}>
      <div className={styles.changeHead}>
        <span className={styles.changeKind}>
          <span className={`${styles.dot} ${change.callers.length > 0 ? (change.kind === "changed" ? styles.you : styles.bad) : ""}`} aria-hidden />
          {t(change.kind)}
        </span>
        <span className={styles.method}>{change.method}</span>
        <Truncate middle className={`${styles.path} ${change.kind === "changed" ? "" : styles.gone}`} title={`${change.path} · ${change.file}:${change.line}`}>
          {change.path}
        </Truncate>
        {change.detail && change.kind === "moved" && <span className={styles.note}>{t("nowAt", { to: change.detail })}</span>}
      </div>
      {change.detail && change.kind !== "moved" && <code className={styles.detail}>{change.detail}</code>}
      {change.callers.length > 0 ? (
        <div className={styles.nested}>
          <CallerRows callers={change.callers} limit={12} />
        </div>
      ) : (
        !quiet && <p className={`${styles.muted} ${styles.nested}`}>{t("noCallers")}</p>
      )}
    </li>
  );
}

/** What a feature's or a thread's change reaches in the connected repositories. Quiet when it moves no endpoint and adds no call that misses. */
export function ImpactCard({ repo, of, stamp = 0 }: { repo: string; of: ImpactOf; stamp?: number }) {
  const t = useT(linkText);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const impact = useImpact(repo, of, stamp);
  const v = impact.data;
  const headline = v ? impactHeadline(v) : null;
  if (!v || !headline) return null;
  const repos = v.checked.join(", ");
  const reached = [...v.changes].sort((a, b) => Number(b.callers.length > 0) - Number(a.callers.length > 0));
  const meta =
    headline.kind === "reached"
      ? [headline.endpoints > 0 ? t("impactReached", { endpoints: t.plural(headline.endpoints, "endpointOne", "endpointMany"), screens: t.plural(headline.screens, "screenOne", "screenMany"), repos }) : "", headline.broken > 0 ? t.plural(headline.broken, "impactBrokenOne", "impactBroken", { calls: t.plural(headline.broken, "callOne", "callMany") }) : ""].filter(Boolean).join(" · ")
      : headline.kind === "clear"
        ? t("impactClear", { repos })
        : "";
  return (
    <section className={styles.card} aria-label={t("impact")}>
      <div className={styles.head}>
        <Icon name="branch" size={14} />
        <h3 className={styles.title}>{t("impact")}</h3>
        <span className={styles.meta}>{meta}</span>
      </div>
      {headline.kind === "unlinked" && (
        <div className={styles.ask}>
          <p className={styles.muted}>{t.plural(headline.endpoints, "impactUnlinkedOne", "impactUnlinked")}</p>
          <Button onClick={() => openSetup(true)}>{t("openSetup")}</Button>
        </div>
      )}
      {v.changes.length > 0 && (
        <CappedList className={styles.changes} items={reached} limit={5} render={(c) => <Change key={`${c.method} ${c.path}`} change={c} quiet={headline.kind !== "reached"} />} />
      )}
      {v.broken.length > 0 && (
        <div className={styles.group}>
          <span className={styles.label}>{t("brokenTitle")}</span>
          <ul className={styles.rows}>
            {v.broken.slice(0, 20).map((b) => (
              <li key={`${b.method} ${b.path} ${b.caller.repo_path} ${b.caller.screen ?? ""} ${b.caller.file}:${b.caller.line}`} className={styles.row}>
                <span className={`${styles.dot} ${styles.bad}`} aria-hidden />
                <span className={styles.method}>{b.method}</span>
                <code className={styles.path}>{b.path}</code>
                <span className={styles.note}>
                  {b.caller.name} · {t("meantFor", { repo: b.backend })}
                </span>
                <code className={styles.at}>
                  {b.caller.repo} · {b.caller.file}:{b.caller.line}
                </code>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className={styles.foot}>
        <span className={styles.footText}>
          {v.base && (
            <>
              {t("checked")} <code className={styles.base}>{v.base}</code>
            </>
          )}
          {v.scanning && <span>{t("stillReading")}</span>}
        </span>
        <Button kind="ghost" onClick={() => void impact.refetch()} disabled={impact.isFetching}>
          {t("refresh")}
        </Button>
      </div>
    </section>
  );
}
