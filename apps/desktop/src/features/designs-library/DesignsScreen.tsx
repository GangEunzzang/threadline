import type { RepoInfo, ScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { DesignFrame } from "../../shared/DesignFrame";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useLibrary, useVersionHtml } from "./api";
import styles from "./Designs.module.css";
import { ORDER, STATUS } from "./status";

function Card({ repo, screen }: { repo: string; screen: ScreenView }) {
  const go = useRoute((s) => s.go);
  const html = useVersionHtml(repo, screen.latest.feature, screen.latest.path);
  const status = STATUS[screen.status];
  return (
    <button className={styles.card} onClick={() => go({ name: "screen", screen: screen.screen })}>
      <DesignFrame html={html.data} title={screen.latest.title} error={html.error?.message} />
      <span className={styles.cardText}>
        <span className={styles.cardTitle}>{screen.title}</span>
        <span className={styles.cardSub}>{screen.latest.title}</span>
      </span>
      <span className={`${styles.status} ${styles[status.tone]}`}>
        <span className={styles.dot} />
        {status.label}
      </span>
      <span className={styles.cardFoot}>
        <span>
          {screen.versions.length} version{screen.versions.length === 1 ? "" : "s"} · {screen.latest.feature}
        </span>
        <span>{relativeTime(screen.latest.at_ms)}</span>
      </span>
    </button>
  );
}

export function DesignsScreen({ repo }: { repo: RepoInfo }) {
  const library = useLibrary(repo.path);
  const go = useRoute((s) => s.go);
  const screens = library.data ?? [];
  return (
    <>
      <ScreenHeader crumbs={[{ label: "Designs" }]} right={<Button onClick={() => go({ name: "system" })}>Design system</Button>} />
      <div className={styles.body}>
        <div className={styles.main}>
          {library.error && <Notice>{library.error.message}</Notice>}
          {library.isSuccess && screens.length === 0 && (
            <div className={styles.empty}>
              <Icon name="image" size={22} color="var(--tl-muted)" />
              <p className={styles.emptyTitle}>No designs yet</p>
              <p>When an agent drafts designs for a feature, every screen and each of its versions collects here, across all features in this repository.</p>
            </div>
          )}
          {ORDER.map((status) => {
            const group = screens.filter((s) => s.status === status);
            if (group.length === 0) return null;
            return (
              <section key={status} className={styles.group} aria-label={STATUS[status].label}>
                <h2 className={styles.groupTitle}>
                  {STATUS[status].label}
                  <span className={styles.groupCount}>{group.length}</span>
                </h2>
                <div className={styles.grid}>
                  {group.map((s) => (
                    <Card key={s.screen} repo={repo.path} screen={s} />
                  ))}
                </div>
              </section>
            );
          })}
        </div>
        <aside className={styles.side} aria-label="Where designs live">
          <h2 className={styles.sideTitle}>Stored in this repository</h2>
          <p className={styles.sideText}>Every design is a file in git. It travels with its feature’s branch and pull request, and the whole team sees the same thing.</p>
          <pre className={styles.tree}>{`threadline/
└─ designs/
   └─ <screen>/
      ├─ v1/
      │  ├─ A.html
      │  └─ B.html
      └─ v2/ …`}</pre>
          <dl className={styles.stats}>
            <dt>Screens</dt>
            <dd>{screens.length}</dd>
            <dt>Versions</dt>
            <dd>{screens.reduce((n, s) => n + s.versions.length, 0)}</dd>
          </dl>
        </aside>
      </div>
    </>
  );
}
