import type { MapScreenView } from "@threadline/api-client";
import { useState } from "react";
import { changedPercent, openChange, ScreenCompare } from "../../entities/map";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Map.module.css";

const text: Dict<"changed" | "added" | "label"> = {
  en: { changed: "{pct}% changed", added: "New", label: "Compare {screen} before and after {feature}" },
  ko: { changed: "{pct}% 바뀜", added: "새 화면", label: "{feature} 전후 {screen} 비교" },
};

/** On a map screen an open feature changed: how much it looks different, opening the Compare view. */
export function ChangeBadge({ repo, screen, name, view, inline = false }: { repo: string; screen: string; name: string; view?: MapScreenView; inline?: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const change = openChange(view?.changed_by);
  if (!change) return null;
  const word = change.visual.kind === "new" ? t("added") : t("changed", { pct: changedPercent(change.visual.share) });
  return (
    <>
      <button className={inline ? styles.changeInline : styles.change} aria-label={t("label", { screen: name, feature: change.feature })} title={change.title} onClick={() => setOpen(true)}>
        <span className={styles.changeDot} aria-hidden />
        <span className={styles.changeId}>{change.feature}</span>
        {word}
      </button>
      {open && <ScreenCompare repo={repo} screen={screen} feature={change.feature} onClose={() => setOpen(false)} />}
    </>
  );
}
