import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type WorktreeInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useLang, useT, type Dict, type LangPref } from "../../shared/i18n";
import { muteKey, useNotifyPrefs } from "../../shared/notifyPrefs";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useRoute } from "../../shared/route";
import { useSetupDialog } from "../../shared/setupDialog";
import { TERM_SIZES, useTermFont } from "../../shared/termFont";
import { relativeTime } from "../../shared/time";
import { AgentClisSection } from "./AgentClisSection";
import { AccountsSection } from "./AccountsSection";
import { AgentToolsSection } from "./AgentToolsSection";
import { CliSection } from "./CliSection";
import { AgentLinksSection } from "./AgentLinksSection";
import { CrashReports } from "./CrashReports";
import { GetReadySection } from "./GetReadySection";
import { StorageSection } from "./StorageSection";
import { UsageSection } from "./UsageSection";
import { HostsSection } from "./HostsSection";
import { ProjectsSection } from "./ProjectsSection";
import { GitHosts } from "./GitHosts";
import { Integrations } from "./Integrations";
import { MachineSection } from "./MachineSection";
import { PhoneSection } from "./PhoneSection";
import { PluginsSection } from "./PluginsSection";
import { ThemePicker } from "./ThemePicker";
import { Toggle } from "./Toggle";
import { UpdatesSection } from "./UpdatesSection";
import { VoiceSection } from "./VoiceSection";
import styles from "./Settings.module.css";

const ALLOW_KEY = "threadline.allowCommands";

const text: Dict<
  | "foldersTitle" | "removeShipped" | "foldersHelp" | "noFolders" | "inUse" | "shipped" | "inProgress" | "keep" | "keepLabel" | "remove"
  | "settings" | "appearance" | "language" | "theme" | "termSize"
  | "notifications" | "notifyTitle" | "notifyMeta" | "sound" | "soundLabel" | "muted" | "unmute" | "muteHelp"
  | "agents" | "runTitle" | "runMeta" | "allowLabel" | "defaultsTitle" | "defaultsMeta" | "repoSetup"
  | "privacy" | "noUsage" | "noUsageMeta" | "shortcuts" | "shortcutsMeta" | "change" | "bots" | "botsMeta" | "openBots"
> = {
  en: {
    foldersTitle: "Feature folders · {name}",
    removeShipped: "Remove {n} shipped",
    foldersHelp: "Each feature works in its own folder. Removing one keeps its branch and history; the folder comes back when the agent runs again.",
    noFolders: "No feature folders right now.",
    inUse: "In use",
    shipped: "Shipped",
    inProgress: "In progress",
    keep: "Keep",
    keepLabel: "Keep the folder for {id}",
    remove: "Remove",
    settings: "Settings",
    appearance: "Appearance",
    language: "Language",
    theme: "Theme",
    termSize: "Terminal text size",
    notifications: "Notifications",
    notifyTitle: "Notify me when I’m in another app",
    notifyMeta: "When an agent finishes, designs are ready, checks finish or a feature ships.",
    sound: "Play a sound",
    soundLabel: "Notification sound",
    muted: "Muted",
    unmute: "Unmute",
    muteHelp: "Mute a single feature with Mute at the top of its screen.",
    agents: "Agents",
    runTitle: "New chats can run commands",
    runMeta: "Tests, builds and other commands in the feature’s folder. You can still switch it per message.",
    allowLabel: "Allow commands by default",
    defaultsTitle: "Default agent, checks, preview and folder setup",
    defaultsMeta: "Saved for your team in threadline/config.json.",
    repoSetup: "Repository setup",
    shortcuts: "Keyboard shortcuts",
    shortcutsMeta: "Every command and its keys. Change any of them.",
    change: "Change",
    privacy: "Privacy",
    noUsage: "Threadline sends no usage data",
    noUsageMeta: "No analytics. Crash reports stay on this Mac unless you report one. Your code, specs and chats stay on this Mac and in your repository.",
    bots: "Bots",
    botsMeta: "Start and follow features from Slack, GitHub and Linear.",
    openBots: "Open",
  },
  ko: {
    foldersTitle: "기능 폴더 · {name}",
    removeShipped: "출시된 {n}개 지우기",
    foldersHelp: "기능마다 자기 폴더에서 작업해요. 폴더를 지워도 브랜치와 기록은 남고, 에이전트가 다시 실행하면 폴더도 다시 생겨요.",
    noFolders: "지금은 기능 폴더가 없어요.",
    inUse: "사용 중",
    shipped: "출시됨",
    inProgress: "진행 중",
    keep: "유지",
    keepLabel: "{id} 폴더 유지",
    remove: "지우기",
    settings: "설정",
    appearance: "모양",
    language: "언어",
    theme: "테마",
    termSize: "터미널 글자 크기",
    notifications: "알림",
    notifyTitle: "다른 앱을 쓰는 중에도 알려 주기",
    notifyMeta: "에이전트 작업이 끝나거나, 디자인 시안이 나오거나, 점검이 끝나거나, 기능이 출시되면 알려요.",
    sound: "소리 내기",
    soundLabel: "알림 소리",
    muted: "알림 꺼짐",
    unmute: "알림 켜기",
    muteHelp: "기능 하나만 알림을 끄려면 그 기능 화면 위쪽에서 꺼요.",
    agents: "에이전트",
    runTitle: "새 대화에서 명령 실행 허용",
    runMeta: "기능 폴더에서 테스트·빌드 같은 명령을 실행해요. 메시지마다 바꿀 수도 있어요.",
    allowLabel: "기본으로 명령 허용",
    defaultsTitle: "기본 에이전트·점검·미리보기·폴더 준비",
    defaultsMeta: "threadline/config.json에 저장돼 팀이 같이 써요.",
    repoSetup: "저장소 설정",
    shortcuts: "키보드 단축키",
    shortcutsMeta: "모든 명령과 키 조합",
    change: "바꾸기",
    privacy: "개인정보",
    noUsage: "Threadline은 사용 데이터를 보내지 않아요",
    noUsageMeta: "분석 데이터는 보내지 않아요. 크래시 보고는 직접 보고할 때만 나가요. 코드·스펙·대화는 이 Mac과 저장소에만 있어요.",
    bots: "봇",
    botsMeta: "Slack·GitHub·Linear에서 기능 시작과 진행 확인",
    openBots: "열기",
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
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("foldersTitle", { name: repo.name })}</h2>
        {removable.length > 0 && (
          <Button onClick={() => remove.mutate(removable.map((w) => w.feature))} disabled={remove.isPending}>
            {t("removeShipped", { n: removable.length })}
          </Button>
        )}
      </div>
      <p className={styles.help}>{t("foldersHelp")}</p>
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
                {w.running ? t("inUse") : w.shipped ? t("shipped") : t("inProgress")} · {w.branch} · {relativeTime(w.updated_ms)}
              </span>
            </span>
            <label className={styles.inline}>
              {t("keep")}
              <Toggle on={w.kept} onChange={() => keep.mutate(w)} label={t("keepLabel", { id: w.feature })} />
            </label>
            <Button kind="ghost" disabled={w.kept || w.running || remove.isPending} onClick={() => remove.mutate([w.feature])}>
              {t("remove")}
            </Button>
          </div>
        ))}
      </div>
    </section>
  );
}

