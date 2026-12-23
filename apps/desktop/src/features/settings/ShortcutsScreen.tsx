import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useMemo, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { bindingOf, chordOf, COMMANDS, keyCaps, PRESETS, presetOf, problemWith, showKeys, useKeymap, type CommandDef, type CommandId, type Preset, type Problem } from "../../shared/keymap";
import { commandText } from "../../shared/keymapText";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import styles from "./Shortcuts.module.css";

const text: Dict<
  | "settings" | "shortcuts" | "help" | "find" | "action" | "keys" | "press" | "taken" | "takenFixed" | "reserved" | "needsModifier" | "replace"
  | "cancel" | "reset" | "resetAll" | "copy" | "copied" | "off" | "none" | "fixed" | "changeLabel" | "resetLabel"
  | "presets" | "default" | "vscode" | "vim"
> = {
  en: {
    settings: "Settings",
    shortcuts: "Shortcuts",
    help: "Click a shortcut, then press the keys you want. Backspace turns it off.",
    find: "Find a shortcut",
    action: "Action",
    keys: "Keys",
    press: "Press new keys…",
    taken: "{keys} is “{other}”. Replace it?",
    takenFixed: "{keys} is “{other}”, which can’t change.",
    reserved: "{keys} belongs to macOS or text editing.",
    needsModifier: "Add ⌘, ⌃ or ⌥ so typing doesn’t set it off.",
    replace: "Replace",
    cancel: "Cancel",
    reset: "Reset",
    resetAll: "Reset all",
    copy: "Copy as JSON",
    copied: "Copied",
    off: "Off",
    none: "No shortcut matches “{query}”.",
    fixed: "Part of the text field",
    changeLabel: "Change the shortcut for {action}",
    resetLabel: "Reset {action} to {keys}",
    presets: "Start from",
    default: "Default",
    vscode: "VS Code",
    vim: "Vim",
  },
  ko: {
    settings: "설정",
    shortcuts: "단축키",
    help: "바꿀 단축키를 누른 뒤 새 키 조합을 눌러 주세요. Backspace를 누르면 꺼져요.",
    find: "단축키 찾기",
    action: "동작",
    keys: "키",
    press: "새 키 입력…",
    taken: "{keys}은(는) “{other}” 단축키. 바꿀까요?",
    takenFixed: "{keys}은(는) 바꿀 수 없는 “{other}” 단축키",
    reserved: "{keys}은(는) macOS나 글 편집용 키",
    needsModifier: "입력 중에 실행되지 않도록 ⌘, ⌃, ⌥ 중 하나 필요",
    replace: "바꾸기",
    cancel: "취소",
    reset: "되돌리기",
    resetAll: "모두 되돌리기",
    copy: "JSON으로 복사",
    copied: "복사됨",
    off: "꺼짐",
    none: "“{query}”에 맞는 단축키가 없어요.",
    fixed: "입력 칸 고정 키",
    changeLabel: "{action} 단축키 바꾸기",
    resetLabel: "{action} 단축키를 {keys}(으)로 되돌리기",
    presets: "기본 키 묶음",
    default: "기본",
    vscode: "VS Code",
    vim: "Vim",
  },
};

type Pending = { id: CommandId; chord: string; problem: Problem | null };

function Caps({ chord }: { chord: string | null }) {
  const t = useT(text);
  if (!chord) return <span className={styles.off}>{t("off")}</span>;
  return (
    <span className={styles.caps}>
      {keyCaps(chord).map((k, i) => (
        <Kbd key={i}>{k}</Kbd>
      ))}
    </span>
  );
}

