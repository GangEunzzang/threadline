import type { CloudProvider, CloudView } from "@threadline/api-client";

/** Running minutes so far, counting the current stretch up to `now`. */
export function upMinutes(c: CloudView, now: number): number {
  const ms = c.used_ms + (c.up_since_ms != null ? Math.max(0, now - c.up_since_ms) : 0);
  return Math.floor(ms / 60_000);
}

/** Dollars spent so far, or null when the provider doesn't bill by the hour. */
export function costSoFar(c: CloudView, now: number): number | null {
  if (c.cost_per_hour == null) return null;
  const ms = c.used_ms + (c.up_since_ms != null ? Math.max(0, now - c.up_since_ms) : 0);
  return (c.cost_per_hour * ms) / 3_600_000;
}

export function dollars(n: number): string {
  return `$${n < 10 ? n.toFixed(2) : n.toFixed(0)}`;
}

/** Ready providers first, tried ones before untried, the rest as listed. */
export function sortProviders(list: CloudProvider[]): CloudProvider[] {
  const rank = (p: CloudProvider) => (p.ready ? 0 : 2) + (p.tested ? 0 : 1);
  return [...list].sort((a, b) => rank(a) - rank(b));
}

export const IDLE_CHOICES = [10, 20, 60] as const;
