import type { RepoInfo, TokenValue } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useSaveTokens, useSystem } from "./api";
import { usePickedSet } from "./picked";
import { contrast, darkenUntil, parseHex } from "../../shared/contrast";
import styles from "./System.module.css";

const text: Dict<
  | "sampleLabel" | "sampleTitle" | "postcode" | "postcodeValue" | "roadAddress" | "roadAddressValue" | "back" | "continue" | "sampleError"
  | "notManaged" | "chooseStart" | "color" | "type" | "shape" | "designs" | "designSystem" | "forkedFrom" | "tokens" | "filter" | "colorOf"
  | "livePreview" | "drawnWith" | "changesChecks" | "changedOne" | "changedMany" | "newValue" | "contrast" | "textOnBrand" | "textOnSurface"
  | "passes" | "failsBody" | "fails" | "darken" | "saved" | "savedTo" | "savedToEnd" | "save" | "noChanges"
  | "theme" | "base" | "addTheme" | "themeName" | "themeHint" | "addToken" | "tokenName" | "tokenValue" | "add" | "remove" | "empty" | "valueOf"
> = {
  en: {
    sampleLabel: "Sample form drawn with these tokens",
    sampleTitle: "Shipping address",
    postcode: "Postcode",
    postcodeValue: "06236",
    roadAddress: "Road address",
    roadAddressValue: "Teheran-ro 152, Gangnam-gu",
    back: "Back",
    continue: "Continue to payment",
    sampleError: "Enter a postcode to continue.",
    notManaged: "Edit tokens after you fork a system or import a tokens file. Threadline doesn’t rewrite your own token files.",
    chooseStart: "Choose a starting point",
    color: "Color",
    type: "Type",
    shape: "Shape and space",
    designs: "Designs",
    designSystem: "Design system",
    forkedFrom: "Forked from {name} · {license}",
    tokens: "Tokens",
    filter: "Filter tokens",
    colorOf: "{name} color",
    livePreview: "Live preview",
    drawnWith: "Drawn with your tokens",
    changesChecks: "Changes and checks",
    changedOne: "{n} token changed from {name}",
    changedMany: "{n} tokens changed from {name}",
    newValue: "new",
    contrast: "Contrast",
    textOnBrand: "Text on --color-brand",
    textOnSurface: "--color-text on surface",
    passes: "passes",
    failsBody: "fails body text",
    fails: "fails",
    darken: "Darken --color-brand to {color} so it passes",
    saved: "Saved. Agents use it from the next design.",
    savedTo: "Saved to ",
    savedToEnd: ".",
    save: "Save to repository",
    noChanges: "No changes",
    theme: "Theme",
    base: "Base",
    addTheme: "Add dark",
    themeName: "dark",
    themeHint: "Change a value here and it differs in this theme only. Values you leave alone follow the base.",
    addToken: "Add a token",
    tokenName: "--token-name",
    tokenValue: "value",
    add: "Add",
    remove: "Remove {name}",
    empty: "This set has no tokens yet. Add the first one below.",
    valueOf: "Value of {name}",
  },
  ko: {
    sampleLabel: "이 토큰으로 그린 예시 입력 폼",
    sampleTitle: "배송지",
    postcode: "우편번호",
    postcodeValue: "06236",
    roadAddress: "도로명 주소",
    roadAddressValue: "서울 강남구 테헤란로 152",
    back: "이전",
    continue: "결제하러 가기",
    sampleError: "우편번호를 입력해야 넘어갈 수 있어요.",
    notManaged: "시스템을 포크하거나 토큰 파일을 가져오면 토큰을 고칠 수 있어요. Threadline은 직접 만든 토큰 파일을 고치지 않아요.",
    chooseStart: "시작점 고르기",
    color: "색",
    type: "글자",
    shape: "모양과 간격",
    designs: "디자인",
    designSystem: "디자인 시스템",
    forkedFrom: "{name}에서 포크 · {license}",
    tokens: "토큰",
    filter: "토큰 찾기",
    colorOf: "{name} 색",
    livePreview: "실시간 미리보기",
    drawnWith: "내 토큰으로 그렸어요",
    changesChecks: "바뀐 값과 점검",
    changedOne: "{name}에서 바뀐 토큰 {n}개",
    changedMany: "{name}에서 바뀐 토큰 {n}개",
    newValue: "새 값",
    contrast: "대비",
    textOnBrand: "--color-brand 위 글자",
    textOnSurface: "바탕 위 --color-text",
    passes: "통과",
    failsBody: "본문 글자 기준 미달",
    fails: "미달",
    darken: "--color-brand를 {color}(으)로 어둡게 해서 통과시키기",
    saved: "저장했어요. 다음 디자인부터 에이전트가 써요.",
    savedTo: "",
    savedToEnd: "에 저장돼요.",
    save: "저장소에 저장",
    noChanges: "바뀐 게 없어요",
    theme: "테마",
    base: "기본",
    addTheme: "dark 추가",
    themeName: "dark",
    themeHint: "여기서 바꾼 값은 이 테마에서만 달라요. 그대로 둔 값은 기본을 따라가요.",
    addToken: "토큰 추가",
    tokenName: "--token-name",
    tokenValue: "값",
    add: "추가",
    remove: "{name} 삭제",
    empty: "아직 토큰이 없어요. 아래에서 첫 토큰을 추가하세요.",
    valueOf: "{name} 값",
  },
};

