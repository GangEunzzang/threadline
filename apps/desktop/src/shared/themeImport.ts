import { contrast, parseHex } from "./contrast";

export type CustomTheme = { id: string; name: string; base: "light" | "dark"; tokens: Record<string, string> };

/** The color tokens a theme may set. Sizes, fonts and radii stay the app's. */
export const COLOR_TOKENS = [
  "--tl-chrome", "--tl-panel", "--tl-sunken", "--tl-raised", "--tl-soft", "--tl-line", "--tl-line-strong",
  "--tl-ink", "--tl-sub", "--tl-muted", "--tl-accent", "--tl-accent-ink", "--tl-accent-soft", "--tl-accent-deep",
  "--tl-ok", "--tl-ok-soft", "--tl-bad", "--tl-bad-soft", "--tl-you", "--tl-you-soft", "--tl-you-line",
  "--tl-term-bg", "--tl-term-ink", "--tl-term-muted", "--tl-term-line",
] as const;

/** VS Code color keys that mean the same as a token, best match first. */
const VSCODE: Record<string, string[]> = {
  "--tl-chrome": ["sideBar.background", "activityBar.background", "titleBar.activeBackground"],
  "--tl-panel": ["editor.background"],
  "--tl-sunken": ["panel.background", "editorGroupHeader.tabsBackground", "sideBar.background"],
  "--tl-raised": ["editorWidget.background", "dropdown.background", "input.background"],
  "--tl-soft": ["list.hoverBackground", "editorWidget.background", "tab.inactiveBackground"],
  "--tl-line": ["editorGroup.border", "panel.border", "sideBar.border", "widget.border"],
  "--tl-line-strong": ["input.border", "dropdown.border", "contrastBorder"],
  "--tl-ink": ["editor.foreground", "foreground"],
  "--tl-sub": ["sideBar.foreground", "foreground", "editor.foreground"],
  "--tl-muted": ["descriptionForeground", "editorLineNumber.foreground", "tab.inactiveForeground"],
  "--tl-accent": ["button.background", "focusBorder", "textLink.foreground"],
  "--tl-accent-ink": ["button.foreground"],
  "--tl-accent-soft": ["list.activeSelectionBackground", "editor.selectionBackground"],
  "--tl-ok": ["gitDecoration.addedResourceForeground", "terminal.ansiGreen"],
  "--tl-bad": ["errorForeground", "editorError.foreground", "terminal.ansiRed"],
  "--tl-you": ["editorWarning.foreground", "terminal.ansiYellow"],
  "--tl-term-bg": ["terminal.background", "editor.background"],
  "--tl-term-ink": ["terminal.foreground", "editor.foreground"],
};

export type Parsed = { theme: CustomTheme; ignored: string[] } | { error: "json" | "shape" | "empty" };

function hex(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const rgb = parseHex(value);
  if (!rgb) return null;
  const alpha = value.trim().replace(/^#/, "").length === 8;
  return alpha ? null : `#${rgb.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function slug(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "theme";
}

/**
 * Reads a theme file: Threadline's own `{ name, base, tokens: { "--tl-ink": "#…" } }`,
 * or a VS Code color theme (`{ name, type, colors }`), whose colors are mapped onto the tokens.
 */
export function parseTheme(text: string): Parsed {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { error: "json" };
  }
  if (!raw || typeof raw !== "object") return { error: "shape" };
  const o = raw as Record<string, unknown>;
  const name = typeof o.name === "string" && o.name.trim() ? o.name.trim().slice(0, 60) : "Imported theme";
  const tokens: Record<string, string> = {};
  const ignored: string[] = [];
  let base: "light" | "dark";
  if (o.tokens && typeof o.tokens === "object") {
    base = o.base === "dark" ? "dark" : "light";
    for (const [k, v] of Object.entries(o.tokens as Record<string, unknown>)) {
      const value = hex(v);
      if ((COLOR_TOKENS as readonly string[]).includes(k) && value) tokens[k] = value;
      else ignored.push(k);
    }
  } else if (o.colors && typeof o.colors === "object") {
    const colors = o.colors as Record<string, unknown>;
    base = typeof o.type === "string" && /light/i.test(o.type) ? "light" : "dark";
    for (const [token, keys] of Object.entries(VSCODE)) {
      const value = keys.map((k) => hex(colors[k])).find((v) => v);
      if (value) tokens[token] = value;
    }
  } else {
    return { error: "shape" };
  }
  if (Object.keys(tokens).length === 0) return { error: "empty" };
  return { theme: { id: slug(name), name, base, tokens }, ignored };
}

export type ContrastCheck = { pair: "text" | "secondary" | "muted" | "onAccent" | "accent" | "sidebar"; ratio: number; min: number; ok: boolean };

const PAIRS: [ContrastCheck["pair"], string, string, number][] = [
  ["text", "--tl-ink", "--tl-panel", 4.5],
  ["secondary", "--tl-sub", "--tl-panel", 4.5],
  ["muted", "--tl-muted", "--tl-panel", 4.5],
  ["onAccent", "--tl-accent-ink", "--tl-accent", 4.5],
  ["accent", "--tl-accent", "--tl-panel", 3],
  ["sidebar", "--tl-ink", "--tl-chrome", 4.5],
];

/** WCAG contrast of the pairs people read most, from the theme's tokens with `fallback` for the rest. */
export function checkContrast(read: (token: string) => string): ContrastCheck[] {
  return PAIRS.flatMap(([pair, fg, bg, min]) => {
    const ratio = contrast(read(fg), read(bg));
    return ratio === null ? [] : [{ pair, ratio: Math.round(ratio * 10) / 10, min, ok: ratio >= min }];
  });
}
