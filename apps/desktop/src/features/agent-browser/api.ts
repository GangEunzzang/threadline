import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type BrowserCmd, type BrowserInput, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useAgentBrowser(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: keys.agentBrowser(repo, id),
    queryFn: () => call("agent_browser.get", { repo, id }),
    refetchInterval: (q) => (q.state.data?.agent_active ? 3000 : q.state.data?.open ? 15_000 : false),
  });
}

/** A command from the person in the pane: the address bar, back, reload, tabs. */
export function useBrowserRun(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (cmd: BrowserCmd) => call("agent_browser.run", { repo, id, cmd, you: true }),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.agentBrowser(repo, id) }),
  });
}

export function useBrowserControl(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (you: boolean) => call("agent_browser.control", { repo, id, you }),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.agentBrowser(repo, id) }),
  });
}

export function sendInput(repo: string, id: FeatureId, input: BrowserInput) {
  return call("agent_browser.input", { repo, id, input });
}

export function nextFrame(repo: string, id: FeatureId, after: number) {
  return call("agent_browser.frame", { repo, id, after });
}

/** Only the person can let agent browsers start with the preview's cookies. */
export function usePreviewCookies(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (on: boolean) => call("agent_browser.preview_cookies", { repo, id, on }),
    onSuccess: (state) => client.setQueryData(keys.agentBrowser(repo, id), state),
  });
}
