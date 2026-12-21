import { Button, Icon, type IconName } from "@threadline/ui";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import type { Editor } from "./editor";
import { layerName, snippetText } from "./model/describe";
import type { Align } from "./model/geometry";
import { el } from "./model/source";
import { inlineValue } from "./model/style";
import type { DesignToken, Slot } from "./model/tokens";
import styles from "./Panels.module.css";
import { TokenField, type FieldValue } from "./TokenField";

const text: Dict<
  | "none" | "noneHint" | "many" | "align" | "left" | "center" | "right" | "top" | "middle" | "bottom" | "spreadX" | "spreadY" | "layout" | "display" | "direction" | "row" | "column"
  | "alignItems" | "justify" | "wrap" | "gap" | "size" | "width" | "height" | "spacing" | "padX" | "padY" | "marginX" | "marginY" | "fill" | "background" | "textSection" | "color"
  | "font" | "fontSize" | "weight" | "lineHeight" | "textAlign" | "border" | "borderWidth" | "borderStyle" | "borderColor" | "radius" | "shadow" | "mixed" | "tokensNone" | "tokensNoneHint"
  | "setUp" | "tokensFrom" | "padding" | "margin" | "opacity" | "start" | "end" | "stretch" | "between" | "around" | "baseline" | "noWrap" | "wraps" | "layers" | "mid"
> = {
  en: {
    none: "Nothing selected",
    noneHint: "Click a layer on the canvas or in the list to change it.",
    many: "{n} layers",
    align: "Align",
    left: "Align left",
    center: "Align centre",
    right: "Align right",
    top: "Align top",
    middle: "Align middle",
    bottom: "Align bottom",
    spreadX: "Distribute across",
    spreadY: "Distribute down",
    layout: "Layout",
    display: "Display",
    direction: "Direction",
    row: "Row",
    column: "Column",
    alignItems: "Align",
    justify: "Justify",
    wrap: "Wrap",
    gap: "Gap",
    size: "Size",
    width: "Width",
    height: "Height",
    spacing: "Spacing",
    padding: "Padding",
    margin: "Margin",
    padX: "Padding left and right",
    padY: "Padding top and bottom",
    marginX: "Margin left and right",
    marginY: "Margin top and bottom",
    fill: "Fill",
    background: "Fill",
    textSection: "Text",
    color: "Colour",
    font: "Font",
    fontSize: "Size",
    weight: "Weight",
    lineHeight: "Line height",
    textAlign: "Align",
    border: "Border",
    borderWidth: "Width",
    borderStyle: "Style",
    borderColor: "Colour",
    radius: "Radius",
    shadow: "Shadow",
    opacity: "Opacity",
    mixed: "Mixed",
    tokensNone: "No design tokens in this repository",
    tokensNoneHint: "Values are saved as you type them. Set up a design system and the pickers here offer its tokens.",
    setUp: "Set up a design system",
    tokensFrom: "{n} design tokens · values outside them are marked off-system",
    start: "Start",
    mid: "Centre",
    end: "End",
    stretch: "Stretch",
    between: "Space between",
    around: "Space around",
    baseline: "Baseline",
    noWrap: "One line",
    wraps: "Wrap",
    layers: "layers",
  },
  ko: {
    none: "선택한 레이어 없음",
    noneHint: "캔버스나 목록에서 레이어를 누르면 여기서 바꿀 수 있어요.",
    many: "레이어 {n}개",
    align: "정렬",
    left: "왼쪽 정렬",
    center: "가운데 정렬",
    right: "오른쪽 정렬",
    top: "위 정렬",
    middle: "세로 가운데 정렬",
    bottom: "아래 정렬",
    spreadX: "가로로 고르게",
    spreadY: "세로로 고르게",
    layout: "레이아웃",
    display: "표시",
    direction: "방향",
    row: "가로",
    column: "세로",
    alignItems: "정렬",
    justify: "분배",
    wrap: "줄바꿈",
    gap: "간격",
    size: "크기",
    width: "너비",
    height: "높이",
    spacing: "여백",
    padding: "안쪽",
    margin: "바깥",
    padX: "좌우 안쪽 여백",
    padY: "상하 안쪽 여백",
    marginX: "좌우 바깥 여백",
    marginY: "상하 바깥 여백",
    fill: "배경",
    background: "배경",
    textSection: "글자",
    color: "색",
    font: "글꼴",
    fontSize: "크기",
    weight: "굵기",
    lineHeight: "줄 높이",
    textAlign: "정렬",
    border: "테두리",
    borderWidth: "두께",
    borderStyle: "모양",
    borderColor: "색",
    radius: "모서리",
    shadow: "그림자",
    opacity: "불투명도",
    mixed: "여러 값",
    tokensNone: "이 저장소에 디자인 토큰 없음",
    tokensNoneHint: "입력한 값 그대로 저장돼요. 디자인 시스템을 만들면 여기서 토큰을 고를 수 있어요.",
    setUp: "디자인 시스템 만들기",
    tokensFrom: "디자인 토큰 {n}개 · 토큰이 아닌 값은 시스템 밖으로 표시",
    start: "시작",
    mid: "가운데",
    end: "끝",
    stretch: "늘이기",
    between: "사이 띄우기",
    around: "둘레 띄우기",
    baseline: "기준선",
    noWrap: "한 줄",
    wraps: "줄바꿈",
    layers: "레이어",
  },
};

