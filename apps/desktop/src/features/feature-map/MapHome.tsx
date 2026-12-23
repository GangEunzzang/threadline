import { useQuery } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { useT } from "../../shared/i18n";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { Page, Segmented } from "../../shared/ui";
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
          <div className={styles.scroll} aria-busy="true">
            <Page>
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
            </Page>
          </div>
        </div>
      </>
    );
  }
  if (mode === "screens" || mode === "wait") return <ScreenMap repo={repo} />;
  const tab = mode === "both" ? (saved ?? (hasScreens ? "screens" : "domains")) : "domains";
  const tabs =
    mode === "both" ? (
      <Segmented
        label={t("which")}
        value={tab}
        onChange={(id) => setTab(repo.path, id)}
        options={[
          { value: "screens", label: t("screens") },
          { value: "domains", label: t("domains") },
        ]}
      />
    ) : undefined;
  return tab === "screens" ? <ScreenMap repo={repo} tabs={tabs} /> : <DomainMap repo={repo} tabs={tabs} view={domains.data} />;
}
