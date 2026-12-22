import { call } from "@threadline/api-client";
import { useEffect, useRef } from "react";
import { create } from "zustand";

export type Scope = "global" | "feature" | "review" | "composer" | "commit" | "terminal" | "files" | "map" | "packs" | "design" | "replay" | "gate" | "designStep" | "issues";

export type CommandId =
  | "palette" | "shortcuts" | "jumpFeature" | "newFeature" | "allWork" | "allFeatures" | "back" | "settings" | "agentTools" | "nextNeedsYou" | "ports"
  | "nextTab" | "prevTab" | "nextStep" | "toggleTerminal" | "chatTerminal" | "chatFocus" | "quickOpen" | "annotate"
  | "nextFile" | "prevFile" | "nextChange" | "prevChange" | "markViewed"
  | "send" | "newLine" | "recall" | "mention" | "insertPrompt" | "findChat" | "startSpec" | "commit" | "saveFile"
  | "splitRight" | "splitDown" | "termFind" | "termClear" | "termZoom" | "termFocusPane" | "termClosePane" | "termToChat" | "termCommands"
  | "followRun" | "focusDevice" | "popOutDevice"
  | "nextPack" | "prevPack" | "approvePack" | "sendBackPack" | "selectPack"
  | "designUndo" | "designRedo" | "designParent" | "designChild" | "designNext" | "designPrev" | "designSelectAll" | "designNudge" | "designNudgeFar"
  | "designDuplicate" | "designDelete" | "designCopy" | "designCut" | "designPaste" | "designGroup" | "designUngroup" | "designHide" | "designLock"
  | "designZoomIn" | "designZoomOut" | "designFit" | "designActual" | "designPan" | "designReplay" | "designCompare" | "designNextSet"
  | "replayToggle" | "replayNext" | "replayPrev" | "replayExit"
  | "gatePick" | "gateNote"
  | "designFromImage" | "designOverlay"
  | "issueNext" | "issuePrev" | "issueOpen" | "issueStatus" | "issueAssignee" | "issuePriority" | "issueLabels" | "issueCreate" | "issueSearch";

export type CommandDef = { id: CommandId; scope: Scope; keys: string | null; fixed?: boolean };

