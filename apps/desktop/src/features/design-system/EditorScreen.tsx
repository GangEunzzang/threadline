import type { RepoInfo, TokenValue } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useSaveTokens, useSystem } from "./api";
import { contrast, darkenUntil, parseHex } from "../../shared/contrast";
import styles from "./System.module.css";

const text: Dict<
  | "sampleLabel" | "sampleTitle" | "postcode" | "postcodeValue" | "roadAddress" | "roadAddressValue" | "back" | "continue" | "sampleError"
  | "notManaged" | "chooseStart" | "color" | "type" | "shape" | "designs" | "designSystem" | "forkedFrom" | "tokens" | "filter" | "colorOf"
  | "livePreview" | "drawnWith" | "changesChecks" | "changedOne" | "changedMany" | "newValue" | "contrast" | "textOnBrand" | "textOnSurface"
  | "passes" | "failsBody" | "fails" | "darken" | "saved" | "savedTo" | "savedToEnd" | "save" | "noChanges"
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
    darken: "--color-brand를 {color}로 어둡게 해서 통과시키기",
    saved: "저장했어요. 다음 디자인부터 에이전트가 써요.",
    savedTo: "",
    savedToEnd: "에 저장돼요.",
    save: "저장소에 저장",
    noChanges: "바뀐 게 없어요",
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
  const system = useSystem(repo.path);
  const save = useSaveTokens(repo.path);
  const go = useRoute((s) => s.go);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [filter, setFilter] = useState("");
  const v = system.data;
  const tokens: TokenValue[] = useMemo(() => (v?.tokens ?? []).map((tok) => ({ name: tok.name, value: edits[tok.name] ?? tok.value })), [v, edits]);
  const value = (n: string) => tokens.find((tok) => tok.name === n)?.value ?? "";
  const base = v?.source.base;
  const changed = base ? tokens.filter((tok) => base.tokens.find((b) => b.name === tok.name)?.value !== tok.value) : [];
  const dirty = Object.keys(edits).length > 0;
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
  const shown = v.tokens.filter((tok) => tok.name.includes(filter.trim()));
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
          <input className={styles.input} placeholder={t("filter")} value={filter} onChange={(e) => setFilter(e.target.value)} aria-label={t("filter")} />
          {groups.map(([title, list]) =>
            list.length === 0 ? null : (
              <section key={title} className={styles.tokenGroup}>
                <h2 className={styles.sectionTitle}>{title}</h2>
                {list.map((tok) => {
                  const current = edits[tok.name] ?? tok.value;
                  const isColor = tok.kind === "color" && parseHex(current);
                  return (
                    <label key={tok.name} className={styles.editRow}>
                      {isColor ? (
                        <input type="color" className={styles.picker} value={current.slice(0, 7)} onChange={(e) => setEdits({ ...edits, [tok.name]: e.target.value.toUpperCase() })} aria-label={t("colorOf", { name: tok.name })} />
                      ) : (
                        <span className={styles.pickerSpace} />
                      )}
                      <span className={styles.tokenName}>{tok.name}</span>
                      <input className={current !== tok.value ? styles.valueChanged : styles.valueInput} value={current} onChange={(e) => setEdits({ ...edits, [tok.name]: e.target.value })} spellCheck={false} />
                    </label>
                  );
                })}
              </section>
            ),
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
            <code>threadline/design-system/tokens.css</code>
            {t("savedToEnd")}
          </span>
          <Button kind="primary" disabled={!dirty || save.isPending} onClick={() => save.mutate(tokens, { onSuccess: () => setEdits({}) })}>
            {dirty ? t("save") : t("noChanges")}
          </Button>
        </aside>
      </div>
    </>
  );
}
