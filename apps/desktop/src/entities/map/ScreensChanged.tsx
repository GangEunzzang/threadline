import type { FeatureId, FeatureScreen } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { DiffShot } from "./DiffShot";
import { capturedRun } from "./FeatureScreensPanel";
import { ScreenCompare } from "./ScreenCompare";
import { changedPercent, groupScreens } from "./visual";
import styles from "./ScreensChanged.module.css";

const text: Dict<"title" | "changed" | "added" | "compare" | "sameOne" | "sameMany" | "pendingOne" | "pendingMany" | "none" | "before" | "after"> = {
  en: {
    title: "Screens this changed",
    changed: "{pct}% changed",
    added: "New",
    compare: "Compare",
    sameOne: "{n} screen looks the same: {names}",
    sameMany: "{n} screens look the same: {names}",
    pendingOne: "Not captured in this feature yet: {names}",
    pendingMany: "Not captured in this feature yet: {names}",
    none: "No screen looks different from the repository.",
    before: "Before",
    after: "After",
  },
  ko: {
    title: "바꾼 화면",
    changed: "{pct}% 바뀜",
    added: "새 화면",
    compare: "비교",
    sameOne: "같아 보이는 화면 {n}개: {names}",
    sameMany: "같아 보이는 화면 {n}개: {names}",
    pendingOne: "이 기능에서 아직 안 찍은 화면: {names}",
    pendingMany: "이 기능에서 아직 안 찍은 화면: {names}",
    none: "저장소와 달라 보이는 화면 없음",
    before: "전",
    after: "후",
  },
};

function Row({ repo, feature, screen, onCompare }: { repo: string; feature: FeatureId; screen: FeatureScreen; onCompare: () => void }) {
  const t = useT(text);
  const v = screen.visual;
  const lead = v?.shots[0];
  const run = capturedRun(screen);
  const isNew = v?.kind === "new";
  return (
    <li className={styles.row} aria-label={screen.name}>
      <span className={styles.pair}>
        {!isNew && v?.base && lead?.before ? <DiffShot repo={repo} run={v.base} name={lead.before} regions={lead.regions} alt={t("before")} /> : <span className={styles.empty} aria-hidden />}
        {run && lead?.after ? <DiffShot repo={repo} run={run.id} name={lead.after} regions={lead.regions} alt={t("after")} /> : <span className={styles.empty} aria-hidden />}
      </span>
      <span className={styles.text}>
        <span className={styles.name} title={screen.name}>
          {screen.name}
        </span>
        <code className={styles.route}>{screen.route}</code>
      </span>
      <span className={styles.state}>
        <span className={styles.dot} aria-hidden />
        {isNew ? t("added") : t("changed", { pct: changedPercent(v?.share ?? 0) })}
      </span>
      <Button kind="ghost" aria-label={`${t("compare")} ${screen.name} · ${feature}`} onClick={onCompare}>
        {t("compare")}
      </Button>
    </li>
  );
}

/** The screens a feature changed, with thumbnails before and after; the ones that look the same or aren't captured yet in one line each. */
export function ScreensChanged({ repo, feature, screens, bare = false }: { repo: string; feature: FeatureId; screens: FeatureScreen[]; bare?: boolean }) {
  const t = useT(text);
  const [comparing, setComparing] = useState<string | null>(null);
  const g = groupScreens(screens);
  const shown = [...g.changed, ...g.added];
  if (screens.length === 0) return null;
  const names = (list: FeatureScreen[]) => list.map((s) => s.name).join(", ");
  return (
    <section className={styles.panel} aria-label={bare ? undefined : t("title")}>
      {!bare && (
        <h3 className={styles.title}>
          {t("title")}
          <span className={styles.count}>{shown.length}</span>
        </h3>
      )}
      {shown.length > 0 ? (
        <ul className={styles.list}>
          {shown.map((s) => (
            <Row key={s.id} repo={repo} feature={feature} screen={s} onCompare={() => setComparing(s.id)} />
          ))}
        </ul>
      ) : (
        g.same.length > 0 && <p className={styles.line}>{t("none")}</p>
      )}
      {g.same.length > 0 && <p className={styles.line}>{t.plural(g.same.length, "sameOne", "sameMany", { n: g.same.length, names: names(g.same) })}</p>}
      {g.pending.length > 0 && <p className={styles.line}>{t.plural(g.pending.length, "pendingOne", "pendingMany", { names: names(g.pending) })}</p>}
      {comparing && <ScreenCompare repo={repo} screen={comparing} feature={feature} onClose={() => setComparing(null)} />}
    </section>
  );
}
