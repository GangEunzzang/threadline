import { openUrl } from "@tauri-apps/plugin-opener";
import type { Automation, AutomationRun, AutomationView, Detection, Finish, Missed, NearLimit, When } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import styles from "./Automations.module.css";
import { outcomeText, prNumber, triggerText } from "./outcome";
import { pad, parseSchedule, toCron, weekdayName, type Preset } from "./schedule";
import { absoluteDate } from "../../shared/time";

const text: Dict<
  | "namePlaceholder" | "on" | "offHere" | "when" | "hourly" | "daily" | "weekdays" | "weekly" | "monthly" | "custom" | "time" | "day" | "cronHint"
  | "agent" | "repoDefault" | "model" | "modelDefault" | "prompt" | "promptPlaceholder" | "done" | "draftPr" | "pr" | "tell" | "checks"
  | "missed" | "runOnce" | "skip" | "limit" | "wait" | "lastRuns" | "noRuns" | "today" | "yesterday" | "runNow" | "save" | "delete"
  | "deleteConfirm" | "deleteYes" | "cancel" | "saveFirst" | "costs" | "push" | "pull_request" | "branchFrom" | "branchPush" | "branchPr"
  | "defaultBranch" | "anyBranch" | "pushHint" | "prHint"
> = {
  en: {
    namePlaceholder: "Name, like Nightly dependency bump",
    on: "Runs on this Mac",
    offHere: "Off on this Mac",
    when: "When",
    hourly: "Every hour",
    daily: "Every day",
    weekdays: "Weekdays",
    weekly: "Every week",
    monthly: "Every month",
    custom: "Custom (cron)",
    time: "Time",
    day: "Day",
    cronHint: "Minute, hour, day of month, month, weekday. This Mac’s time zone.",
    agent: "Agent",
    repoDefault: "Repository default",
    model: "Model",
    modelDefault: "Agent’s default",
    prompt: "Prompt",
    promptPlaceholder: "What the agent should do each time",
    done: "When it’s done",
    draftPr: "Open a draft PR",
    pr: "Open a PR",
    tell: "Only tell me",
    checks: "Run checks first",
    missed: "Missed while the Mac was off or asleep",
    runOnce: "Run once on wake",
    skip: "Skip",
    limit: "Near the plan limit",
    wait: "Wait for the reset",
    lastRuns: "Last runs",
    noRuns: "No runs yet",
    today: "Today",
    yesterday: "Yesterday",
    runNow: "Run now",
    save: "Save",
    delete: "Delete",
    deleteConfirm: "Removes it for the whole team.",
    deleteYes: "Delete for everyone",
    cancel: "Cancel",
    saveFirst: "Save first",
    costs: "${n}",
    push: "On push",
    pull_request: "On pull request opened",
    branchFrom: "Start from branch",
    branchPush: "Branch",
    branchPr: "Into branch",
    defaultBranch: "Default branch",
    anyBranch: "Any branch",
    pushHint: "Looks for new commits once a minute.",
    prHint: "Looks for new pull requests once a minute. Each run starts from the pull request’s branch.",
  },
  ko: {
    namePlaceholder: "이름 (예: 매일 밤 의존성 업데이트)",
    on: "이 Mac에서 실행",
    offHere: "이 Mac에서 꺼짐",
    when: "실행 조건",
    hourly: "매시간",
    daily: "매일",
    weekdays: "평일",
    weekly: "매주",
    monthly: "매월",
    custom: "직접 입력 (cron)",
    time: "시각",
    day: "요일",
    cronHint: "분, 시, 일, 월, 요일 · 이 Mac의 시간대",
    agent: "에이전트",
    repoDefault: "저장소 기본값",
    model: "모델",
    modelDefault: "에이전트 기본값",
    prompt: "프롬프트",
    promptPlaceholder: "매번 에이전트가 할 일",
    done: "끝난 뒤",
    draftPr: "초안 PR 열기",
    pr: "PR 열기",
    tell: "알림만",
    checks: "먼저 점검 실행",
    missed: "Mac이 꺼져 있거나 잠자기 중에 놓친 일정",
    runOnce: "깨어나면 한 번 실행",
    skip: "건너뛰기",
    limit: "한도 임박 시",
    wait: "초기화 후 실행",
    lastRuns: "최근 실행",
    noRuns: "실행 기록 없음",
    today: "오늘",
    yesterday: "어제",
    runNow: "지금 실행",
    save: "저장",
    delete: "삭제",
    deleteConfirm: "팀 전체에서 삭제",
    deleteYes: "모두에게서 삭제",
    cancel: "취소",
    saveFirst: "먼저 저장",
    costs: "${n}",
    push: "푸시될 때",
    pull_request: "PR이 열릴 때",
    branchFrom: "시작 브랜치",
    branchPush: "브랜치",
    branchPr: "대상 브랜치",
    defaultBranch: "기본 브랜치",
    anyBranch: "모든 브랜치",
    pushHint: "1분마다 새 커밋 확인",
    prHint: "1분마다 새 PR 확인 · 실행마다 PR 브랜치에서 시작",
  },
};

