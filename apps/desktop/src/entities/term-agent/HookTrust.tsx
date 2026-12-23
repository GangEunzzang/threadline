import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { keys } from "../../shared/queryKeys";
import { useT, type Dict } from "../../shared/i18n";

const text: Dict<"trust" | "trusting"> = {
  en: { trust: "Trust in Codex", trusting: "Asking Codex…" },
  ko: { trust: "Codex에서 신뢰", trusting: "Codex에 요청 중…" },
};

/**
 * Codex runs a hook only once its trust is on record, and asks about it only in its full-screen terminal. The button has
 * Codex record Threadline's own hooks as trusted; nothing is trusted before the person presses it.
 */
export function useHookTrust(kind: "primary" | "secondary" = "primary") {
  const t = useT(text);
  const client = useQueryClient();
  const trust = useMutation({
    mutationFn: () => call("agent_hooks.trust"),
    onSuccess: (v) => {
      client.setQueryData(keys.agentHooks, v);
      void client.invalidateQueries({ queryKey: ["collecting"] });
    },
  });
  const button = (
    <Button kind={kind} disabled={trust.isPending} onClick={() => trust.mutate()}>
      {t(trust.isPending ? "trusting" : "trust")}
    </Button>
  );
  return { button, error: trust.error, reset: trust.reset };
}
