import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { keys } from "./queryKeys";

export function useRecord(repo: string) {
  return useQuery({ queryKey: keys.record(repo), queryFn: () => call("record.get", { repo }), staleTime: 60_000 });
}

/** The repository's `threadline/` record is kept on this Mac, so nothing of it is committed. */
export function useRecordOnMac(repo: string): boolean {
  return useRecord(repo).data?.mode === "private";
}
