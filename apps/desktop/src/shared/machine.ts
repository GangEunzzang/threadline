import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type MachinePrefs } from "@threadline/api-client";

const KEY = ["machine"] as const;

/** This Mac's settings and whether it is being kept awake; polled so the indicator follows agent runs. */
export function useMachine(enabled = true) {
  return useQuery({ queryKey: KEY, queryFn: () => call("machine.get"), refetchInterval: 5_000, enabled });
}

export function useSetMachine() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (prefs: MachinePrefs) => call("machine.set", { prefs }),
    onSuccess: (view) => {
      client.setQueryData(KEY, view);
      void client.invalidateQueries({ queryKey: ["agent-tools"] });
    },
  });
}
