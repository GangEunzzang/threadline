import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type ShotCompare } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { Shot } from "../run";
import { DiffShot, Regions } from "./DiffShot";
import { changedPercent, isChanged } from "./visual";
import styles from "./ScreenCompare.module.css";

const text: Dict<
  | "title" | "side" | "swipe" | "overlay" | "mode" | "before" | "after" | "repo" | "close" | "steps" | "loading" | "none" | "changed" | "same" | "newScreen"
  | "summaryChanged" | "summarySame" | "summaryNew" | "base" | "noBefore" | "divider" | "keys" | "missing" | "regionsOne" | "regionsMany"
> = {
  en: {
    title: "Compare {screen}",
    side: "Side by side",
    swipe: "Swipe",
    overlay: "Overlay",
    mode: "How to compare",
    before: "Before",
    after: "After",
    repo: "Repository",
    close: "Close",
    steps: "Steps",
    loading: "Comparing the screenshots…",
    none: "This feature hasn’t captured the screen yet. Run its screen checks to capture it.",
    changed: "{pct}%",
    same: "Same",
    newScreen: "New",
    summaryChanged: "{pct}% of the screen changed",
    summarySame: "Looks the same as the repository",
    summaryNew: "New screen: nothing on the repository to compare with",
    base: "Compared with the repository’s capture from {when}",
    noBefore: "Not on the repository",
    divider: "Divider position",
    keys: "1 2 3 views · ↑↓ steps · Esc close",
    missing: "Not in this run",
    regionsOne: "{n} changed area",
    regionsMany: "{n} changed areas",
  },
  ko: {
    title: "{screen} 비교",
    side: "나란히",
    swipe: "밀어 보기",
    overlay: "겹쳐 보기",
    mode: "비교 방식",
    before: "전",
    after: "후",
    repo: "저장소",
    close: "닫기",
    steps: "단계",
    loading: "스크린샷 비교 중…",
    none: "이 기능에서 아직 이 화면을 찍지 않음. 화면 점검을 실행하면 찍어요.",
    changed: "{pct}%",
    same: "같음",
    newScreen: "새 화면",
    summaryChanged: "화면 {pct}% 바뀜",
    summarySame: "저장소와 같아 보임",
    summaryNew: "새 화면: 저장소에 비교할 화면 없음",
    base: "저장소의 {when} 화면과 비교",
    noBefore: "저장소에 없음",
    divider: "구분선 위치",
    keys: "1 2 3 보기 · ↑↓ 단계 · Esc 닫기",
    missing: "이번 실행에 없음",
    regionsOne: "바뀐 곳 {n}군데",
    regionsMany: "바뀐 곳 {n}군데",
  },
};

type Mode = "side" | "swipe" | "overlay";
const MODES: Mode[] = ["side", "swipe", "overlay"];

function Side({ repo, run, shot, label, by, empty, regions }: { repo: string; run: string | null; shot: string | null; label: string; by: string; empty: string; regions: ShotCompare["regions"] }) {
  return (
    <figure className={styles.figure}>
      <figcaption className={styles.caption}>
        <span className={styles.captionLabel}>{label}</span>
        <span className={styles.captionBy}>{by}</span>
      </figcaption>
      {run && shot ? <DiffShot repo={repo} run={run} name={shot} regions={regions} alt={`${label} · ${by}`} size="stage" /> : <span className={styles.blank}>{empty}</span>}
    </figure>
  );
}

function Swipe({ repo, before, after, shot }: { repo: string; before: string; after: string; shot: ShotCompare }) {
  const t = useT(text);
  const [split, setSplit] = useState(50);
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    ref.current?.style.setProperty("--swipe", `${split}%`);
  }, [split]);
  return (
    <div className={styles.swipeWrap}>
      <div ref={ref} className={styles.swipe}>
        <Shot repo={repo} run={before} name={shot.before ?? ""} className={styles.layer} alt={t("before")} />
        <Shot repo={repo} run={after} name={shot.after ?? ""} className={`${styles.layer} ${styles.swipeAfter}`} alt={t("after")} />
        <span className={styles.swipeLine} aria-hidden />
        <span className={`${styles.tag} ${styles.tagBefore}`}>{t("before")}</span>
        <span className={`${styles.tag} ${styles.tagAfter}`}>{t("after")}</span>
      </div>
      <input className={styles.range} type="range" min={0} max={100} value={split} aria-label={t("divider")} onChange={(e) => setSplit(Number(e.target.value))} />
    </div>
  );
}

