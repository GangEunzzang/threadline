import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AgentTool, type RepoInfo, type UserTools } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useMachine, useSetMachine } from "../../shared/machine";
import { Notice } from "../../shared/Notice";
import own from "./AgentTools.module.css";
import styles from "./Settings.module.css";

const SHOWN = 6;

const text: Dict<
  | "title" | "mode" | "tools" | "all" | "off" | "toolsMeta" | "allMeta" | "offMeta" | "leftOut" | "hooks" | "plugins" | "rules"
  | "servers" | "skills" | "noServers" | "noSkills" | "yours" | "repo" | "showAll" | "showLess" | "mcpNote" | "loading" | "failed"
  | "allowedTitle" | "noAllowed" | "remove" | "pluginList" | "codex" | "codexMeta" | "upFront" | "upFrontMeta" | "allowAll" | "allowAllLabel" | "allAllowed" | "allAllowedLabel"
> = {
  en: {
    title: "What agents can use",
    mode: "Your Claude Code setup",
    tools: "Tools only",
    all: "Everything",
    off: "Off",
    toolsMeta: "Your MCP servers, skills, subagents and commands from ~/.claude. Your hooks, plugins and permission rules stay out, so Threadline’s permissions decide.",
    allMeta: "All of ~/.claude, including hooks, plugins and permission rules. Your hooks can change what the agent replies.",
    offMeta: "Only this repository’s .claude settings.",
    leftOut: "Left out: {list}",
    hooks: "{n} hooks",
    plugins: "{n} plugins",
    rules: "{n} permission rules",
    servers: "MCP servers · {n}",
    skills: "Skills · {n}",
    noServers: "No MCP servers.",
    noSkills: "No skills.",
    yours: "Yours",
    repo: "Repository",
    showAll: "Show all {n}",
    showLess: "Show less",
    mcpNote: "The agent asks before it first uses a tool. Allow it from the chat, or allow a whole server here.",
    loading: "Reading your setup…",
    failed: "Couldn’t read what agents can use.",
    allowedTitle: "Always allowed in {name}",
    noAllowed: "Nothing yet. Tools you allow for good from the chat show here.",
    remove: "Remove",
    pluginList: "Plugins: {list}",
    codex: "Your Codex setup",
    codexMeta: "Codex uses ~/.codex as it is, with its MCP servers, skills and AGENTS.md. Its sandbox lets it write only in the feature’s folder, and reach the network only with Can run commands on or once you allow it from the chat.",
    upFront: "Allow all my MCP servers without asking",
    upFrontMeta: "Every tool of the servers in ~/.claude.json, on every repository. Read-only runs still can't use them.",
    allowAll: "Allow all",
    allowAllLabel: "Always allow all {name} tools in this repository",
    allAllowed: "Allowed",
    allAllowedLabel: "Stop always allowing {name} tools",
  },
  ko: {
    title: "에이전트가 쓸 수 있는 것",
    mode: "내 Claude Code 설정",
    tools: "도구만",
    all: "전부",
    off: "끄기",
    toolsMeta: "~/.claude의 MCP 서버·스킬·서브에이전트·명령을 써요. 훅·플러그인·권한 규칙은 빼서 Threadline 권한을 따라요.",
    allMeta: "훅·플러그인·권한 규칙까지 ~/.claude 전부를 써요. 훅이 에이전트 답을 바꿀 수 있어요.",
    offMeta: "이 저장소의 .claude 설정만 써요.",
    leftOut: "빠진 것: {list}",
    hooks: "훅 {n}개",
    plugins: "플러그인 {n}개",
    rules: "권한 규칙 {n}개",
    servers: "MCP 서버 · {n}",
    skills: "스킬 · {n}",
    noServers: "MCP 서버가 없어요.",
    noSkills: "스킬이 없어요.",
    yours: "내 설정",
    repo: "저장소",
    showAll: "{n}개 모두 보기",
    showLess: "접기",
    mcpNote: "에이전트가 도구를 처음 쓸 때는 허용이 필요해요. 대화에서 허용하거나, 여기서 서버 단위로 허용해 주세요.",
    loading: "설정 읽는 중…",
    failed: "에이전트가 쓸 수 있는 것을 읽지 못했어요.",
    allowedTitle: "{name}에서 항상 허용",
    noAllowed: "아직 없어요. 대화에서 항상 허용한 도구가 여기 보여요.",
    remove: "지우기",
    pluginList: "플러그인: {list}",
    codex: "내 Codex 설정",
    codexMeta: "~/.codex 설정을 그대로 써요. MCP 서버·스킬·AGENTS.md 포함. 샌드박스 안에서 기능 폴더에만 쓰고, 네트워크는 명령 실행 허용이 켜져 있거나 대화에서 허용했을 때만 써요.",
    upFront: "내 MCP 서버 전부 묻지 않고 허용",
    upFrontMeta: "~/.claude.json에 있는 서버의 모든 도구를 모든 저장소에서 써요. 읽기만 하는 실행에서는 여전히 못 써요.",
    allowAll: "전부 허용",
    allowAllLabel: "이 저장소에서 {name} 도구 전부 항상 허용",
    allAllowed: "허용됨",
    allAllowedLabel: "{name} 도구 항상 허용 그만하기",
  },
};

