import { describe, expect, it } from "vitest";
import { bindingOf, chordOf, commandFor, COMMANDS, keyCaps, PRESETS, presetOf, problemWith, runCommand, showKeys, type CommandId } from "./keymap";

const press = (code: string, mods: Partial<Record<"metaKey" | "ctrlKey" | "altKey" | "shiftKey", boolean>> = {}) => ({
  code,
  key: "",
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...mods,
});

describe("keymap", () => {
  it("reads physical keys, so the Korean layout and Shift don't change the chord", () => {
    expect(chordOf(press("KeyK", { metaKey: true }), true)).toBe("Mod+K");
    expect(chordOf(press("BracketRight", { metaKey: true, shiftKey: true }), true)).toBe("Mod+Shift+]");
    expect(chordOf(press("KeyK", { ctrlKey: true }), false)).toBe("Mod+K");
    expect(chordOf(press("Backquote", { ctrlKey: true }), true)).toBe("Ctrl+`");
    expect(chordOf(press("ShiftLeft", { shiftKey: true }), true)).toBeNull();
  });

  it("shows key caps", () => {
    expect(keyCaps("Mod+Shift+]", true)).toEqual(["⌘", "⇧", "]"]);
    expect(showKeys("Alt+ArrowDown", true)).toBe("⌥↓");
    expect(showKeys("Mod+K", false)).toBe("Ctrl+K");
  });

  it("uses changes over defaults and turns shortcuts off", () => {
    expect(bindingOf("palette", {})).toBe("Mod+K");
    expect(bindingOf("palette", { palette: "Mod+P" })).toBe("Mod+P");
    expect(bindingOf("palette", { palette: null })).toBeNull();
  });

  it("finds conflicts in overlapping places only", () => {
    expect(problemWith("jumpFeature", "Mod+K", {})).toEqual({ kind: "taken", by: "palette", fixed: false });
    expect(problemWith("jumpFeature", "Mod+K", { palette: "Mod+P" })).toBeNull();
    expect(problemWith("nextTab", "Mod+Q", {})).toEqual({ kind: "reserved" });
    expect(problemWith("nextTab", "G", {})).toEqual({ kind: "needsModifier" });
    expect(problemWith("nextFile", "G", {})).toBeNull();
    expect(problemWith("nextFile", "J", {})).toEqual({ kind: "taken", by: "nextChange", fixed: false });
    expect(problemWith("nextTab", "Mod+D", {})).toBeNull();
  });

  it("lists the design editor's keys without taking them from the rest of the app", () => {
    const design = COMMANDS.filter((c) => c.scope === "design");
    expect(design.every((c) => c.fixed)).toBe(true);
    expect(new Set(design.map((c) => c.keys)).size).toBe(design.length);
    expect(design.find((c) => c.id === "designDuplicate")?.keys).toBe("Mod+D");
    expect(problemWith("nextTab", "Mod+G", {})).toBeNull();
    expect(commandFor({ ...press("KeyZ", { metaKey: true }), target: null }, {}, true)).toBeNull();
  });

  it("binds ⌘\\ to focusing the chat, clashing with nothing", () => {
    expect(chordOf(press("Backslash", { metaKey: true }), true)).toBe("Mod+\\");
    expect(bindingOf("chatFocus", {})).toBe("Mod+\\");
    expect(problemWith("chatFocus", "Mod+\\", {})).toBeNull();
    expect(showKeys("Mod+\\", true)).toBe("⌘\\");
  });

  it("ships presets without clashes and recognises them", () => {
    for (const [name, preset] of Object.entries(PRESETS)) {
      for (const [id, chord] of Object.entries(preset)) {
        expect(chord && problemWith(id as CommandId, chord, preset), `${name}.${id}`).toBeNull();
      }
      expect(presetOf(preset)).toBe(name);
    }
    expect(presetOf({ palette: "Mod+P" })).toBeNull();
    expect(chordOf(press("Minus", { ctrlKey: true }), true)).toBe("Ctrl+-");
  });

  it("ignores letter shortcuts while typing", () => {
    const input = document.createElement("textarea");
    expect(commandFor({ ...press("KeyJ"), target: input }, {}, true)).toBeNull();
    expect(runCommand("nextChange")).toBe(false);
  });
});
