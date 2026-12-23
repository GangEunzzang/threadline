import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AgentTool, type RepoInfo, type UserTools } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useMachine, useSetMachine } from "../../shared/machine";
import { Notice } from "../../shared/Notice";
import own from "./AgentTools.module.css";
import { allowRule } from "./allowRule";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";
import { useAgentToolCounts } from "../../shared/agentToolCounts";
import { useRoute } from "../../shared/route";
import { Truncate } from "../../shared/ui";

const SHOWN = 6;

const text: Dict<
  | "title" | "mode" | "tools" | "all" | "off" | "toolsMeta" | "allMeta" | "offMeta" | "leftOut" | "hooks" | "plugins" | "rules"
  | "servers" | "skills" | "noServers" | "noSkills" | "yours" | "repo" | "showAll" | "showLess" | "mcpNote" | "loading" | "failed"
  | "allowedTitle" | "noAllowed" | "remove" | "rulePrefix" | "ruleExact" | "ruleServer" | "ruleTool" | "pluginList" | "codex" | "codexMeta" | "upFront" | "upFrontMeta" | "allowAll" | "allowAllLabel" | "allAllowed" | "allAllowedLabel" | "everywhere" | "everyAgent" | "everyAgentMeta" | "openHub" | "open"
> = {
  en: {
    title: "What agents can use",
    mode: "Your Claude Code setup",
    tools: "Tools only",
    all: "Everything",
    off: "Off",
    toolsMeta: "Your MCP servers, skills, subagents and commands from your own Claude Code settings. Your hooks, plugins and permission rules stay out, so Threadline’s permissions decide.",
    allMeta: "All of your own Claude Code settings, including hooks, plugins and permission rules. Your hooks can change what the agent replies.",
    offMeta: "Only the Claude Code settings kept in this repository.",
    leftOut: "Left out: {list}",
    hooks: "{n} hooks",
    plugins: "{n} plugins",
    rules: "{n} permission rules",
    servers: "Claude Code’s MCP servers · {n}",
    skills: "Claude Code’s skills · {n}",
    noServers: "No MCP servers.",
    noSkills: "No skills.",
    yours: "Yours",
    repo: "Repository",
    showAll: "Show all {n}",
    showLess: "Show less",
    mcpNote: "The agent asks before it first uses a tool. Allow it from the chat, or allow a whole server here.",
    loading: "Reading your setup…",
    failed: "Couldn’t read what agents can use.",
    allowedTitle: "Commands always allowed in this repository",
    rulePrefix: "Commands that start with",
    ruleExact: "The command",
    ruleServer: "Every tool of",
    ruleTool: "A tool of {server}",
    noAllowed: "Nothing yet. Tools you allow for good from the chat show here.",
    remove: "Remove",
    pluginList: "Plugins: {list}",
    codex: "Your Codex setup",
    codexMeta: "Codex uses your own settings as they are, with their MCP servers, skills and instructions file. Its sandbox lets it write only in the feature’s folder, and reach the network only with Can run commands on or once you allow it from the chat.",
    upFront: "Allow all my MCP servers without asking",
    upFrontMeta: "Every tool of the servers in your own Claude Code settings, on every repository. Read-only runs still can't use them.",
    allowAll: "Allow all",
    allowAllLabel: "Always allow all {name} tools in this repository",
    allAllowed: "Allowed",
    everywhere: "Allowed everywhere",
    everyAgent: "Every agent on this Mac",
    everyAgentMeta: "{servers} MCP servers and {skills} skills across all agents. Add a server once for several of them.",
    openHub: "Open Tools for agents",
    open: "Open",
    allAllowedLabel: "Stop always allowing {name} tools",
  },
  ko: {
    title: "에이전트가 쓸 수 있는 것",
    mode: "내 Claude Code 설정",
    tools: "도구만",
    all: "전부",
    off: "끄기",
    toolsMeta: "내 Claude Code 설정의 MCP 서버, 스킬, 서브에이전트, 명령을 써요. 훅, 플러그인, 권한 규칙은 빼고 Threadline 권한을 따라요.",
    allMeta: "훅, 플러그인, 권한 규칙까지 내 Claude Code 설정 전부를 써요. 훅이 에이전트 답을 바꿀 수 있어요.",
    offMeta: "이 저장소에 있는 Claude Code 설정만 써요.",
    leftOut: "빠진 것: {list}",
    hooks: "훅 {n}개",
    plugins: "플러그인 {n}개",
    rules: "권한 규칙 {n}개",
    servers: "Claude Code의 MCP 서버 · {n}",
    skills: "Claude Code의 스킬 · {n}",
    noServers: "MCP 서버가 없어요.",
    noSkills: "스킬이 없어요.",
    yours: "내 설정",
    repo: "저장소",
    showAll: "{n}개 모두 보기",
    showLess: "접기",
    mcpNote: "에이전트가 도구를 처음 쓸 때는 허용이 필요해요. 대화에서 허용하거나, 여기서 서버 단위로 허용해 주세요.",
    loading: "설정 읽는 중…",
    failed: "에이전트가 쓸 수 있는 것을 읽지 못했어요.",
    allowedTitle: "이 저장소에서 항상 허용한 명령",
    rulePrefix: "이렇게 시작하는 명령",
    ruleExact: "이 명령",
    ruleServer: "이 서버의 모든 도구",
    ruleTool: "{server} 서버의 도구",
    noAllowed: "아직 없어요. 대화에서 항상 허용한 도구가 여기 보여요.",
    remove: "지우기",
    pluginList: "플러그인: {list}",
    codex: "내 Codex 설정",
    codexMeta: "내 Codex 설정을 MCP 서버, 스킬, 지침 파일까지 그대로 써요. 샌드박스 안에서 기능 폴더에만 쓰고, 네트워크는 명령 실행 허용이 켜져 있거나 대화에서 허용했을 때만 써요.",
    upFront: "내 MCP 서버 전부 묻지 않고 허용",
    upFrontMeta: "내 Claude Code 설정에 있는 서버의 모든 도구를 모든 저장소에서 써요. 읽기만 하는 실행에서는 여전히 못 써요.",
    allowAll: "전부 허용",
    allowAllLabel: "이 저장소에서 {name} 도구 전부 항상 허용",
    allAllowed: "허용됨",
    everywhere: "모든 저장소에서 허용됨",
    everyAgent: "이 Mac의 모든 에이전트",
    everyAgentMeta: "모든 에이전트를 합쳐 MCP 서버 {servers}개, 스킬 {skills}개가 있어요. 서버 하나를 여러 에이전트에 한 번에 추가할 수 있어요.",
    openHub: "에이전트 도구 열기",
    open: "열기",
    allAllowedLabel: "{name} 도구 항상 허용 그만하기",
  },
};

