import { Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { useResources } from "./api";
import { bytes, cpu } from "./format";
import styles from "./Resources.module.css";

const text: Dict<"usage" | "warn" | "critical" | "title"> = {
  en: { usage: "{cpu} CPU · {memory}", warn: "Mac memory tight · Threadline {memory}", critical: "Mac out of memory · Threadline {memory}", title: "What Threadline is using. Open Resources." },
  ko: { usage: "CPU {cpu} · {memory}", warn: "Mac 메모리 부족 직전 · Threadline {memory}", critical: "Mac 메모리 부족 · Threadline {memory}", title: "Threadline 자원 사용량 · 리소스 열기" },
};

/** Threadline's CPU and memory in the sidebar; it turns orange or red when the Mac runs short of memory. */
export function ResourcePill({ connected }: { connected: boolean }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const res = useResources(false, connected);
  const v = res.data;
  if (!v) return null;
  const level = v.machine?.pressure ?? "normal";
  const memory = bytes(v.memory);
  const label = level === "critical" ? t("critical", { memory }) : level === "warn" ? t("warn", { memory }) : t("usage", { cpu: cpu(v.cpu), memory });
  return (
    <button className={styles.pill} data-level={level} title={t("title")} onClick={() => go({ name: "resources" })}>
      <Icon name="gauge" size={12} />
      <span className={styles.pillText} role={level === "normal" ? undefined : "status"}>
        {label}
      </span>
    </button>
  );
}
