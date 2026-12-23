import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type WorktreeInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useLang, useT, type Dict, type LangPref } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useRoute, type SettingsSection } from "../../shared/route";
import { Page, PageTitle, Truncate } from "../../shared/ui";
import { useSetupDialog } from "../../shared/setupDialog";
import { TERM_SIZES, useTermFont, useTermGpu } from "../../shared/termFont";
import { ago } from "../../shared/time";
import { AgentClisSection } from "./AgentClisSection";
import { AccountsSection } from "./AccountsSection";
import { AgentToolsSection } from "./AgentToolsSection";
import { CliSection } from "./CliSection";
import { AgentLinksSection } from "./AgentLinksSection";
import { AgentHooksSection } from "./AgentHooksSection";
import { CaptureSection } from "./CaptureSection";
import { ChecksSection } from "./ChecksSection";
import { CrashReports } from "./CrashReports";
import { GetReadySection } from "./GetReadySection";
import { StorageSection } from "./StorageSection";
import { UsageSection } from "./UsageSection";
import { HostsSection } from "./HostsSection";
import { ProjectsSection } from "./ProjectsSection";
import { GitHosts } from "./GitHosts";
import { ConfluenceSettings, IssueTrackers, NotionSettings } from "./Integrations";
import { findSections, GROUPS, isSection, lastSection, rememberSection, SECTIONS, type SectionGroup } from "./sections";
import { SectionTitle, SettingsPageTitle } from "./SectionTitle";
import { MachineSection } from "./MachineSection";
import { NotificationsSection } from "./NotificationsSection";
import { PhoneSection } from "./PhoneSection";
import { PluginsSection } from "./PluginsSection";
import { ThemePicker } from "./ThemePicker";
import { Toggle } from "./Toggle";
import { UpdatesSection } from "./UpdatesSection";
import { VoiceSection } from "./VoiceSection";
import { useRecordOnMac } from "../../shared/recordPlace";
import styles from "./Settings.module.css";

const ALLOW_KEY = "threadline.allowCommands";

const text: Dict<
  | "foldersTitle" | "removeShipped" | "foldersHelp" | "noFolders" | "inUse" | "shipped" | "inProgress" | "keep" | "keepLabel" | "removeFolder"
  | "settings" | "sections" | "search" | "noMatch" | "repoGroup" | "language" | "langSystem" | "theme" | "termSize" | "termDraw" | "termDrawMeta" | "termGpu" | "termPlain"
  | "runTitle" | "runMeta" | "allowLabel" | "defaultsTitle" | "defaultsMeta" | "defaultsOnMac" | "repoSetup"
  | "noUsage" | "noUsageMeta" | "shortcuts" | "shortcutsMeta" | "change" | "botsTitle" | "botsMeta" | "open" | "agentTools" | "agentToolsMeta"
