import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AccountPrefs, type AccountsView, type AccountView, type FeatureView, type LimitWindow } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

const FIVE_MIN = 5 * 60 * 1000;
const WAITING = 2000;

/** Every agent account. While one waits for its sign-in, the list is asked again every two seconds. */
export function useAccounts() {
  return useQuery({
    queryKey: keys.accounts,
    queryFn: () => call("accounts.list", {}),
    refetchInterval: (q) => (q.state.data?.accounts.some((a) => a.pending) ? WAITING : FIVE_MIN),
    staleTime: 30_000,
  });
}

export function useAccountActions() {
  const client = useQueryClient();
  const put = (view: AccountsView) => {
    client.setQueryData(keys.accounts, view);
    void client.invalidateQueries({ queryKey: keys.usage });
  };
  const refetch = () => void client.invalidateQueries({ queryKey: keys.accounts });
  return {
    add: useMutation({ mutationFn: (agent: string) => call("accounts.add", { agent }), onSuccess: refetch }),
    signIn: useMutation({ mutationFn: (a: AccountView) => call("accounts.sign_in", { agent: a.agent, id: a.id }), onSuccess: refetch }),
    remove: useMutation({ mutationFn: (a: AccountView) => call("accounts.remove", { agent: a.agent, id: a.id }), onSuccess: put }),
    order: useMutation({ mutationFn: (p: { agent: string; ids: string[] }) => call("accounts.order", p), onSuccess: put }),
    setDefault: useMutation({ mutationFn: (a: AccountView) => call("accounts.default", { agent: a.agent, id: a.id }), onSuccess: put }),
    prefs: useMutation({ mutationFn: (prefs: AccountPrefs) => call("accounts.prefs", { prefs }), onSuccess: put }),
  };
}

export function accountsOf(view: AccountsView | undefined, agent: string): AccountView[] {
  return (view?.accounts ?? []).filter((a) => a.agent === agent);
}

export type AccountState = "in_use" | "ready" | "limit" | "signed_out" | "pending";

export function accountState(a: AccountView): AccountState {
  if (a.pending) return "pending";
  const status = a.usage?.status;
  if (status === "signed_out" || status === "expired" || status === "keychain_denied") return "signed_out";
  if (a.blocked_until != null || !a.ready) return "limit";
  return a.default ? "in_use" : "ready";
}

/** The window closest to its limit among the five-hour and plan-wide weekly ones; that's the one that stops runs first. */
export function binding(a: AccountView): LimitWindow | undefined {
  const windows = (a.usage?.status === "ok" ? a.usage.windows : []).filter((w) => !w.scope && (w.kind === "five_hour" || w.kind === "weekly"));
  return windows.reduce<LimitWindow | undefined>((worst, w) => (!worst || w.used_percent > worst.used_percent ? w : worst), undefined);
}

/** How the account is named: its email, else the agent and its place in the list. */
export function accountName(a: AccountView, agentLabel: string, all: AccountView[]): string {
  if (a.email) return a.email;
  const place = all.filter((x) => x.agent === a.agent).findIndex((x) => x.id === a.id);
  return place <= 0 ? agentLabel : `${agentLabel} ${place + 1}`;
}

/** The account a feature's next run of `agent` uses: its pick or the default, or the next ready one when that's at its limit. */
export function nextAccount(view: AccountsView | undefined, feature: Pick<FeatureView, "accounts">, agent: string): AccountView | undefined {
  const mine = accountsOf(view, agent);
  const picked = feature.accounts.find((p) => p.agent === agent)?.account;
  const wanted = mine.find((a) => a.id === picked) ?? mine.find((a) => a.default) ?? mine[0];
  if (!wanted || wanted.ready || !view?.prefs.auto_switch) return wanted;
  return mine.find((a) => a.ready) ?? wanted;
}

/** Moves one id to another's place, for dragging rows. */
export function moved(ids: string[], from: string, to: string): string[] {
  const rest = ids.filter((id) => id !== from);
  const at = rest.indexOf(to);
  if (at < 0 || from === to) return ids;
  const target = ids.indexOf(from) < ids.indexOf(to) ? at + 1 : at;
  return [...rest.slice(0, target), from, ...rest.slice(target)];
}