/** An always-allowed rule in words, with what it names as a code chip; the rule as written is the tooltip. */
function AllowedRule({ rule }: { rule: string }) {
  const t = useT(text);
  const r = allowRule(rule);
  const [label, value] =
    r.kind === "prefix" ? [t("rulePrefix"), r.value] : r.kind === "exact" ? [t("ruleExact"), r.value] : r.kind === "server" ? [t("ruleServer"), r.server] : r.kind === "tool" ? [t("ruleTool", { server: r.server }), r.tool] : [r.tool, r.value];
  return (
    <span className={own.rule} title={rule}>
      <span>{label}</span>
      {value && <code className={own.ruleValue}>{value}</code>}
    </span>
  );
}

type ServerLink = { allowed: (tool: AgentTool) => "repo" | "everywhere" | null; toggle: (tool: AgentTool) => void; busy: boolean };

function ToolList({ title, empty, items, servers }: { title: string; empty: string; items: AgentTool[]; servers?: ServerLink }) {
  const t = useT(text);
  const [shown, setShown] = useState(SHOWN);
  return (
    <div className={styles.block}>
      <h3 className={styles.subTitle}>{title}</h3>
      {items.length === 0 && <p className={styles.none}>{empty}</p>}
      {items.slice(0, shown).map((tool) => (
        <div key={`${tool.origin}-${tool.name}`} className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{tool.name}</span>
            {tool.detail && <Truncate className={styles.rowMeta}>{tool.detail}</Truncate>}
          </span>
          <span className={own.tag}>{tool.origin === "user" ? t("yours") : t("repo")}</span>
          {servers && tool.rule && servers.allowed(tool) === "everywhere" && <span className={styles.rowMeta}>{t("everywhere")}</span>}
          {servers && tool.rule && servers.allowed(tool) !== "everywhere" && (
            <Button aria-pressed={!!servers.allowed(tool)} aria-label={servers.allowed(tool) ? t("allAllowedLabel", { name: tool.name }) : t("allowAllLabel", { name: tool.name })} disabled={servers.busy} onClick={() => servers.toggle(tool)}>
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
          <button className={styles.textLink} onClick={() => setShown(shown > SHOWN ? SHOWN : items.length)}>
            {shown > SHOWN ? t("showLess") : t("showAll", { n: items.length })}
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
  const counts = useAgentToolCounts(repo.path);
  const go = useRoute((s) => s.go);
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
      <SectionTitle>{t("title")}</SectionTitle>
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
            {counts && (
              <div className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>{t("everyAgent")}</span>
                  <span className={styles.rowMetaWrap}>{t("everyAgentMeta", counts)}</span>
                </span>
                <Button aria-label={t("openHub")} onClick={() => go({ name: "agent-tools" })}>
                  {t("open")}
                </Button>
              </div>
            )}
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
      <h3 className={styles.subTitle}>{t("allowedTitle")}</h3>
      <div className={styles.card}>
        {v && v.allowed.length === 0 && <p className={styles.none}>{t("noAllowed")}</p>}
        {v?.allowed.map((rule) => (
          <div key={rule} className={styles.row}>
            <AllowedRule rule={rule} />
            <Button kind="ghost" disabled={forget.isPending} onClick={() => forget.mutate(rule)}>
              {t("remove")}
            </Button>
          </div>
        ))}
      </div>
    </section>
  );
}
