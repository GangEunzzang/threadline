import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type AgentSpec, type AgentTrial } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { formOf, specOf, type FormState } from "./agentForm";
import styles from "./Agents.module.css";

type Key =
  | "addTitle" | "editTitle" | "name" | "namePh" | "command" | "commandPh" | "args" | "argsHelp" | "promptBy" | "argument" | "stdin" | "typed"
  | "reads" | "json" | "plain" | "doneWhen" | "exits" | "promptShows" | "marker" | "markerPh" | "more" | "id" | "autoApprove" | "autoHelp"
  | "readOnly" | "readOnlyHelp" | "resume" | "resumeHelp" | "model" | "modelHelp" | "jsonIn" | "models" | "modelsHelp" | "try" | "trying" | "tryOk" | "tryFail" | "add" | "save" | "cancel";

const text: Dict<Key> = {
  en: {
    addTitle: "Add an agent",
    editTitle: "Edit {name}",
    name: "Name",
    namePh: "My agent",
    command: "Command",
    commandPh: "opencode",
    args: "Arguments",
    argsHelp: "{prompt} is where the prompt goes.",
    promptBy: "Prompt goes in by",
    argument: "Argument",
    stdin: "Stdin",
    typed: "Typed",
    jsonIn: "JSON",
    reads: "Reads tool calls from",
    json: "JSON lines",
    plain: "Plain text",
    doneWhen: "Done when",
    exits: "It exits",
    promptShows: "Prompt shows",
    marker: "Prompt text",
    markerPh: ">",
    more: "More options",
    id: "Id",
    autoApprove: "When commands are allowed",
    autoHelp: "Added so it edits and runs commands without asking, e.g. --yolo",
    readOnly: "For read-only runs",
    readOnlyHelp: "Added for spec reviews and questions, e.g. --plan",
    resume: "To continue a session",
    resumeHelp: "{session} is the session id, e.g. --resume {session}",
    model: "To pick a model",
    modelHelp: "{model} is the model id, e.g. -m {model}",
    models: "Models to offer",
    modelsHelp: "Shown in the message box’s picker, e.g. fast smart",
    try: "Try it on a sample",
    trying: "Trying…",
    tryOk: "It answered",
    tryFail: "It didn’t work: {error}",
    add: "Add agent",
    save: "Save",
    cancel: "Cancel",
  },
  ko: {
    addTitle: "에이전트 추가",
    editTitle: "{name} 편집",
    name: "이름",
    namePh: "내 에이전트",
    command: "명령",
    commandPh: "opencode",
    args: "인자",
    argsHelp: "{prompt} 자리에 프롬프트 입력",
    promptBy: "프롬프트 전달 방식",
    argument: "인자",
    stdin: "표준 입력",
    typed: "직접 입력",
    jsonIn: "JSON",
    reads: "도구 호출 읽기",
    json: "JSON 줄",
    plain: "일반 텍스트",
    doneWhen: "끝 판단",
    exits: "종료 시",
    promptShows: "프롬프트 표시 시",
    marker: "프롬프트 글자",
    markerPh: ">",
    more: "추가 옵션",
    id: "id",
    autoApprove: "명령 허용 시",
    autoHelp: "묻지 않고 수정·실행하도록 붙는 인자. 예: --yolo",
    readOnly: "읽기 전용 실행 시",
    readOnlyHelp: "스펙 검토·질문에 붙는 인자. 예: --plan",
    resume: "세션 이어 가기",
    resumeHelp: "{session}은(는) 세션 id. 예: --resume {session}",
    model: "모델 선택",
    modelHelp: "{model}은(는) 모델 id. 예: -m {model}",
    models: "선택할 모델",
    modelsHelp: "메시지 상자 선택 목록에 표시. 예: fast smart",
    try: "샘플로 시험",
    trying: "시험하는 중…",
    tryOk: "응답 확인",
    tryFail: "실패: {error}",
    add: "에이전트 추가",
    save: "저장",
    cancel: "취소",
  },
};

function Segment<V extends string>({ label, value, options, onChange }: { label: string; value: V; options: [V, string][]; onChange: (v: V) => void }) {
  return (
    <span className={styles.segment} role="radiogroup" aria-label={label}>
      {options.map(([v, name]) => (
        <button key={v} type="button" role="radio" aria-checked={value === v} className={value === v ? styles.segOn : styles.seg} onClick={() => onChange(v)}>
          {name}
        </button>
      ))}
    </span>
  );
}