type ServerLink = { allowed: (tool: AgentTool) => "repo" | "everywhere" | null; toggle: (tool: AgentTool) => void; busy: boolean };

function ToolList({ title, empty, items, servers }: { title: string; empty: string; items: AgentTool[]; servers?: ServerLink }) {
  const t = useT(text);
  const [all, setAll] = useState(false);
  const shown = all ? items : items.slice(0, SHOWN);
  return (
    <div className={styles.block}>
      <h3 className={styles.subTitle}>{title}</h3>
      {items.length === 0 && <p className={styles.none}>{empty}</p>}
      {shown.map((tool) => (
        <div key={`${tool.origin}-${tool.name}`} className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{tool.name}</span>
            {tool.detail && (
              <span className={styles.rowMeta} title={tool.detail}>
                {tool.detail}
              </span>
            )}
          </span>
          <span className={own.tag}>{tool.origin === "user" ? t("yours") : t("repo")}</span>
          {servers && tool.rule && (
            <Button
              kind="ghost"
              aria-pressed={!!servers.allowed(tool)}
              aria-label={servers.allowed(tool) ? t("allAllowedLabel", { name: tool.name }) : t("allowAllLabel", { name: tool.name })}
              disabled={servers.busy || servers.allowed(tool) === "everywhere"}
              onClick={() => servers.toggle(tool)}
            >
              {servers.allowed(tool) ? (
                <>
                  <Icon name="check" size={12} />
                  {t("allAllowed")}
                </>
              ) : (
                t("allowAll")
              )}
            </Button>
          )}
        </div>
      ))}
      {items.length > SHOWN && (
        <div className={own.more}>
          <button className={styles.textLink} onClick={() => setAll(!all)}>
            {all ? t("showLess") : t("showAll", { n: items.length })}
          </button>
        </div>
      )}
    </div>
  );
}

