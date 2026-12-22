import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type GroupBy, type RepoInfo, type Report, type ReportSettings, type ReportTemplate } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useMemo, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { resetTime } from "../../shared/time";
import { useLinearView } from "../../entities/linear";
import { clockOf, dayOf, minuteOf, mondayOf, reportBlocks, type ReportBlock } from "./report";
import styles from "./Report.module.css";

type Choice = "this_week" | "last_week" | "since_last" | "custom";
type Format = "markdown" | "text";

const text: Dict<
  | "allWork" | "title" | "period" | "p_this_week" | "p_last_week" | "p_since_last" | "p_custom" | "from" | "to" | "scope" | "thisRepo" | "allRepos" | "format" | "f_markdown" | "f_text"
  | "copy" | "copied" | "polish" | "polishing" | "polishTitle" | "polished" | "undo" | "template" | "loading" | "loadFailed" | "retry"
  | "emptyTitle" | "emptyBody" | "tryLastWeek" | "collect" | "notCollected" | "notCollectedOne" | "setUp" | "plainLabel"
  | "prepared" | "showPrepared" | "showLive" | "preparedShown"
  | "headings" | "headingsMeta" | "h_done" | "h_doing" | "h_next" | "group" | "groupMeta" | "g_issue" | "g_area" | "g_day" | "g_cycle" | "g_project" | "commits" | "commitsMeta" | "everyone" | "everyoneMeta" | "schedule" | "scheduleMeta" | "scheduleAt" | "day_0" | "day_1" | "day_2" | "day_3" | "day_4" | "day_5" | "day_6" | "weekday" | "time"
