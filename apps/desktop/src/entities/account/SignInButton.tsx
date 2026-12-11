import { useQuery, useQueryClient } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { Notice } from "../../shared/Notice";
import { accountsOf, useAccountActions, useAccounts } from "./accounts";
import { SignInSheet } from "./SignInSheet";

const text: Dict<"signIn"> = {
  en: { signIn: "Sign in" },
  ko: { signIn: "로그인" },
};

/** Runs the agent's own sign-in for the account it uses, in a terminal inside the app. Nothing shows for an agent without one. */
export function SignInButton({ agent, primary }: { agent: string; primary?: boolean }) {
  const t = useT(text);
  const accounts = useAccounts();
  const actions = useAccountActions();
  const detect = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const mine = accountsOf(accounts.data, agent);
  const account = mine.find((a) => a.default) ?? mine[0];
  if (!account) return null;
  const label = detect.data?.find((d) => d.agent === agent)?.label ?? agent;
  return (
    <>
      <Button kind={primary ? "primary" : "secondary"} onClick={() => setOpen(true)}>
        {t("signIn")}
      </Button>
      {open && (
        <SignInSheet
          account={account}
          agentLabel={label}
          onTerminalApp={() => {
            setOpen(false);
            actions.signIn.mutate(account);
          }}
          onClose={() => {
            setOpen(false);
            void client.invalidateQueries({ queryKey: keys.accounts });
            void client.invalidateQueries({ queryKey: keys.usage });
          }}
        />
      )}
      {actions.signIn.error && <Notice onDismiss={() => actions.signIn.reset()}>{actions.signIn.error.message}</Notice>}
    </>
  );
}