export function SettingsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const langPref = useLang((s) => s.pref);
  const setLangPref = useLang((s) => s.setPref);
  const termSize = useTermFont((s) => s.size);
  const setTermSize = useTermFont((s) => s.setSize);
  const prefs = useNotifyPrefs();
  const openSetup = useSetupDialog((s) => s.setOpen);
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const mutedHere = (features.data ?? []).filter((f) => prefs.muted.includes(muteKey(repo.path, f.id)));
  const allow = localStorage.getItem(ALLOW_KEY) !== "false";

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("settings") }]} />
      <div className={styles.page}>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("appearance")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowTitle}>Language · 언어</span>
              <span className={styles.segment} role="radiogroup" aria-label={t("language")}>
                {(["system", "en", "ko"] as LangPref[]).map((l) => (
                  <button key={l} role="radio" aria-checked={langPref === l} className={langPref === l ? styles.segOn : styles.seg} onClick={() => setLangPref(l)}>
                    {l === "system" ? "System" : l === "en" ? "English" : "한국어"}
                  </button>
                ))}
              </span>
            </div>
            <div className={styles.block}>
              <div className={styles.row}>
                <span className={styles.rowTitle}>{t("theme")}</span>
              </div>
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
          </div>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("shortcuts")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("shortcuts")}</span>
                <span className={styles.rowMeta}>{t("shortcutsMeta")}</span>
              </span>
              <Button onClick={() => go({ name: "shortcuts" })}>{t("change")}</Button>
            </div>
          </div>
        </section>
        <MachineSection />
        <VoiceSection />
        <UpdatesSection />
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("notifications")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("notifyTitle")}</span>
                <span className={styles.rowMeta}>{t("notifyMeta")}</span>
              </span>
              <Toggle on={prefs.enabled} onChange={(v) => prefs.update({ enabled: v })} label={t("notifications")} />
            </div>
            <div className={styles.row}>
              <span className={styles.rowTitle}>{t("sound")}</span>
              <Toggle on={prefs.sound} onChange={(v) => prefs.update({ sound: v })} label={t("soundLabel")} />
            </div>
            {mutedHere.map((f) => (
              <div key={f.id} className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>
                    {f.id} · {f.title}
                  </span>
                  <span className={styles.rowMeta}>{t("muted")}</span>
                </span>
                <Button kind="ghost" onClick={() => prefs.toggleMute(muteKey(repo.path, f.id))}>
                  {t("unmute")}
                </Button>
              </div>
            ))}
          </div>
          <p className={styles.help}>{t("muteHelp")}</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("agents")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("runTitle")}</span>
                <span className={styles.rowMeta}>{t("runMeta")}</span>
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
                <span className={styles.rowMeta}>{t("defaultsMeta")}</span>
              </span>
              <Button onClick={() => openSetup(true)}>{t("repoSetup")}</Button>
            </div>
          </div>
        </section>
        <UsageSection />
        <GetReadySection repo={repo} />
        <StorageSection repo={repo} />
        <ProjectsSection repo={repo} />
        <HostsSection />
        <PhoneSection />
        <AccountsSection />
        <AgentClisSection />
        <AgentToolsSection repo={repo} />
        <PluginsSection />
        <CliSection />
        <AgentLinksSection />
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("privacy")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("noUsage")}</span>
                <span className={styles.rowMeta}>{t("noUsageMeta")}</span>
              </span>
            </div>
          </div>
          <CrashReports />
        </section>
        <GitHosts repo={repo} />
        <Integrations repo={repo} />
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("bots")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("bots")}</span>
                <span className={styles.rowMeta}>{t("botsMeta")}</span>
              </span>
              <Button onClick={() => go({ name: "bots" })}>{t("openBots")}</Button>
            </div>
          </div>
        </section>
        <Folders repo={repo} />
      </div>
    </>
  );
}
