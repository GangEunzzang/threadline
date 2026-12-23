import { Button, Icon } from "@threadline/ui";
import { useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { BUILTINS, useTheme, type Builtin, type Theme } from "../../shared/theme";
import { checkContrast, parseTheme, type ContrastCheck, type CustomTheme } from "../../shared/themeImport";
import styles from "./Themes.module.css";

type Key =
  | "theme" | "system" | "light" | "dark" | "solarized-light" | "solarized-dark" | "contrast" | "import" | "importHelp" | "remove"
  | "json" | "shape" | "empty" | "preview" | "use" | "cancel" | "ignored" | "allGood" | "someLow" | "base" | "baseLight" | "baseDark"
  | "text" | "secondary" | "muted" | "onAccent" | "accent" | "sidebar" | "minimum";

const text: Dict<Key> = {
  en: {
    theme: "Theme",
    system: "Match the system",
    light: "Light",
    dark: "Dark",
    "solarized-light": "Solarized light",
    "solarized-dark": "Solarized dark",
    contrast: "High contrast",
    import: "Import theme…",
    importHelp: "A Threadline theme file or a VS Code color theme.",
    remove: "Remove {name}",
    json: "That file isn’t valid JSON.",
    shape: "That file has no tokens or colors to use.",
    empty: "None of its colors could be used. Colors must be hex, like #1b1922.",
    preview: "Previewing {name}",
    use: "Use this theme",
    cancel: "Cancel",
    ignored: "Left out: {keys}",
    allGood: "Text is easy to read on every surface.",
    someLow: "Some text may be hard to read. You can still use it.",
    base: "Based on",
    baseLight: "light",
    baseDark: "dark",
    text: "Text on panels",
    secondary: "Secondary text",
    muted: "Muted text",
    onAccent: "Text on buttons",
    accent: "Accent on panels",
    sidebar: "Text in the sidebar",
    minimum: "needs {min}:1",
  },
  ko: {
    theme: "테마",
    system: "시스템 설정",
    light: "라이트",
    dark: "다크",
    "solarized-light": "Solarized 라이트",
    "solarized-dark": "Solarized 다크",
    contrast: "고대비",
    import: "테마 가져오기…",
    importHelp: "Threadline 테마 파일이나 VS Code 색 테마를 가져올 수 있어요.",
    remove: "{name} 삭제",
    json: "올바른 JSON 파일이 아님",
    shape: "쓸 수 있는 토큰이나 색이 없음",
    empty: "쓸 수 있는 색이 없음. #1b1922 같은 hex 색만 가능",
    preview: "{name} 미리보기",
    use: "이 테마 쓰기",
    cancel: "취소",
    ignored: "제외: {keys}",
    allGood: "모든 면에서 글자 대비 충분",
    someLow: "일부 글자 대비 부족. 그래도 쓸 수 있음",
    base: "기준",
    baseLight: "라이트",
    baseDark: "다크",
    text: "패널 위 글자",
    secondary: "보조 글자",
    muted: "흐린 글자",
    onAccent: "버튼 위 글자",
    accent: "패널 위 강조색",
    sidebar: "사이드바 글자",
    minimum: "기준 {min}:1",
  },
};

const SWATCH: Record<Builtin, string | undefined> = {
  system: styles.swSystem,
  light: styles.swLight,
  dark: styles.swDark,
  "solarized-light": styles.swSolLight,
  "solarized-dark": styles.swSolDark,
  contrast: styles.swContrast,
};

function paintSwatch(el: HTMLElement | null, t: CustomTheme) {
  if (!el) return;
  const pick = (k: string, fallback: string) => t.tokens[k] ?? fallback;
  el.style.setProperty("--sw-panel", pick("--tl-panel", t.base === "dark" ? "#1b1922" : "#ffffff"));
  el.style.setProperty("--sw-chrome", pick("--tl-chrome", pick("--tl-panel", "#888888")));
  el.style.setProperty("--sw-ink", pick("--tl-ink", t.base === "dark" ? "#f2f1f6" : "#191f28"));
  el.style.setProperty("--sw-accent", pick("--tl-accent", "#7c5cff"));
}

type Preview = { theme: CustomTheme; ignored: string[]; checks: ContrastCheck[] };

export function ThemePicker() {
  const t = useT(text);
  const theme = useTheme((s) => s.theme);
  const custom = useTheme((s) => s.custom);
  const setTheme = useTheme((s) => s.setTheme);
  const addCustom = useTheme((s) => s.addCustom);
  const removeCustom = useTheme((s) => s.removeCustom);
  const preview = useTheme((s) => s.preview);
  const input = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<"json" | "shape" | "empty" | null>(null);
  const [pending, setPending] = useState<Preview | null>(null);

  const onFile = async (file: File | undefined) => {
    if (!file) return;
    setError(null);
    const parsed = parseTheme(await file.text());
    if ("error" in parsed) return setError(parsed.error);
    preview(parsed.theme);
    const css = getComputedStyle(document.documentElement);
    setPending({ ...parsed, checks: checkContrast((token) => css.getPropertyValue(token).trim()) });
  };
  const cancel = () => {
    preview(null);
    setPending(null);
  };
  const option = (id: Theme, label: string, swatch: ReactNode, onRemove?: () => void) => (
    <span key={id} className={styles.optionWrap}>
      <button role="radio" aria-checked={theme === id} className={theme === id ? styles.optionOn : styles.option} onClick={() => setTheme(id)}>
        {swatch}
        <span className={styles.optionName}>{label}</span>
      </button>
      {onRemove && (
        <button className={styles.remove} aria-label={t("remove", { name: label })} onClick={onRemove}>
          <Icon name="x" size={12} />
        </button>
      )}
    </span>
  );

  return (
    <div className={styles.picker}>
      <div className={styles.grid} role="radiogroup" aria-label={t("theme")}>
        {BUILTINS.map((b) =>
          option(
            b.id,
            t(b.id),
            <span className={`${styles.swatch} ${SWATCH[b.id]}`} aria-hidden>
              <span className={styles.swBar} />
              <span className={styles.swLine} />
              <span className={styles.swDot} />
            </span>,
          ),
        )}
        {custom.map((c) =>
          option(
            `custom:${c.id}`,
            c.name,
            <span ref={(el) => paintSwatch(el, c)} className={`${styles.swatch} ${styles.swCustom}`} aria-hidden>
              <span className={styles.swBar} />
              <span className={styles.swLine} />
              <span className={styles.swDot} />
            </span>,
            () => removeCustom(c.id),
          ),
        )}
      </div>
      <div className={styles.importRow}>
        <Button onClick={() => input.current?.click()} disabled={!!pending}>
          {t("import")}
        </Button>
        <span className={styles.help}>{t("importHelp")}</span>
        <input
          ref={input}
          type="file"
          accept=".json,application/json"
          className="tl-sr-only"
          tabIndex={-1}
          onChange={(e) => {
            void onFile(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
      </div>
      {error && <Notice onDismiss={() => setError(null)}>{t(error)}</Notice>}
      {pending && (
        <div className={styles.preview} role="region" aria-label={t("preview", { name: pending.theme.name })}>
          <div className={styles.previewHead}>
            <span className={styles.previewTitle}>{t("preview", { name: pending.theme.name })}</span>
            <span className={styles.help}>
              {t("base")} {pending.theme.base === "dark" ? t("baseDark") : t("baseLight")}
            </span>
          </div>
          <ul className={styles.checks}>
            {pending.checks.map((c) => (
              <li key={c.pair} className={styles.check}>
                <span className={c.ok ? styles.pass : styles.fail}>
                  <Icon name={c.ok ? "check" : "x"} size={12} />
                </span>
                <span className={styles.checkName}>{t(c.pair)}</span>
                <span className={styles.ratio}>{c.ratio}:1</span>
                {!c.ok && <span className={styles.need}>{t("minimum", { min: c.min })}</span>}
              </li>
            ))}
          </ul>
          <p className={pending.checks.every((c) => c.ok) ? styles.good : styles.warn}>{pending.checks.every((c) => c.ok) ? t("allGood") : t("someLow")}</p>
          {pending.ignored.length > 0 && <p className={styles.help}>{t("ignored", { keys: pending.ignored.slice(0, 6).join(", ") })}</p>}
          <div className={styles.previewFoot}>
            <Button kind="ghost" onClick={cancel}>
              {t("cancel")}
            </Button>
            <Button
              kind="primary"
              onClick={() => {
                addCustom(pending.theme);
                setPending(null);
              }}
            >
              {t("use")}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