function Preview({ tokens }: { tokens: TokenValue[] }) {
  const t = useT(text);
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    for (const tok of tokens) el.style.setProperty(tok.name, tok.value);
  }, [tokens]);
  return (
    <div ref={ref} className={styles.previewStage}>
      <div className={styles.sample} role="img" aria-label={t("sampleLabel")}>
        <span className={styles.sampleTitle}>{t("sampleTitle")}</span>
        <span className={styles.sampleField}>
          <span className={styles.sampleLabel}>{t("postcode")}</span>
          <span className={styles.sampleInput}>{t("postcodeValue")}</span>
        </span>
        <span className={styles.sampleField}>
          <span className={styles.sampleLabel}>{t("roadAddress")}</span>
          <span className={styles.sampleInput}>{t("roadAddressValue")}</span>
        </span>
        <span className={styles.sampleActions}>
          <span className={styles.sampleSecondary}>{t("back")}</span>
          <span className={styles.samplePrimary}>{t("continue")}</span>
        </span>
        <span className={styles.sampleError}>{t("sampleError")}</span>
      </div>
    </div>
  );
}

export function EditorScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const set = usePickedSet((s) => s.byRepo[repo.path]);
  const system = useSystem(repo.path, set);
  const save = useSaveTokens(repo.path);
  const go = useRoute((s) => s.go);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [added, setAdded] = useState<TokenValue[]>([]);
  const [removed, setRemoved] = useState<string[]>([]);
  const [fresh, setFresh] = useState({ name: "", value: "" });
  const [theme, setTheme] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const v = system.data;
  const inTheme = useMemo(() => new Map((v?.themes.find((th) => th.name === theme)?.tokens ?? []).map((x) => [x.name, x.value])), [v, theme]);
  const tokens: TokenValue[] = useMemo(
    () => [...(v?.tokens ?? []).filter((tok) => !removed.includes(tok.name)).map((tok) => ({ name: tok.name, value: edits[tok.name] ?? inTheme.get(tok.name) ?? tok.value })), ...(theme ? [] : added)],
    [v, edits, added, removed, inTheme, theme],
  );
  const value = (n: string) => tokens.find((tok) => tok.name === n)?.value ?? "";
  const base = v?.source.base;
  const changed = base ? tokens.filter((tok) => base.tokens.find((b) => b.name === tok.name)?.value !== tok.value) : [];
  const dirty = Object.keys(edits).length > 0 || added.length > 0 || removed.length > 0;
  const switchTheme = (next: string | null) => {
    setEdits({});
    setTheme(next);
  };
  const validName = /^--[A-Za-z0-9_-]+$/.test(fresh.name.trim()) && !tokens.some((x) => x.name === fresh.name.trim());
  const brandOnWhite = contrast(value("--color-brand"), value("--color-on-brand") || "#FFFFFF");
  const textOnSurface = contrast(value("--color-text"), value("--color-surface") || "#FFFFFF");
  const fixBrand = brandOnWhite != null && brandOnWhite < 4.5 ? darkenUntil(value("--color-brand"), value("--color-on-brand") || "#FFFFFF") : null;

  if (system.error) return <Notice>{system.error.message}</Notice>;
  if (!v) return null;
  if (!v.source.managed) {
    return (
      <div className={styles.emptyCard}>
        <p>{t("notManaged")}</p>
        <Button kind="primary" onClick={() => go({ name: "system-start" })}>
          {t("chooseStart")}
        </Button>
      </div>
    );
  }
  const all = [...v.tokens.filter((tok) => !removed.includes(tok.name)), ...(theme ? [] : added.map((a) => ({ name: a.name, value: a.value, kind: /^#|^rgb|^hsl/.test(a.value) ? ("color" as const) : ("other" as const), group: "other" as const, uses: 0, file: "" })))];
  const shown = all.filter((tok) => tok.name.includes(filter.trim()));
  const groups: [string, typeof shown][] = [
    [t("color"), shown.filter((tok) => tok.kind === "color")],
    [t("type"), shown.filter((tok) => tok.kind === "font" || tok.name.startsWith("--text"))],
    [t("shape"), shown.filter((tok) => tok.kind !== "color" && tok.kind !== "font" && !tok.name.startsWith("--text"))],
  ];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("designs"), to: { name: "designs" } }, { label: t("designSystem"), to: { name: "system" } }, { label: v.source.name }]}
        right={base && <span className={styles.baseBadge}>{t("forkedFrom", { name: base.name, license: base.license })}</span>}
      />
      <div className={styles.body}>
        <nav className={styles.tokenList} aria-label={t("tokens")}>
          <span className={styles.themeBar}>
            <span className={styles.seg} role="tablist" aria-label={t("theme")}>
              <button role="tab" aria-selected={theme == null} className={styles.segItem} onClick={() => switchTheme(null)}>
                {t("base")}
              </button>
              {[...new Set([...v.themes.map((th) => th.name), ...(theme ? [theme] : [])])].map((name) => (
                <button key={name} role="tab" aria-selected={theme === name} className={styles.segItem} onClick={() => switchTheme(name)}>
                  {name}
                </button>
              ))}
            </span>
            {!v.themes.some((th) => th.name === "dark") && theme !== "dark" && v.tokens.length > 0 && (
              <button className={styles.link} disabled={dirty} onClick={() => switchTheme(t("themeName"))}>
                {t("addTheme")}
              </button>
            )}
          </span>
          {theme && <span className={styles.sideText}>{t("themeHint")}</span>}
          <input className={styles.input} placeholder={t("filter")} value={filter} onChange={(e) => setFilter(e.target.value)} aria-label={t("filter")} />
          {all.length === 0 && <p className={styles.sideText}>{t("empty")}</p>}
          {groups.map(([title, list]) =>
            list.length === 0 ? null : (
              <section key={title} className={styles.tokenGroup}>
                <h2 className={styles.sectionTitle}>{title}</h2>
                {list.map((tok) => {
                  const saved = inTheme.get(tok.name) ?? tok.value;
                  const isNew = added.some((a) => a.name === tok.name);
                  const current = edits[tok.name] ?? (isNew ? tok.value : saved);
                  const change = (value: string) => (isNew ? setAdded(added.map((a) => (a.name === tok.name ? { ...a, value } : a))) : setEdits({ ...edits, [tok.name]: value }));
                  const isColor = tok.kind === "color" && parseHex(current);
                  return (
                    <label key={tok.name} className={`${styles.editRow} ${styles.editRow4}`}>
                      {isColor ? (
                        <input type="color" className={styles.picker} value={current.slice(0, 7)} onChange={(e) => change(e.target.value.toUpperCase())} aria-label={t("colorOf", { name: tok.name })} />
                      ) : (
                        <span className={styles.pickerSpace} />
                      )}
                      <span className={styles.tokenName}>{tok.name}</span>
                      <input className={current !== saved || isNew ? styles.valueChanged : styles.valueInput} aria-label={t("valueOf", { name: tok.name })} value={current} onChange={(e) => change(e.target.value)} spellCheck={false} />
                      {theme == null ? (
                        <button
                          type="button"
                          className={styles.removeBtn}
                          aria-label={t("remove", { name: tok.name })}
                          title={t("remove", { name: tok.name })}
                          onClick={(e) => {
                            e.preventDefault();
                            if (isNew) setAdded(added.filter((a) => a.name !== tok.name));
                            else setRemoved([...removed, tok.name]);
                          }}
                        >
                          <Icon name="x" size={12} />
                        </button>
                      ) : (
                        <span />
                      )}
                    </label>
                  );
                })}
              </section>
            ),
          )}
          {theme == null && (
            <form
              className={styles.addRow}
              aria-label={t("addToken")}
              onSubmit={(e) => {
                e.preventDefault();
                if (!validName || !fresh.value.trim()) return;
                setAdded([...added, { name: fresh.name.trim(), value: fresh.value.trim() }]);
                setFresh({ name: "", value: "" });
              }}
            >
              <input className={styles.valueInput} aria-label={t("tokenName")} placeholder={t("tokenName")} value={fresh.name} spellCheck={false} onChange={(e) => setFresh({ ...fresh, name: e.target.value })} />
              <input className={styles.valueInput} aria-label={t("tokenValue")} placeholder={t("tokenValue")} value={fresh.value} spellCheck={false} onChange={(e) => setFresh({ ...fresh, value: e.target.value })} />
              <Button type="submit" disabled={!validName || !fresh.value.trim()}>
                {t("add")}
              </Button>
            </form>
          )}
        </nav>
        <div className={styles.previewCol}>
          <div className={styles.previewHead}>
            <span className={styles.previewTitle}>{t("livePreview")}</span>
            <span className={styles.uses}>{t("drawnWith")}</span>
          </div>
          <Preview tokens={tokens} />
        </div>
        <aside className={styles.side} aria-label={t("changesChecks")}>
          {base && (
            <>
              <h2 className={styles.sideTitle}>
                {t.plural(changed.length, "changedOne", "changedMany", { name: base.name })}
              </h2>
              {changed.slice(0, 8).map((tok) => (
                <div key={tok.name} className={styles.diffRow}>
                  <span className={styles.tokenName}>{tok.name}</span>
                  <span className={styles.uses}>
                    {base.tokens.find((b) => b.name === tok.name)?.value ?? t("newValue")} → <span className={styles.ink}>{tok.value}</span>
                  </span>
                </div>
              ))}
            </>
          )}
          <h2 className={styles.sideTitle}>{t("contrast")}</h2>
          {brandOnWhite != null && (
            <div className={styles.diffRow}>
              <span>{t("textOnBrand")}</span>
              <span className={brandOnWhite >= 4.5 ? styles.pass : styles.fail}>
                {brandOnWhite.toFixed(1)}:1 · {brandOnWhite >= 4.5 ? t("passes") : t("failsBody")}
              </span>
            </div>
          )}
          {textOnSurface != null && (
            <div className={styles.diffRow}>
              <span>{t("textOnSurface")}</span>
              <span className={textOnSurface >= 4.5 ? styles.pass : styles.fail}>
                {textOnSurface.toFixed(1)}:1 · {textOnSurface >= 4.5 ? t("passes") : t("fails")}
              </span>
            </div>
          )}
          {fixBrand && (
            <button className={styles.link} onClick={() => setEdits({ ...edits, "--color-brand": fixBrand })}>
              {t("darken", { color: fixBrand })}
            </button>
          )}
          <span className={styles.spacer} />
          {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
          {save.isSuccess && !dirty && <span className={styles.pass}>{t("saved")}</span>}
          <span className={styles.sideText}>
            {t("savedTo")}
            <code>{v.files[0] ?? "threadline/design-sets"}</code>
            {t("savedToEnd")}
          </span>
          <Button kind="primary" disabled={!dirty || save.isPending} onClick={() => save.mutate({ set: v.id, theme, tokens }, { onSuccess: () => (setEdits({}), setAdded([]), setRemoved([])) })}>
            {dirty ? t("save") : t("noChanges")}
          </Button>
        </aside>
      </div>
    </>
  );
}
