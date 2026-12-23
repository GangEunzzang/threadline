import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type PingKind, type PingPrefs, type PingTarget, type PingView, type RepoInfo } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { muteKey, PAUSE_MS, pausedNow, useNotifyPrefs } from "../../shared/notifyPrefs";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago, resetTime } from "../../shared/time";
import { Toggle } from "./Toggle";
import base from "./Settings.module.css";
import styles from "./Notifications.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "notifyTitle" | "notifyMeta" | "sound" | "soundLabel" | "muted" | "unmute" | "muteHelp" | "closedTitle" | "closedMeta"
  | "whatTitle" | "question" | "questionMeta" | "spec" | "specMeta" | "design" | "designMeta" | "failed" | "failedMeta" | "ship" | "shipMeta"
  | "quiet" | "quietMeta" | "from" | "to" | "group" | "groupMeta" | "now" | "s20" | "m1" | "m5"
  | "discord" | "discordMeta" | "discordHow" | "slack" | "slackMeta" | "slackHow" | "hookLabel" | "save" | "remove" | "test" | "sent" | "saved"
  | "useBot" | "useBotMeta" | "inChannel" | "whereTitle" | "brief" | "briefMeta" | "briefAt" | "viaBot" | "viaHook" | "channel" | "channelHint" | "on" | "loadFailed" | "retry" | "lastSent" | "lastFailed" | "botChannel"
  | "menuBar" | "menuBarMeta" | "pause" | "pauseMeta" | "pausedUntil" | "pauseHour" | "resume"