function Overlay({ repo, after, shot }: { repo: string; after: string; shot: ShotCompare }) {
  const t = useT(text);
  return (
    <div className={styles.overlayWrap}>
      <span className={styles.overlay}>
        <Shot repo={repo} run={after} name={shot.after ?? ""} className={styles.overlayImg} alt={t("after")} />
        <Regions regions={shot.regions} strong />
      </span>
      <span className={styles.meta}>{t.plural(shot.regions.length, "regionsOne", "regionsMany", { n: shot.regions.length })}</span>
    </div>
  );
}

/**
 * A feature's capture of a screen next to the repository's newest one: side by side, a divider to swipe, or the changed areas lit up.
 * 1, 2 and 3 switch views, ↑ and ↓ move between steps, Esc closes.
 */
export function ScreenCompare({ repo, screen, feature, onClose }: { repo: string; screen: string; feature: FeatureId; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const q = useQuery({ queryKey: ["mapVisual", repo, screen, feature], queryFn: () => call("map.visual", { repo, screen, feature }) });
  const [mode, setMode] = useState<Mode>("side");
  const [at, setAt] = useState(0);
  useEffect(() => {
    ref.current?.showModal?.();
  }, []);
  const v = q.data ?? null;
  const shots = v?.visual.shots ?? [];
  const shot = shots[Math.min(at, Math.max(0, shots.length - 1))];
  const both = !!(shot?.before && shot.after && v?.visual.base);
  const shown: Mode = both ? mode : "side";
  const name = v?.name ?? screen;
  const keyDown = (e: KeyboardEvent<HTMLDialogElement>) => {
    if ((e.target as HTMLElement).tagName === "INPUT") return;
    const n = Number(e.key);
    if (n >= 1 && n <= 3 && both) setMode(MODES[n - 1] ?? "side");
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setAt((i) => Math.max(0, Math.min(shots.length - 1, i + (e.key === "ArrowDown" ? 1 : -1))));
    }
  };
  const summary = !v ? "" : v.visual.kind === "new" ? t("summaryNew") : v.visual.kind === "same" ? t("summarySame") : t("summaryChanged", { pct: changedPercent(v.visual.share) });
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} onKeyDown={keyDown} aria-label={t("title", { screen: name })}>
      <header className={styles.head}>
        <div className={styles.headText}>
          <span className={styles.name} title={name}>
            {name}
          </span>
          <span className={styles.meta}>
            <span className={styles.mono}>{feature}</span>
            {summary && ` · ${summary}`}
            {v?.visual.base_ms != null && ` · ${t("base", { when: ago(v.visual.base_ms) })}`}
          </span>
        </div>
        {both && (
          <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
            {MODES.map((m, i) => (
              <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? styles.segOn : styles.seg} onClick={() => setMode(m)}>
                {t(m)}
                <Kbd>{String(i + 1)}</Kbd>
              </button>
            ))}
          </span>
        )}
        <Button kind="ghost" aria-label={t("close")} title={t("close")} icon={<Icon name="x" size={14} />} onClick={() => ref.current?.close()} />
      </header>
      {q.error && <Notice>{q.error.message}</Notice>}
      {!q.data && !q.error && <p className={styles.loading}>{t("loading")}</p>}
      {q.data === null && <p className={styles.loading}>{t("none")}</p>}
      {v && shot && (
        <div className={styles.body}>
          {shots.length > 1 && (
            <ol className={styles.steps} aria-label={t("steps")}>
              {shots.map((s, i) => (
                <li key={`${s.journey}-${s.step}-${i}`}>
                  <button className={i === at ? styles.stepOn : styles.step} aria-current={i === at || undefined} onClick={() => setAt(i)}>
                    <span className={styles.stepName} title={s.step}>
                      {s.step || "—"}
                    </span>
                    <span className={styles.stepShare}>{!s.before ? t("newScreen") : isChanged(s.share) ? t("changed", { pct: changedPercent(s.share) }) : t("same")}</span>
                  </button>
                </li>
              ))}
            </ol>
          )}
          <div className={styles.stage}>
            {shown === "side" && (
              <div className={styles.side}>
                <Side repo={repo} run={v.visual.base} shot={shot.before} label={t("before")} by={t("repo")} empty={v.visual.base ? t("missing") : t("noBefore")} regions={shot.regions} />
                <Side repo={repo} run={v.run} shot={shot.after} label={t("after")} by={feature} empty={t("missing")} regions={shot.regions} />
              </div>
            )}
            {shown === "swipe" && v.visual.base && <Swipe key={`${at}`} repo={repo} before={v.visual.base} after={v.run} shot={shot} />}
            {shown === "overlay" && <Overlay repo={repo} after={v.run} shot={shot} />}
            <span className={styles.keys}>{t("keys")}</span>
          </div>
        </div>
      )}
    </dialog>
  );
}
