import type { ScreenUse } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT } from "../../shared/i18n";
import { useSetupDialog } from "../../shared/setupDialog";
import { useScreenUses } from "./api";
import styles from "./ApiLinks.module.css";
import { groupUses } from "./model";
import { linkText } from "./text";

function Use({ use }: { use: ScreenUse }) {
  const t = useT(linkText);
  const missing = use.state === "missing";
  return (
    <li className={styles.row}>
      {missing && <span className={`${styles.dot} ${styles.bad}`} aria-hidden />}
      <span className={styles.method}>{use.method}</span>
      <code className={styles.path} title={`${use.path} · ${use.file}:${use.line}`}>
        {use.path}
      </code>
      {missing ? <span className={styles.note}>{use.repo ? t("noEndpointIn", { repo: use.repo }) : t("noEndpoint")}</span> : <span className={styles.note} />}
      {use.domain_name && <span className={styles.domain}>{use.domain_name}</span>}
      <code className={styles.at} title={`${use.file}:${use.line}`}>
        {use.file}:{use.line}
      </code>
    </li>
  );
}

/** The endpoints a screen's code requests, each placed on a connected backend's endpoint and domain. */
export function ScreenUses({ repo, screen }: { repo: string; screen: string }) {
  const t = useT(linkText);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const uses = useScreenUses(repo, screen);
  const v = uses.data;
  if (!v) return null;
  if (v.uses.length === 0 && !v.scanning && v.backends === 0) return null;
  const g = groupUses(v.uses);
  return (
    <section className={styles.uses} aria-label={t("uses")}>
      <div className={styles.usesHead}>
        <h3 className={styles.label}>{t("uses")}</h3>
        {v.scanning && <span className={styles.muted}>{t("reading")}</span>}
      </div>
      {v.uses.length === 0 && !v.scanning && <p className={styles.muted}>{t("usesNone")}</p>}
      {g.missing.length > 0 && (
        <ul className={styles.rows}>
          {g.missing.map((u) => (
            <Use key={`${u.method} ${u.path} ${u.file}:${u.line}`} use={u} />
          ))}
        </ul>
      )}
      {g.known.map((k) => (
        <div key={k.repo} className={styles.group}>
          <span className={styles.muted}>{t("in", { repo: k.repo })}</span>
          <ul className={styles.rows}>
            {k.uses.map((u) => (
              <Use key={`${u.method} ${u.path} ${u.file}:${u.line}`} use={u} />
            ))}
          </ul>
        </div>
      ))}
      {g.elsewhere.length > 0 && (
        <div className={styles.group}>
          {v.backends > 0 && (
            <span className={styles.muted}>
              {t("other")} · {t("otherHint")}
            </span>
          )}
          <ul className={styles.rows}>
            {g.elsewhere.map((u) => (
              <Use key={`${u.method} ${u.path} ${u.file}:${u.line}`} use={u} />
            ))}
          </ul>
        </div>
      )}
      {v.backends === 0 && v.uses.length > 0 && (
        <div className={styles.ask}>
          <p className={styles.muted}>{t("connectHint")}</p>
          <Button onClick={() => openSetup(true)}>{t("openSetup")}</Button>
        </div>
      )}
    </section>
  );
}