const PRESETS: Preset[] = ["hourly", "daily", "weekdays", "weekly", "monthly", "custom"];
const CLAUDE_MODELS = ["haiku", "sonnet", "opus"];

export function newAutomation(): Automation {
  return { id: "", name: "", prompt: "", when: "schedule", schedule: "0 9 * * 1-5", branch: null, agent: null, model: null, checks: true, finish: "draft_pr", missed: "run_once", near_limit: "wait" };
}

function Segment<V extends string>({ label, value, options, onChange }: { label: string; value: V; options: [V, string][]; onChange: (v: V) => void }) {
  return (
    <span className={styles.segment} role="radiogroup" aria-label={label}>
      {options.map(([v, name]) => (
        <button key={v} role="radio" aria-checked={value === v} className={value === v ? styles.segOn : styles.seg} onClick={() => onChange(v)}>
          {name}
        </button>
      ))}
    </span>
  );
}

function day(ms: number, t: (k: "today" | "yesterday") => string): string {
  const d = new Date(ms);
  const today = new Date();
  const yesterday = new Date(today.getTime() - 86_400_000);
  const clock = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (d.toDateString() === today.toDateString()) return `${t("today")} ${clock}`;
  if (d.toDateString() === yesterday.toDateString()) return `${t("yesterday")} ${clock}`;
  return absoluteDate(ms, { time: true });
}

function RunRow({ run }: { run: AutomationRun }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const out = outcomeText(run.outcome);
  const trigger = triggerText(run);
  const pr = run.outcome.state === "done" ? run.outcome.pr : null;
  const sub = [trigger, run.cost_usd ? t("costs", { n: run.cost_usd.toFixed(2) }) : null].filter(Boolean).join(" · ");
  return (
    <div className={styles.runRow}>
      <span className={styles.runWhen}>{day(run.started_ms ?? run.due_ms, t)}</span>
      <span className={styles.runText}>
        <span className={styles[out.tone]}>{out.text}</span>
        {sub && <span className={styles.runSub}>{sub}</span>}
      </span>
      <span className={styles.runLinks}>
        {run.feature && (
          <button className={styles.link} onClick={() => go({ name: "feature", id: run.feature! })}>
            {run.feature}
          </button>
        )}
        {pr && (
          <button className={styles.link} onClick={() => void openUrl(pr)}>
            {prNumber(pr) ? `#${prNumber(pr)}` : "PR"}
          </button>
        )}
      </span>
    </div>
  );
}

type Props = {
  saved: AutomationView | null;
  agents: Detection[];
  busy: boolean;
  error: string | null;
  onDismissError: () => void;
  onSave: (a: Automation) => void;
  onToggle: (on: boolean) => void;
  onRun: () => void;
  onDelete: () => void;
};

