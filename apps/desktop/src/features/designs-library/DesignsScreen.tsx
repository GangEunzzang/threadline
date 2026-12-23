import type { RepoInfo, ScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { EmptyPlace, FileHere, FileUnder, FilterBar, iaText, NO_FILTERS, passes, ScreenTree, useFileUnder, useIa, useNothingText, type Filters, type Ia, type Place } from "../../entities/ia";
import { DesignFrame } from "../../shared/DesignFrame";
import { useT, type Dict } from "../../shared/i18n";
import { useImageDesign } from "../../shared/imageDesign";
import { imageDesignText } from "../../shared/imageDesignText";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useVersionHtml } from "./api";
import styles from "./Gallery.module.css";
import { statusText, TONE } from "./status";

const text: Dict<
  | "designs" | "designSystem" | "emptyTitle" | "emptyBody" | "emptyAction" | "unsortedTitle" | "unsortedHelp" | "openScreen" | "earlier" | "later" | "version" | "designOne"
  | "designMany" | "loading" | "open" | "scrub" | "approved" | "options" | "noScreenDesigns" | "noUnsorted" | "showAll" | "fileHere"
> = {
  en: {
    designs: "Designs",
    designSystem: "Design system",
    emptyTitle: "No designs yet",
    emptyBody: "When an agent drafts designs for a feature, each screen’s versions collect here.",
    emptyAction: "New feature",
    unsortedTitle: "Unsorted",
    unsortedHelp: "These features don’t name a screen on the map yet.",
    openScreen: "Open screen",
    earlier: "Earlier version",
    later: "Later version",
    version: "v{n} of {total}",
    designOne: "{n} design",
    designMany: "{n} designs",
    loading: "Loading designs…",
    open: "Open {title}",
    scrub: "Versions",
    approved: "Approved",
    options: "{n} options",
    noScreenDesigns: "No designs for this screen yet",
    noUnsorted: "Every design is filed",
    showAll: "Show all designs",
    fileHere: "File a design here…",
  },
  ko: {
    designs: "디자인",
    designSystem: "디자인 시스템",
    emptyTitle: "아직 디자인 없음",
    emptyBody: "에이전트가 기능의 디자인 시안을 그리면 화면별 버전이 여기에 모여요.",
    emptyAction: "새 기능",
    unsortedTitle: "미분류",
    unsortedHelp: "아직 지도의 화면을 정하지 않은 기능",
    openScreen: "화면 열기",
    earlier: "이전 버전",
    later: "다음 버전",
    version: "v{n} / {total}",
    designOne: "디자인 {n}개",
    designMany: "디자인 {n}개",
    loading: "디자인 불러오는 중…",
    open: "{title} 열기",
    scrub: "버전",
    approved: "승인됨",
    options: "시안 {n}개",
    noScreenDesigns: "이 화면의 디자인 없음",
    noUnsorted: "미분류 디자인 없음",
    showAll: "디자인 모두 보기",
    fileHere: "여기로 디자인 옮기기…",
  },
};

function Card({ repo, design, ia, unsorted }: { repo: string; design: ScreenView; ia: Ia; unsorted?: boolean }) {
  const t = useT(text);
  const st = useT(statusText);
  const go = useRoute((s) => s.go);
  const file = useFileUnder(repo);
  const ordered = [...design.versions].reverse();
  const [picked, setAt] = useState<number | null>(null);
  const at = Math.min(picked ?? ordered.length - 1, ordered.length - 1);
  const v = ordered[at] ?? design.latest;
  const html = useVersionHtml(repo, v.feature, v.path);
  return (
    <article className={styles.card}>
      <button className={styles.thumb} onClick={() => go({ name: "design", screen: design.screen })} aria-label={t("open", { title: design.title })}>
        <DesignFrame html={html.data} title={v.title} error={html.error?.message} />
      </button>
      <div className={styles.cardBody}>
        <span className={styles.cardTitle} title={design.title}>
          {design.title}
        </span>
        <span className={styles.cardSub}>
          {v.title} · {v.approved ? t("approved") : t("options", { n: v.options })}
        </span>
      </div>
      {ordered.length > 1 && (
        <div className={styles.scrub} role="group" aria-label={t("scrub")}>
          <button className={styles.scrubBtn} aria-label={t("earlier")} disabled={at === 0} onClick={() => setAt(at - 1)}>
            <Icon name="back" size={12} />
          </button>
          <span className={styles.dots}>
            {ordered.map((o, i) => (
              <button key={`${o.feature}-${o.round}`} className={styles.scrubDot} aria-current={i === at} aria-label={`v${i + 1}`} onClick={() => setAt(i)} />
            ))}
          </span>
          <span className={styles.scrubLabel}>{t("version", { n: at + 1, total: ordered.length })}</span>
          <button className={styles.scrubBtn} aria-label={t("later")} disabled={at === ordered.length - 1} onClick={() => setAt(at + 1)}>
            <Icon name="chev" size={12} />
          </button>
        </div>
      )}
      <div className={styles.cardFoot}>
        <span className={`${styles.status} ${styles[TONE[design.status]]}`}>
          <span className={styles.dot} />
          {st(design.status)}
        </span>
        <span className={styles.meta}>
          {v.feature} · {relativeTime(v.at_ms)}
        </span>
      </div>
      {unsorted && (
        <div className={styles.fileRow}>
          <FileUnder ia={ia} disabled={file.isPending} onFile={(place) => file.mutate({ key: `design:${design.screen}`, place })} />
        </div>
      )}
    </article>
  );
}