type TKey = keyof (typeof text)["en"];

function read(editor: Editor, ids: number[], prop: string): FieldValue {
  const values = ids.map((id) => (editor.mirror?.style(id)?.getPropertyValue(prop).trim() ?? "").replace(/^normal$/, prop === "gap" ? "0px" : "normal"));
  const first = ids[0];
  return { computed: values[0] ?? "", authored: first != null ? inlineValue(editor.doc, first, prop) : undefined, mixed: values.some((v) => v !== values[0]) };
}

/** Two properties shown as one field, such as left and right padding. */
function pair(a: FieldValue, b: FieldValue): FieldValue {
  return a.computed === b.computed && !a.mixed && !b.mixed ? a : { computed: "", mixed: true };
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <h4 className={styles.sectionTitle}>{title}</h4>
      {children}
    </section>
  );
}

function Line({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={styles.line}>
      <span className={styles.lineLabel}>{label}</span>
      <span className={styles.lineBody}>{children}</span>
    </div>
  );
}

function Choice({ label, value, options, mixed, onPick }: { label: string; value: string; options: [string, string][]; mixed?: boolean; onPick: (v: string) => void }) {
  const id = useId();
  const known = options.some(([v]) => v === value);
  return (
    <select id={id} className={styles.select} aria-label={label} value={mixed ? "" : value} onChange={(e) => onPick(e.target.value)}>
      {(mixed || !known) && <option value={mixed ? "" : value}>{mixed ? "—" : value}</option>}
      {options.map(([v, name]) => (
        <option key={v} value={v}>
          {name}
        </option>
      ))}
    </select>
  );
}

function Seg({ label, value, options, onPick }: { label: string; value: string; options: { value: string; icon: IconName; name: string }[]; onPick: (v: string) => void }) {
  return (
    <span className={styles.seg} role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} role="radio" aria-checked={value === o.value} aria-label={o.name} title={o.name} className={styles.segItem} onClick={() => onPick(o.value)}>
          <Icon name={o.icon} size={14} />
        </button>
      ))}
    </span>
  );
}

function Raw({ label, value, onCommit }: { label: string; value: FieldValue; onCommit: (css: string) => void }) {
  const shown = value.mixed ? "" : value.computed.replace(/(\.\d)\d+px/g, "$1px").replace(/px$/, "");
  const [draft, setDraft] = useState<string | null>(null);
  const commit = (raw: string) => {
    const v = raw.trim();
    if (v && v !== shown) onCommit(/^-?\d*\.?\d+$/.test(v) ? `${v}px` : v);
  };
  return (
    <input
      className={styles.raw}
      aria-label={label}
      placeholder={value.mixed ? "—" : undefined}
      value={draft ?? shown}
      spellCheck={false}
      onFocus={(e) => (setDraft(shown), requestAnimationFrame(() => e.target.select()))}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft != null) commit(draft);
        setDraft(null);
      }}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Enter") e.currentTarget.blur();
        else if (e.key === "Escape") {
          setDraft(null);
          requestAnimationFrame(() => (e.target as HTMLInputElement).blur());
        } else if ((e.key === "ArrowUp" || e.key === "ArrowDown") && draft != null && /^-?\d*\.?\d+$/.test(draft.trim())) {
          e.preventDefault();
          const next = String(Math.max(0, parseFloat(draft) + (e.key === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 10 : 1)));
          setDraft(next);
          onCommit(`${next}px`);
        }
      }}
    />
  );
}

const ALIGNS: { how: Align; icon: IconName; key: TKey }[] = [
  { how: "left", icon: "alignLeft", key: "left" },
  { how: "center", icon: "alignCenter", key: "center" },
  { how: "right", icon: "alignRight", key: "right" },
  { how: "top", icon: "alignTop", key: "top" },
  { how: "middle", icon: "alignMiddle", key: "middle" },
  { how: "bottom", icon: "alignBottom", key: "bottom" },
];

