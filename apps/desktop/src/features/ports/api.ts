import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type PortItem } from "@threadline/api-client";
import { portsKey } from "../../entities/ports";

export function useStopPort() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (i: PortItem) => call("ports.stop", { repo: i.repo, id: i.feature ?? undefined, pid: i.pid, port: i.port }),
    onSettled: () => {
      void client.invalidateQueries({ queryKey: portsKey });
      void client.invalidateQueries({ queryKey: ["resources"] });
      void client.invalidateQueries({ queryKey: ["preview"] });
    },
  });
}

/** Shows the address in the feature's Browser pane, starting its browser when needed. */
export function useOpenInPane(repo: string, id: FeatureId, onOpened: () => void) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (url: string) => call("agent_browser.run", { repo, id, cmd: { cmd: "open", url }, you: true }),
    onSettled: () => void client.invalidateQueries({ queryKey: ["agent-browser", repo, id] }),
    onSuccess: onOpened,
  });
}
