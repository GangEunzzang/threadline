import { useQuery } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { useT } from "../../shared/i18n";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useDomains } from "./domains/api";
import { DomainMap } from "./domains/DomainMap";
import { domainText } from "./domains/domainText";
import styles from "./domains/Domains.module.css";
import { mapMode, useMapTab } from "./domains/model";
import { ScreenMap } from "./MapScreen";

/** The repository's map: its screens, its backend domains, or both behind a switch. */
export function MapScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(domainText);
  const domains = useDomains(repo.path);
  const screens = useQuery({ queryKey: ["map", repo.path], queryFn: () => call("map.get", { repo: repo.path }), staleTime: 3000 });
  const saved = useMapTab((s) => s.tabs[repo.path]);
  const setTab = useMapTab((s) => s.set);
  const hasScreens = !!screens.data?.exists;
  const mode = domains.error ? "screens" : mapMode(domains.data, hasScreens);
  if (mode === "wait" && !screens.error) {
    return (
      <>
        <ScreenHeader crumbs={[{ label: t("map") }]} />
        <div className={styles.layout}>
          <div className={styles.page} aria-busy="true">
            <p className={styles.muted} role="status">
              {t("reading")}
            </p>
            <ul className={styles.grid} aria-hidden>
              {[0, 1, 2].map((i) => (
                <li key={i} className={styles.cardSkeleton}>
                  <span className={styles.bar} />
                  <span className={`${styles.bar} ${styles.barShort}`} />
                </li>
              ))}
            </ul>
          </div>
        </div>
      </>
    );
  }
  if (mode === "screens" || mode === "wait") return <ScreenMap repo={repo} />;
  const tab = mode === "both" ? (saved ?? (hasScreens ? "screens" : "domains")) : "domains";
  const tabs =
    mode === "both" ? (
      <span className={styles.segment} role="tablist" aria-label={t("which")}>
        {(["screens", "domains"] as const).map((id) => (
          <button key={id} role="tab" aria-selected={tab === id} className={tab === id ? styles.segOn : styles.seg} onClick={() => setTab(repo.path, id)}>
            {t(id)}
          </button>
        ))}
      </span>
    ) : undefined;
  return tab === "screens" ? <ScreenMap repo={repo} tabs={tabs} /> : <DomainMap repo={repo} tabs={tabs} view={domains.data} />;
}
