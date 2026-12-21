import type { DesignRound, DesignVariant, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { ScreenShot, useFeatureScreens, useMapView } from "../../entities/ia";
import { useT, type Dict } from "../../shared/i18n";
import { useApproveDesign } from "./api";
import { FRAME_H, FRAME_W, numbered } from "./canvasModel";
import { DesignFrame } from "./DesignFrame";
import styles from "./Board.module.css";

const text: Dict<
  | "options" | "fit" | "actual" | "size" | "pick" | "picking" | "picked" | "shows" | "missing" | "pins" | "noPins" | "open" | "now" | "after" | "beforeAfter"
  | "noScreen" | "coverage" | "pinOn" | "edit" | "editTitle" | "edited" | "replay" | "replayTitle"
> = {
  en: {
    options: "{n} options side by side",
    fit: "Fit",
    actual: "Actual size",
    size: "Size",
    pick: "Pick this",
    picking: "Picking…",
    picked: "Picked",
    shows: "Shows {n} of {total}",
    missing: "Doesn’t show: {item}",
    pins: "Pins",
    noPins: "No pins",
    open: "Open {title}",
    now: "Now · {screen}",
    after: "Picked · {title}",
    beforeAfter: "Before and after",
    noScreen: "No screenshot of this screen yet. Run its journeys on the Map.",
    coverage: "Done-when items it shows",
    pinOn: "Pin {n}: {text}",
    edit: "Edit",
    editTitle: "Edit {title} by hand",
    edited: "Edited by hand",
    replay: "Replay",
    replayTitle: "Replay how {title} was made",
  },
  ko: {
    options: "시안 {n}개 나란히",
    fit: "맞춤",
    actual: "실제 크기",
    size: "크기",
    pick: "이걸로",
    picking: "고르는 중…",
    picked: "선택됨",
    shows: "완료 조건 {total}개 중 {n}개",
    missing: "빠짐: {item}",
    pins: "핀",
    noPins: "핀 없음",
    open: "{title} 열기",
    now: "지금 · {screen}",
    after: "선택 · {title}",
    beforeAfter: "전후 비교",
    noScreen: "아직 이 화면의 스크린샷 없음. 지도에서 사용 흐름 실행",
    coverage: "담은 완료 조건",
    pinOn: "핀 {n}: {text}",
    edit: "편집",
    editTitle: "{title} 직접 편집",
    edited: "직접 수정함",
    replay: "다시 보기",
    replayTitle: "{title} 만들어진 과정 다시 보기",
  },
};

const at = (x: number, y: number) => (el: HTMLElement | null) => {
  el?.style.setProperty("--pin-x", `${(x / FRAME_W) * 100}%`);
  el?.style.setProperty("--pin-y", `${(Math.min(y, FRAME_H) / FRAME_H) * 100}%`);
};

function Option({ repo, feature, round, v, locked, actual, onOpen, onEdit, onReplay }: { repo: string; feature: FeatureView; round: DesignRound; v: DesignVariant; locked: boolean; actual: boolean; onOpen: (v: DesignVariant) => void; onEdit?: (v: DesignVariant) => void; onReplay?: (v: DesignVariant) => void }) {
  const t = useT(text);
  const approve = useApproveDesign(repo, feature.id);
  const picked = feature.design?.approved?.path === v.path;
  const pins = numbered(feature.design?.pins ?? [], round.round, v.key).filter((p) => !p.resolved);
  const shown = v.covers.filter((n) => n >= 1 && n <= feature.criteria.length).length;
  const versions = round.versions.filter((x) => x.key === v.key);
  const edited = versions[versions.length - 1]?.by === "person";
  return (
    <section className={`${styles.option} ${picked ? styles.picked : ""} ${locked && !picked ? styles.dim : ""}`} aria-label={v.title}>
      <header className={styles.head}>
        <span className={styles.key}>{v.key}</span>
        <span className={styles.title}>{v.title.replace(/^[A-Z]\s*·\s*/, "")}</span>
        {edited && <span className={styles.editedTag}>{t("edited")}</span>}
        {picked && (
          <span className={styles.pickedTag}>
            <Icon name="check" size={12} />
            {t("picked")}
          </span>
        )}
        {onReplay && !v.route && !round.running && round.revising !== v.key && (
          <button className={`${styles.editBtn} ${styles.replayBtn}`} aria-label={t("replayTitle", { title: v.title })} title={t("replayTitle", { title: v.title })} onClick={() => onReplay(v)}>
            <Icon name="play" size={13} />
          </button>
        )}
        {onEdit && !v.route && !round.running && round.revising !== v.key && (
          <button className={styles.editBtn} aria-label={t("editTitle", { title: v.title })} title={t("editTitle", { title: v.title })} onClick={() => onEdit(v)}>
            <Icon name="edit" size={13} />
            {t("edit")}
          </button>
        )}
      </header>
      <div className={styles.frameWrap}>
        <button className={styles.frameButton} onClick={() => onOpen(v)} aria-label={t("open", { title: v.title })}>
          <DesignFrame repo={repo} id={feature.id} path={v.path} title={v.title} version={feature.updated_ms} large={actual} />
        </button>
        {pins.map((p) => (
          <span key={p.id} ref={at(p.x, p.y)} className={p.by === "agent" ? styles.pinAgent : styles.pin} title={p.text} aria-label={t("pinOn", { n: p.n, text: p.text })}>
            {p.n}
          </span>
        ))}
      </div>
      {feature.criteria.length > 0 && (
        <div className={styles.coverage} aria-label={t("coverage")}>
          <span className={styles.coverageHead}>{t("shows", { n: shown, total: feature.criteria.length })}</span>
          <span className={styles.chips}>
            {feature.criteria.map((c, i) => {
              const yes = v.covers.includes(i + 1);
              return (
                <span key={c} className={yes ? styles.chipYes : styles.chipNo} title={yes ? c : t("missing", { item: c })}>
                  {yes ? <Icon name="check" size={11} /> : <Icon name="x" size={11} />}
                  <span className={styles.chipText}>{c}</span>
                </span>
              );
            })}
          </span>
        </div>
      )}
      {pins.length > 0 && (
        <ol className={styles.pins} aria-label={t("pins")}>
          {pins.map((p) => (
            <li key={p.id}>
              <span className={p.by === "agent" ? styles.pinAgentSmall : styles.pinSmall}>{p.n}</span>
              {p.text}
            </li>
          ))}
        </ol>
      )}
      {!locked && (
        <Button size="large" className={styles.pick} icon={<Icon name="check" size={14} />} disabled={approve.isPending || round.running} onClick={() => approve.mutate({ round: round.round, key: v.key })}>
          {approve.isPending ? t("picking") : t("pick")}
        </Button>
      )}
    </section>
  );
}

/** The round's options next to each other, each with what it covers, its pins and one action to pick it. */
export function Board({ repo, feature, round, locked, onOpen, onEdit, onReplay }: { repo: string; feature: FeatureView; round: DesignRound; locked: boolean; onOpen: (v: DesignVariant) => void; onEdit?: (v: DesignVariant) => void; onReplay?: (v: DesignVariant) => void }) {
  const t = useT(text);
  const [actual, setActual] = useState(false);
  return (
    <div className={styles.board}>
      <div className={styles.bar}>
        <span className={styles.count}>{t("options", { n: round.variants.length })}</span>
        <span className={styles.seg} role="tablist" aria-label={t("size")}>
          <button role="tab" aria-selected={!actual} className={styles.segItem} onClick={() => setActual(false)}>
            {t("fit")}
          </button>
          <button role="tab" aria-selected={actual} className={styles.segItem} onClick={() => setActual(true)}>
            {t("actual")}
          </button>
        </span>
      </div>
      <div className={actual ? styles.rowActual : styles.row}>
        {round.variants.map((v) => (
          <Option key={v.key} repo={repo} feature={feature} round={round} v={v} locked={locked} actual={actual} onOpen={onOpen} onEdit={onEdit} onReplay={onReplay} />
        ))}
      </div>
    </div>
  );
}

/** The picked option next to the screen as it is now. */
export function BeforeAfter({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const map = useMapView(repo);
  const screens = useFeatureScreens(repo, feature.id);
  const approved = feature.design?.approved;
  const screen = screens[0];
  if (!approved || !screen) return null;
  return (
    <section className={styles.ba} aria-label={t("beforeAfter")}>
      <figure className={styles.baSide}>
        <figcaption className={styles.baHead}>{t("now", { screen: screen.name })}</figcaption>
        <ScreenShot repo={repo} map={map.data} id={screen.id} />
      </figure>
      <span className={styles.arrow} aria-hidden>
        <Icon name="chev" size={14} />
      </span>
      <figure className={styles.baSide}>
        <figcaption className={styles.baHeadNext}>{t("after", { title: approved.title })}</figcaption>
        <DesignFrame repo={repo} id={feature.id} path={approved.path} title={approved.title} version={feature.updated_ms} large />
      </figure>
    </section>
  );
}
