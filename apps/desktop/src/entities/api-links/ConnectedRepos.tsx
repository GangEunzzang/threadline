import { useQuery } from "@tanstack/react-query";
import { call, type LinkedRepoView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useConnect, useLinks } from "./api";
import styles from "./ApiLinks.module.css";
import { linkLine } from "./model";
import { linkText } from "./text";

function Line({ repo }: { repo: LinkedRepoView }) {
  const t = useT(linkText);
  const side = linkLine(repo);
  if (side === "unavailable") return <>{t("unavailable")}</>;
  if (side === "reading") return <>{t("reading")}</>;
  if (side === "none") return <>{t("noCode")}</>;
  const parts = [side === "both" ? t("both") : side === "backend" ? t("backend") : t("client")];
  if (repo.endpoints > 0) parts.push(t("endpoints", { n: repo.endpoints }));
  if (repo.calls > 0) parts.push(t("calls", { n: repo.calls }));
  if (repo.matched > 0) parts.push(t("answered", { n: repo.matched }));
  if (repo.missing > 0) parts.push(t("missing", { n: repo.missing }));
  return <>{parts.join(" · ")}</>;
}

/** The repositories that make one product with this one: connected ones, ones that seem to belong, and a way to add another. */
export function ConnectedRepos({ repo, name }: { repo: string; name: string }) {
  const t = useT(linkText);
  const links = useLinks(repo);
  const recent = useQuery({ queryKey: ["repo-recent"], queryFn: () => call("repo.recent"), staleTime: 30_000 });
  const { connect, disconnect } = useConnect(repo, name);
  const [picked, setPicked] = useState("");
  const v = links.data;
  if (links.error) return <Notice>{links.error.message}</Notice>;
  if (!v) return <span className={styles.muted}>{t("reading")}</span>;
  const taken = new Set([repo, ...v.repos.map((r) => r.path), ...v.suggestions.map((s) => s.path)]);
  const others = (recent.data ?? []).filter((r) => !taken.has(r.path));
  const busy = connect.isPending || disconnect.isPending;
  const error = connect.error ?? disconnect.error;
  return (
    <div className={styles.repos} role="group" aria-label={t("connected")}>
      {v.repos.length === 0 ? (
        <span>
          {t("none")} {t("noneHint")}
        </span>
      ) : (
        <>
          {v.project && <span>{t("partOf", { project: v.project.name })}</span>}
          <ul className={styles.rows}>
            {v.repos.map((r) => (
              <li key={r.path} className={styles.repoRow}>
                {r.scanning && <span className={styles.spin} aria-hidden />}
                {!r.scanning && r.missing > 0 && <span className={`${styles.dot} ${styles.bad}`} aria-hidden />}
                <span className={styles.repoText}>
                  <span className={styles.repoName} title={r.path}>
                    {r.name}
                  </span>
                  <span className={styles.repoLine}>
                    <Line repo={r} />
                  </span>
                </span>
                <Button kind="ghost" disabled={busy} onClick={() => disconnect.mutate({ view: v, other: r.path })} aria-label={`${t("disconnect")} ${r.name}`}>
                  {t("disconnect")}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
      {v.suggestions.map((s) => (
        <div key={s.path} className={styles.suggest} role="group" aria-label={`${t("suggested")}: ${s.name}`}>
          <div className={styles.repoRow}>
            <span className={styles.repoText}>
              <span className={styles.repoName} title={s.path}>
                {s.name}
              </span>
              <span className={styles.repoLine}>{t("suggested")}</span>
            </span>
            <Button kind="primary" disabled={busy} onClick={() => connect.mutate({ view: v, other: s.path })} aria-label={`${t("connect")} ${s.name}`}>
              {t("connect")}
            </Button>
          </div>
          {s.reasons.map((r) => (
            <span key={r} className={styles.repoLine}>
              {r}
            </span>
          ))}
        </div>
      ))}
      {v.suggesting && (
        <span className={styles.repoRow}>
          <span className={styles.spin} aria-hidden />
          <span className={styles.muted}>{t("looking")}</span>
        </span>
      )}
      {others.length > 0 && (
        <div className={styles.add}>
          <select className={styles.select} aria-label={t("add")} value={picked} onChange={(e) => setPicked(e.target.value)}>
            <option value="">{t("pick")}</option>
            {others.map((r) => (
              <option key={r.path} value={r.path}>
                {r.name}
              </option>
            ))}
          </select>
          <Button disabled={!picked || busy} onClick={() => connect.mutate({ view: v, other: picked }, { onSuccess: () => setPicked("") })}>
            {t("connect")}
          </Button>
        </div>
      )}
      {error && <Notice>{error.message}</Notice>}
    </div>
  );
}
