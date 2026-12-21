import { Icon } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { usePopover } from "../../../shared/usePopover";
import { matchToken, nearestToken, offSystem, parseColor, tokenLabel, tokensFor, toHex, type DesignToken, type Slot } from "./model/tokens";
import styles from "./Panels.module.css";

const text: Dict<"offSystem" | "offSystemHint" | "useNearest" | "tokens" | "designVars" | "noTokens" | "mixed" | "pick" | "search" | "none" | "bound"> = {
  en: {
    offSystem: "Off-system",
    offSystemHint: "This value isn’t one of the repository’s design tokens.",
    useNearest: "Use {name}",
    tokens: "Design tokens",
    designVars: "Variables in this design",
    noTokens: "No tokens for this property. Type a value instead.",
    mixed: "Mixed",
    pick: "Pick a token for {label}",
    search: "Find a token",
    none: "None",
    bound: "{name} · {value}",
  },
  ko: {
    offSystem: "시스템 밖",
    offSystemHint: "이 값은 저장소의 디자인 토큰이 아니에요.",
    useNearest: "{name} 쓰기",
    tokens: "디자인 토큰",
    designVars: "이 디자인의 변수",
    noTokens: "이 속성에 맞는 토큰 없음. 값을 직접 입력",
    mixed: "여러 값",
    pick: "{label} 토큰 고르기",
    search: "토큰 찾기",
    none: "없음",
    bound: "{name} · {value}",
  },
};

export type FieldValue = { computed: string; authored?: string; mixed: boolean };

const swatch = (value: string) => (node: HTMLElement | null) => void node?.style.setProperty("--swatch", value);

function display(slot: Slot, v: FieldValue): string {
  if (slot === "color") {
    const c = parseColor(v.computed);
    if (c) return c[3] === 0 ? "transparent" : toHex(c);
  }
  if (slot === "shadow" || slot === "font") return v.computed.length > 28 ? `${v.computed.slice(0, 27)}…` : v.computed;
  return v.computed.replace(/(\.\d)\d+px/g, "$1px").replace(/px$/, "");
}

/** Raw text as CSS: a bare number is pixels for lengths. */
function toCss(slot: Slot, raw: string): string {
  const v = raw.trim();
  if (slot === "color" || slot === "font" || slot === "shadow") return v;
  if (slot === "lineHeight") return v;
  return /^-?\d*\.?\d+$/.test(v) ? `${v}px` : v;
}

/** One property bound to design tokens: the token list comes first, a typed value is kept and marked off-system. */
export function TokenField({ slot, label, icon, value, tokens, compact, onToken, onRaw }: { slot: Slot; label: string; icon?: React.ReactNode; value: FieldValue; tokens: DesignToken[]; compact?: boolean; onToken: (token: DesignToken) => void; onRaw: (css: string) => void }) {
  const t = useT(text);
  const id = useId();
  const { open, setOpen, root, button } = usePopover<HTMLDivElement>();
  const list = useMemo(() => tokensFor(slot, tokens), [slot, tokens]);
  const bound = value.mixed ? null : matchToken(slot, value.authored, value.computed, tokens);
  const off = !value.mixed && offSystem(slot, value.authored, value.computed, tokens);
  const nearest = off ? nearestToken(slot, value.computed, tokens) : null;
  const shown = value.mixed ? "" : bound ? tokenLabel(bound.name) : display(slot, value);
  const [draft, setDraft] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    search.current?.focus();
    menu.current?.scrollIntoView({ block: "nearest" });
  }, [open]);
  const commit = () => {
    if (draft == null) return;
    const next = draft.trim();
    setDraft(null);
    if (next && next !== shown) {
      const named = list.find((x) => tokenLabel(x.name) === next || x.name === next);
      if (named) onToken(named);
      else onRaw(toCss(slot, next));
    }
  };
  const found = list.filter((x) => !query || x.name.toLowerCase().includes(query.toLowerCase()) || x.value.toLowerCase().includes(query.toLowerCase()));
  const system = found.filter((x) => x.source === "system");
  const own = found.filter((x) => x.source === "design");
  const item = (x: DesignToken) => (
    <button key={x.name} role="option" aria-selected={bound?.name === x.name} className={styles.tokenItem} onClick={() => (onToken(x), setOpen(false), button.current?.focus())}>
      {slot === "color" && <span className={styles.swatch} ref={swatch(x.value)} />}
      <span className={styles.tokenName}>{tokenLabel(x.name)}</span>
      <span className={styles.tokenValue}>{x.value}</span>
      {bound?.name === x.name && <Icon name="check" size={12} />}
    </button>
  );
  return (
    <div ref={root} className={`${styles.field} ${compact ? styles.fieldCompact : ""} ${bound ? styles.fieldBound : ""}`}>
      {slot === "color" ? <span className={styles.swatch} ref={swatch(value.mixed ? "transparent" : value.computed)} /> : icon ? <span className={styles.fieldIcon}>{icon}</span> : null}
      <input
        id={id}
        className={styles.fieldInput}
        aria-label={label}
        title={bound ? t("bound", { name: tokenLabel(bound.name), value: bound.value }) : off ? t("offSystemHint") : undefined}
        placeholder={value.mixed ? t("mixed") : undefined}
        value={draft ?? shown}
        spellCheck={false}
        onFocus={(e) => {
          setDraft(bound ? display(slot, value) : shown);
          requestAnimationFrame(() => e.target.select());
        }}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter") e.currentTarget.blur();
          else if (e.key === "Escape") {
            setDraft(null);
            requestAnimationFrame(() => (e.target as HTMLInputElement).blur());
          } else if ((e.key === "ArrowUp" || e.key === "ArrowDown") && draft != null && /^-?\d*\.?\d+$/.test(draft.trim()) && slot !== "color") {
            e.preventDefault();
            const next = String(Math.max(slot === "space" || slot === "size" ? -9999 : 0, parseFloat(draft) + (e.key === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 10 : 1)));
            setDraft(next);
            onRaw(toCss(slot, next));
          }
        }}
      />
      {off && (
        <span className={styles.off} title={t("offSystemHint")}>
          <span className={styles.offDot} aria-hidden />
          {!compact && <span className={styles.offText}>{t("offSystem")}</span>}
          {compact && <span className="tl-sr-only">{t("offSystem")}</span>}
        </span>
      )}
      <button ref={button} className={styles.fieldMore} aria-haspopup="listbox" aria-expanded={open} aria-label={t("pick", { label })} title={t("pick", { label })} onClick={() => (setQuery(""), setOpen(!open))}>
        <Icon name="down" size={12} />
      </button>
      {open && (
        <div ref={menu} className={styles.tokenMenu} role="listbox" aria-label={t("pick", { label })} onKeyDown={(e) => e.stopPropagation()}>
          {list.length > 6 && <input ref={search} className={styles.tokenSearch} placeholder={t("search")} aria-label={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} />}
          {nearest && (
            <button className={styles.nearest} onClick={() => (onToken(nearest), setOpen(false))}>
              <span className={styles.offDot} aria-hidden />
              <span className={styles.nearestText}>{t("offSystemHint")}</span>
              <span className={styles.nearestUse}>{t("useNearest", { name: tokenLabel(nearest.name) })}</span>
            </button>
          )}
          {system.length > 0 && <span className={styles.tokenGroup}>{t("tokens")}</span>}
          {system.map(item)}
          {own.length > 0 && <span className={styles.tokenGroup}>{t("designVars")}</span>}
          {own.map(item)}
          {found.length === 0 && <p className={styles.tokenNone}>{t("noTokens")}</p>}
        </div>
      )}
    </div>
  );
}
