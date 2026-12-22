import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";

export { PortsLink } from "./PortsLink";

export const portsKey = ["ports"] as const;

/** While a ports view is open it asks every few seconds; a count elsewhere asks rarely. */
export const PORTS_LIVE_MS = 3_000;
export const PORTS_QUIET_MS = 20_000;

/** Listening ports of every repository, of one, or of one feature. */
export function usePorts(scope: { repo?: string; id?: FeatureId } = {}, every = PORTS_QUIET_MS) {
  return useQuery({
    queryKey: [...portsKey, scope.repo ?? "", scope.id ?? ""],
    queryFn: () => call("ports.get", scope),
    refetchInterval: every,
  });
}
