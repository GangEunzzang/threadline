import { call, type CheckoutView } from "@threadline/api-client";
import { useCallback, useState } from "react";

/** Ask before a run when the checkout is behind, unless the person already chose to run anyway at this point. */
export function shouldAsk(view: CheckoutView | null, ranAnywayAt: string | null): boolean {
  if (!view || view.behind === 0 || !view.against) return false;
  return ranAnywayAt !== `${view.against}:${view.behind}`;
}

/** Wraps a run so it first checks the checkout; a failed check never blocks the run. */
export function useCheckoutGate(repo: string) {
  const [asking, setAsking] = useState<{ view: CheckoutView; go: () => void } | null>(null);
  const [checking, setChecking] = useState(false);
  const [ranAnywayAt, setRanAnywayAt] = useState<string | null>(null);
  const gate = useCallback(
    async (go: () => void) => {
      setChecking(true);
      const view = await call("map.checkout", { repo }).catch(() => null);
      setChecking(false);
      if (view && shouldAsk(view, ranAnywayAt)) setAsking({ view, go });
      else go();
    },
    [repo, ranAnywayAt],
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
  return { gate, asking: asking?.view ?? null, checking, runAnyway, updated, dismiss: () => setAsking(null) };
}