> = {
  en: {
    foldersTitle: "Feature folders",
    removeShipped: "Remove {n} shipped",
    foldersHelp: "Each feature works in its own folder. Removing one keeps its branch and history; the folder comes back when the agent runs again.",
    noFolders: "No feature folders right now.",
    inUse: "In use",
    shipped: "Shipped",
    inProgress: "In progress",
    keep: "Keep",
    keepLabel: "Keep the folder for {id}",
    removeFolder: "Remove folder",
    settings: "Settings",
    sections: "Settings pages",
    search: "Search settings",
    noMatch: "No setting matches “{query}”.",
    repoGroup: "Repository · {name}",
    language: "Language",
    langSystem: "System",
    theme: "Theme",
    termSize: "Terminal text size",
    termDraw: "Terminal drawing",
    termDrawMeta: "GPU is faster with a lot of output. A pane switches to Standard by itself when the GPU isn’t available.",
    termGpu: "GPU",
    termPlain: "Standard",
    runTitle: "New chats can run commands",
    runMeta: "Tests, builds and other commands in the feature’s folder. You can still switch it per message.",
    allowLabel: "Allow commands by default",
    defaultsTitle: "Default agent, checks, preview and folder setup",
    defaultsMeta: "Saved in the repository, so your team shares them.",
    defaultsOnMac: "Saved on this Mac only; the repository’s tracked files aren’t changed.",
    repoSetup: "Repository setup",
    shortcuts: "Keyboard shortcuts",
    shortcutsMeta: "Every command and its keys. Change any of them.",
    change: "Change",
    noUsage: "Threadline sends no usage data",
    noUsageMeta: "No analytics. Crash reports stay on this Mac unless you report one. Your code, specs and chats stay on this Mac and in your repository.",
    botsTitle: "Slack, GitHub and Linear bots",
    botsMeta: "Start a feature by mentioning the bot, and follow its progress there.",
    open: "Open",
    agentTools: "Tools for agents",
    agentToolsMeta: "MCP servers and skills of every agent on this Mac. Add a server once for several agents.",
  },
  ko: {
    foldersTitle: "기능 폴더",
    removeShipped: "출시된 {n}개 지우기",
    foldersHelp: "기능마다 자기 폴더에서 작업해요. 폴더를 지워도 브랜치와 기록은 남고, 에이전트가 다시 실행하면 폴더도 다시 생겨요.",
    noFolders: "지금은 기능 폴더가 없어요.",
    inUse: "사용 중",
    shipped: "출시됨",
    inProgress: "진행 중",
    keep: "유지",
    keepLabel: "{id} 폴더 유지",
    removeFolder: "폴더 지우기",
    settings: "설정",
    sections: "설정 페이지",
    search: "설정 검색",
    noMatch: "“{query}”에 맞는 설정이 없어요.",
    repoGroup: "저장소 · {name}",
    language: "언어",
    langSystem: "시스템 설정",
    theme: "테마",
    termSize: "터미널 글자 크기",
    termDraw: "터미널 그리기",
    termDrawMeta: "출력이 많으면 GPU가 더 빨라요. GPU를 쓸 수 없는 창은 알아서 표준으로 바뀌어요.",
    termGpu: "GPU",
    termPlain: "표준",
    runTitle: "새 대화에서 명령 실행 허용",
    runMeta: "기능 폴더에서 테스트·빌드 같은 명령을 실행해요. 메시지마다 바꿀 수도 있어요.",
    allowLabel: "기본으로 명령 허용",
    defaultsTitle: "기본 에이전트·점검·미리보기·폴더 준비",
    defaultsMeta: "저장소에 저장돼 팀이 같이 써요.",
    defaultsOnMac: "이 Mac에만 저장돼요. 저장소의 추적 파일은 바꾸지 않아요.",
    repoSetup: "저장소 설정",
    shortcuts: "키보드 단축키",
    shortcutsMeta: "모든 명령과 키 조합을 보고 바꿀 수 있어요.",
    change: "바꾸기",
    noUsage: "Threadline은 사용 데이터를 보내지 않아요",
    noUsageMeta: "분석 데이터는 보내지 않아요. 크래시 보고는 직접 보고할 때만 나가요. 코드·스펙·대화는 이 Mac과 저장소에만 있어요.",
    botsTitle: "Slack·GitHub·Linear 봇",
    botsMeta: "봇을 멘션해 기능을 시작하고, 진행 상황을 그 자리에서 받아요.",
    open: "열기",
    agentTools: "에이전트 도구",
    agentToolsMeta: "이 Mac 모든 에이전트의 MCP 서버와 스킬이에요. 서버 하나를 여러 에이전트에 한 번에 추가할 수 있어요.",
  },
};

