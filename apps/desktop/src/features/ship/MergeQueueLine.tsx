import type { FeatureView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Ship.module.css";

const text: Dict<"on" | "off" | "working"> = {
  en: { on: "Merges one repository after another as checks pass", off: "Turn off", working: "Working…" },
  ko: { on: "점검이 통과하는 대로 저장소를 차례로 병합", off: "끄기", working: "처리하는 중…" },
};

export function MergeQueueLine({ feature, busy, onStop }: { feature: FeatureView; busy: boolean; onStop: () => void }) {
  const t = useT(text);
  if (!feature.merge_queue?.running) return null;
  return (
    <div className={styles.mergeRow} role="status">
      <span className={styles.autoOn}>{t("on")}</span>
      <Button kind="ghost" disabled={busy} onClick={onStop}>
        {busy ? t("working") : t("off")}
      </Button>
    </div>
  );
}
