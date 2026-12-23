import type { AgentModels, ContextView, ModelChoice } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useLayoutEffect, useRef } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { tokens } from "./composerText";
import { agentDefault, optionsFor, sameChoice, withModel } from "./modelPick";
import styles from "./Composer.module.css";
import { usePopover } from "./usePopover";

const EFFORTS = ["minimal", "low", "medium", "high", "xhigh", "max", "ultra"] as const;
type Effort = (typeof EFFORTS)[number];

const text: Dict<
  | "picker" | "agent" | "canRun" | "canRunHint" | "editOnly" | "model" | "effort" | "agentDefault" | "fast" | "fastHint" | "useDefault" | "isDefault" | "defaultHint" | "saving" | "loading" | "noModels"
  | "context" | "contextLabel" | "contextNoWindow" | "contextNote" | "contextShort" | Effort
> = {
  en: {
    picker: "Agent, model and permissions",
    agent: "Agent",
    canRun: "Can run commands",
    canRunHint: "Tests and builds in its folder",
    editOnly: "Edit only",
    model: "Model",
    effort: "Effort",
    agentDefault: "Default",
    fast: "Fast mode",
    fastHint: "Quicker replies, billed at a higher rate",
    useDefault: "Use for new chats in this repository",
    isDefault: "This repository's default",
    defaultHint: "Saved in threadline/config.json",
    saving: "Saving…",
    loading: "Loading models…",
    noModels: "This agent uses its own setting.",
    context: "Context",
    contextLabel: "Context {used} of {window} tokens, {percent}% used",
    contextNoWindow: "Context {used} tokens",
    contextNote: "From the agent's latest reply",
    contextShort: "Context",
    minimal: "Minimal",
    low: "Low",
    medium: "Medium",
    high: "High",
    xhigh: "Extra high",
    max: "Max",
    ultra: "Ultra",
  },
  ko: {
    picker: "에이전트, 모델, 권한",
    agent: "에이전트",
    canRun: "명령 실행 허용",
    canRunHint: "자기 폴더에서 테스트·빌드 실행",
    editOnly: "편집만",
    model: "모델",
    effort: "추론 수준",
    agentDefault: "기본",
    fast: "빠른 모드",
    fastHint: "더 빠른 답, 더 높은 요금",
    useDefault: "이 저장소의 새 대화에 쓰기",
    isDefault: "이 저장소의 기본값",
    defaultHint: "threadline/config.json에 저장",
    saving: "저장 중…",
    loading: "모델 불러오는 중…",
    noModels: "에이전트 자체 설정 사용",
    context: "컨텍스트",
    contextLabel: "컨텍스트 {window} 토큰 중 {used}, {percent}% 사용",
    contextNoWindow: "컨텍스트 {used} 토큰",
    contextNote: "에이전트의 마지막 답 기준",
    contextShort: "컨텍스트",
    minimal: "최소",
    low: "낮음",
    medium: "중간",
    high: "높음",
    xhigh: "매우 높음",
    max: "최대",
    ultra: "울트라",
  },
};

function isEffort(e: string): e is Effort {
  return (EFFORTS as readonly string[]).includes(e);
}

type AgentPick = { list: { agent: string; label: string }[]; current: string; set: (agent: string) => void };
type Commands = { on: boolean; set: (on: boolean) => void };