function Folders({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = ["worktrees", repo.path];
  const list = useQuery({ queryKey: key, queryFn: () => call("worktrees.list", { repo: repo.path }) });
  const keep = useMutation({ mutationFn: (w: WorktreeInfo) => call("worktrees.keep", { repo: repo.path, id: w.feature, keep: !w.kept }), onSuccess: () => void client.invalidateQueries({ queryKey: key }) });
  const remove = useMutation({
    mutationFn: async (ids: string[]) => {
      for (const id of ids) await call("worktrees.remove", { repo: repo.path, id });
    },
    onSuccess: () => void client.invalidateQueries({ queryKey: key }),
  });
  const present = (list.data ?? []).filter((w) => w.exists);
  const removable = present.filter((w) => w.shipped && !w.kept && !w.running);
  return (
    <section className={styles.section}>
      <SectionTitle
        aside={
          removable.length > 0 && (
            <Button onClick={() => remove.mutate(removable.map((w) => w.feature))} disabled={remove.isPending}>
              {t("removeShipped", { n: removable.length })}
            </Button>
          )
        }
      >
        {t("foldersTitle")}
      </SectionTitle>
      {(remove.error || keep.error) && <Notice onDismiss={() => (remove.reset(), keep.reset())}>{(remove.error ?? keep.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        {present.length === 0 && <p className={styles.none}>{t("noFolders")}</p>}
        {present.map((w) => (
          <div key={w.feature} className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>
                {w.feature} · {w.title}
              </span>
              <span className={styles.rowMeta}>
                {w.running ? t("inUse") : w.shipped ? t("shipped") : t("inProgress")} · {w.branch} · {ago(w.updated_ms)}
              </span>
              {!w.kept && !w.running && (
                <span className={styles.rowLinks}>
                  <button type="button" className={styles.textLink} disabled={remove.isPending} onClick={() => remove.mutate([w.feature])}>
                    {t("removeFolder")}
                  </button>
                </span>
              )}
            </span>
            <label className={styles.inline}>
              {t("keep")}
              <Toggle on={w.kept} onChange={() => keep.mutate(w)} label={t("keepLabel", { id: w.feature })} />
            </label>
          </div>
        ))}
      </div>
      <p className={styles.help}>{t("foldersHelp")}</p>
    </section>
  );
}

type PageProps = { repo: RepoInfo };

function General() {
  const t = useT(text);
  const langPref = useLang((s) => s.pref);
  const setLangPref = useLang((s) => s.setPref);
  const go = useRoute((s) => s.go);
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowTitle}>{t("language")}</span>
          <span className={styles.segment} role="radiogroup" aria-label={t("language")}>
            {(["system", "en", "ko"] as LangPref[]).map((l) => (
              <button key={l} role="radio" aria-checked={langPref === l} className={langPref === l ? styles.segOn : styles.seg} onClick={() => setLangPref(l)}>
                {l === "system" ? t("langSystem") : l === "en" ? "English" : "한국어"}
              </button>
            ))}
          </span>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("shortcuts")}</span>
            <span className={styles.rowMeta}>{t("shortcutsMeta")}</span>
          </span>
          <Button onClick={() => go({ name: "shortcuts" })}>{t("change")}</Button>
        </div>
      </div>
    </section>
  );
}

function Appearance() {
  const t = useT(text);
  const termSize = useTermFont((s) => s.size);
  const setTermSize = useTermFont((s) => s.setSize);
  const termGpu = useTermGpu((s) => s.gpu);
  const setTermGpu = useTermGpu((s) => s.setGpu);
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <div className={styles.block}>
          <div className={styles.rowHead}>{t("theme")}</div>
          <ThemePicker />
        </div>
        <div className={styles.row}>
          <span className={styles.rowTitle}>{t("termSize")}</span>
          <span className={styles.segment} role="radiogroup" aria-label={t("termSize")}>
            {TERM_SIZES.map((s) => (
              <button key={s} role="radio" aria-checked={termSize === s} className={termSize === s ? styles.segOn : styles.seg} onClick={() => setTermSize(s)}>
                {s}
              </button>
            ))}
          </span>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("termDraw")}</span>
            <span className={styles.rowMetaWrap}>{t("termDrawMeta")}</span>
          </span>
          <span className={styles.segment} role="radiogroup" aria-label={t("termDraw")}>
            <button role="radio" aria-checked={termGpu} className={termGpu ? styles.segOn : styles.seg} onClick={() => setTermGpu(true)}>
              {t("termGpu")}
            </button>
            <button role="radio" aria-checked={!termGpu} className={!termGpu ? styles.segOn : styles.seg} onClick={() => setTermGpu(false)}>
              {t("termPlain")}
            </button>
          </span>
        </div>
      </div>
    </section>
  );
}

function AgentDefaults({ repo }: PageProps) {
  const t = useT(text);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const onMac = useRecordOnMac(repo.path);
  const allow = localStorage.getItem(ALLOW_KEY) !== "false";
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("runTitle")}</span>
            <span className={styles.rowMetaWrap}>{t("runMeta")}</span>
          </span>
          <Toggle
            on={allow}
            onChange={(v) => {
              localStorage.setItem(ALLOW_KEY, String(v));
              void features.refetch();
            }}
            label={t("allowLabel")}
          />
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("defaultsTitle")}</span>
            <span className={styles.rowMetaWrap}>{t(onMac ? "defaultsOnMac" : "defaultsMeta")}</span>
          </span>
          <Button onClick={() => openSetup(true)}>{t("repoSetup")}</Button>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("agentTools")}</span>
            <span className={styles.rowMetaWrap}>{t("agentToolsMeta")}</span>
          </span>
          <Button aria-label={t("agentTools")} onClick={() => go({ name: "agent-tools" })}>
            {t("open")}
          </Button>
        </div>
      </div>
    </section>
  );
}

function Privacy() {
  const t = useT(text);
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("noUsage")}</span>
            <span className={styles.rowMetaWrap}>{t("noUsageMeta")}</span>
          </span>
        </div>
      </div>
    </section>
  );
}

function Bots() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  return (
    <section className={styles.section}>
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("botsTitle")}</span>
            <span className={styles.rowMetaWrap}>{t("botsMeta")}</span>
          </span>
          <Button onClick={() => go({ name: "bots" })}>
            {t("open")}
          </Button>
        </div>
      </div>
    </section>
  );
}

