import type { RepoInfo, ScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { DesignFrame } from "../../shared/DesignFrame";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useLibrary, useVersionHtml } from "./api";
import styles from "./Designs.module.css";
import { ORDER, statusText, TONE } from "./status";

const text: Dict<
  "designs" | "designSystem" | "versionOne" | "versionMany" | "emptyTitle" | "emptyBody" | "whereLabel" | "storedTitle" | "storedBody" | "screens" | "versions"
> = {
  en: {
    designs: "Designs",
    designSystem: "Design system",
    versionOne: "{n} version",
    versionMany: "{n} versions",
    emptyTitle: "No designs yet",
    emptyBody: "When an agent drafts designs for a feature, every screen and each of its versions collects here, across all features in this repository.",
    whereLabel: "Where designs live",
    storedTitle: "Stored in this repository",
    storedBody: "Every design is a file in git. It travels with its feature’s branch and pull request, and the whole team sees the same thing.",
    screens: "Screens",
    versions: "Versions",
  },
  ko: {
    designs: "디자인",
    designSystem: "디자인 시스템",
    versionOne: "버전 {n}개",
    versionMany: "버전 {n}개",
    emptyTitle: "아직 디자인이 없어요",
    emptyBody: "에이전트가 기능의 디자인 시안을 그리면, 이 저장소의 모든 기능에서 나온 화면과 버전이 여기에 모여요.",
    whereLabel: "디자인 저장 위치",
    storedTitle: "이 저장소에 저장돼요",
    storedBody: "디자인은 모두 git 파일이에요. 기능의 브랜치와 PR에 함께 실려 가서, 팀 모두가 같은 걸 봐요.",
    screens: "화면",
    versions: "버전",
  },
};

function Card({ repo, screen }: { repo: string; screen: ScreenView }) {
  const go = useRoute((s) => s.go);
  const t = useT(text);
  const st = useT(statusText);
  const html = useVersionHtml(repo, screen.latest.feature, screen.latest.path);
  return (
    <button className={styles.card} onClick={() => go({ name: "screen", screen: screen.screen })}>
      <DesignFrame html={html.data} title={screen.latest.title} error={html.error?.message} />
      <span className={styles.cardText}>
        <span className={styles.cardTitle}>{screen.title}</span>
        <span className={styles.cardSub}>{screen.latest.title}</span>
      </span>
      <span className={`${styles.status} ${styles[TONE[screen.status]]}`}>
        <span className={styles.dot} />
        {st(screen.status)}
      </span>
      <span className={styles.cardFoot}>
        <span>
          {t.plural(screen.versions.length, "versionOne", "versionMany")} · {screen.latest.feature}
        </span>
        <span>{relativeTime(screen.latest.at_ms)}</span>
      </span>
    </button>
  );
}

export function DesignsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const st = useT(statusText);
  const library = useLibrary(repo.path);
  const go = useRoute((s) => s.go);
  const screens = library.data ?? [];
  return (
    <>
      <ScreenHeader crumbs={[{ label: t("designs") }]} right={<Button onClick={() => go({ name: "system" })}>{t("designSystem")}</Button>} />
      <div className={styles.body}>
        <div className={styles.main}>
          {library.error && <Notice>{library.error.message}</Notice>}
          {library.isSuccess && screens.length === 0 && (
            <div className={styles.empty}>
              <Icon name="image" size={22} color="var(--tl-muted)" />
              <p className={styles.emptyTitle}>{t("emptyTitle")}</p>
              <p>{t("emptyBody")}</p>
            </div>
          )}
          {ORDER.map((status) => {
            const group = screens.filter((s) => s.status === status);
            if (group.length === 0) return null;
            return (
              <section key={status} className={styles.group} aria-label={st(status)}>
                <h2 className={styles.groupTitle}>
                  {st(status)}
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
        <aside className={styles.side} aria-label={t("whereLabel")}>
          <h2 className={styles.sideTitle}>{t("storedTitle")}</h2>
          <p className={styles.sideText}>{t("storedBody")}</p>
          <pre className={styles.tree}>{`threadline/
└─ designs/
   └─ <screen>/
      ├─ v1/
      │  ├─ A.html
      │  └─ B.html
      └─ v2/ …`}</pre>
          <dl className={styles.stats}>
            <dt>{t("screens")}</dt>
            <dd>{screens.length}</dd>
            <dt>{t("versions")}</dt>
            <dd>{screens.reduce((n, s) => n + s.versions.length, 0)}</dd>
          </dl>
        </aside>
      </div>
    </>
  );
}