export function AgentToolsSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const machine = useMachine();
  const save = useSetMachine();
  const key = ["agent-tools", repo.path];
  const view = useQuery({ queryKey: key, queryFn: () => call("agents.tools", { repo: repo.path }) });
  const forget = useMutation({ mutationFn: (rule: string) => call("tools.forget", { repo: repo.path, rule }), onSuccess: () => void client.invalidateQueries({ queryKey: key }) });
  const remember = useMutation({ mutationFn: (rule: string) => call("tools.remember", { repo: repo.path, rule }), onSuccess: () => void client.invalidateQueries({ queryKey: key }) });
  const prefs = machine.data?.prefs;
  const mode = prefs?.user_tools;
  const v = view.data;
  const leftOut = v && mode === "tools" ? [v.user_hooks > 0 && t("hooks", { n: v.user_hooks }), v.user_plugins.length > 0 && t("plugins", { n: v.user_plugins.length }), v.user_rules > 0 && t("rules", { n: v.user_rules })].filter(Boolean) : [];
  const error = save.error ?? forget.error ?? remember.error;
  const servers: ServerLink = {
    allowed: (tool) =>
      prefs?.allow_user_mcp && tool.origin === "user" && mode !== "off" ? "everywhere" : tool.rule && v?.allowed.includes(tool.rule) ? "repo" : null,
    toggle: (tool) => {
      if (!tool.rule) return;
      if (v?.allowed.includes(tool.rule)) forget.mutate(tool.rule);
      else remember.mutate(tool.rule);
    },
    busy: forget.isPending || remember.isPending,
  };

  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>{t("title")}</h2>
      {error && <Notice onDismiss={() => (save.reset(), forget.reset(), remember.reset())}>{error.message}</Notice>}
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("mode")}</span>
            <span className={styles.rowMetaWrap}>
              {mode === "all" ? t("allMeta") : mode === "off" ? t("offMeta") : t("toolsMeta")}
              {leftOut.length > 0 && ` ${t("leftOut", { list: leftOut.join(" · ") })}`}
              {mode === "all" && v && v.user_plugins.length > 0 && ` ${t("pluginList", { list: v.user_plugins.join(", ") })}`}
            </span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
            {(["tools", "all", "off"] as UserTools[]).map((m) => (
              <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? styles.segOn : styles.seg} disabled={!prefs || save.isPending} onClick={() => prefs && save.mutate({ ...prefs, user_tools: m })}>
                {m === "tools" ? t("tools") : m === "all" ? t("all") : t("off")}
              </button>
            ))}
          </span>
        </div>
        {view.isLoading && <p className={styles.none}>{t("loading")}</p>}
        {view.error && <p className={`${styles.none} ${styles.rowBad}`}>{t("failed")}</p>}
        {v && (
          <>
            {mode !== "off" && v.mcp_servers.some((m) => m.origin === "user") && (
              <div className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>{t("upFront")}</span>
                  <span className={styles.rowMetaWrap}>{t("upFrontMeta")}</span>
                </span>
                <button
                  role="switch"
                  aria-checked={!!prefs?.allow_user_mcp}
                  aria-label={t("upFront")}
                  className={prefs?.allow_user_mcp ? styles.switchOn : styles.switch}
                  disabled={!prefs || save.isPending}
                  onClick={() => prefs && save.mutate({ ...prefs, allow_user_mcp: !prefs.allow_user_mcp })}
                />
              </div>
            )}
            <ToolList title={t("servers", { n: v.mcp_servers.length })} empty={t("noServers")} items={v.mcp_servers} servers={servers} />
            <ToolList title={t("skills", { n: v.skills.length })} empty={t("noSkills")} items={v.skills} />
          </>
        )}
      </div>
      <p className={styles.help}>{t("mcpNote")}</p>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("codex")}</span>
            <span className={styles.rowMetaWrap}>{t("codexMeta")}</span>
          </span>
        </div>
      </div>
      <h3 className={styles.subTitle}>{t("allowedTitle", { name: repo.name })}</h3>
      <div className={styles.card}>
        {v && v.allowed.length === 0 && <p className={styles.none}>{t("noAllowed")}</p>}
        {v?.allowed.map((rule) => (
          <div key={rule} className={styles.row}>
            <code className={own.rule}>{rule}</code>
            <Button kind="ghost" disabled={forget.isPending} onClick={() => forget.mutate(rule)}>
              {t("remove")}
            </Button>
          </div>
        ))}
      </div>
    </section>
  );
}