const PAGES: Record<SettingsSection, (p: PageProps) => ReactNode> = {
  general: () => <General />,
  appearance: () => <Appearance />,
  notifications: ({ repo }) => <NotificationsSection repo={repo} />,
  voice: () => <VoiceSection />,
  mac: () => (
    <>
      <MachineSection />
      <CliSection />
    </>
  ),
  devices: () => (
    <>
      <PhoneSection />
      <HostsSection />
    </>
  ),
  usage: () => <UsageSection />,
  agents: ({ repo }) => (
    <>
      <AgentDefaults repo={repo} />
      <AgentClisSection repo={repo.path} />
    </>
  ),
  accounts: () => <AccountsSection />,
  "agent-tools": ({ repo }) => (
    <>
      <AgentToolsSection repo={repo} />
      <PluginsSection />
    </>
  ),
  "agent-links": () => (
    <>
      <AgentLinksSection />
      <AgentHooksSection />
    </>
  ),
  git: ({ repo }) => <GitHosts repo={repo} />,
  issues: ({ repo }) => <IssueTrackers repo={repo} />,
  notion: ({ repo }) => <NotionSettings repo={repo} />,
  confluence: ({ repo }) => <ConfluenceSettings repo={repo} />,
  bots: () => <Bots />,
  "repo-work": ({ repo }) => (
    <>
      <ProjectsSection repo={repo} />
      <CaptureSection repo={repo} />
      <ChecksSection repo={repo} />
    </>
  ),
  "repo-storage": ({ repo }) => (
    <>
      <Folders repo={repo} />
      <StorageSection repo={repo} />
      <GetReadySection repo={repo} />
    </>
  ),
  privacy: () => <Privacy />,
  diagnostics: () => <CrashReports />,
  updates: () => <UpdatesSection />,
};

/** Notion and Confluence bring their own headline. */
const OWN_TITLE = new Set<SettingsSection>(["notion", "confluence"]);

export function SettingsScreen({ repo }: PageProps) {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  const go = useRoute((s) => s.go);
  const at = useRoute((s) => (s.view.name === "settings" ? s.view.at : undefined));
  const current = isSection(at) ? at : lastSection();
  const [query, setQuery] = useState("");
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    rememberSection(current);
    body.current?.scrollTo({ top: 0 });
  }, [current]);

  const hits = useMemo(() => findSections(query, lang), [query, lang]);
  const section = SECTIONS.find((s) => s.id === current) ?? SECTIONS[0]!;
  const open = (id: SettingsSection) => go({ name: "settings", at: id });
  const groupTitle = (id: SectionGroup) => (id === "repo" ? t("repoGroup", { name: repo.name }) : GROUPS.find((g) => g.id === id)!.title[lang]);

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("settings"), to: { name: "settings", at: current } }, { label: section.title[lang] }]} />
      <div className={styles.split}>
        <nav className={styles.nav} aria-label={t("sections")}>
          <label className={styles.search}>
            <Icon name="search" size={14} />
            <input
              type="search"
              className={styles.searchInput}
              placeholder={t("search")}
              aria-label={t("search")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.nativeEvent.isComposing) return;
                if (e.key === "Enter" && hits[0]) open(hits[0].section.id);
                if (e.key === "Escape" && query) {
                  e.stopPropagation();
                  setQuery("");
                }
              }}
            />
          </label>
          <div className={styles.navList}>
            {hits.length === 0 && (
              <p className={styles.navNone} role="status">
                {t("noMatch", { query: query.trim() })}
              </p>
            )}
            {GROUPS.map((g) => {
              const inGroup = hits.filter((h) => h.section.group === g.id);
              if (inGroup.length === 0) return null;
              return (
                <div key={g.id} className={styles.navGroup} role="group" aria-label={groupTitle(g.id)}>
                  <div className={styles.navLabel} title={groupTitle(g.id)}>
                    {groupTitle(g.id)}
                  </div>
                  {inGroup.map(({ section: s, settings }) => (
                    <div key={s.id}>
                      <button type="button" className={styles.navItem} aria-current={s.id === current ? "page" : undefined} onClick={() => open(s.id)}>
                        <Icon name={s.icon} size={14} />
                        <Truncate>{s.title[lang]}</Truncate>
                      </button>
                      {settings.map((name) => (
                        <button key={name} type="button" className={styles.navHit} onClick={() => open(s.id)}>
                          <Truncate>{name}</Truncate>
                        </button>
                      ))}
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </nav>
        <div className={styles.body} ref={body} data-settings-body>
          <Page width="narrow" className={styles.content}>
            <SettingsPageTitle.Provider value={section.title[lang]}>
              <section data-settings-section={current} className={styles.sectionPage}>
                {!OWN_TITLE.has(current) && <PageTitle title={section.title[lang]} sub={section.sub[lang]} />}
                {PAGES[current]({ repo })}
              </section>
            </SettingsPageTitle.Provider>
          </Page>
        </div>
      </div>
    </>
  );
}
