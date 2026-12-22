import type { PromptCacheView } from "@threadline/api-client";

/** Seconds left before the agent's prompt cache likely lapses, or null once it has. */
export function cacheLeft(cache: PromptCacheView | null | undefined, now: number): number | null {
  if (!cache) return null;
  const left = Math.ceil((cache.at_ms + cache.ttl_s * 1000 - now) / 1000);
  return left > 0 ? Math.min(left, cache.ttl_s) : null;
}

/** `4:05` under an hour, `58 min` above ten minutes so the number doesn't tick every second. */
export function clock(seconds: number): string {
  if (seconds >= 600) return `${Math.ceil(seconds / 60)} min`;
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** The last minute, or the last tenth of a long cache: time to send. */
export function lapsingSoon(seconds: number, ttl: number): boolean {
  return seconds <= Math.max(60, ttl / 10);
}
