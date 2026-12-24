import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "@threadline/ui";
import type { ReactNode } from "react";
import { useT } from "../../shared/i18n";
import { ago } from "../../shared/time";
import { Path } from "../../shared/ui";
import { noteLines, useUpdate, type UpdateChannel, type UpdateMode } from "../../shared/update";
import { compareUrl, errorKeys, releaseUrl, updateText } from "../../shared/updateText";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

function Link({ href, children }: { href: string; children: ReactNode }) {
  return (
    <button className={styles.textLink} onClick={() => void openUrl(href)}>
      {children}
    </button>
  );
}

export function UpdatesSection() {
  const t = useT(updateText);
  const { version, source, ahead, prefs, phase, info, blocker, step, checkedAt, setPrefs, check, install, restart, cancelWait } = useUpdate();
  const fromSource = source !== null;
  const next = info?.version ?? "";
  const build = ahead ? t.plural(ahead, "sourceBuildOne", "sourceBuild", { version }) : t("current", { version });

  const status = (() => {
    if (phase === "waiting" && blocker?.kind === "busy") {
      return { title: t.plural(blocker.running, "waitTitleOne", "waitTitle"), meta: <>{t("waitMeta")}</>, action: <Button kind="ghost" onClick={cancelWait}>{t("notThisTime")}</Button> };
    }
    if (phase === "downloading") {
      if (step?.kind === "download") {
        return { title: t("downloadTitle", { version: next, percent: step.percent }), bar: <progress className={styles.progress} max={100} value={step.percent} aria-label={t("downloadTitle", { version: next, percent: step.percent })} /> };
      }
      return { title: t("buildTitle"), meta: <>{t("buildMeta")}</> };
    }
    if (phase === "restarting") return { title: t("restarting") };
    if (phase === "ready") {
      return { title: t("restartTitle"), meta: <>{t("restartMeta", { version: next })}</>, action: <Button onClick={() => void restart()}>{t("restart")}</Button> };
    }
    if (phase === "error") {
      const [title, meta] = errorKeys(blocker);
      return { title: t(title), bad: true, meta: <>{t(meta)}</>, action: <Button onClick={() => void install()}>{t("retry")}</Button> };
    }
    if (phase === "available" && info?.available) {
      if (info.from_source) {
        return {
          title: t("sourceTitle", { n: info.behind }),
          meta: (
            <>
              {t("sourceNow", { sha: info.current ?? "—" })}
              {info.current && (
                <>
                  {" · "}
                  <Link href={compareUrl(info.current)}>{t("changes")}</Link>
                </>
              )}
            </>
          ),
          notes: noteLines(info.notes),
          action: <Button onClick={() => void install()}>{t("buildRestart")}</Button>,
        };
      }
      return {
        title: t("readyTitle", { version: info.version }),
        meta: (
          <>
            {t("now", { version, channel: t(prefs.channel) })}
            {" · "}
            <Link href={releaseUrl(info.version)}>{t("whatsNew")}</Link>
          </>
        ),
        notes: noteLines(info.notes),
        action: <Button onClick={() => void install()}>{t("restartToUpdate")}</Button>,
      };
    }
    const checkButton = (
      <Button onClick={() => void check(true)} disabled={phase === "checking"}>
        {phase === "checking" ? t("checking") : t("checkNow")}
      </Button>
    );
    const when = checkedAt ? t("checked", { when: ago(checkedAt) }) : t("neverChecked");
    if (fromSource) {
      return {
        title: checkedAt ? t("sourceUpToDate", { version: info?.current ?? version }) : build,
        meta: <>{checkedAt ? `${build} · ${when}` : when}</>,
        path: source,
        action: checkButton,
      };
    }
    return {
      title: checkedAt ? t("upToDate", { version }) : t("current", { version: version || "—" }),
      meta: (
        <>
          {when}
          {version && (
            <>
              {" · "}
              <Link href={releaseUrl(version)}>{t("whatsNew")}</Link>
            </>
          )}
        </>
      ),
      action: checkButton,
    };
  })();

  return (
    <section className={styles.section}>
      <SectionTitle>{t("updates")}</SectionTitle>
      <div className={styles.card}>
        <div className={styles.row} role="status">
          <span className={styles.rowText}>
            <span className={`${styles.rowTitle} ${"bad" in status && status.bad ? styles.rowBad : ""}`}>{status.title}</span>
            {"meta" in status && status.meta && <span className={styles.rowMetaWrap}>{status.meta}</span>}
            {"path" in status && status.path && <Path value={status.path} />}
            {"notes" in status && status.notes && status.notes.length > 0 && (
              <ul className={styles.notes}>
                {status.notes.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            )}
            {"bar" in status && status.bar}
          </span>
          {"action" in status && status.action}
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("mode")}</span>
            <span className={styles.rowMetaWrap}>{t("modeMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
            {(["auto", "ask", "off"] as UpdateMode[]).map((m) => (
              <button key={m} role="radio" aria-checked={prefs.mode === m} className={prefs.mode === m ? styles.segOn : styles.seg} onClick={() => void setPrefs({ mode: m })}>
                {t(m)}
              </button>
            ))}
          </span>
        </div>
        {fromSource ? (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("sourceRow")}</span>
              <span className={styles.rowMetaWrap}>{t("sourceRowMeta")}</span>
            </span>
          </div>
        ) : (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("channel")}</span>
              <span className={styles.rowMetaWrap}>{t("channelMeta")}</span>
            </span>
            <span className={styles.segment} role="radiogroup" aria-label={t("channel")}>
              {(["stable", "beta"] as UpdateChannel[]).map((c) => (
                <button key={c} role="radio" aria-checked={prefs.channel === c} className={prefs.channel === c ? styles.segOn : styles.seg} onClick={() => void setPrefs({ channel: c })}>
                  {t(c)}
                </button>
              ))}
            </span>
          </div>
        )}
      </div>
    </section>
  );
}
