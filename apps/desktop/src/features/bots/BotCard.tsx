import { useMutation, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type BotConfig, type BotHealth, type BotsView } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ServiceConnect } from "../../shared/connect/Connect";
import { text, type Key } from "./copy";
import { listText, NAME, parseList, repoName, SLACK_APPS_URL, toggled, turnedOn } from "./model";
import styles from "./Bots.module.css";

type Props = {
  bot: BotConfig;
  health: BotHealth | undefined;
  manifest: string;
  repos: string[];
  current: string | null;
  busy: boolean;
  onChange: (bot: BotConfig) => void;
};

const PEOPLE: Record<BotConfig["kind"], Key> = { slack: "peopleSlack", github: "peopleGithub", linear: "peopleLinear" };

export function BotCard({ bot, health, manifest, repos, current, busy, onChange }: Props) {
  const t = useT(text);
  const ready = health?.ready ?? false;
  const [open, setOpen] = useState(false);
  const how = bot.kind === "slack" ? t("howSlack", { handle: health?.handle ?? "threadline" }) : bot.kind === "github" ? t("howGithub") : t("howLinear");
  const status = !ready ? t("needsSetup") : !bot.enabled ? t("off") : health?.connected ? t("connected") : (health?.detail ?? "");
  return (
    <div className={styles.block}>
      <div className={styles.row}>
        <span className={bot.enabled && ready ? `${styles.mark} ${styles.markOn}` : styles.mark} aria-hidden>
          {NAME[bot.kind].slice(0, 1)}
        </span>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{NAME[bot.kind]}</span>
          <span className={styles.rowMeta} title={health?.detail}>
            {ready ? `${health?.detail ?? ""} · ${how}` : (health?.detail ?? "")}
          </span>
        </span>
        <Badge tone={!ready ? "you" : bot.enabled && health?.connected ? "ok" : "neutral"}>{status}</Badge>
        <Button kind="ghost" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? t("close") : ready ? t("edit") : t("setUp")}
        </Button>
        <button
          role="switch"
          aria-checked={bot.enabled}
          aria-label={t("turnOn", { name: NAME[bot.kind] })}
          className={bot.enabled ? styles.switchOn : styles.switch}
          disabled={!ready || busy}
          onClick={() => onChange(bot.enabled ? { ...bot, enabled: false } : turnedOn(bot, health?.me ?? null, current))}
        />
      </div>
      {open && (
        <div className={styles.detail}>
          {bot.kind === "slack" && <SlackSetup ready={ready} manifest={manifest} />}
          {bot.kind === "linear" && <LinearSetup ready={ready} />}
          {bot.kind === "github" && !ready && (
            <>
              <p className={styles.help}>{t("ghSignIn")}</p>
              <ServiceConnect service="github" refresh={[keys.bots]} />
            </>
          )}
          {ready && <Permissions bot={bot} health={health} repos={repos} onChange={onChange} />}
        </div>
      )}
    </div>
  );
}

function Permissions({ bot, health, repos, onChange }: { bot: BotConfig; health: BotHealth | undefined; repos: string[]; onChange: (b: BotConfig) => void }) {
  const t = useT(text);
  const [people, setPeople] = useState(listText(bot.people));
  const [places, setPlaces] = useState(listText(bot.places));
  const me = health?.me ?? null;
  const all = [...bot.repos, ...repos.filter((r) => !bot.repos.includes(r))];
  return (
    <>
      <div className={styles.field}>
        <span>{t("repos")}</span>
        {all.length === 0 ? (
          <p className={styles.help}>{t("noRepos")}</p>
        ) : (
          <span className={styles.checks}>
            {all.map((r) => (
              <label key={r} className={styles.check} title={r}>
                <input type="checkbox" checked={bot.repos.includes(r)} onChange={() => onChange({ ...bot, repos: toggled(bot.repos, r) })} />
                {repoName(r)}
              </label>
            ))}
          </span>
        )}
        <p className={styles.help}>{bot.kind === "github" && health?.watching.length ? t("watching", { repos: health.watching.join(", ") }) : t("reposHelp")}</p>
      </div>
      <div className={styles.field}>
        <span>{t("who")}</span>
        <span className={styles.segment} role="radiogroup" aria-label={t("who")}>
          <button role="radio" aria-checked={!bot.anyone} className={!bot.anyone ? styles.segOn : styles.seg} onClick={() => onChange({ ...bot, anyone: false })}>
            {t("onlyThese")}
          </button>
          <button role="radio" aria-checked={bot.anyone} className={bot.anyone ? styles.segOn : styles.seg} onClick={() => onChange({ ...bot, anyone: true })}>
            {t("anyone")}
          </button>
        </span>
        {!bot.anyone && (
          <>
            <input
              className={styles.input}
              value={people}
              placeholder={t(PEOPLE[bot.kind])}
              aria-label={t(PEOPLE[bot.kind])}
              spellCheck={false}
              onChange={(e) => setPeople(e.target.value)}
              onBlur={() => onChange({ ...bot, people: parseList(people) })}
            />
            {me && !bot.people.includes(me) && (
              <span>
                <button
                  className={styles.textLink}
                  onClick={() => {
                    const next = [...parseList(people), me];
                    setPeople(listText(next));
                    onChange({ ...bot, people: next });
                  }}
                >
                  {t("addMe", { me })}
                </button>
              </span>
            )}
          </>
        )}
      </div>
      <div className={styles.field}>
        <span>{t("access")}</span>
        <span className={styles.segment} role="radiogroup" aria-label={t("access")}>
          <button role="radio" aria-checked={bot.access === "read_only"} className={bot.access === "read_only" ? styles.segOn : styles.seg} onClick={() => onChange({ ...bot, access: "read_only" })}>
            {t("readOnly")}
          </button>
          <button role="radio" aria-checked={bot.access === "build"} className={bot.access === "build" ? styles.segOn : styles.seg} onClick={() => onChange({ ...bot, access: "build" })}>
            {t("build")}
          </button>
        </span>
        <p className={styles.help}>{bot.access === "build" ? t("buildHelp") : t("readOnlyHelp")}</p>
      </div>
      <div className={styles.field}>
        <span>{t("replyLanguage")}</span>
        <span className={styles.segment} role="radiogroup" aria-label={t("replyLanguage")}>
          {(["en", "ko"] as const).map((l) => (
            <button key={l} role="radio" aria-checked={bot.language === l} className={bot.language === l ? styles.segOn : styles.seg} onClick={() => onChange({ ...bot, language: l })}>
              {l === "en" ? "English" : "한국어"}
            </button>
          ))}
        </span>
        <p className={styles.help}>{t("replyLanguageHelp")}</p>
      </div>
      {bot.kind !== "github" && (
        <label className={styles.field}>
          <span>{bot.kind === "slack" ? t("placesSlack") : t("placesLinear")}</span>
          <input
            className={styles.input}
            value={places}
            placeholder={bot.kind === "slack" ? "#shop-dev, #support" : "SHOP"}
            spellCheck={false}
            onChange={(e) => setPlaces(e.target.value)}
            onBlur={() => onChange({ ...bot, places: parseList(places) })}
          />
          <span className={styles.help}>{t("placesHelp")}</span>
        </label>
      )}
    </>
  );
}