> = {
  en: {
    allWork: "All work",
    title: "Report",
    period: "Period",
    p_this_week: "This week",
    p_last_week: "Last week",
    p_since_last: "Since last report",
    p_custom: "Custom",
    from: "From",
    to: "to",
    scope: "Repositories",
    thisRepo: "{name}",
    allRepos: "All repositories",
    format: "Format",
    f_markdown: "Markdown",
    f_text: "Plain text",
    copy: "Copy",
    copied: "Copied",
    polish: "Polish wording",
    polishing: "Polishing…",
    polishTitle: "Asks this repository’s agent to reword the sentences. Entries, numbers and links stay as they are, or its version isn’t used.",
    polished: "Wording polished by the agent. Facts and structure are unchanged.",
    undo: "Undo",
    template: "Template",
    loading: "Writing the report from what was collected…",
    loadFailed: "Couldn’t write the report: {error}",
    retry: "Try again",
    emptyTitle: "Nothing to report for this period",
    emptyBody: "No feature or collected work landed, moved or is open in it.",
    tryLastWeek: "Show last week",
    collect: "Collect work outside Threadline",
    notCollected: "Work outside Threadline isn’t collected for {names}, so only their features are in here.",
    notCollectedOne: "Work outside Threadline isn’t collected for {names}, so only its features are in here.",
    setUp: "Set up",
    plainLabel: "The report as plain text",
    prepared: "A report for {span} was prepared on schedule {when}. It wasn’t sent anywhere.",
    showPrepared: "Show it",
    showLive: "Back to the live report",
    preparedShown: "Showing the report prepared {when}.",
    headings: "Headings",
    headingsMeta: "Leave one empty to use the app’s own word.",
    h_done: "Done",
    h_doing: "In progress",
    h_next: "Next",
    group: "Group by",
    groupMeta: "Issue keeps one entry per issue key, feature or thread. Cycle and Project come from Linear when it is connected.",
    g_issue: "Issue",
    g_area: "Area",
    g_day: "Day",
    g_cycle: "Cycle",
    g_project: "Project",
    commits: "List commits",
    commitsMeta: "Each entry’s commits under its pull requests.",
    everyone: "Everyone’s work",
    everyoneMeta: "Also collected work with none of your commits, sessions or open pull requests in it. Off: only yours.",
    schedule: "Prepare it every week",
    scheduleMeta: "Last week’s report is written at this time and you are told. It is never sent anywhere by itself.",
    scheduleAt: "Prepared every {day} at {time}.",
    day_0: "Monday",
    day_1: "Tuesday",
    day_2: "Wednesday",
    day_3: "Thursday",
    day_4: "Friday",
    day_5: "Saturday",
    day_6: "Sunday",
    weekday: "Day of the week",
    time: "Time",
  },
  ko: {
    allWork: "전체 작업",
    title: "보고서",
    period: "기간",
    p_this_week: "이번 주",
    p_last_week: "지난주",
    p_since_last: "지난 보고 이후",
    p_custom: "직접 지정",
    from: "시작",
    to: "~",
    scope: "저장소",
    thisRepo: "{name}",
    allRepos: "모든 저장소",
    format: "형식",
    f_markdown: "마크다운",
    f_text: "일반 텍스트",
    copy: "복사",
    copied: "복사됨",
    polish: "문장 다듬기",
    polishing: "다듬는 중…",
    polishTitle: "이 저장소의 에이전트에게 문장만 다듬어 달라고 해요. 항목, 숫자, 링크가 달라지면 쓰지 않아요.",
    polished: "에이전트가 문장을 다듬었어요. 내용과 구조는 그대로예요.",
    undo: "되돌리기",
    template: "템플릿",
    loading: "모은 기록으로 보고서를 쓰는 중…",
    loadFailed: "보고서를 쓰지 못했어요: {error}",
    retry: "다시 시도",
    emptyTitle: "이 기간에 보고할 작업 없음",
    emptyBody: "끝나거나 진행됐거나 열려 있는 기능·수집된 작업이 없어요.",
    tryLastWeek: "지난주 보기",
    collect: "Threadline 밖 작업 모으기",
    notCollected: "{names}은(는) Threadline 밖 작업을 모으지 않아 기능만 들어 있어요.",
    notCollectedOne: "{names}은(는) Threadline 밖 작업을 모으지 않아 기능만 들어 있어요.",
    setUp: "설정",
    plainLabel: "일반 텍스트 보고서",
    prepared: "{span} 보고서를 {when}에 예약대로 준비했어요. 어디에도 보내지 않았어요.",
    showPrepared: "보기",
    showLive: "지금 보고서로",
    preparedShown: "{when}에 준비한 보고서",
    headings: "제목",
    headingsMeta: "비워 두면 앱의 기본 단어를 써요.",
    h_done: "한 일",
    h_doing: "진행 중",
    h_next: "할 일",
    group: "묶는 기준",
    groupMeta: "이슈는 이슈 키·기능·스레드마다 한 항목이에요. 사이클과 프로젝트는 Linear가 연결돼 있을 때 Linear에서 가져와요.",
    g_issue: "이슈",
    g_area: "영역",
    g_day: "날짜",
    g_cycle: "사이클",
    g_project: "프로젝트",
    commits: "커밋 목록",
    commitsMeta: "항목마다 PR 아래에 커밋을 적어요.",
    everyone: "모두의 작업",
    everyoneMeta: "내 커밋·세션·열린 PR이 없는 수집된 작업도 넣어요. 끄면 내 작업만 나와요.",
    schedule: "매주 준비",
    scheduleMeta: "이 시각에 지난주 보고서를 써 두고 알려 줘요. 알아서 어디에 보내지는 않아요.",
    scheduleAt: "매주 {day} {time}에 준비",
    day_0: "월요일",
    day_1: "화요일",
    day_2: "수요일",
    day_3: "목요일",
    day_4: "금요일",
    day_5: "토요일",
    day_6: "일요일",
    weekday: "요일",
    time: "시각",
  },
};

const CHOICES: Choice[] = ["this_week", "last_week", "since_last", "custom"];
const GROUPS: GroupBy[] = ["issue", "area", "day"];
const TRACKER_GROUPS: GroupBy[] = ["cycle", "project"];
const MERGED = new Set(["merged", "병합됨"]);
const OPEN = new Set(["open", "draft", "열림", "초안"]);
const settingsKey = (repo: string) => ["report-settings", repo] as const;

function span(from: number, to: number): string {
  const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  return `${day(from)} – ${day(to - 1)}`;
}

function Block({ block }: { block: ReportBlock }) {
  switch (block.kind) {
    case "title":
      return <h1 className={styles.docTitle}>{block.text}</h1>;
    case "facts":
      return (
        <p className={styles.facts}>
          {block.parts.map((part, i) => (
            <span key={i} className={i === 0 ? `${styles.fact} ${styles.factLead}` : styles.fact}>
              {part}
            </span>
          ))}
        </p>
      );
    case "section":
      return <h2 className={styles.section}>{block.text}</h2>;
    case "group":
      return <h3 className={styles.group}>{block.text}</h3>;
    case "entry":
      return (
        <p className={styles.entry}>
          <span className={styles.entryName}>{block.name}</span>
          {block.text && <span className={styles.entrySep}>—</span>}
          {block.text}
        </p>
      );
    case "pr":
      return (
        <div className={styles.sub}>
          {block.url ? (
            <a className={styles.subNumber} href={block.url} target="_blank" rel="noreferrer">
              #{block.number}
            </a>
          ) : (
            <span className={styles.subNumber}>#{block.number}</span>
          )}
          <span className={styles.subTitle} title={block.title}>
            {block.title}
          </span>
          <span className={styles.subState}>
            <span className={`${styles.dot} ${MERGED.has(block.state) ? styles.dot_merged : OPEN.has(block.state) ? styles.dot_open : ""}`} aria-hidden />
            {block.state}
          </span>
        </div>
      );
    case "commit":
      return (
        <div className={styles.sub}>
          <span className={styles.sha}>{block.sha}</span>
          <span className={styles.subTitle} title={block.text}>
            {block.text}
          </span>
        </div>
      );
    default:
      return <p className={styles.note}>{block.text}</p>;
  }
}

