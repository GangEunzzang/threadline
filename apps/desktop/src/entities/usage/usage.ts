import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type LimitWindow, type UsageReport } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

const FIVE_MIN = 5 * 60 * 1000;

/** Plan limits per agent, asked again every five minutes while the window is open. */
export function useUsage() {
  return useQuery({ queryKey: keys.usage, queryFn: () => call("agents.usage", {}), refetchInterval: FIVE_MIN, staleTime: FIVE_MIN, refetchOnWindowFocus: false });
}

export function useRefreshUsage() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("agents.usage", { refresh: true }),
    onSuccess: (data) => client.setQueryData(keys.usage, data),
  });
}

export type Level = "low" | "high" | "full";

export function level(used: number): Level {
  return used >= 100 ? "full" : used >= 80 ? "high" : "low";
}

/** The five-hour and plan-wide weekly windows, for the compact view. */
export function headline(report: UsageReport | undefined): LimitWindow[] {
  if (!report || report.status !== "ok") return [];
  return report.windows.filter((w) => !w.scope && (w.kind === "five_hour" || w.kind === "weekly"));
}

/** A five-hour window with nothing used and no reset hasn't started yet. */
export function notStarted(w: LimitWindow): boolean {
  return w.used_percent === 0 && w.resets_ms == null;
}

export function percent(used: number): string {
  return `${Math.round(used)}%`;
}