> = {
  en: {
    title: "Notifications",
    notifyTitle: "Notify me when I’m in another app",
    notifyMeta: "When an agent finishes, designs are ready, checks finish or a feature ships.",
    sound: "Play a sound",
    soundLabel: "Notification sound",
    muted: "Muted",
    unmute: "Unmute",
    muteHelp: "Mute a single feature with Mute at the top of its screen.",
    closedTitle: "Also when Threadline is closed",
    closedMeta: "The background service tells macOS when no window is open.",
    whatTitle: "What pings you",
    question: "The agent asks you something",
    questionMeta: "A question, a permission or an app it wants to use",
    spec: "A spec is ready to approve",
    specMeta: "The agent finished a draft",
    design: "Designs are ready to pick",
    designMeta: "A design round came back",
    failed: "Something failed",
    failedMeta: "A run, checks or CI on the pull request",
    ship: "Ready to ship",
    shipMeta: "Checks passed and nothing else is left",
    quiet: "Quiet hours",
    quietMeta: "Nothing is sent between these times. The Brief keeps what came in.",
    from: "From",
    to: "To",
    group: "Group pings",
    groupMeta: "Pings that arrive close together go out as one message.",
    now: "Right away",
    s20: "20 s",
    m1: "1 min",
    m5: "5 min",
    discord: "Discord",
    discordMeta: "Posts in a channel through a webhook.",
    discordHow: "In Discord: channel settings → Integrations → Webhooks → New webhook → Copy webhook URL.",
    slack: "Slack",
    slackMeta: "Posts in a channel through Threadline’s Slack bot or a webhook.",
    slackHow: "In Slack: create an app → Incoming Webhooks → Add new webhook → copy the URL.",
    hookLabel: "Webhook URL",
    save: "Save",
    remove: "Remove",
    test: "Send test",
    sent: "Test sent to {place}.",
    saved: "Saved. The address stays in the macOS keychain.",
    useBot: "Use the Slack bot",
    inChannel: "The bot posts in {channel}",
    whereTitle: "Where pings go",
    brief: "Daily brief",
    briefMeta: "What changed, what is blocked and what needs you, once a day.",
    briefAt: "Time of the daily brief",
    useBotMeta: "Threadline’s Slack bot is set up. Pings can come from it.",
    viaBot: "Bot",
    viaHook: "Webhook",
    channel: "Channel",
    channelHint: "#channel or channel ID",
    on: "On",
    loadFailed: "Couldn’t load the notification settings.",
    retry: "Try again",
    lastSent: "Last ping {when}",
    lastFailed: "{place} didn’t take the last ping: {error}",
    botChannel: "Invite the bot to the channel first.",
    menuBar: "Show in the menu bar",
    menuBarMeta: "How many features wait on you, with what is waiting, running and failed.",
    pause: "Pause notifications",
    pauseMeta: "Nothing is sent for an hour, and the menu bar count hides.",
    pausedUntil: "Paused until {time}",
    pauseHour: "Pause for 1 hour",
    resume: "Resume",
  },
  ko: {
    title: "알림",
    notifyTitle: "다른 앱을 쓰는 중에도 알려 주기",
    notifyMeta: "에이전트 작업이 끝나거나, 디자인 시안이 나오거나, 점검이 끝나거나, 기능이 출시되면 알려요.",
    sound: "소리 내기",
    soundLabel: "알림 소리",
    muted: "알림 꺼짐",
    unmute: "알림 켜기",
    muteHelp: "기능 하나만 알림을 끄려면 그 기능 화면 위쪽에서 꺼요.",
    closedTitle: "Threadline을 닫았을 때도",
    closedMeta: "창이 없으면 백그라운드 서비스가 macOS 알림을 보내요.",
    whatTitle: "알림 받을 때",
    question: "에이전트의 질문",
    questionMeta: "질문, 권한 요청, 앱 사용 요청",
    spec: "승인할 스펙",
    specMeta: "에이전트가 초안 완료",
    design: "고를 디자인 시안",
    designMeta: "디자인 라운드 도착",
    failed: "실패",
    failedMeta: "실행, 점검, PR의 CI",
    ship: "출시 준비 완료",
    shipMeta: "점검 통과, 남은 일 없음",
    quiet: "방해 금지 시간",
    quietMeta: "이 시간에는 보내지 않아요. 들어온 일은 브리핑에 남아요.",
    from: "시작",
    to: "끝",
    group: "알림 묶기",
    groupMeta: "가까이 들어온 알림을 메시지 하나로",
    now: "바로",
    s20: "20초",
    m1: "1분",
    m5: "5분",
    discord: "Discord",
    discordMeta: "웹훅으로 채널에 게시",
    discordHow: "Discord: 채널 설정 → 연동 → 웹후크 → 새 웹후크 → 웹후크 URL 복사",
    slack: "Slack",
    slackMeta: "Threadline Slack 봇이나 웹훅으로 채널에 게시",
    slackHow: "Slack: 앱 만들기 → Incoming Webhooks → Add new webhook → URL 복사",
    hookLabel: "웹훅 URL",
    save: "저장",
    remove: "삭제",
    test: "테스트 보내기",
    sent: "{place}에 테스트를 보냈어요.",
    saved: "저장했어요. 주소는 macOS 키체인에 있어요.",
    useBot: "Slack 봇 쓰기",
    inChannel: "봇이 {channel}에 게시",
    whereTitle: "알림 보낼 곳",
    brief: "매일 브리핑",
    briefMeta: "바뀐 것, 막힌 일, 내 차례를 하루 한 번",
    briefAt: "매일 브리핑 시간",
    useBotMeta: "Threadline Slack 봇이 준비돼 있어요. 봇이 알림을 보낼 수 있어요.",
    viaBot: "봇",
    viaHook: "웹훅",
    channel: "채널",
    channelHint: "#채널 또는 채널 ID",
    on: "켜짐",
    loadFailed: "알림 설정을 불러오지 못했어요.",
    retry: "다시 시도",
    lastSent: "마지막 알림 {when}",
    lastFailed: "{place}이(가) 마지막 알림을 받지 못했어요: {error}",
    botChannel: "먼저 봇을 채널에 초대해 주세요.",
    menuBar: "메뉴 막대에 표시",
    menuBarMeta: "나를 기다리는 기능 수와 대기·실행 중·실패 목록",
    pause: "알림 일시 중지",
    pauseMeta: "1시간 동안 보내지 않고, 메뉴 막대 숫자도 숨겨요.",
    pausedUntil: "{time}까지 일시 중지",
    pauseHour: "1시간 일시 중지",
    resume: "다시 받기",
  },
};

const KINDS: { kind: PingKind; title: "question" | "spec" | "design" | "failed" | "ship"; meta: "questionMeta" | "specMeta" | "designMeta" | "failedMeta" | "shipMeta" }[] = [
  { kind: "question", title: "question", meta: "questionMeta" },
  { kind: "spec", title: "spec", meta: "specMeta" },
  { kind: "design", title: "design", meta: "designMeta" },
  { kind: "failed", title: "failed", meta: "failedMeta" },
  { kind: "ship", title: "ship", meta: "shipMeta" },
];

const GROUPS = [
  { secs: 0, label: "now" },
  { secs: 20, label: "s20" },
  { secs: 60, label: "m1" },
  { secs: 300, label: "m5" },
] as const;

const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const minutes = (s: string) => {
  const [h = NaN, m = NaN] = s.split(":").map(Number);
  return Number.isFinite(h) && Number.isFinite(m) ? h * 60 + m : null;
};