/** Every shortcut, with its default keys. `fixed` ones are part of a text field and can't be changed. */
export const COMMANDS: CommandDef[] = [
  { id: "palette", scope: "global", keys: "Mod+K" },
  { id: "jumpFeature", scope: "global", keys: "Mod+J" },
  { id: "newFeature", scope: "global", keys: "Mod+N" },
  { id: "allWork", scope: "global", keys: "Mod+0" },
  { id: "allFeatures", scope: "global", keys: "Mod+1" },
  { id: "nextNeedsYou", scope: "global", keys: "Alt+ArrowDown" },
  { id: "back", scope: "global", keys: "Mod+[" },
  { id: "settings", scope: "global", keys: "Mod+," },
  { id: "agentTools", scope: "global", keys: "Mod+Shift+T" },
  { id: "shortcuts", scope: "global", keys: "Mod+/" },
  { id: "ports", scope: "global", keys: "Mod+Alt+P" },
  { id: "nextTab", scope: "feature", keys: "Mod+Shift+]" },
  { id: "prevTab", scope: "feature", keys: "Mod+Shift+[" },
  { id: "nextStep", scope: "feature", keys: "Mod+Shift+Enter" },
  { id: "toggleTerminal", scope: "feature", keys: "Ctrl+`" },
  { id: "chatTerminal", scope: "feature", keys: "Mod+Shift+J" },
  { id: "chatFocus", scope: "feature", keys: "Mod+\\" },
  { id: "quickOpen", scope: "feature", keys: "Mod+P" },
  { id: "annotate", scope: "feature", keys: "Mod+Shift+A" },
  { id: "nextFile", scope: "review", keys: "]" },
  { id: "prevFile", scope: "review", keys: "[" },
  { id: "nextChange", scope: "review", keys: "J" },
  { id: "prevChange", scope: "review", keys: "K" },
  { id: "markViewed", scope: "review", keys: "V" },
  { id: "send", scope: "composer", keys: "Enter", fixed: true },
  { id: "newLine", scope: "composer", keys: "Shift+Enter", fixed: true },
  { id: "recall", scope: "composer", keys: "ArrowUp", fixed: true },
  { id: "mention", scope: "composer", keys: "@", fixed: true },
  { id: "insertPrompt", scope: "composer", keys: "/", fixed: true },
  { id: "findChat", scope: "composer", keys: "Mod+F", fixed: true },
  { id: "startSpec", scope: "composer", keys: "Mod+Enter", fixed: true },
  { id: "commit", scope: "commit", keys: "Mod+Enter", fixed: true },
  { id: "saveFile", scope: "files", keys: "Mod+S", fixed: true },
  { id: "splitRight", scope: "terminal", keys: "Mod+D", fixed: true },
  { id: "splitDown", scope: "terminal", keys: "Mod+Shift+D", fixed: true },
  { id: "termFind", scope: "terminal", keys: "Mod+F", fixed: true },
  { id: "termClear", scope: "terminal", keys: "Mod+K", fixed: true },
  { id: "termZoom", scope: "terminal", keys: "Mod+Shift+Enter", fixed: true },
  { id: "termFocusPane", scope: "terminal", keys: "Mod+Alt+ArrowRight", fixed: true },
  { id: "termClosePane", scope: "terminal", keys: "Mod+Shift+W", fixed: true },
  { id: "termToChat", scope: "terminal", keys: "Mod+Shift+L", fixed: true },
  { id: "termCommands", scope: "terminal", keys: "Mod+Shift+P", fixed: true },
  { id: "followRun", scope: "map", keys: "P", fixed: true },
  { id: "focusDevice", scope: "map", keys: "F", fixed: true },
  { id: "popOutDevice", scope: "map", keys: "O", fixed: true },
  { id: "nextPack", scope: "packs", keys: "J", fixed: true },
  { id: "prevPack", scope: "packs", keys: "K", fixed: true },
  { id: "approvePack", scope: "packs", keys: "A", fixed: true },
  { id: "sendBackPack", scope: "packs", keys: "R", fixed: true },
  { id: "selectPack", scope: "packs", keys: "X", fixed: true },
  { id: "designUndo", scope: "design", keys: "Mod+Z", fixed: true },
  { id: "designRedo", scope: "design", keys: "Mod+Shift+Z", fixed: true },
  { id: "designParent", scope: "design", keys: "Escape", fixed: true },
  { id: "designChild", scope: "design", keys: "Enter", fixed: true },
  { id: "designNext", scope: "design", keys: "Tab", fixed: true },
  { id: "designPrev", scope: "design", keys: "Shift+Tab", fixed: true },
  { id: "designSelectAll", scope: "design", keys: "Mod+A", fixed: true },
  { id: "designNudge", scope: "design", keys: "ArrowRight", fixed: true },
  { id: "designNudgeFar", scope: "design", keys: "Shift+ArrowRight", fixed: true },
  { id: "designDuplicate", scope: "design", keys: "Mod+D", fixed: true },
  { id: "designDelete", scope: "design", keys: "Backspace", fixed: true },
  { id: "designCopy", scope: "design", keys: "Mod+C", fixed: true },
  { id: "designCut", scope: "design", keys: "Mod+X", fixed: true },
  { id: "designPaste", scope: "design", keys: "Mod+V", fixed: true },
  { id: "designGroup", scope: "design", keys: "Mod+G", fixed: true },
  { id: "designUngroup", scope: "design", keys: "Mod+Shift+G", fixed: true },
  { id: "designHide", scope: "design", keys: "Mod+Shift+H", fixed: true },
  { id: "designLock", scope: "design", keys: "Mod+Shift+L", fixed: true },
  { id: "designZoomIn", scope: "design", keys: "Mod+=", fixed: true },
  { id: "designZoomOut", scope: "design", keys: "Mod+-", fixed: true },
  { id: "designFit", scope: "design", keys: "Shift+1", fixed: true },
  { id: "designActual", scope: "design", keys: "Shift+0", fixed: true },
  { id: "designPan", scope: "design", keys: "Space", fixed: true },
  { id: "designReplay", scope: "design", keys: "Shift+R", fixed: true },
  { id: "designCompare", scope: "design", keys: "Shift+C", fixed: true },
  { id: "designNextSet", scope: "design", keys: "Shift+S", fixed: true },
  { id: "replayToggle", scope: "replay", keys: "Space", fixed: true },
  { id: "replayNext", scope: "replay", keys: "ArrowRight", fixed: true },
  { id: "replayPrev", scope: "replay", keys: "ArrowLeft", fixed: true },
  { id: "replayExit", scope: "replay", keys: "Escape", fixed: true },
  { id: "gatePick", scope: "gate", keys: "1", fixed: true },
  { id: "gateNote", scope: "gate", keys: "N", fixed: true },
  { id: "designFromImage", scope: "designStep", keys: "Mod+V", fixed: true },
  { id: "designOverlay", scope: "designStep", keys: "O", fixed: true },
  { id: "issueNext", scope: "issues", keys: "J", fixed: true },
  { id: "issuePrev", scope: "issues", keys: "K", fixed: true },
  { id: "issueOpen", scope: "issues", keys: "Enter", fixed: true },
  { id: "issueStatus", scope: "issues", keys: "S", fixed: true },
  { id: "issueAssignee", scope: "issues", keys: "A", fixed: true },
  { id: "issuePriority", scope: "issues", keys: "P", fixed: true },
  { id: "issueLabels", scope: "issues", keys: "L", fixed: true },
  { id: "issueCreate", scope: "issues", keys: "C", fixed: true },
  { id: "issueSearch", scope: "issues", keys: "/", fixed: true },
];