export function Editor({ saved, agents, busy, error, onDismissError, onSave, onToggle, onRun, onDelete }: Props) {
  const t = useT(text);
  const [draft, setDraft] = useState<Automation>(saved?.automation ?? newAutomation());
  const [confirming, setConfirming] = useState(false);
  const parsed = parseSchedule(draft.schedule);
  const [custom, setCustom] = useState(parsed.preset === "custom");
  const schedule = custom ? { ...parsed, preset: "custom" as const } : parsed;
  const set = (patch: Partial<Automation>) => setDraft((d) => ({ ...d, ...patch }));
  const setSchedule = (patch: Partial<typeof schedule>) => set({ schedule: toCron({ ...schedule, ...patch }) });
  const dirty = !saved || JSON.stringify(normalize(saved.automation)) !== JSON.stringify(normalize(draft));
  const scheduled = draft.when === "schedule";
  const valid = draft.name.trim() !== "" && draft.prompt.trim() !== "" && (!scheduled || draft.schedule.trim() !== "");
  const branchLabel = scheduled ? t("branchFrom") : draft.when === "push" ? t("branchPush") : t("branchPr");
  const agentId = draft.agent ?? "";
  const installed = agents.filter((a) => a.installed);
  const modelChoices = (agentId || installed[0]?.agent) === "claude_code" ? CLAUDE_MODELS : [];

  return (
    <aside className={styles.detail} aria-label={saved?.automation.name || t("namePlaceholder")}>
      <div className={styles.detailHead}>
        <input className={styles.nameInput} value={draft.name} placeholder={t("namePlaceholder")} aria-label={t("namePlaceholder")} onChange={(e) => set({ name: e.target.value })} />
        {saved && <button role="switch" aria-checked={saved.on} aria-label={t("on")} title={saved.on ? t("on") : t("offHere")} className={saved.on ? styles.switchOn : styles.switch} disabled={busy} onClick={() => onToggle(!saved.on)} />}
      </div>
      {saved && !saved.on && <span className={styles.offNote}>{t("offHere")}</span>}
      {error && <Notice onDismiss={onDismissError}>{error}</Notice>}

      <div className={styles.field}>
        <span className={styles.label} id="when">
          {t("when")}
        </span>
        <div className={styles.pair}>
          <select
            className={styles.control}
            aria-labelledby="when"
            value={scheduled ? schedule.preset : draft.when}
            onChange={(e) => {
              const value = e.target.value;
              if (value === "push" || value === "pull_request") return set({ when: value as When });
              const preset = value as Preset;
              setCustom(preset === "custom");
              setDraft((d) => ({ ...d, when: "schedule", schedule: preset === "custom" ? d.schedule : toCron({ ...parseSchedule(d.schedule), preset }) }));
            }}
          >
            {PRESETS.map((p) => (
              <option key={p} value={p}>
                {t(p)}
              </option>
            ))}
            <option value="push">{t("push")}</option>
            <option value="pull_request">{t("pull_request")}</option>
          </select>
          {scheduled && schedule.preset === "weekly" && (
            <select className={styles.control} aria-label={t("day")} value={schedule.weekday} onChange={(e) => setSchedule({ weekday: Number(e.target.value) })}>
              {[1, 2, 3, 4, 5, 6, 0].map((d) => (
                <option key={d} value={d}>
                  {weekdayName(d)}
                </option>
              ))}
            </select>
          )}
          {scheduled && schedule.preset !== "custom" && (
            <input
              className={styles.control}
              type="time"
              aria-label={t("time")}
              value={`${pad(schedule.hour)}:${pad(schedule.minute)}`}
              onChange={(e) => {
                const [h, m] = e.target.value.split(":").map(Number);
                if (Number.isFinite(h) && Number.isFinite(m)) setSchedule({ hour: h!, minute: m! });
              }}
            />
          )}
        </div>
        {scheduled && schedule.preset === "custom" && (
          <>
            <input className={`${styles.control} ${styles.mono}`} aria-label={t("custom")} value={draft.schedule} placeholder="0 9 * * 1-5" onChange={(e) => set({ schedule: e.target.value })} />
            <span className={styles.hint}>{t("cronHint")}</span>
          </>
        )}
        {!scheduled && <span className={styles.hint}>{draft.when === "push" ? t("pushHint") : t("prHint")}</span>}
      </div>

      <label className={styles.field}>
        <span className={styles.label}>{branchLabel}</span>
        <input
          className={`${styles.control} ${styles.mono}`}
          value={draft.branch ?? ""}
          placeholder={draft.when === "pull_request" ? t("anyBranch") : t("defaultBranch")}
          onChange={(e) => set({ branch: e.target.value || null })}
        />
      </label>

      <div className={styles.field}>
        <span className={styles.label}>{t("agent")}</span>
        <div className={styles.pair}>
          <select className={styles.control} aria-label={t("agent")} value={agentId} onChange={(e) => set({ agent: e.target.value || null, model: null })}>
            <option value="">{t("repoDefault")}</option>
            {installed.map((a) => (
              <option key={a.agent} value={a.agent}>
                {a.label}
              </option>
            ))}
          </select>
          <input className={styles.control} aria-label={t("model")} list="automation-models" placeholder={t("modelDefault")} value={draft.model ?? ""} onChange={(e) => set({ model: e.target.value || null })} />
          <datalist id="automation-models">
            {modelChoices.map((m) => (
              <option key={m} value={m} />
            ))}
          </datalist>
        </div>
      </div>

      <label className={styles.field}>
        <span className={styles.label}>{t("prompt")}</span>
        <textarea className={styles.prompt} rows={5} value={draft.prompt} placeholder={t("promptPlaceholder")} onChange={(e) => set({ prompt: e.target.value })} />
      </label>

      <div className={styles.field}>
        <span className={styles.label}>{t("done")}</span>
        <Segment<Finish> label={t("done")} value={draft.finish} onChange={(finish) => set({ finish })} options={[["draft_pr", t("draftPr")], ["pull_request", t("pr")], ["tell", t("tell")]]} />
        <label className={styles.check}>
          <input type="checkbox" checked={draft.checks} onChange={(e) => set({ checks: e.target.checked })} />
          {t("checks")}
        </label>
      </div>

      {scheduled && (
        <div className={styles.field}>
          <span className={styles.label}>{t("missed")}</span>
          <Segment<Missed> label={t("missed")} value={draft.missed} onChange={(missed) => set({ missed })} options={[["run_once", t("runOnce")], ["skip", t("skip")]]} />
        </div>
      )}

      <div className={styles.field}>
        <span className={styles.label}>{t("limit")}</span>
        <Segment<NearLimit> label={t("limit")} value={draft.near_limit} onChange={(near_limit) => set({ near_limit })} options={[["wait", t("wait")], ["skip", t("skip")]]} />
      </div>

      {saved && (
        <section className={styles.runs} aria-label={t("lastRuns")}>
          <h2 className={styles.runsTitle}>{t("lastRuns")}</h2>
          {saved.runs.length === 0 ? <p className={styles.noRuns}>{t("noRuns")}</p> : saved.runs.slice(0, 8).map((r) => <RunRow key={r.id} run={r} />)}
        </section>
      )}

      <div className={styles.actions}>
        {saved && !confirming && (
          <Button kind="ghost" disabled={busy} onClick={() => setConfirming(true)}>
            {t("delete")}
          </Button>
        )}
        {confirming && (
          <>
            <span className={styles.confirm}>{t("deleteConfirm")}</span>
            <Button kind="danger" disabled={busy} onClick={onDelete}>
              {t("deleteYes")}
            </Button>
            <Button kind="ghost" onClick={() => setConfirming(false)}>
              {t("cancel")}
            </Button>
          </>
        )}
        <span className={styles.grow} />
        {saved && (
          <Button kind="ghost" icon={<Icon name="play" size={13} />} disabled={busy || dirty} title={dirty ? t("saveFirst") : undefined} onClick={onRun}>
            {t("runNow")}
          </Button>
        )}
        <Button kind="primary" disabled={busy || !dirty || !valid} onClick={() => onSave({ ...draft, model: draft.model?.trim() || null })}>
          {t("save")}
        </Button>
      </div>
    </aside>
  );
}

function normalize(a: Automation): Automation {
  return { ...a, agent: a.agent ?? null, model: a.model ?? null, branch: a.branch ?? null };
}
