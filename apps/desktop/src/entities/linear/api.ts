import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

/** Linear as it is kept on this Mac for a repository. Nothing is asked of Linear; the Issues screen keeps it fresh. */
export function useLinearView(repo: string) {
  return useQuery({ queryKey: keys.linear(repo), queryFn: () => call("linear.get", { repo }), staleTime: 10_000 });
}