const BY_ID = new Map(COMMANDS.map((c) => [c.id, c]));

export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

const CODES: Record<string, string> = {
  BracketLeft: "[", BracketRight: "]", Backquote: "`", Slash: "/", Backslash: "\\", Comma: ",", Period: ".", Semicolon: ";", Quote: "'",
  Minus: "-", Equal: "=", Space: "Space", Enter: "Enter", NumpadEnter: "Enter", Tab: "Tab", Escape: "Escape", Backspace: "Backspace", Delete: "Delete",
  ArrowUp: "ArrowUp", ArrowDown: "ArrowDown", ArrowLeft: "ArrowLeft", ArrowRight: "ArrowRight", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
};

type KeyLike = Pick<KeyboardEvent, "code" | "key" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">;

/** The physical key, so a Korean keyboard layout or the IME doesn't change which shortcut runs. */
function keyName(e: KeyLike): string | null {
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
  if (/^Digit\d$/.test(e.code)) return e.code.slice(5);
  if (/^F\d{1,2}$/.test(e.code)) return e.code;
  return CODES[e.code] ?? null;
}

/** `Mod+Shift+]` style text for a key press, or null for a lone modifier. Mod is ⌘ on a Mac and Ctrl elsewhere. */
export function chordOf(e: KeyLike, mac = isMac): string | null {
  const key = keyName(e);
  if (!key) return null;
  const parts: string[] = [];
  if (mac ? e.metaKey : e.ctrlKey) parts.push("Mod");
  if (mac && e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(key);
  return parts.join("+");
}

const SYMBOLS: Record<string, string> = { Shift: "⇧", Alt: "⌥", Ctrl: "⌃", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Enter: "↵", Escape: "Esc", Backspace: "⌫", Delete: "⌦" };

/** Key caps for a chord: `Mod+Shift+]` → ⌘ ⇧ ]. */
export function keyCaps(chord: string, mac = isMac): string[] {
  return chord.split("+").map((p) => (p === "Mod" ? (mac ? "⌘" : "Ctrl") : !mac && (p === "Alt" || p === "Ctrl" || p === "Shift") ? p : (SYMBOLS[p] ?? p)));
}

export const showKeys = (chord: string | null, mac = isMac) => (chord ? keyCaps(chord, mac).join(mac ? "" : "+") : "");

const hasModifier = (chord: string) => /(^|\+)(Mod|Ctrl|Alt)\+/.test(chord) || /^F\d/.test(chord);
const commandKey = (chord: string) => /(^|\+)(Mod|Ctrl)\+/.test(chord);

const RESERVED = new Set(["Mod+Q", "Mod+W", "Mod+C", "Mod+V", "Mod+X", "Mod+A", "Mod+Z", "Mod+Shift+Z", "Mod+H", "Mod+M", "Mod+R", "Mod+F", "Mod+O", "Mod+S", "Mod+Enter", "Enter", "Shift+Enter", "Escape", "Tab", "Shift+Tab"]);

const OWN_KEYS: Scope[] = ["terminal", "files", "design", "replay", "gate", "designStep", "issues"];

/** The terminal, the file editor and the design canvas keep their own keys while they have focus, so only their own shortcuts clash with them. */
function overlaps(a: Scope, b: Scope): boolean {
  if (a === b) return true;
  if (OWN_KEYS.includes(a) || OWN_KEYS.includes(b)) return false;
  if (a === "global" || b === "global") return true;
  const inFeature = (s: Scope) => s === "review" || s === "commit" || s === "composer";
  return (a === "feature" && inFeature(b)) || (b === "feature" && inFeature(a));
}

export type Bindings = Record<string, string | null>;

export function bindingOf(id: CommandId, overrides: Bindings): string | null {
  return id in overrides ? (overrides[id] ?? null) : (BY_ID.get(id)?.keys ?? null);
}

export type Preset = "default" | "vscode" | "vim";

/** Ready-made sets of changes from the defaults, for people used to another editor. */
export const PRESETS: Record<Preset, Bindings> = {
  default: {},
  vscode: {
    palette: "Mod+Shift+P",
    back: "Ctrl+-",
    nextTab: "Mod+Alt+ArrowRight",
    prevTab: "Mod+Alt+ArrowLeft",
    nextChange: "F7",
    prevChange: "Shift+F7",
  },
  vim: {
    back: "Ctrl+O",
    jumpFeature: "Ctrl+P",
    nextTab: "Ctrl+Alt+L",
    prevTab: "Ctrl+Alt+H",
    nextChange: "N",
    prevChange: "Shift+N",
  },
};

/** The preset these changes match exactly, if any. */
export function presetOf(overrides: Bindings): Preset | null {
  const same = (a: Bindings, b: Bindings) => Object.keys(a).length === Object.keys(b).length && Object.entries(a).every(([k, v]) => k in b && b[k] === v);
  return (Object.keys(PRESETS) as Preset[]).find((p) => same(PRESETS[p], overrides)) ?? null;
}

export type Problem ={ kind: "reserved" } | { kind: "needsModifier" } | { kind: "taken"; by: CommandId; fixed: boolean };

/** Why `chord` can't go on `id`, or null when it can. */
export function problemWith(id: CommandId, chord: string, overrides: Bindings): Problem | null {
  const def = BY_ID.get(id);
  if (!def) return null;
  if (RESERVED.has(chord)) return { kind: "reserved" };
  if (def.scope !== "review" && !hasModifier(chord)) return { kind: "needsModifier" };
  const other = COMMANDS.find((c) => c.id !== id && bindingOf(c.id, overrides) === chord && overlaps(c.scope, def.scope));
  return other ? { kind: "taken", by: other.id, fixed: !!other.fixed } : null;
}

type KeymapState = {
  overrides: Bindings;
  /** The shortcut editor is waiting for keys; nothing else reacts to them. */
  recording: boolean;
  error: string | null;
  load: () => Promise<void>;
  save: (next: Bindings) => Promise<void>;
  setRecording: (on: boolean) => void;
};

export const useKeymap = create<KeymapState>((set, get) => ({
  overrides: {},
  recording: false,
  error: null,
  load: async () => {
    try {
      set({ overrides: await call("keys.get"), error: null });
    } catch (e) {
      set({ error: e instanceof Error ? e.message : String(e) });
    }
  },
  save: async (next) => {
    const before = get().overrides;
    set({ overrides: next, error: null });
    try {
      await call("keys.set", { bindings: next });
    } catch (e) {
      set({ overrides: before, error: e instanceof Error ? e.message : String(e) });
    }
  },
  setRecording: (recording) => set({ recording }),
}));

export function useBinding(id: CommandId): string | null {
  return useKeymap((s) => bindingOf(id, s.overrides));
}

type Handler = () => void;
const registry = new Map<CommandId, Handler[]>();

/** Runs a command the way its shortcut would; false when no screen handles it right now. */
export function runCommand(id: CommandId): boolean {
  const list = registry.get(id);
  const fn = list?.[list.length - 1];
  if (!fn) return false;
  fn();
  return true;
}

export function isHandled(id: CommandId): boolean {
  return (registry.get(id)?.length ?? 0) > 0;
}

/** Handles these commands while the component is mounted; the newest screen wins. */
export function useCommandHandlers(handlers: Partial<Record<CommandId, Handler>>) {
  const ref = useRef(handlers);
  useEffect(() => {
    ref.current = handlers;
  });
  const ids = Object.keys(handlers).sort().join(",");
  useEffect(() => {
    const own = ids.split(",").filter(Boolean) as CommandId[];
    const wrappers = own.map((id) => {
      const fn: Handler = () => ref.current[id]?.();
      registry.set(id, [...(registry.get(id) ?? []), fn]);
      return [id, fn] as const;
    });
    return () => {
      for (const [id, fn] of wrappers) registry.set(id, (registry.get(id) ?? []).filter((h) => h !== fn));
    };
  }, [ids]);
}

function typingIn(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || target.tagName === "TEXTAREA" || (target.tagName === "INPUT" && !["checkbox", "radio", "button"].includes((target as HTMLInputElement).type));
}

/** Matches a key press to a command; while typing only ⌘ and Ctrl shortcuts count, so letters and ⌥ arrows keep editing text. */
export function commandFor(e: KeyLike & { target: EventTarget | null }, overrides: Bindings, mac = isMac): CommandId | null {
  const chord = chordOf(e, mac);
  if (!chord) return null;
  if (typingIn(e.target) && !commandKey(chord)) return null;
  const match = COMMANDS.filter((c) => !c.fixed && bindingOf(c.id, overrides) === chord);
  return match.find((c) => isHandled(c.id))?.id ?? null;
}

/** The one key listener for the whole app. */
export function useKeymapListener() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const state = useKeymap.getState();
      if (e.isComposing || e.defaultPrevented || state.recording) return;
      const id = commandFor(e, state.overrides);
      if (!id) return;
      e.preventDefault();
      runCommand(id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