function TemplatePanel({ repo, settings, onSave, busy }: { repo: string; settings: ReportSettings; onSave: (next: ReportSettings) => void; busy: boolean }) {
  const tracker = useLinearView(repo).data?.link === "connected";
  const t = useT(text);
  const [draft, setDraft] = useState<Partial<Record<"done" | "doing" | "next", string>>>({});
  const template = settings.template;
  const set = (patch: Partial<ReportTemplate>) => onSave({ ...settings, template: { ...template, ...patch } });
  const commit = (key: "done" | "doing" | "next") => {
    const value = draft[key];
    if (value !== undefined && value.trim() !== template[key]) set({ [key]: value });
    setDraft((d) => ({ ...d, [key]: undefined }));
  };
  const schedule = settings.schedule;
  const setSchedule = (patch: Partial<ReportSettings["schedule"]>) => onSave({ ...settings, schedule: { ...schedule, ...patch } });
  return (
    <section className={`${styles.card} ${styles.template}`} aria-label={t("template")}>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("headings")}</span>
          <span className={styles.rowMeta}>{t("headingsMeta")}</span>
        </span>
        <span className={styles.headings}>
          {(["done", "doing", "next"] as const).map((key) => (
            <input
              key={key}
              className={`${styles.field} ${styles.heading}`}
              value={draft[key] ?? template[key]}
              placeholder={t(`h_${key}`)}
              aria-label={t(`h_${key}`)}
              onChange={(e) => setDraft((d) => ({ ...d, [key]: e.target.value }))}
              onBlur={() => commit(key)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
              }}
            />
          ))}
        </span>
      </div>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("group")}</span>
          <span className={styles.rowMeta}>{t("groupMeta")}</span>
        </span>
        <span className={styles.segment} role="radiogroup" aria-label={t("group")}>
          {[...GROUPS, ...(tracker || TRACKER_GROUPS.includes(template.group_by) ? TRACKER_GROUPS : [])].map((g) => (
            <button key={g} role="radio" aria-checked={template.group_by === g} className={template.group_by === g ? styles.segOn : styles.seg} disabled={busy} onClick={() => set({ group_by: g })}>
              {t(`g_${g}`)}
            </button>
          ))}
        </span>
      </div>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("commits")}</span>
          <span className={styles.rowMeta}>{t("commitsMeta")}</span>
        </span>
        <button role="switch" aria-checked={template.commits} aria-label={t("commits")} className={template.commits ? styles.switchOn : styles.switch} disabled={busy} onClick={() => set({ commits: !template.commits })} />
      </div>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("everyone")}</span>
          <span className={styles.rowMeta}>{t("everyoneMeta")}</span>
        </span>
        <button role="switch" aria-checked={template.everyone} aria-label={t("everyone")} className={template.everyone ? styles.switchOn : styles.switch} disabled={busy} onClick={() => set({ everyone: !template.everyone })} />
      </div>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{t("schedule")}</span>
          <span className={styles.rowMeta}>{schedule.on ? `${t("scheduleAt", { day: t(`day_${schedule.weekday}` as "day_0"), time: clockOf(schedule.minute) })} ${t("scheduleMeta")}` : t("scheduleMeta")}</span>
        </span>
        {schedule.on && (
          <>
            <select className={styles.field} value={schedule.weekday} aria-label={t("weekday")} onChange={(e) => setSchedule({ weekday: Number(e.target.value) })}>
              {[0, 1, 2, 3, 4, 5, 6].map((d) => (
                <option key={d} value={d}>
                  {t(`day_${d}` as "day_0")}
                </option>
              ))}
            </select>
            <input
              type="time"
              className={styles.field}
              value={clockOf(schedule.minute)}
              aria-label={t("time")}
              onChange={(e) => {
                const minute = minuteOf(e.target.value);
                if (minute !== null) setSchedule({ minute });
              }}
            />
          </>
        )}
        <button role="switch" aria-checked={schedule.on} aria-label={t("schedule")} className={schedule.on ? styles.switchOn : styles.switch} disabled={busy} onClick={() => setSchedule({ on: !schedule.on })} />
      </div>
    </section>
  );
}

