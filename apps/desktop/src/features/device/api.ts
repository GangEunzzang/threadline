import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DeviceCmd, type DeviceInput, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

/** The feature's device as its pane shows it; asking looks for devices on this Mac, and keeps looking while the pane is open. */
export function useDevice(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: keys.device(repo, id),
    queryFn: () => call("device.get", { repo, id, look: true }),
    refetchInterval: (q) => (q.state.data?.agent_active ? 2500 : 5000),
  });
}

/** Whether an agent is driving the feature's device right now, without looking for devices. */
export function useDeviceDriven(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: [...keys.device(repo, id), "driven"],
    queryFn: () => call("device.get", { repo, id }),
    refetchInterval: (q) => (q.state.data?.agent_active ? 3000 : false),
    select: (s) => s.agent_active,
  });
}

/** A command from the person in the pane: attach, a button, open a URL, a screenshot. */
export function useDeviceRun(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (cmd: DeviceCmd) => call("device.run", { repo, id, cmd, you: true }),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.device(repo, id) }),
  });
}

export function useDeviceControl(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (you: boolean) => call("device.control", { repo, id, you }),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.device(repo, id) }),
  });
}

export function sendInput(repo: string, id: FeatureId, input: DeviceInput) {
  return call("device.input", { repo, id, input });
}

export function nextFrame(repo: string, id: FeatureId, after: number) {
  return call("device.frame", { repo, id, after });
}