function useConnect(kind: BotConfig["kind"], done: () => void) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (fields: Record<string, string>) => call("bots.connect", { kind, fields }),
    onSuccess: (view: BotsView) => {
      client.setQueryData(keys.bots, view);
      done();
    },
  });
}

function SlackSetup({ ready, manifest }: { ready: boolean; manifest: string }) {
  const t = useT(text);
  const [editing, setEditing] = useState(!ready);
  const [bot, setBot] = useState("");
  const [app, setApp] = useState("");
  const [copied, setCopied] = useState(false);
  const connect = useConnect("slack", () => {
    setBot("");
    setApp("");
    setEditing(false);
  });
  if (!editing) {
    return (
      <span className={styles.stepActions}>
        <Button onClick={() => setEditing(true)}>{t("replaceTokens")}</Button>
        <Button kind="ghost" disabled={connect.isPending} onClick={() => connect.mutate({ bot_token: "", app_token: "" })}>
          {t("removeTokens")}
        </Button>
      </span>
    );
  }
  return (
    <form
      className={styles.form}
      onSubmit={(e) => {
        e.preventDefault();
        connect.mutate({ bot_token: bot, app_token: app });
      }}
    >
      <ol className={styles.steps}>
        <li>
          {t("slackStep1")}
          <span className={styles.stepActions}>
            <Button icon={<Icon name={copied ? "check" : "docs"} size={13} />} onClick={() => void navigator.clipboard.writeText(manifest).then(() => setCopied(true))}>
              {copied ? t("copied") : t("copyManifest")}
            </Button>
            <Button kind="ghost" onClick={() => void openUrl(SLACK_APPS_URL)}>
              {t("openSlack")}
            </Button>
          </span>
        </li>
        <li>
          {t("slackStep2")}
          <input className={styles.input} type="password" autoComplete="off" spellCheck={false} placeholder="xoxb-…" aria-label={t("botToken")} value={bot} onChange={(e) => setBot(e.target.value)} />
        </li>
        <li>
          {t("slackStep3")}
          <input className={styles.input} type="password" autoComplete="off" spellCheck={false} placeholder="xapp-…" aria-label={t("appToken")} value={app} onChange={(e) => setApp(e.target.value)} />
        </li>
      </ol>
      {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
      <span className={styles.formFoot}>
        <span className={styles.help}>{t("keychain")}</span>
        {ready && (
          <Button kind="ghost" onClick={() => setEditing(false)}>
            {t("close")}
          </Button>
        )}
        <Button type="submit" kind="primary" disabled={connect.isPending || !bot.trim() || !app.trim()}>
          {connect.isPending ? t("checking") : t("save")}
        </Button>
      </span>
    </form>
  );
}

function LinearSetup({ ready }: { ready: boolean }) {
  const t = useT(text);
  const [key, setKey] = useState("");
  const connect = useConnect("linear", () => setKey(""));
  if (ready) {
    return (
      <span className={styles.stepActions}>
        <span className={styles.help}>{t("linearShared")}</span>
        <Button kind="ghost" disabled={connect.isPending} onClick={() => connect.mutate({ key: "" })}>
          {t("removeKey")}
        </Button>
      </span>
    );
  }
  return (
    <ServiceConnect
      service="linear"
      refresh={[keys.bots]}
      paste={(close) => (
        <form
          className={styles.form}
          onSubmit={(e) => {
            e.preventDefault();
            connect.mutate({ key }, { onSuccess: close });
          }}
        >
          <label className={styles.field}>
            <span>{t("linearKey")}</span>
            <input className={styles.input} type="password" autoComplete="off" spellCheck={false} placeholder="lin_api_…" value={key} onChange={(e) => setKey(e.target.value)} />
            <span className={styles.help}>{t("linearShared")}</span>
          </label>
          {connect.error && <Notice onDismiss={() => connect.reset()}>{connect.error.message}</Notice>}
          <span className={styles.formFoot}>
            <span className={styles.help}>{t("keychain")}</span>
            <Button type="submit" kind="primary" disabled={connect.isPending || !key.trim()}>
              {connect.isPending ? t("checking") : t("save")}
            </Button>
          </span>
        </form>
      )}
    />
  );
}
