import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type HubAgent, type HubChangeInput, type HubServer, type HubSkill, type RepoInfo, type ToolsHub } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { AddServerDialog, ChangeDialog } from "./ServerDialogs";
import { ExportDialog, InstallSkillDialog } from "./SkillDialogs";
import { text } from "./copy";
import { cellChange, columns, serverLine, skillGroups } from "./model";
import styles from "./AgentTools.module.css";

type Tab = "servers" | "skills";
const UNDO_FRESH_MS = 15 * 60_000;

export const hubKey = (repo: string) => ["tools-hub", repo];

function agentName(agents: HubAgent[], id: string) {
  return agents.find((a) => a.id === id)?.name ?? id;
}

function ServerMatrix({ hub, onCell }: { hub: ToolsHub; onCell: (s: HubServer, a: HubAgent) => void }) {
  const t = useT(text);
  const cols = columns(hub.agents);
  return (
    <div className={styles.tableWrap}>
      <table className={styles.matrix}>
        <thead>
          <tr>
            <th className={styles.nameHead} scope="col">
              {t("server")}
            </th>
            {cols.map((a) => (
              <th key={a.id} scope="col" className={styles.agentHead} title={a.error ?? a.config}>
                <span className={styles.agentName}>{a.name}</span>
                {a.error && <span className={styles.warnDot} aria-label={t("unreadable", { name: a.name })} />}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {hub.servers.map((s) => (
            <tr key={`${s.scope}:${s.name}`}>
              <th scope="row" className={styles.nameCell}>
                <span className={styles.serverName}>
                  {s.name}
                  {s.scope === "project" && <span className={styles.tag}>{t("project")}</span>}
                  {s.ours && <span className={styles.tag}>{t("ours")}</span>}
                </span>
                <span className={styles.serverLine}>
                  <span className={styles.serverCmd} title={serverLine(s)}>
                    {serverLine(s)}
                  </span>
                  {s.secrets.length > 0 && (
                    <span className={styles.meta}>
                      <Icon name="lock" size={12} />
                      {t("keychainNote", { n: s.secrets.length })}
                    </span>
                  )}
                  {s.differs && <span className={styles.meta}>{t("differs")}</span>}
                </span>
              </th>
              {cols.map((a) => {
                const has = s.agents.includes(a.id);
                const change = a.error ? null : cellChange(s, a);
                return (
                  <td key={a.id} className={styles.cell}>
                    {change ? (
                      <button className={has ? styles.on : styles.off} aria-label={has ? t("has", { server: s.name, agent: a.name }) : t("hasNot", { server: s.name, agent: a.name })} title={has ? t("removeFrom", { agent: a.name }) : t("addTo", { agent: a.name })} onClick={() => onCell(s, a)}>
                        {has ? (
                          <Icon name="check" size={14} />
                        ) : (
                          <>
                            <span className={styles.dashMark}>–</span>
                            <span className={styles.plusIcon}>
                              <Icon name="plus" size={14} />
                            </span>
                          </>
                        )}
                      </button>
                    ) : has ? (
                      <span className={styles.fixed} aria-label={a.name}>
                        <Icon name="check" size={14} />
                      </span>
                    ) : (
                      <span className={styles.dash} aria-hidden="true">
                        –
                      </span>
                    )}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function SkillList({ hub, selected, toggle }: { hub: ToolsHub; selected: Set<string>; toggle: (path: string) => void }) {
  const t = useT(text);
  return (
    <div className={styles.groups}>
      {skillGroups(hub.skills).map((g) => (
        <section key={g.key} className={styles.group} aria-label={`${agentName(hub.agents, g.agent)} · ${g.scope === "project" ? t("repo") : t("yours")}`}>
          <h3 className={styles.groupTitle}>
            {agentName(hub.agents, g.agent)} · {g.scope === "project" ? t("repo") : t("yours")}
            <span className={styles.count}>{g.skills.length}</span>
          </h3>
          <div className={styles.card}>
            {g.skills.map((s: HubSkill) => (
              <label key={s.path} className={styles.skillRow}>
                <input type="checkbox" className={styles.box} checked={selected.has(s.path)} onChange={() => toggle(s.path)} aria-label={t("select", { name: s.name })} />
                <span className={styles.skillText}>
                  <span className={styles.skillName}>{s.name}</span>
                  {s.description && (
                    <span className={styles.skillDesc} title={s.description}>
                      {s.description}
                    </span>
                  )}
                </span>
                <span className={styles.skillMeta}>{s.files === 1 ? t("file") : t("files", { n: s.files })}</span>
                <span className={styles.skillMeta}>{s.scripts === 1 ? t("script") : s.scripts > 1 ? t("scripts", { n: s.scripts }) : ""}</span>
              </label>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

type Pending = { change: HubChangeInput; title: string; body?: string };

export function AgentToolsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = hubKey(repo.path);
  const hub = useQuery({ queryKey: key, queryFn: () => call("tools_hub.get", { repo: repo.path }) });
  const [tab, setTab] = useState<Tab>("servers");
  const [adding, setAdding] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const [installing, setInstalling] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [note, setNote] = useState<string | null>(null);
  const set = (view: ToolsHub) => client.setQueryData(key, view);
  const undo = useMutation({ mutationFn: () => call("tools_hub.undo", { repo: repo.path }), onSuccess: (v) => (set(v), setNote(t("undone"))) });
  const v = hub.data;
  const toggle = (path: string) =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });

  const onCell = (s: HubServer, a: HubAgent) => {
    const c = cellChange(s, a);
    if (!c || !v) return;
    if (c.remove) setPending({ change: { name: s.name, agents: [a.id], remove: true, args: [], env: [] }, title: t("removeTitle", { name: s.name, agent: a.name }) });
    else setPending({ change: { name: s.name, agents: [a.id], remove: false, copy_from: c.copyFrom, args: [], env: [] }, title: t("copyTitle", { name: s.name, agent: a.name }), body: t("copyBody", { from: agentName(v.agents, c.copyFrom ?? "") }) });
  };

  const primary =
    tab === "servers" ? (
      <Button kind="primary" disabled={!v} onClick={() => setAdding(true)}>
        <Icon name="plus" size={14} />
        {t("addServer")}
      </Button>
    ) : (
      <Button kind="primary" disabled={!v} onClick={() => setInstalling(true)}>
        <Icon name="plus" size={14} />
        {t("installSkill")}
      </Button>
    );
  const fresh = v?.undo && hub.dataUpdatedAt - v.undo.at_ms < UNDO_FRESH_MS ? v.undo : null;
  const found = v ? columns(v.agents) : [];

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("settings"), to: { name: "settings" } }, { label: t("title") }]} right={primary} />
      <div className={styles.page}>
        <p className={styles.intro}>{t("intro")}</p>
        <div className={styles.tabs}>
        <div className={styles.segment} role="tablist" aria-label={t("title")}>
          {(["servers", "skills"] as Tab[]).map((k) => (
            <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? styles.segOn : styles.seg} onClick={() => setTab(k)}>
              {t(k)}
              {v && <span className={styles.count}>{k === "servers" ? v.servers.length : v.skills.length}</span>}
            </button>
          ))}
        </div>
        </div>
        {undo.error && <Notice onDismiss={() => undo.reset()}>{undo.error.message}</Notice>}
        {note && (
          <Notice tone="info" onDismiss={() => setNote(null)}>
            {note}
          </Notice>
        )}
        {fresh && !note && (
          <Notice
            tone="info"
            action={
              <Button kind="ghost" disabled={undo.isPending} onClick={() => undo.mutate()}>
                <Icon name="undo" size={14} />
                {t("undo")}
              </Button>
            }
          >
            {fresh.label}
          </Notice>
        )}
        {!v ? (
          hub.error ? (
            <StateCard icon="alert" tone="bad" title={t("loadFailed")} actions={<Button onClick={() => void hub.refetch()}>{t("retry")}</Button>}>
              {hub.error.message}
            </StateCard>
          ) : (
            <div className={styles.skeleton} role="status" aria-label={t("loading")}>
              <span />
              <span />
              <span />
            </div>
          )
        ) : tab === "servers" ? (
          found.length === 0 ? (
            <StateCard icon="agents" title={t("noAgents")} size="inline">
              {t("noAgentsHelp")}
            </StateCard>
          ) : v.servers.length === 0 ? (
            <StateCard icon="box" title={t("noServers")} size="inline" actions={<Button onClick={() => setAdding(true)}>{t("addServer")}</Button>}>
              {t("noServersHelp")}
            </StateCard>
          ) : (
            <>
              <ServerMatrix hub={v} onCell={onCell} />
              <p className={styles.help}>{t("matrixHelp")}</p>
            </>
          )
        ) : (
          <>
            <p className={styles.help}>{t("skillsIntro")}</p>
            {selected.size > 0 && (
              <div className={styles.selectionBar}>
                <span>{t("selected", { n: selected.size })}</span>
                <span className={styles.grow} />
                <Button kind="ghost" onClick={() => setSelected(new Set())}>
                  {t("clear")}
                </Button>
                <Button onClick={() => setExporting(true)}>{t("export")}</Button>
              </div>
            )}
            {v.skills.length === 0 ? (
              <StateCard icon="box" title={t("noSkills")} size="inline" actions={<Button onClick={() => setInstalling(true)}>{t("installSkill")}</Button>}>
                {t("noSkillsHelp")}
              </StateCard>
            ) : (
              <SkillList hub={v} selected={selected} toggle={toggle} />
            )}
          </>
        )}
      </div>
      {v && adding && <AddServerDialog hub={v} repo={repo.path} onDone={(next) => (next && set(next), setAdding(false), setNote(null))} />}
      {v && pending && <ChangeDialog hub={v} repo={repo.path} {...pending} onDone={(next) => (next && set(next), setPending(null), setNote(null))} />}
      {v && installing && <InstallSkillDialog hub={v} repo={repo.path} onDone={(next) => (next && set(next), setInstalling(false), setNote(null))} />}
      {v && exporting && <ExportDialog hub={v} paths={[...selected]} onDone={(saved) => (setExporting(false), saved && (setNote(t("exported", { path: saved })), setSelected(new Set())))} />}
    </>
  );
}