export function AddAgentForm({ base, editing, repo, onDone }: { base: AgentSpec | null; editing: string | null; repo?: string; onDone: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const [f, setF] = useState<FormState>(() => formOf(base));
  const [more, setMore] = useState(!!editing);
  const [trial, setTrial] = useState<AgentTrial | null>(null);
  const set = <K extends keyof FormState>(k: K, v: FormState[K]) => {
    setF((prev) => ({ ...prev, [k]: v }));
    setTrial(null);
  };
  const spec = specOf(f, base);
  const tryIt = useMutation({
    mutationFn: () => call("agents.try", { spec, repo }),
    onSuccess: (result) => {
      setTrial(result);
      if (repo) void client.invalidateQueries({ queryKey: ["runs", repo] });
    },
  });
  const save = useMutation({
    mutationFn: () => call("agents.save", { spec, editing: editing ?? undefined }),
    onSuccess: (list) => {
      client.setQueryData(keys.agentClis, list);
      void client.invalidateQueries({ queryKey: keys.agents });
      void client.invalidateQueries({ queryKey: keys.agentUpdates });
      onDone();
    },
  });
  const ready = f.label.trim() !== "" && f.command.trim() !== "";
  const field = (k: keyof FormState, label: string, placeholder?: string, help?: string) => (
    <label className={styles.field}>
      {label}
      <input className={styles.input} value={f[k]} placeholder={placeholder} spellCheck={false} onChange={(e) => set(k, e.target.value as never)} />
      {help && <span className={styles.fieldHelp}>{help}</span>}
    </label>
  );

  return (
    <form
      className={styles.form}
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) save.mutate();
      }}
    >
      <h3 className={styles.formTitle}>{editing ? t("editTitle", { name: base?.label ?? editing }) : t("addTitle")}</h3>
      <div className={styles.fieldRow}>
        {field("label", t("name"), t("namePh"))}
        {field("command", t("command"), t("commandPh"))}
      </div>
      {field("args", t("args"), "run --format json {prompt}", t("argsHelp"))}
      <div className={styles.choice}>
        <span className={styles.choiceLabel}>{t("promptBy")}</span>
        <Segment label={t("promptBy")} value={f.prompt} onChange={(v) => set("prompt", v)} options={[["argument", t("argument")], ["stdin", t("stdin")], ["typed", t("typed")], ["json", t("jsonIn")]]} />
      </div>
      <div className={styles.choice}>
        <span className={styles.choiceLabel}>{t("reads")}</span>
        <Segment label={t("reads")} value={f.output} onChange={(v) => set("output", v)} options={[["json_lines", t("json")], ["text", t("plain")]]} />
      </div>
      <div className={styles.choice}>
        <span className={styles.choiceLabel}>{t("doneWhen")}</span>
        <Segment
          label={t("doneWhen")}
          value={f.doneMarker !== "" || f.prompt === "typed" ? "prompt" : "exit"}
          onChange={(v) => set("doneMarker", v === "prompt" ? f.doneMarker || ">" : "")}
          options={[["exit", t("exits")], ["prompt", t("promptShows")]]}
        />
        {(f.doneMarker !== "" || f.prompt === "typed") && <input className={`${styles.input} ${styles.markerInput}`} aria-label={t("marker")} placeholder={t("markerPh")} value={f.doneMarker} onChange={(e) => set("doneMarker", e.target.value)} />}
      </div>
      <button type="button" className={styles.textLink} aria-expanded={more} onClick={() => setMore(!more)}>
        {t("more")}
      </button>
      {more && (
        <div className={styles.more}>
          {!editing && field("id", t("id"), spec.id)}
          {field("autoApprove", t("autoApprove"), "--yolo", t("autoHelp"))}
          {field("readOnly", t("readOnly"), "--plan", t("readOnlyHelp"))}
          {field("resume", t("resume"), "--resume {session}", t("resumeHelp"))}
          {field("model", t("model"), "-m {model}", t("modelHelp"))}
          {field("models", t("models"), "fast smart", t("modelsHelp"))}
        </div>
      )}
      {(save.error || tryIt.error) && <Notice onDismiss={() => (save.reset(), tryIt.reset())}>{(save.error ?? tryIt.error)?.message ?? ""}</Notice>}
      {trial && (
        <div className={trial.ok ? styles.trialOk : styles.trialBad} role="status">
          <span className={styles.trialHead}>{trial.ok ? t("tryOk") : t("tryFail", { error: trial.error ?? "" })}</span>
          {trial.lines.length > 0 && <pre className={styles.trialLines}>{trial.lines.slice(0, 12).join("\n")}</pre>}
        </div>
      )}
      <div className={styles.formFoot}>
        <Button onClick={() => tryIt.mutate()} disabled={!ready || tryIt.isPending}>
          {tryIt.isPending ? t("trying") : t("try")}
        </Button>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={onDone}>
          {t("cancel")}
        </Button>
        <Button kind="primary" type="submit" disabled={!ready || save.isPending}>
          {editing ? t("save") : t("add")}
        </Button>
      </div>
    </form>
  );
}
