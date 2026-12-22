import type { ImpactChange } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT } from "../../shared/i18n";
import { useSetupDialog } from "../../shared/setupDialog";
import { useImpact, type ImpactOf } from "./api";
import styles from "./ApiLinks.module.css";
import { CallerRows } from "./CallerRows";
import { impactHeadline } from "./model";
import { linkText } from "./text";

function Change({ change }: { change: ImpactChange }) {
  const t = useT(linkText);
  return (
    <li className={styles.change}>
      <div className={styles.changeHead}>
        <span className={styles.changeKind}>
          <span className={`${styles.dot} ${change.callers.length > 0 ? (change.kind === "changed" ? styles.you : styles.bad) : ""}`} aria-hidden />
          {t(change.kind)}
        </span>
        <span className={styles.method}>{change.method}</span>
        <code className={`${styles.path} ${change.kind === "changed" ? "" : styles.gone}`} title={`${change.path} · ${change.file}:${change.line}`}>
          {change.path}
        </code>
        {change.detail && <span className={styles.note}>{change.kind === "moved" ? t("nowAt", { to: change.detail }) : change.detail}</span>}
      </div>
      <div className={styles.nested}>{change.callers.length > 0 ? <CallerRows callers={change.callers} limit={12} /> : <p className={styles.muted}>{t("noCallers")}</p>}</div>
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
        <ul className={styles.changes}>
          {v.changes.map((c) => (
            <Change key={`${c.method} ${c.path}`} change={c} />
          ))}
        </ul>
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
        <span className={styles.muted}>{[v.base ? t("checked", { base: v.base }) : "", v.scanning ? t("stillReading") : ""].filter(Boolean).join(" · ")}</span>
        <Button kind="ghost" onClick={() => void impact.refetch()} disabled={impact.isFetching}>
          {t("refresh")}
        </Button>
      </div>
    </section>
  );
}
