import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type LinearView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useId, useState } from "react";
import { ServiceConnect, useConnections } from "../../shared/connect/Connect";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Issues.module.css";
import { text } from "./text";

const KEYS_PAGE = "https://linear.app/settings/account/security";

/** Linear isn't connected, or the saved key stopped working: the steps to get a key, and the field that takes it. */
export function ConnectCard({ repo, revoked, onConnected }: { repo: string; revoked: boolean; onConnected: (view: LinearView) => void }) {
  const t = useT(text);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = useId();
  const connections = useConnections();
  const browser = !revoked && (!connections.data || connections.data.some((c) => c.service === "linear"));
  const connect = () => {
    setBusy(true);
    setError(null);
    call("linear.connect", { repo, key }).then(
      (view) => {
        setKey("");
        onConnected(view);
      },
      (e: Error) => setError(e.message),
    ).finally(() => setBusy(false));
  };
  return (
    <div className={styles.cardPage}>
      <StateCard icon="issue" tone={revoked ? "you" : "neutral"} title={revoked ? t("revokedTitle") : t("connectTitle")}>
        <p>{revoked ? t("revokedBody") : t("connectBody")}</p>
        <ol className={styles.steps}>
          <li>{t("step1")}</li>
          <li>{t("step2")}</li>
          <li>{t("step3")}</li>
        </ol>
        <Button kind="secondary" onClick={() => void openUrl(KEYS_PAGE)}>
          <Icon name="popOut" size={14} />
          {t("openLinear")}
        </Button>
        <form
          className={styles.keyForm}
          onSubmit={(e) => {
            e.preventDefault();
            if (key.trim() && !busy) connect();
          }}
        >
          <label className={styles.keyLabel} htmlFor={id}>
            {t("keyLabel")}
          </label>
          <span className={styles.keyRow}>
            <input id={id} className={styles.input} type="password" autoComplete="off" spellCheck={false} placeholder={t("keyPlaceholder")} value={key} onChange={(e) => setKey(e.target.value)} />
            <Button type="submit" kind="primary" disabled={busy || !key.trim()}>
              {busy ? t("checking") : t("connect")}
            </Button>
          </span>
          <span className={styles.help}>{t("keyHelp")}</span>
          {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
        </form>
        {browser && (
          <div className={styles.signIn}>
            <ServiceConnect service="linear" title={t("orSignIn")} refresh={[keys.linear(repo)]} />
          </div>
        )}
      </StateCard>
    </div>
  );
}

/** Which teams a repository shows: asked once after connecting, and again from the ⋯ menu. */
export function TeamsCard({ view, onPick, busy }: { view: LinearView; onPick: (teams: string[]) => void; busy: boolean }) {
  const t = useT(text);
  const [on, setOn] = useState<string[]>(view.picked);
  return (
    <div className={styles.cardPage}>
      <StateCard icon="issue" title={t("teamsTitle")} actions={<Button kind="primary" disabled={busy || on.length === 0} onClick={() => onPick(on)}>{t("teamsSave")}</Button>}>
        <p>{view.teams.length ? t("teamsBody") : t("teamsNone")}</p>
        <div className={styles.teamList} role="group" aria-label={t("teamsEdit")}>
          {view.teams.map((team) => (
            <label key={team.id} className={styles.teamRow}>
              <input type="checkbox" checked={on.includes(team.id)} onChange={(e) => setOn(e.target.checked ? [...on, team.id] : on.filter((x) => x !== team.id))} />
              <span className={styles.teamKey}>{team.key}</span>
              <span className={styles.teamName}>{team.name}</span>
            </label>
          ))}
        </div>
      </StateCard>
    </div>
  );
}
