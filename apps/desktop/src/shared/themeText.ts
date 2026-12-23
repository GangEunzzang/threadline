import type { Dict } from "./i18n";
import type { Builtin } from "./theme";

/** The built-in themes by name: Settings → Appearance and the palette's theme commands read the same words. */
export const themeNames: Dict<Builtin> = {
  en: { system: "Match the system", light: "Light", dark: "Dark", "solarized-light": "Solarized light", "solarized-dark": "Solarized dark", contrast: "High contrast" },
  ko: { system: "시스템 설정", light: "라이트", dark: "다크", "solarized-light": "Solarized 라이트", "solarized-dark": "Solarized 다크", contrast: "고대비" },
};

/** A theme's name inside a sentence or after a colon: lower case unless it starts with a proper name. */
export function themeInline(name: string): string {
  return /^Solarized/.test(name) ? name : name.charAt(0).toLowerCase() + name.slice(1);
}
