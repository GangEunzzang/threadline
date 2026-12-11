import { useQueryClient } from "@tanstack/react-query";
import { call, type CheckoutView, type ReadySettings } from "@threadline/api-client";
import { useCallback, useState } from "react";
import { useReadySettings } from "../../entities/blocker";

/** Ask before a run when the checkout is behind, unless the person already chose to run anyway at this point. */
export function shouldAsk(view: CheckoutView | null, ranAnywayAt: string | null): boolean {
  if (!view || view.behind === 0 || !view.against) return false;
  return ranAnywayAt !== `${view.against}:${view.behind}`;
}

/** With **Fix the Mac without asking** on, a clean checkout that is behind moves to the latest code with no card. */
export function catchesUp(view: CheckoutView | null, settings: ReadySettings | undefined): boolean {
  if (!view || view.behind === 0 || !view.against || view.dirty) return false;
  return settings?.fix_without_asking ?? true;
}

/** Wraps a run so it first checks the checkout; a failed check never blocks the run. */
export function useCheckoutGate(repo: string) {
  const client = useQueryClient();
  const settings = useReadySettings(repo).data;
  const [asking, setAsking] = useState<{ view: CheckoutView; go: () => void; error: string | null } | null>(null);
  const [checking, setChecking] = useState(false);
  const [ranAnywayAt, setRanAnywayAt] = useState<string | null>(null);
  const gate = useCallback(
    async (go: () => void) => {
      setChecking(true);
      const view = await call("map.checkout", { repo }).catch(() => null);
      let error: string | null = null;
      let now = view;
      if (view && catchesUp(view, settings)) {
        try {
          now = await call("map.update_checkout", { repo, auto: true });
        } catch (e) {
          error = e instanceof Error ? e.message : String(e);
        }
        void client.invalidateQueries({ queryKey: ["map", repo] });
      }
      setChecking(false);
      if (now && (error || shouldAsk(now, ranAnywayAt))) setAsking({ view: now, go, error });
      else go();
    },
    [repo, ranAnywayAt, settings, client],
  );
  const runAnyway = () => {
    if (!asking) return;
    setRanAnywayAt(`${asking.view.against}:${asking.view.behind}`);
    asking.go();
    setAsking(null);
  };
  const updated = () => {
    asking?.go();
    setAsking(null);
  };
  return { gate, asking: asking?.view ?? null, error: asking?.error ?? null, checking, runAnyway, updated, dismiss: () => setAsking(null) };
}
