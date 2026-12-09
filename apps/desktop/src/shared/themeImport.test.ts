import { describe, expect, it } from "vitest";
import { checkContrast, parseTheme } from "./themeImport";

describe("parseTheme", () => {
  it("reads Threadline token themes and keeps only color tokens", () => {
    const parsed = parseTheme(JSON.stringify({ name: "Rosé Pine", base: "dark", tokens: { "--tl-panel": "#191724", "--tl-ink": "#E0DEF4", "--tl-radius-card": "4px", "--tl-accent": "red" } }));
    expect(parsed).toEqual({ theme: { id: "ros-pine", name: "Rosé Pine", base: "dark", tokens: { "--tl-panel": "#191724", "--tl-ink": "#e0def4" } }, ignored: ["--tl-radius-card", "--tl-accent"] });
  });

  it("maps a VS Code color theme onto the tokens", () => {
    const parsed = parseTheme(JSON.stringify({ name: "Quiet Light", type: "light", colors: { "editor.background": "#F5F5F5", "editor.foreground": "#333333", "button.background": "#705697", "sideBar.background": "#F2F2F2" } }));
    if ("error" in parsed) throw new Error(parsed.error);
    expect(parsed.theme.base).toBe("light");
    expect(parsed.theme.tokens).toMatchObject({ "--tl-panel": "#f5f5f5", "--tl-ink": "#333333", "--tl-accent": "#705697", "--tl-chrome": "#f2f2f2" });
  });

  it("says why a file can't be used", () => {
    expect(parseTheme("{nope")).toEqual({ error: "json" });
    expect(parseTheme("[1,2]")).toEqual({ error: "shape" });
    expect(parseTheme(JSON.stringify({ tokens: { "--tl-ink": "#12345678" } }))).toEqual({ error: "empty" });
  });
});

describe("checkContrast", () => {
  it("flags text that is too faint to read", () => {
    const tokens: Record<string, string> = { "--tl-ink": "#191f28", "--tl-sub": "#4e5968", "--tl-muted": "#b0b8c1", "--tl-panel": "#ffffff", "--tl-chrome": "#f2f4f6", "--tl-accent": "#7c5cff", "--tl-accent-ink": "#ffffff" };
    const checks = checkContrast((t) => tokens[t] ?? "");
    expect(checks.find((c) => c.pair === "text")?.ok).toBe(true);
    expect(checks.find((c) => c.pair === "muted")).toMatchObject({ ok: false, min: 4.5 });
    expect(checks.find((c) => c.pair === "accent")?.min).toBe(3);
  });
});