export function DesignsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const { ia, map, features, loading, error } = useIa(repo.path);
  const st = useT(imageDesignText);
  const openImage = useImageDesign((s) => s.open);
  const [place, setPlace] = useState<Place>({ kind: "all" });
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const ok = (d: ScreenView) => passes(filters, { features: d.versions.map((v) => v.feature), shipped: d.status === "live", at: d.latest.at_ms });
  const total = ia.areas.reduce((n, a) => n + a.screens.reduce((m, s) => m + s.designs.length, 0), 0) + ia.unsorted.designs.length;
  const count = (id: string | null) => (id === null ? ia.areas.flatMap((a) => a.screens).reduce((n, s) => n + s.designs.filter(ok).length, 0) + ia.unsorted.designs.filter(ok).length : (ia.screen(id)?.designs.filter(ok).length ?? 0));
  const screens = ia.areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name }))).filter((s) => place.kind === "all" || (place.kind === "screen" && place.id === s.id));
  const it = useT(iaText);
  const nothingText = useNothingText();
  const file = useFileUnder(repo.path);
  const groups = place.kind === "unsorted" ? [] : screens.map((s) => ({ s, list: s.designs.filter(ok) })).filter((g) => g.list.length > 0);
  const unsorted = place.kind !== "screen" ? ia.unsorted.designs.filter(ok) : [];
  const nothing = groups.length === 0 && unsorted.length === 0;
  const here = place.kind === "all" ? total : place.kind === "unsorted" ? ia.unsorted.designs.length : (ia.screen(place.id)?.designs.length ?? 0);
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("designs") }]}
        right={
          <>
            <Button kind="ghost" title={st("fromImageTitle")} icon={<Icon name="plus" size={14} />} onClick={() => openImage()}>
              {st("fromImage")}
            </Button>
            <Button kind="ghost" icon={<Icon name="image" size={14} />} onClick={() => go({ name: "system" })}>
              {t("designSystem")}
            </Button>
          </>
        }
      />
      <div className={styles.body}>
        <ScreenTree ia={ia} map={map} at={place} onPick={setPlace} count={count} unsorted={ia.unsorted.designs.filter(ok).length} />
        <div className={styles.main}>
          {total > 0 && (
            <div className={styles.top}>
              <FilterBar value={filters} onChange={setFilters} features={features} />
              <span className={styles.total}>{t.plural(total, "designOne", "designMany")}</span>
            </div>
          )}
          {error && <Notice>{error.message}</Notice>}
          {loading && (
            <div className={styles.skeleton} aria-label={t("loading")} aria-busy="true">
              {[0, 1, 2].map((i) => (
                <span key={i} className={styles.skelCard} />
              ))}
            </div>
          )}
          {!loading && total === 0 && (
            <div className={styles.empty}>
              <span className={styles.tile}>
                <Icon name="image" size={20} />
              </span>
              <p className={styles.emptyTitle}>{t("emptyTitle")}</p>
              <p>{t("emptyBody")}</p>
              <Button kind="primary" size="large" className={styles.emptyAction} onClick={() => go({ name: "new" })}>
                {t("emptyAction")}
              </Button>
            </div>
          )}
          {!loading && total > 0 && nothing && (
            <EmptyPlace
              title={here > 0 ? nothingText(filters) : place.kind === "screen" ? t("noScreenDesigns") : t("noUnsorted")}
              actions={
                <>
                  {here > 0 ? <Button onClick={() => setFilters(NO_FILTERS)}>{it("clearFilters")}</Button> : <Button onClick={() => setPlace({ kind: "all" })}>{t("showAll")}</Button>}
                  {here === 0 && place.kind === "screen" && ia.unsorted.designs.length > 0 && (
                    <FileHere
                      label={t("fileHere")}
                      disabled={file.isPending}
                      items={ia.unsorted.designs.map((d) => ({ key: d.screen, label: d.title }))}
                      onPick={(k) => file.mutate({ key: `design:${k}`, place: `screen:${place.id}` })}
                    />
                  )}
                </>
              }
            />
          )}
          {groups.map(({ s, list }) => (
            <section key={s.id} className={styles.group} aria-label={s.name}>
              <header className={styles.groupHead}>
                <h2 className={styles.groupTitle}>{s.name}</h2>
                <span className={styles.groupMeta}>
                  {s.area} · <code>{s.route}</code> · {t.plural(list.length, "designOne", "designMany")}
                </span>
                <span className={styles.grow} />
                <Button kind="ghost" onClick={() => go({ name: "screen", screen: s.id })}>
                  {t("openScreen")}
                </Button>
              </header>
              <div className={styles.grid}>
                {list.map((d) => (
                  <Card key={d.screen} repo={repo.path} design={d} ia={ia} />
                ))}
              </div>
            </section>
          ))}
          {unsorted.length > 0 && (
            <section className={styles.group} aria-label={t("unsortedTitle")}>
              <header className={styles.groupHead}>
                <h2 className={styles.groupTitle}>{t("unsortedTitle")}</h2>
                <span className={styles.groupMeta}>{t("unsortedHelp")}</span>
              </header>
              <div className={styles.grid}>
                {unsorted.map((d) => (
                  <Card key={d.screen} repo={repo.path} design={d} ia={ia} unsorted />
                ))}
              </div>
            </section>
          )}
        </div>
      </div>
    </>
  );
}