export function ModelPicker({
  agents,
  models,
  loading,
  choice,
  repoDefault,
  saving,
  commands,
  onChange,
  onMakeDefault,
}: {
  agents: AgentPick | null;
  models: AgentModels | undefined;
  loading: boolean;
  choice: ModelChoice;
  repoDefault: ModelChoice | undefined;
  saving: boolean;
  commands: Commands | null;
  onChange: (choice: ModelChoice) => void;
  onMakeDefault: () => void;
}) {
  const t = useT(text);
  const { open: popOpen, setOpen, root: popRoot, button: popButton } = usePopover<HTMLDivElement>();
  const effortLabel = (e: string) => (isEffort(e) ? t(e) : e);
  const modelLabel = models?.models.find((m) => m.id === choice.model)?.label ?? choice.model ?? t("agentDefault");
  const { efforts, fast } = optionsFor(models, choice);
  const agentName = agents?.list.find((a) => a.agent === agents.current)?.label;
  const label = [agentName, modelLabel, choice.effort ? effortLabel(choice.effort) : null, choice.fast ? t("fast") : null, commands && !commands.on ? t("editOnly") : null]
    .filter(Boolean)
    .join(" · ");
  const isDefault = sameChoice(choice, repoDefault ?? agentDefault);
  const choices = models?.models ?? [];

  return (
    <div className={`${styles.popRoot} ${styles.pickerRoot}`} ref={popRoot}>
      <button ref={popButton} type="button" className={styles.pill} aria-haspopup="dialog" aria-expanded={popOpen} aria-label={`${t("picker")}: ${label}`} title={label} onClick={() => setOpen(!popOpen)}>
        <span className={styles.pillText}>{label}</span>
        <Icon name="down" size={11} />
      </button>
      {popOpen && (
        <div className={`${styles.menu} ${styles.menuStart}`} role="dialog" aria-label={t("picker")}>
          {agents && (
            <fieldset className={styles.group}>
              <legend className={styles.groupTitle}>{t("agent")}</legend>
              {agents.list.map((a) => (
                <button key={a.agent} type="button" role="radio" aria-checked={a.agent === agents.current} className={styles.option} onClick={() => agents.set(a.agent)}>
                  <span className={styles.optionMark} aria-hidden>
                    {a.agent === agents.current && <Icon name="check" size={12} />}
                  </span>
                  {a.label}
                </button>
              ))}
            </fieldset>
          )}
          {loading && <p className={styles.menuNote}>{t("loading")}</p>}
          {!loading && choices.length === 0 && efforts.length === 0 && <p className={styles.menuNote}>{t("noModels")}</p>}
          {choices.length > 0 && (
            <fieldset className={styles.group}>
              <legend className={styles.groupTitle}>{t("model")}</legend>
              {[{ id: undefined, label: t("agentDefault") }, ...choices].map((m) => (
                <button
                  key={m.id ?? "default"}
                  type="button"
                  role="radio"
                  aria-checked={(choice.model ?? undefined) === m.id}
                  className={styles.option}
                  onClick={() => onChange(withModel(models, choice, m.id))}
                >
                  <span className={styles.optionMark} aria-hidden>
                    {(choice.model ?? undefined) === m.id && <Icon name="check" size={12} />}
                  </span>
                  {m.label}
                </button>
              ))}
            </fieldset>
          )}
          {efforts.length > 0 && (
            <fieldset className={styles.group}>
              <legend className={styles.groupTitle}>{t("effort")}</legend>
              <div className={styles.chips}>
                {[undefined, ...efforts].map((e) => (
                  <button key={e ?? "default"} type="button" role="radio" aria-checked={(choice.effort ?? undefined) === e} className={styles.chip} onClick={() => onChange({ ...choice, effort: e })}>
                    {e ? effortLabel(e) : t("agentDefault")}
                  </button>
                ))}
              </div>
            </fieldset>
          )}
          {fast && (
            <button type="button" role="switch" aria-checked={choice.fast} className={styles.switchRow} onClick={() => onChange({ ...choice, fast: !choice.fast })}>
              <span className={styles.switchText}>
                {t("fast")}
                <span className={styles.menuNote}>{t("fastHint")}</span>
              </span>
              <span className={styles.switch} aria-hidden />
            </button>
          )}
          {commands && (
            <button type="button" role="switch" aria-checked={commands.on} className={styles.switchRow} onClick={() => commands.set(!commands.on)}>
              <span className={styles.switchText}>
                {t("canRun")}
                <span className={styles.menuNote}>{t("canRunHint")}</span>
              </span>
              <span className={styles.switch} aria-hidden />
            </button>
          )}
          <div className={styles.menuFoot}>
            {isDefault ? (
              <span className={styles.menuNote}>
                <Icon name="check" size={11} /> {t("isDefault")}
              </span>
            ) : (
              <button type="button" className={styles.linkButton} onClick={onMakeDefault} disabled={saving} title={t("defaultHint")}>
                {saving ? t("saving") : t("useDefault")}
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

export function ContextGauge({ context, window }: { context: ContextView | null; window: number | null }) {
  const t = useT(text);
  const ring = useRef<HTMLSpanElement>(null);
  const size = context?.window ?? window;
  const percent = context && size ? Math.min(100, Math.round((context.used / size) * 100)) : null;
  useLayoutEffect(() => {
    ring.current?.style.setProperty("--used", String((percent ?? 0) / 100));
  }, [percent]);
  if (!context) return null;
  const label =
    percent === null || !size
      ? t("contextNoWindow", { used: tokens(context.used) })
      : t("contextLabel", { used: tokens(context.used), window: tokens(size), percent });
  return (
    <span className={`${styles.gauge} ${percent !== null && percent >= 85 ? styles.gaugeFull : ""}`} role="img" aria-label={label} title={`${label}\n${t("contextNote")}`}>
      {percent !== null && <span ref={ring} className={styles.ring} />}
      <span className={styles.gaugeText}>
        <span className={styles.gaugeName}>{t("contextShort")} </span>
        {percent !== null ? `${percent}%` : tokens(context.used)}
      </span>
    </span>
  );
}
