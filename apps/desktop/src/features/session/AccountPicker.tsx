import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { accountName, accountState, accountsOf, nextAccount, useAccountLine, useAccounts } from "../../entities/account";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { resetTime } from "../../shared/time";
import styles from "./AccountPicker.module.css";

const text: Dict<"title" | "chip" | "manage" | "label"> = {
  en: { title: "{agent} account for this feature", chip: "{name}", manage: "Manage accounts…", label: "{agent} account: {name}" },
  ko: { title: "이 기능의 {agent} 계정", chip: "{name}", manage: "계정 관리…", label: "{agent} 계정: {name}" },
};

/** Which of the agent's accounts this feature runs on. Shown once the agent has more than one. */
export function AccountPicker({ repo, feature, agent, agentLabel }: { repo: string; feature: FeatureView; agent: string; agentLabel: string }) {
  const t = useT(text);
  const line = useAccountLine();
  const accounts = useAccounts();
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const pick = useMutation({
    mutationFn: (account: string) => call("feature.account", { repo, id: feature.id, agent, account }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, feature.id), view),
  });

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const view = accounts.data;
  const mine = accountsOf(view, agent);
  if (mine.length < 2) return null;
  const all = view?.accounts ?? [];
  const current = nextAccount(view, feature, agent);
  const currentName = current ? accountName(current, agentLabel, all) : agentLabel;

  return (
    <div className={styles.wrap} ref={wrap}>
      <button
        type="button"
        className={styles.chip}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t("label", { agent: agentLabel, name: currentName })}
        title={currentName}
        onClick={() => setOpen(!open)}
        disabled={pick.isPending}
      >
        <Icon name="agents" size={11} />
        <span className={styles.chipText}>{t("chip", { agent: agentLabel, name: currentName })}</span>
        <Icon name="down" size={11} />
      </button>
      {open && (
        <div className={styles.menu} role="menu" aria-label={t("title", { agent: agentLabel })}>
          <span className={styles.head}>{t("title", { agent: agentLabel })}</span>
          {mine.map((a) => {
            const state = accountState(a);
            const off = state === "signed_out" || state === "pending";
            const chosen = a.id === current?.id;
            return (
              <button
                key={a.id}
                role="menuitemradio"
                aria-checked={chosen}
                className={`${styles.item} ${chosen ? styles.itemOn : ""} ${off ? styles.itemOff : ""}`}
                onClick={() => {
                  setOpen(false);
                  if (off) go({ name: "settings", at: "accounts" });
                  else if (!chosen) pick.mutate(a.id);
                }}
              >
                <span className={styles.itemText}>
                  <span className={styles.itemName}>{accountName(a, agentLabel, all)}</span>
                  <span className={styles.itemMeta}>{line(a)}</span>
                </span>
                {chosen && <Icon name="check" size={12} />}
                {!chosen && state === "limit" && a.blocked_until != null && <span className={styles.reset}>{resetTime(a.blocked_until)}</span>}
              </button>
            );
          })}
          <span className={styles.sep} />
          <button role="menuitem" className={styles.item} onClick={() => (setOpen(false), go({ name: "settings", at: "accounts" }))}>
            {t("manage")}
          </button>
        </div>
      )}
    </div>
  );
}
