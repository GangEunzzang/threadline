import type { PromptCacheView } from "@threadline/api-client";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Composer.module.css";
import { cacheLeft, clock, lapsingSoon } from "./promptCache";

const text: Dict<"cache" | "label" | "soon" | "hint" | "hour"> = {
  en: {
    cache: "Cache",
    label: "Prompt cache: {left} left",
    soon: "Prompt cache lapses in {left}",
    hint: "Send now and Claude reuses this conversation from its cache: quicker and cheaper. After it lapses, the next message reads everything again.",
    hour: "This session keeps its cache for an hour.",
  },
  ko: {
    cache: "캐시",
    label: "프롬프트 캐시 {left} 남음",
    soon: "프롬프트 캐시 {left} 뒤 만료",
    hint: "지금 보내면 Claude가 캐시된 대화를 다시 써요. 더 빠르고 저렴해요. 만료되면 다음 메시지가 대화 전체를 다시 읽어요.",
    hour: "이 세션은 캐시를 1시간 유지해요.",
  },
};

/** A ring that empties as Claude's prompt cache runs out after the latest request. Hidden while the agent works and once it lapses. */
export function PromptCacheTimer({ cache }: { cache: PromptCacheView | null }) {
  const t = useT(text);
  const [now, setNow] = useState(() => Date.now());
  const left = cacheLeft(cache, now);
  const live = left !== null;
  const ring = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!live) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [live]);
  useLayoutEffect(() => {
    if (cache && left !== null) ring.current?.style.setProperty("--used", String(left / cache.ttl_s));
  }, [left, cache]);
  if (!cache || left === null) return null;
  const soon = lapsingSoon(left, cache.ttl_s);
  const shown = clock(left);
  const label = t(soon ? "soon" : "label", { left: shown });
  const title = [label, t("hint"), cache.ttl_s >= 3600 ? t("hour") : ""].filter(Boolean).join("\n");
  return (
    <span className={`${styles.gauge} ${styles.cache} ${soon ? styles.cacheSoon : ""}`} role="timer" aria-label={label} title={title} data-testid="prompt-cache">
      <span ref={ring} className={styles.ring} />
      <span className={styles.gaugeText}>
        {t("cache")} {shown}
      </span>
    </span>
  );
}