/** What the selected layers look like, each value bound to the repository's design tokens. */
export function PropertiesPanel({ editor, tokens, onSetUp }: { editor: Editor; tokens: DesignToken[]; onSetUp?: () => void }) {
  const t = useT(text);
  const selection = useStore(editor.store, (s) => s.selection);
  const doc = useStore(editor.store, (s) => s.doc);
  useStore(editor.store, (s) => s.tick);
  const ready = useStore(editor.store, (s) => s.ready);
  const system = tokens.filter((x) => x.source === "system").length;
  const foot =
    system > 0 ? (
      <p className={styles.tokenNote}>{t("tokensFrom", { n: system })}</p>
    ) : (
      <div className={styles.askCard}>
        <strong>{t("tokensNone")}</strong>
        <span>{t("tokensNoneHint")}</span>
        {onSetUp && (
          <Button onClick={onSetUp} icon={<Icon name="plus" size={12} />}>
            {t("setUp")}
          </Button>
        )}
      </div>
    );
  const first = selection[0] != null ? el(doc, selection[0]) : undefined;
  const top = useRef<HTMLDivElement>(null);
  const firstId = selection[0];
  useEffect(() => {
    top.current?.parentElement?.scrollTo({ top: 0 });
  }, [firstId]);
  if (!first || !ready || !editor.mirror) {
    return (
      <div className={styles.props}>
        <div className={styles.nothing}>
          <strong>{t("none")}</strong>
          <span>{t("noneHint")}</span>
        </div>
        {foot}
      </div>
    );
  }
  const ids = selection;
  const v = (prop: string) => read(editor, ids, prop);
  const set = (patch: Record<string, string | null>) => editor.setStyles(ids, patch, { group: `props:${Object.keys(patch).join(",")}:${ids.join(",")}` });
  const field = (slot: Slot, label: string, props: string[], extra: { icon?: ReactNode; compact?: boolean } = {}) => (
    <TokenField
      slot={slot}
      label={label}
      icon={extra.icon}
      compact={extra.compact}
      value={props.length === 2 ? pair(v(props[0]!), v(props[1]!)) : v(props[0]!)}
      tokens={tokens}
      onToken={(token) => editor.setToken(ids, props, token)}
      onRaw={(css) => set(Object.fromEntries(props.map((p) => [p, css])))}
    />
  );
  const display = v("display");
  const flex = /flex/.test(display.computed);
  const grid = /grid/.test(display.computed);
  const direction = v("flex-direction").computed.startsWith("column") ? "column" : "row";
  const borderOn = parseFloat(v("border-top-width").computed) > 0;
  const hasText = snippetText(first) !== "";
  return (
    <div className={styles.props} ref={top}>
      <header className={styles.propsHead}>
        <span className={styles.propsName} title={ids.length === 1 ? layerName(first) : undefined}>
          {ids.length === 1 ? layerName(first) : t("many", { n: ids.length })}
        </span>
        <span className={styles.propsTag}>{ids.length === 1 ? first.tag : t("layers")}</span>
      </header>
      <div className={styles.alignBar} role="toolbar" aria-label={t("align")}>
        {ALIGNS.map((a) => (
          <button key={a.how} className={styles.iconBtn} aria-label={t(a.key)} title={t(a.key)} disabled={!editor.canAlign(a.how)} onClick={() => editor.align(a.how)}>
            <Icon name={a.icon} size={14} />
          </button>
        ))}
        <span className={styles.rule} />
        <button className={styles.iconBtn} aria-label={t("spreadX")} title={t("spreadX")} disabled={ids.length < 2} onClick={() => editor.distribute("x")}>
          <Icon name="distributeH" size={14} />
        </button>
        <button className={styles.iconBtn} aria-label={t("spreadY")} title={t("spreadY")} disabled={ids.length < 2} onClick={() => editor.distribute("y")}>
          <Icon name="distributeV" size={14} />
        </button>
      </div>

      <Section title={t("layout")}>
        <Line label={t("display")}>
          <Choice label={t("display")} value={display.computed} mixed={display.mixed} options={[["block", "Block"], ["flex", "Flex"], ["grid", "Grid"], ["inline-flex", "Inline flex"], ["inline-block", "Inline block"], ["inline", "Inline"]]} onPick={(d) => set({ display: d })} />
        </Line>
        {flex && (
          <>
            <Line label={t("direction")}>
              <Seg label={t("direction")} value={direction} options={[{ value: "row", icon: "arrowRight", name: t("row") }, { value: "column", icon: "arrowDown", name: t("column") }]} onPick={(d) => set({ "flex-direction": d })} />
              <Choice label={t("wrap")} value={v("flex-wrap").computed} options={[["nowrap", t("noWrap")], ["wrap", t("wraps")]]} onPick={(w) => set({ "flex-wrap": w })} />
            </Line>
            <Line label={t("alignItems")}>
              <Choice label={t("alignItems")} value={v("align-items").computed === "normal" ? "stretch" : v("align-items").computed} options={[["flex-start", t("start")], ["center", t("mid")], ["flex-end", t("end")], ["stretch", t("stretch")], ["baseline", t("baseline")]]} onPick={(a) => set({ "align-items": a })} />
            </Line>
            <Line label={t("justify")}>
              <Choice label={t("justify")} value={v("justify-content").computed === "normal" ? "flex-start" : v("justify-content").computed} options={[["flex-start", t("start")], ["center", t("mid")], ["flex-end", t("end")], ["space-between", t("between")], ["space-around", t("around")]]} onPick={(j) => set({ "justify-content": j })} />
            </Line>
          </>
        )}
        {(flex || grid) && <Line label={t("gap")}>{field("space", t("gap"), ["gap"])}</Line>}
      </Section>

      <Section title={t("size")}>
        <div className={styles.duo}>
          <label className={styles.duoItem}>
            <span className={styles.duoKey}>W</span>
            <Raw label={t("width")} value={v("width")} onCommit={(w) => set({ width: w })} />
          </label>
          <label className={styles.duoItem}>
            <span className={styles.duoKey}>H</span>
            <Raw label={t("height")} value={v("height")} onCommit={(h) => set({ height: h })} />
          </label>
        </div>
      </Section>

      <Section title={t("spacing")}>
        <Line label={t("padding")}>
          <span className={styles.duo}>
            {field("space", t("padX"), ["padding-left", "padding-right"], { icon: "↔", compact: true })}
            {field("space", t("padY"), ["padding-top", "padding-bottom"], { icon: "↕", compact: true })}
          </span>
        </Line>
        <Line label={t("margin")}>
          <span className={styles.duo}>
            {field("space", t("marginX"), ["margin-left", "margin-right"], { icon: "↔", compact: true })}
            {field("space", t("marginY"), ["margin-top", "margin-bottom"], { icon: "↕", compact: true })}
          </span>
        </Line>
      </Section>

      <Section title={t("fill")}>
        <Line label={t("background")}>{field("color", t("fill"), ["background-color"])}</Line>
        <Line label={t("radius")}>{field("radius", t("radius"), ["border-radius"])}</Line>
        <Line label={t("shadow")}>{field("shadow", t("shadow"), ["box-shadow"])}</Line>
      </Section>

      {(hasText || ids.length > 1) && (
        <Section title={t("textSection")}>
          <Line label={t("color")}>{field("color", `${t("textSection")} ${t("color")}`, ["color"])}</Line>
          <Line label={t("font")}>{field("font", t("font"), ["font-family"])}</Line>
          <Line label={t("fontSize")}>
            <span className={styles.duo}>
              {field("fontSize", `${t("font")} ${t("fontSize")}`, ["font-size"], { compact: true })}
              <Choice label={t("weight")} value={v("font-weight").computed} mixed={v("font-weight").mixed} options={[["400", "Regular"], ["500", "Medium"], ["600", "Semibold"], ["700", "Bold"]]} onPick={(w) => set({ "font-weight": w })} />
            </span>
          </Line>
          <Line label={t("textAlign")}>
            <Seg
              label={`${t("textSection")} ${t("textAlign")}`}
              value={v("text-align").computed === "start" ? "left" : v("text-align").computed}
              options={[{ value: "left", icon: "alignLeft", name: t("left") }, { value: "center", icon: "alignCenter", name: t("center") }, { value: "right", icon: "alignRight", name: t("right") }]}
              onPick={(a) => set({ "text-align": a })}
            />
            <Raw label={t("lineHeight")} value={v("line-height")} onCommit={(h) => set({ "line-height": h })} />
          </Line>
        </Section>
      )}

      <Section title={t("border")}>
        <Line label={t("borderStyle")}>
          <span className={styles.duo}>
            <Choice label={`${t("border")} ${t("borderStyle")}`} value={borderOn ? v("border-top-style").computed : "none"} options={[["none", "None"], ["solid", "Solid"], ["dashed", "Dashed"], ["dotted", "Dotted"]]} onPick={(s) => set(s === "none" ? { "border-style": "none" } : borderOn ? { "border-style": s } : { "border-style": s, "border-width": "1px" })} />
            <Raw label={`${t("border")} ${t("borderWidth")}`} value={v("border-top-width")} onCommit={(w) => set({ "border-width": w })} />
          </span>
        </Line>
        {borderOn && <Line label={t("borderColor")}>{field("color", `${t("border")} ${t("borderColor")}`, ["border-color"])}</Line>}
      </Section>
      {foot}
    </div>
  );
}
