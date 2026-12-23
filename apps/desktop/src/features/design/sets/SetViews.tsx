import type { DesignSetsView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { showKeys } from "../../../shared/keymap";
import { looksOf, lookKey } from "./api";
import { type Look, type Remap } from "./remap";
import styles from "./Sets.module.css";

const text: Dict<
  | "sets" | "newSet" | "drawn" | "noMatch" | "noMatchOne" | "shownAs" | "backTo" | "mapTokens" | "compare" | "compareWith" | "matched" | "allMatch" | "missing" | "missingHint"
  | "use" | "useName" | "useAll" | "useAllOne" | "paired" | "unpair" | "nothing" | "pickToken" | "noSuggestion" | "showAs" | "asDrawn" | "loading" | "frameOf" | "focus" | "noVars" | "without"
> = {
  en: {
    sets: "Design sets",
    newSet: "New design set",
    drawn: "drawn with",
    noMatch: "{n} tokens have no match in {name}",
    noMatchOne: "{n} token has no match in {name}",
    shownAs: "Shown as",
    backTo: "Back to {name}",
    mapTokens: "Map tokens",
    compare: "Compare",
    compareWith: "Compare under",
    matched: "{n} of {total} tokens matched",
    allMatch: "Every token this design reads has a match in {name}.",
    missing: "No match in {name} · {n}",
    missingHint: "These keep the value the design was drawn with until you pick what stands in for them.",
    use: "Use",
    useName: "Use {to} for {from}",
    useAll: "Use all {n} suggestions",
    useAllOne: "Use the suggestion",
    paired: "Paired by you · {n}",
    unpair: "Forget the pairing for {name}",
    nothing: "Nothing close",
    pickToken: "Token of {name} to use for {from}",
    noSuggestion: "Pick…",
    showAs: "Show as",
    asDrawn: "As drawn · {name}",
    loading: "Loading {name}…",
    frameOf: "{title} as {name}",
    focus: "Show what {name} has no match for",
    noVars: "This design reads no token variables, so it looks the same under every set.",
    without: "{n} without a match",
  },
  ko: {
    sets: "디자인 세트",
    newSet: "새 디자인 세트",
    drawn: "이 세트로 그림",
    noMatch: "{name}에 짝이 없는 토큰 {n}개",
    noMatchOne: "{name}에 짝이 없는 토큰 {n}개",
    shownAs: "지금 보기",
    backTo: "{name}(으)로 돌아가기",
    mapTokens: "토큰 짝짓기",
    compare: "비교",
    compareWith: "비교할 세트",
    matched: "토큰 {total}개 중 {n}개 일치",
    allMatch: "이 디자인이 쓰는 토큰이 모두 {name}에 있어요.",
    missing: "{name}에 짝 없음 · {n}",
    missingHint: "짝을 고르기 전까지는 그릴 때의 값 그대로 보여요.",
    use: "사용",
    useName: "{from} 대신 {to} 사용",
    useAll: "추천 {n}개 모두 사용",
    useAllOne: "추천 사용",
    paired: "직접 짝지은 토큰 · {n}",
    unpair: "{name} 짝 지우기",
    nothing: "가까운 토큰 없음",
    pickToken: "{from} 대신 쓸 {name} 토큰",
    noSuggestion: "선택…",
    showAs: "보기",
    asDrawn: "그린 그대로 · {name}",
    loading: "{name} 불러오는 중…",
    frameOf: "{name}(으)로 본 {title}",
    focus: "{name}에 짝이 없는 토큰 보기",
    noVars: "이 디자인은 토큰 변수를 쓰지 않아서 어느 세트에서나 똑같이 보여요.",
    without: "짝 없음 {n}개",
  },
};

const sameLook = (a: Look | null, b: Look) => !!a && a.set === b.set && a.theme === b.theme;
const swatch = (value: string) => (node: HTMLElement | null) => void node?.style.setProperty("--swatch", value);
const isColor = (v: string) => /^(#|rgb|hsl|oklch)/i.test(v.trim());

/** The repository's sets under the layers: pick one and the canvas shows the design with that set's values. */
export function SetList({ sets, drawn, look, missing, onLook, onNew }: { sets: DesignSetsView; drawn: string | null; look: Look | null; missing: number; onLook: (look: Look | null) => void; onNew: () => void }) {
  const t = useT(text);
  const looks = looksOf(sets);
  return (
    <section className={styles.list} aria-label={t("sets")}>
      <header className={styles.listHead}>
        <h3 className={styles.listTitle}>{t("sets")}</h3>
        <button className={styles.iconBtn} aria-label={t("newSet")} title={t("newSet")} onClick={onNew}>
          <Icon name="plus" size={14} />
        </button>
      </header>
      <div className={styles.looks} role="radiogroup" aria-label={t("showAs")}>
        {looks.map((l) => {
          const own = l.set === drawn && l.theme == null;
          const on = look ? sameLook(look, l) : own;
          return (
            <button key={lookKey(l)} role="radio" aria-checked={on} className={styles.look} title={`${l.label} ${showKeys("Shift+S")}`} onClick={() => onLook(own ? null : l)}>
              <span className={styles.lookName}>{l.label}</span>
              {on && !own && missing > 0 && <span className={styles.youDot} aria-hidden />}
              {own && <span className={styles.lookNote}>{t("drawn")}</span>}
            </button>
          );
        })}
      </div>
    </section>
  );
}

/** One line above the canvas while a design is shown under a set it wasn't drawn with. */
export function ShownAs({ name, drawnName, result, onBack, onMap }: { name: string; drawnName: string; result: Remap | null; onBack: () => void; onMap: () => void }) {
  const t = useT(text);
  const missing = result?.missing.length ?? 0;
  return (
    <div className={styles.shownAs} role="status">
      <span>
        {t("shownAs")} <strong>{name}</strong>
      </span>
      {missing > 0 && (
        <>
          <span className={styles.youDot} aria-hidden />
          <span>{t.plural(missing, "noMatchOne", "noMatch", { n: missing, name })}</span>
        </>
      )}
      <span className={styles.spacer} />
      {missing > 0 && <Button onClick={onMap}>{t("mapTokens")}</Button>}
      <Button kind="ghost" onClick={onBack}>
        {t("backTo", { name: drawnName })}
      </Button>
    </div>
  );
}

/** What a design's variables become under a set: how many match, and for the rest a suggestion one click away. */
export function MatchPanel({ name, result, target, busy, onPair }: { name: string; result: Remap | null; target: { name: string; value: string }[]; busy: boolean; onPair: (pairs: { token: string; target: string | null }[]) => void }) {
  const t = useT(text);
  if (!result) return <p className={`${styles.match} ${styles.none}`}>{t("loading", { name })}</p>;
  const total = result.same.length + result.mapped.length + result.missing.length;
  const suggested = result.missing.filter((m) => m.suggestion);
  return (
    <div className={styles.match} data-match-panel>
      <div className={styles.matchHead}>
        <h3 className={styles.matchTitle}>{name}</h3>
        <p className={styles.matchLead}>{total === 0 ? t("noVars") : t("matched", { n: total - result.missing.length, total })}</p>
      </div>
      {total > 0 && result.missing.length === 0 && <p className={styles.none}>{t("allMatch", { name })}</p>}
      {result.missing.length > 0 && (
        <>
          <h4 className={styles.groupTitle}>
            <span className={styles.youDot} aria-hidden />
            {t("missing", { name, n: result.missing.length })}
          </h4>
          <p className={styles.none}>{t("missingHint")}</p>
          <ul className={styles.rows}>
            {result.missing.map((m) => (
              <li key={m.name} className={styles.row}>
                <span className={styles.token}>
                  {isColor(m.value) && <span className={styles.swatch} ref={swatch(m.value)} />}
                  <span className={styles.tokenName} title={`${m.name}: ${m.value}`}>
                    {m.name}
                  </span>
                </span>
                {m.suggestion ? (
                  <>
                    <span className={styles.to}>
                      →{isColor(m.suggestion.value) && <span className={styles.swatch} ref={swatch(m.suggestion.value)} />}
                      <span className={styles.tokenName} title={`${m.suggestion.name}: ${m.suggestion.value}`}>
                        {m.suggestion.name}
                      </span>
                    </span>
                    <button className={styles.use} disabled={busy} aria-label={t("useName", { from: m.name, to: m.suggestion.name })} onClick={() => onPair([{ token: m.name, target: m.suggestion!.name }])}>
                      {t("use")}
                    </button>
                  </>
                ) : (
                  <>
                    <span className={styles.to}>{t("nothing")}</span>
                    <select className={styles.pick} aria-label={t("pickToken", { name, from: m.name })} value="" disabled={busy} onChange={(e) => e.target.value && onPair([{ token: m.name, target: e.target.value }])}>
                      <option value="">{t("noSuggestion")}</option>
                      {target.map((x) => (
                        <option key={x.name} value={x.name}>
                          {x.name}
                        </option>
                      ))}
                    </select>
                  </>
                )}
              </li>
            ))}
          </ul>
          {suggested.length > 1 && (
            <Button className={styles.all} disabled={busy} onClick={() => onPair(suggested.map((m) => ({ token: m.name, target: m.suggestion!.name })))}>
              {t("useAll", { n: suggested.length })}
            </Button>
          )}
        </>
      )}
      {result.mapped.length > 0 && (
        <>
          <h4 className={styles.groupTitle}>{t("paired", { n: result.mapped.length })}</h4>
          <ul className={styles.rows}>
            {result.mapped.map((m) => (
              <li key={m.from} className={styles.row}>
                <span className={styles.token}>
                  <span className={styles.tokenName}>{m.from}</span>
                </span>
                <span className={styles.to}>
                  → <span className={styles.tokenName}>{m.to}</span>
                </span>
                <button className={styles.use} disabled={busy} aria-label={t("unpair", { name: m.from })} title={t("unpair", { name: m.from })} onClick={() => onPair([{ token: m.from, target: null }])}>
                  <Icon name="x" size={12} />
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

export type Compared = { look: Look; label: string; html: string | null; result: Remap | null };

/** The same design under two or three sets, side by side. */
export function CompareSets({ title, sets, drawn, picked, shown, height, focus, onPick, onFocus }: { title: string; sets: DesignSetsView; drawn: string | null; picked: Look[]; shown: Compared[]; height: number; focus: string | null; onPick: (looks: Look[]) => void; onFocus: (key: string) => void }) {
  const t = useT(text);
  const box = useRef<HTMLDivElement>(null);
  const [z, setZ] = useState(0.3);
  const n = Math.max(1, shown.length);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const fit = () => setZ(Math.max(0.05, (el.clientWidth - 32 - (n - 1) * 16) / n / 1280));
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    return () => observer.disconnect();
  }, [n]);
  const toggle = (l: Look) => onPick(picked.some((p) => sameLook(p, l)) ? picked.filter((p) => !sameLook(p, l)) : [...picked, l]);
  return (
    <div className={styles.compare} data-compare>
      <div className={styles.chips} role="group" aria-label={t("compareWith")}>
        <span className={styles.chipsLabel}>{t("compareWith")}</span>
        {looksOf(sets).map((l) => {
          const on = picked.some((p) => sameLook(p, l));
          return (
            <button key={lookKey(l)} className={styles.chip} aria-pressed={on} disabled={(!on && picked.length >= 3) || (on && picked.length <= 2)} onClick={() => toggle(l)}>
              {l.label}
            </button>
          );
        })}
      </div>
      <div
        ref={(node) => {
          box.current = node;
          node?.style.setProperty("--n", String(n));
          node?.style.setProperty("--z", String(z));
          node?.style.setProperty("--h", `${height}px`);
        }}
        className={styles.frames}
      >
        {shown.map((c) => {
          const key = lookKey(c.look);
          const own = c.look.set === drawn && c.look.theme == null;
          const missing = c.result?.missing.length ?? 0;
          return (
            <figure key={key} className={`${styles.cell} ${focus === key ? styles.cellOn : ""}`}>
              <figcaption className={styles.caption}>
                <button className={styles.captionBtn} aria-pressed={focus === key} aria-label={t("focus", { name: c.label })} onClick={() => onFocus(key)}>
                  <span className={styles.captionName}>{c.label}</span>
                  {own ? <span className={styles.captionNote}>{t("drawn")}</span> : missing > 0 ? <span className={styles.captionNote}>{t("without", { n: missing })}</span> : null}
                </button>
              </figcaption>
              <div className={styles.shot}>
                {c.html != null ? <iframe className={styles.shotFrame} srcDoc={c.html} sandbox="" title={t("frameOf", { title, name: c.label })} tabIndex={-1} /> : <p className={styles.none}>{t("loading", { name: c.label })}</p>}
              </div>
            </figure>
          );
        })}
      </div>
    </div>
  );
}