/** What was done, what is in progress and what is next, written from the features and the collected work, ready to copy. */
export function ReportScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const repos = useRoute((s) => s.repos);
  const client = useQueryClient();
  const [choice, setChoice] = useState<Choice>("this_week");
  const [from, setFrom] = useState(() => dayOf(mondayOf(Date.now())));
  const [to, setTo] = useState(() => dayOf(Date.now()));
  const [all, setAll] = useState(false);
  const [format, setFormat] = useState<Format>("markdown");
  const [editing, setEditing] = useState(false);
  const [copied, setCopied] = useState(false);
  const [polished, setPolished] = useState<{ of: string; markdown: string } | null>(null);
  const [showPrepared, setShowPrepared] = useState(false);
  const many = repos.length > 1;
  const scopeAll = many && all;
  const params = choice === "custom" ? { repo: repo.path, all: scopeAll, from, to } : { repo: repo.path, all: scopeAll, period: { kind: choice } };
  const report = useQuery({ queryKey: keys.report(repo.path, choice, scopeAll, choice === "custom" ? `${from}..${to}` : ""), queryFn: () => call("report.get", params), staleTime: 30_000 });
  const settings = useQuery({ queryKey: settingsKey(repo.path), queryFn: () => call("report.settings", { repo: repo.path }) });
  const save = useMutation({
    mutationFn: (next: ReportSettings) => call("report.set", { repo: repo.path, settings: next }),
    onMutate: (next) => client.setQueryData(settingsKey(repo.path), next),
    onSuccess: (saved) => {
      client.setQueryData(settingsKey(repo.path), saved);
      void client.invalidateQueries({ queryKey: ["report", repo.path] });
    },
  });
  const polish = useMutation({
    mutationFn: (r: Report) => call("report.polish", { repo: repo.path, markdown: r.markdown }).then((markdown) => ({ of: r.markdown, markdown })),
    onSuccess: setPolished,
  });
  const r = report.data;
  const prepared = settings.data?.prepared ?? null;
  const reworded = r && polished?.of === r.markdown ? polished.markdown : null;
  const markdown = showPrepared && prepared ? prepared.markdown : (reworded ?? r?.markdown ?? "");
  const plain = showPrepared && prepared ? prepared.text : (r?.text ?? "");
  const blocks = useMemo(() => reportBlocks(markdown), [markdown]);
  const pick = (next: Choice) => {
    setChoice(next);
    setShowPrepared(false);
    setCopied(false);
  };
  const copy = () => {
    void navigator.clipboard?.writeText(format === "markdown" ? markdown : plain).then(() => setCopied(true), () => undefined);
    if (r && !showPrepared) void call("report.mark", { repo: repo.path, to_ms: Math.min(r.to_ms, Date.now()) }).then((s) => client.setQueryData(settingsKey(repo.path), s), () => undefined);
  };
  const empty = !showPrepared && r?.empty;
  const uncollected = r && !showPrepared ? r.not_collected : [];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("allWork"), to: { name: "work" } }, { label: t("title") }]}
        right={
          <span className={styles.tools}>
            <Button kind="ghost" icon={<Icon name="tidy" size={14} />} title={t("polishTitle")} disabled={!r || r.empty || showPrepared || polish.isPending} onClick={() => r && polish.mutate(r)}>
              {polish.isPending ? t("polishing") : t("polish")}
            </Button>
            <Button kind="ghost" icon={<Icon name="settings" size={14} />} aria-pressed={editing} onClick={() => setEditing((v) => !v)}>
              {t("template")}
            </Button>
            <Button kind="primary" icon={<Icon name="copy" size={14} />} disabled={!markdown || !!empty} onClick={copy}>
              {copied ? t("copied") : t("copy")}
            </Button>
          </span>
        }
      />
      <div className={`${screenStyles.body} ${styles.page}`}>
        <div className={styles.bar}>
          <div className={styles.segment} role="tablist" aria-label={t("period")}>
            {CHOICES.map((c) => (
              <button key={c} role="tab" aria-selected={choice === c} className={choice === c ? styles.segOn : styles.seg} onClick={() => pick(c)}>
                {t(`p_${c}`)}
              </button>
            ))}
          </div>
          {choice === "custom" && (
            <span className={styles.dates}>
              <input type="date" className={styles.field} value={from} max={to} aria-label={t("from")} onChange={(e) => e.target.value && setFrom(e.target.value)} />
              {t("to")}
              <input type="date" className={styles.field} value={to} min={from} aria-label={t("to")} onChange={(e) => e.target.value && setTo(e.target.value)} />
            </span>
          )}
          <span className={styles.grow} />
          {many && (
            <div className={styles.segment} role="tablist" aria-label={t("scope")}>
              <button role="tab" aria-selected={!all} className={!all ? styles.segOn : styles.seg} onClick={() => setAll(false)}>
                {t("thisRepo", { name: repo.name })}
              </button>
              <button role="tab" aria-selected={all} className={all ? styles.segOn : styles.seg} onClick={() => setAll(true)}>
                {t("allRepos")}
              </button>
            </div>
          )}
          <div className={styles.segment} role="tablist" aria-label={t("format")}>
            {(["markdown", "text"] as Format[]).map((f) => (
              <button
                key={f}
                role="tab"
                aria-selected={format === f}
                className={format === f ? styles.segOn : styles.seg}
                onClick={() => {
                  setFormat(f);
                  setCopied(false);
                }}
              >
                {t(`f_${f}`)}
              </button>
            ))}
          </div>
        </div>

        {editing && settings.data && <TemplatePanel repo={repo.path} settings={settings.data} onSave={(next) => save.mutate(next)} busy={save.isPending} />}
        {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
        {polish.error && <Notice onDismiss={() => polish.reset()}>{polish.error.message}</Notice>}

        {prepared && (
          <p className={styles.quiet} role="status">
            <Icon name="calendar" size={12} />
            <span className={styles.quietText}>{showPrepared ? t("preparedShown", { when: resetTime(prepared.at_ms) }) : t("prepared", { span: span(prepared.from_ms, prepared.to_ms), when: resetTime(prepared.at_ms) })}</span>
            <button className={styles.textLink} onClick={() => setShowPrepared((v) => !v)}>
              {showPrepared ? t("showLive") : t("showPrepared")}
            </button>
          </p>
        )}
        {reworded && !showPrepared && (
          <p className={styles.quiet} role="status">
            <Icon name="tidy" size={12} />
            <span className={styles.quietText}>{t("polished")}</span>
            <button className={styles.textLink} onClick={() => setPolished(null)}>
              {t("undo")}
            </button>
          </p>
        )}

        {report.error && !showPrepared ? (
          <Notice action={<Button onClick={() => void report.refetch()}>{t("retry")}</Button>}>{t("loadFailed", { error: report.error.message })}</Notice>
        ) : !r && !showPrepared ? (
          <div className={`${styles.card} ${styles.skeleton}`} aria-busy>
            <span className={`${styles.bar10} ${styles.short}`} />
            <span className={`${styles.bar10} ${styles.mid}`} />
            <span className={styles.bar10} />
            <p className={styles.note}>{t("loading")}</p>
          </div>
        ) : empty ? (
          <StateCard
            size="page"
            icon="docs"
            title={t("emptyTitle")}
            actions={
              <>
                {choice !== "last_week" && <Button onClick={() => pick("last_week")}>{t("tryLastWeek")}</Button>}
                {uncollected.length > 0 && (
                  <Button kind="ghost" onClick={() => go({ name: "settings" })}>
                    {t("collect")}
                  </Button>
                )}
              </>
            }
          >
            {t("emptyBody")}
          </StateCard>
        ) : format === "markdown" ? (
          <article className={`${styles.card} ${styles.doc}`} aria-label={t("title")} data-selectable>
            {blocks.map((b, i) => (
              <Block key={i} block={b} />
            ))}
          </article>
        ) : (
          <div className={styles.card}>
            <pre className={styles.plain} tabIndex={0} aria-label={t("plainLabel")} data-selectable>
              {plain}
            </pre>
          </div>
        )}

        {!empty && uncollected.length > 0 && (
          <p className={styles.quiet}>
            <Icon name="info" size={12} />
            <span className={styles.quietText}>{t.plural(uncollected.length, "notCollectedOne", "notCollected", { names: uncollected.join(", ") })}</span>
            <button className={styles.textLink} onClick={() => go({ name: "settings" })}>
              {t("setUp")}
            </button>
          </p>
        )}
      </div>
    </>
  );
}