function HookForm({ target, placeholder, onSaved }: { target: PingTarget; placeholder: string; onSaved: (v: PingView) => void }) {
  const t = useT(text);
  const [url, setUrl] = useState("");
  const save = useMutation({ mutationFn: () => call("pings.hook", { target, url }), onSuccess: (v) => (setUrl(""), onSaved(v)) });
  return (
    <div className={styles.hookForm}>
      <input
        className={base.input}
        type="password"
        autoComplete="off"
        spellCheck={false}
        aria-label={t("hookLabel")}
        placeholder={placeholder}
        value={url}
        onChange={(e) => setUrl(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing && url.trim()) save.mutate();
        }}
      />
      <Button disabled={!url.trim() || save.isPending} onClick={() => save.mutate()}>
        {t("save")}
      </Button>
      {save.error && (
        <div className={styles.formError}>
          <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>
        </div>
      )}
    </div>
  );
}

export function NotificationsSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const prefs = useNotifyPrefs();
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const mutedHere = (features.data ?? []).filter((f) => prefs.muted.includes(muteKey(repo.path, f.id)));
  const view = useQuery({ queryKey: keys.pings, queryFn: () => call("pings.get") });
  const put = (v: PingView) => client.setQueryData(keys.pings, v);
  const save = useMutation({ mutationFn: (p: PingPrefs) => call("pings.save", { prefs: p }), onSuccess: put });
  const remove = useMutation({ mutationFn: (target: PingTarget) => call("pings.hook", { target, url: "" }), onSuccess: put });
  const [sent, setSent] = useState<string | null>(null);
  const test = useMutation({
    mutationFn: (target: PingTarget) => call("pings.test", { target }).then(() => target),
    onSuccess: (target) => setSent(target === "discord" ? "Discord" : target === "slack" ? "Slack" : "macOS"),
  });
  const [savedNote, setSavedNote] = useState(false);
  const [channel, setChannel] = useState<string | null>(null);

  const v = view.data;
  const p = v?.prefs;
  const change = (c: Partial<PingPrefs>) => p && save.mutate({ ...p, ...c });
  const error = (save.error ?? remove.error ?? test.error)?.message ?? null;
  const failed = v?.last?.failed[0];
  const place = (target: PingTarget) => (target === "discord" ? "Discord" : target === "slack" ? "Slack" : "macOS");
  const slackChannel = channel ?? p?.slack_channel ?? "";
  const [now, setNow] = useState(() => Date.now());
  const until = p?.paused_until_ms ?? null;
  useEffect(() => {
    if (until === null || until <= Date.now()) return;
    const timer = window.setTimeout(() => setNow(Date.now()), until - Date.now() + 50);
    return () => window.clearTimeout(timer);
  }, [until]);
  const paused = !!p && pausedNow(p, now);

  return (
    <section className={base.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {error && (
        <Notice
          onDismiss={() => {
            save.reset();
            remove.reset();
            test.reset();
          }}
        >
          {error}
        </Notice>
      )}
      {sent && (
        <Notice tone="info" onDismiss={() => setSent(null)}>
          {t("sent", { place: sent })}
        </Notice>
      )}
      {savedNote && (
        <Notice tone="info" onDismiss={() => setSavedNote(false)}>
          {t("saved")}
        </Notice>
      )}
      {failed && <Notice>{t("lastFailed", { place: place(failed.target), error: failed.error })}</Notice>}
      <div className={base.card}>
        <div className={base.row}>
          <span className={base.rowText}>
            <span className={base.rowTitle}>{t("notifyTitle")}</span>
            <span className={base.rowMeta}>{t("notifyMeta")}</span>
          </span>
          <Toggle on={prefs.enabled} onChange={(on) => prefs.update({ enabled: on })} label={t("title")} />
        </div>
        <div className={base.row}>
          <span className={base.rowText}>
            <span className={base.rowTitle}>{t("closedTitle")}</span>
            <span className={base.rowMeta}>{t("closedMeta")}</span>
            {p && (
              <span className={base.rowLinks}>
                <button type="button" className={base.textLink} onClick={() => test.mutate("mac")} disabled={test.isPending}>
                  {t("test")}
                </button>
              </span>
            )}
          </span>
          <Toggle on={p?.mac ?? false} disabled={!p} onChange={(mac) => change({ mac })} label={t("closedTitle")} />
        </div>
        <div className={base.row}>
          <span className={base.rowTitle}>{t("sound")}</span>
          <Toggle on={prefs.sound} onChange={(sound) => prefs.update({ sound })} label={t("soundLabel")} />
        </div>
        <div className={base.row}>
          <span className={base.rowText}>
            <span className={base.rowTitle}>{t("menuBar")}</span>
            <span className={base.rowMeta}>{t("menuBarMeta")}</span>
          </span>
          <Toggle on={prefs.menuBar} onChange={(menuBar) => prefs.update({ menuBar })} label={t("menuBar")} />
        </div>
        {mutedHere.map((f) => (
          <div key={f.id} className={base.row}>
            <span className={base.rowText}>
              <span className={base.rowTitle}>
                {f.id} · {f.title}
              </span>
              <span className={base.rowMeta}>{t("muted")}</span>
            </span>
            <Button kind="ghost" onClick={() => prefs.toggleMute(muteKey(repo.path, f.id))}>
              {t("unmute")}
            </Button>
          </div>
        ))}
      </div>
      <p className={base.help}>{t("muteHelp")}</p>

      {view.isError ? (
        <div className={base.card}>
          <div className={base.row}>
            <span className={base.rowTitle}>{t("loadFailed")}</span>
            <Button onClick={() => void view.refetch()}>{t("retry")}</Button>
          </div>
        </div>
      ) : !p ? (
        <div className={base.card}>
          <div className={base.skeleton} />
          <div className={base.skeleton} />
        </div>
      ) : (
        <>
          <h3 className={base.subTitle}>{t("whatTitle")}</h3>
          <div className={base.card}>
            {KINDS.map((k) => (
              <div key={k.kind} className={base.row}>
                <span className={base.rowText}>
                  <span className={base.rowTitle}>{t(k.title)}</span>
                  <span className={base.rowMeta}>{t(k.meta)}</span>
                </span>
                <Toggle on={!p.off.includes(k.kind)} onChange={(on) => change({ off: on ? p.off.filter((o) => o !== k.kind) : [...p.off, k.kind] })} label={t(k.title)} />
              </div>
            ))}
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("quiet")}</span>
                <span className={base.rowMeta}>{t("quietMeta")}</span>
              </span>
              {p.quiet && (
                <span className={styles.times}>
                  <input
                    type="time"
                    className={styles.time}
                    aria-label={t("from")}
                    value={hhmm(p.quiet.from)}
                    onChange={(e) => {
                      const m = minutes(e.target.value);
                      if (m !== null && p.quiet) change({ quiet: { ...p.quiet, from: m } });
                    }}
                  />
                  <span className={styles.dash}>–</span>
                  <input
                    type="time"
                    className={styles.time}
                    aria-label={t("to")}
                    value={hhmm(p.quiet.to)}
                    onChange={(e) => {
                      const m = minutes(e.target.value);
                      if (m !== null && p.quiet) change({ quiet: { ...p.quiet, to: m } });
                    }}
                  />
                </span>
              )}
              <Toggle on={!!p.quiet} onChange={(on) => change({ quiet: on ? { from: 22 * 60, to: 8 * 60 } : null })} label={t("quiet")} />
            </div>
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("pause")}</span>
                <span className={base.rowMeta}>{paused && until !== null ? t("pausedUntil", { time: resetTime(until, now) }) : t("pauseMeta")}</span>
              </span>
              <Button
                disabled={save.isPending}
                onClick={() => {
                  const at = Date.now();
                  setNow(at);
                  change({ paused_until_ms: paused ? null : at + PAUSE_MS });
                }}
              >
                {paused ? t("resume") : t("pauseHour")}
              </Button>
            </div>
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("group")}</span>
                <span className={base.rowMeta}>{t("groupMeta")}</span>
              </span>
              <span className={base.segment} role="radiogroup" aria-label={t("group")}>
                {GROUPS.map((g) => (
                  <button key={g.secs} role="radio" aria-checked={p.debounce_secs === g.secs} className={p.debounce_secs === g.secs ? base.segOn : base.seg} onClick={() => change({ debounce_secs: g.secs })}>
                    {t(g.label)}
                  </button>
                ))}
              </span>
            </div>
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("brief")}</span>
                <span className={base.rowMeta}>{t("briefMeta")}</span>
              </span>
              {p.brief_at !== null && (
                <input
                  type="time"
                  className={styles.time}
                  aria-label={t("briefAt")}
                  value={hhmm(p.brief_at)}
                  onChange={(e) => {
                    const m = minutes(e.target.value);
                    if (m !== null) change({ brief_at: m });
                  }}
                />
              )}
              <Toggle on={p.brief_at !== null} onChange={(on) => change({ brief_at: on ? 9 * 60 : null })} label={t("brief")} />
            </div>
          </div>

          <h3 className={base.subTitle}>{t("whereTitle")}</h3>
          <div className={base.card}>
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("discord")}</span>
                <span className={base.rowMetaWrap}>{v.discord_hook ? "discord.com/api/webhooks/••••" : t("discordHow")}</span>
                {v.discord_hook && (
                  <span className={base.rowLinks}>
                    <button type="button" className={base.textLink} onClick={() => test.mutate("discord")} disabled={test.isPending}>
                      {t("test")}
                    </button>
                    <button type="button" className={base.textLink} onClick={() => remove.mutate("discord")}>
                      {t("remove")}
                    </button>
                  </span>
                )}
              </span>
              {v.discord_hook && <Toggle on={p.discord} onChange={(discord) => change({ discord })} label={t("discord")} />}
            </div>
            {!v.discord_hook && (
              <HookForm
                target="discord"
                placeholder="https://discord.com/api/webhooks/…"
                onSaved={(nv) => {
                  put(nv);
                  setSavedNote(true);
                }}
              />
            )}
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("slack")}</span>
                <span className={base.rowMetaWrap}>
                  {p.slack_via === "bot" && v.slack_bot ? (p.slack_channel ? t("inChannel", { channel: p.slack_channel }) : t("useBotMeta")) : v.slack_hook ? "hooks.slack.com/services/••••" : t("slackHow")}
                </span>
                {((p.slack_via === "webhook" && v.slack_hook) || (p.slack_via === "bot" && v.slack_bot && p.slack_channel)) && (
                  <span className={base.rowLinks}>
                    <button type="button" className={base.textLink} onClick={() => test.mutate("slack")} disabled={test.isPending}>
                      {t("test")}
                    </button>
                    {p.slack_via === "webhook" && v.slack_hook && (
                      <button type="button" className={base.textLink} onClick={() => remove.mutate("slack")}>
                        {t("remove")}
                      </button>
                    )}
                  </span>
                )}
              </span>
              {v.slack_bot && (
                <span className={base.segment} role="radiogroup" aria-label={t("slack")}>
                  {(["bot", "webhook"] as const).map((via) => (
                    <button key={via} role="radio" aria-checked={p.slack_via === via} className={p.slack_via === via ? base.segOn : base.seg} onClick={() => change({ slack_via: via })}>
                      {via === "bot" ? t("viaBot") : t("viaHook")}
                    </button>
                  ))}
                </span>
              )}
              {((p.slack_via === "webhook" && v.slack_hook) || (p.slack_via === "bot" && v.slack_bot && p.slack_channel)) && <Toggle on={p.slack} onChange={(slack) => change({ slack })} label={t("slack")} />}
            </div>
            {p.slack_via === "webhook" && v.slack_bot && !v.slack_hook && (
              <div className={base.row}>
                <span className={base.rowText}>
                  <span className={base.rowTitle}>{t("useBot")}</span>
                  <span className={base.rowMeta}>{t("useBotMeta")}</span>
                </span>
                <Button onClick={() => change({ slack_via: "bot" })}>
                  {t("useBot")}
                </Button>
              </div>
            )}
            {p.slack_via === "bot" && v.slack_bot && (
              <div className={styles.hookForm}>
                <input
                  className={base.input}
                  aria-label={t("channel")}
                  placeholder={t("channelHint")}
                  value={slackChannel}
                  onChange={(e) => setChannel(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.nativeEvent.isComposing) change({ slack_channel: slackChannel, slack: !!slackChannel.trim() });
                  }}
                />
                <Button disabled={slackChannel.trim() === p.slack_channel} onClick={() => change({ slack_channel: slackChannel, slack: !!slackChannel.trim() })}>
                  {t("save")}
                </Button>
                <span className={styles.formHint}>{t("botChannel")}</span>
              </div>
            )}
            {p.slack_via === "webhook" && !v.slack_hook && (
              <HookForm
                target="slack"
                placeholder="https://hooks.slack.com/services/…"
                onSaved={(nv) => {
                  put(nv);
                  setSavedNote(true);
                }}
              />
            )}
          </div>
          {v.last && (
            <p className={base.help}>
              {t("lastSent", { when: ago(v.last.at_ms) })}
              {v.last.delivered.length > 0 && (
                <span className={styles.delivered}>
                  {v.last.delivered.map((d) => (
                    <Badge key={d} tone="ok">
                      {place(d)}
                    </Badge>
                  ))}
                </span>
              )}
            </p>
          )}
        </>
      )}
    </section>
  );
}