export function ShortcutsScreen() {
  const t = useT(text);
  const c = useT(commandText);
  const overrides = useKeymap((s) => s.overrides);
  const save = useKeymap((s) => s.save);
  const error = useKeymap((s) => s.error);
  const setRecording = useKeymap((s) => s.setRecording);
  const [query, setQuery] = useState("");
  const [recording, setRecordingId] = useState<CommandId | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [copied, setCopied] = useState(false);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return COMMANDS;
    return COMMANDS.filter((cmd) => `${c(cmd.id)} ${c(cmd.scope)} ${showKeys(bindingOf(cmd.id, overrides))}`.toLowerCase().includes(q));
  }, [query, overrides, c]);

  const groups = useMemo(() => {
    const by = new Map<CommandDef["scope"], CommandDef[]>();
    for (const cmd of rows) by.set(cmd.scope, [...(by.get(cmd.scope) ?? []), cmd]);
    return [...by];
  }, [rows]);

  const stop = () => {
    setRecordingId(null);
    setRecording(false);
  };

  const assign = (id: CommandId, chord: string | null, also: Record<string, string | null> = {}) => {
    const def = COMMANDS.find((cmd) => cmd.id === id);
    const next = { ...overrides, ...also };
    if (def && chord === def.keys) delete next[id];
    else next[id] = chord;
    void save(next);
  };

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.isComposing) return;
      if (e.code === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey) return stop();
      if ((e.code === "Backspace" || e.code === "Delete") && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        assign(recording, null);
        return stop();
      }
      const chord = chordOf(e);
      if (!chord) return;
      const problem = problemWith(recording, chord, overrides);
      stop();
      if (problem) setPending({ id: recording, chord, problem });
      else assign(recording, chord);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- assign and stop read the latest overrides through the closure made with `recording`
  }, [recording, overrides]);

  useEffect(() => () => setRecording(false), [setRecording]);

  const changed = Object.keys(overrides).length > 0;
  const preset = presetOf(overrides);
  const problemText = (p: Pending) => {
    const keys = showKeys(p.chord);
    if (!p.problem) return "";
    if (p.problem.kind === "reserved") return t("reserved", { keys });
    if (p.problem.kind === "needsModifier") return t("needsModifier");
    return t(p.problem.fixed ? "takenFixed" : "taken", { keys, other: c(p.problem.by) });
  };

  const row = (cmd: CommandDef) => {
    const chord = bindingOf(cmd.id, overrides);
    const isRecording = recording === cmd.id;
    const conflict = pending?.id === cmd.id ? pending : null;
    const custom = cmd.id in overrides;
    return (
      <div key={cmd.id} className={`${styles.row} ${isRecording || conflict ? styles.rowOn : ""}`} role="row">
        <span role="cell" className={styles.action}>
          {c(cmd.id)}
        </span>
        <span role="cell" className={styles.keysCell}>
          {cmd.fixed ? (
            <span className={styles.fixed} title={t("fixed")}>
              <Caps chord={chord} />
            </span>
          ) : isRecording ? (
            <span className={styles.recording} aria-live="polite">
              {t("press")}
            </span>
          ) : (
            <button
              className={styles.keysButton}
              aria-label={t("changeLabel", { action: c(cmd.id) })}
              onClick={() => {
                setPending(null);
                setRecordingId(cmd.id);
                setRecording(true);
              }}
            >
              <Caps chord={chord} />
            </button>
          )}
          {custom && !isRecording && (
            <button className={styles.reset} aria-label={t("resetLabel", { action: c(cmd.id), keys: showKeys(cmd.keys) })} onClick={() => assign(cmd.id, cmd.keys)}>
              {t("reset")}
            </button>
          )}
        </span>
        {conflict && (
          <span role="cell" className={styles.conflict}>
            <span className={styles.conflictText}>{problemText(conflict)}</span>
            {conflict.problem?.kind === "taken" && !conflict.problem.fixed && (
              <Button
                kind="primary"
                onClick={() => {
                  const by = conflict.problem?.kind === "taken" ? conflict.problem.by : null;
                  assign(conflict.id, conflict.chord, by ? { [by]: null } : {});
                  setPending(null);
                }}
              >
                {t("replace")}
              </Button>
            )}
            <Button kind="ghost" onClick={() => setPending(null)}>
              {t("cancel")}
            </Button>
          </span>
        )}
      </div>
    );
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("settings"), to: { name: "settings", at: "general" } }, { label: t("shortcuts") }]} />
      <div className={styles.page}>
        <section className={styles.card}>
          <div className={styles.head}>
            <span className={styles.headText}>
              <h1 className={styles.title}>{t("shortcuts")}</h1>
              <span className={styles.help}>{t("help")}</span>
            </span>
            <span className={styles.segment} role="radiogroup" aria-label={t("presets")}>
              {(["default", "vscode", "vim"] as Preset[]).map((name) => (
                <button key={name} role="radio" aria-checked={preset === name} className={preset === name ? styles.segOn : styles.seg} onClick={() => void save(PRESETS[name])}>
                  {t(name)}
                </button>
              ))}
            </span>
          </div>
          <label className={styles.search}>
            <Icon name="search" size={14} color="var(--tl-muted)" />
            <input className={styles.searchInput} value={query} placeholder={t("find")} aria-label={t("find")} onChange={(e) => setQuery(e.target.value)} spellCheck={false} />
          </label>
          {error && <Notice onDismiss={() => useKeymap.setState({ error: null })}>{error}</Notice>}
          <div className={styles.table} role="table" aria-label={t("shortcuts")}>
            <div className={styles.headRow} role="row">
              <span role="columnheader">{t("action")}</span>
              <span role="columnheader">{t("keys")}</span>
            </div>
            {groups.map(([scope, list]) => (
              <div key={scope} role="rowgroup" aria-label={c(scope)} className={styles.group} data-shortcut-group={scope}>
                <div className={styles.groupHead} role="row">
                  <span role="rowheader" className={styles.groupName}>
                    {c(scope)}
                  </span>
                  <span role="cell" className={styles.groupCount}>
                    {list.length}
                  </span>
                </div>
                {list.map(row)}
              </div>
            ))}
            {rows.length === 0 && <p className={styles.none}>{t("none", { query })}</p>}
          </div>
          <div className={styles.foot}>
            <Button kind="ghost" disabled={!changed} onClick={() => void save({})}>
              {t("resetAll")}
            </Button>
            <Button
              kind="ghost"
              onClick={() => {
                const all = Object.fromEntries(COMMANDS.filter((cmd) => !cmd.fixed).map((cmd) => [cmd.id, bindingOf(cmd.id, overrides)]));
                void navigator.clipboard.writeText(JSON.stringify(all, null, 2)).then(() => {
                  setCopied(true);
                  window.setTimeout(() => setCopied(false), 1500);
                });
              }}
            >
              {copied ? t("copied") : t("copy")}
            </Button>
          </div>
        </section>
      </div>
    </>
  );
}
