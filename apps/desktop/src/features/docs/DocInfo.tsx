import type { DocEntry, DocKind, FeatureView, GeneratedPage, MapView, Purpose } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { CappedList, Truncate } from "../../shared/ui";
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { KINDS, mapScreens } from "../../entities/ia";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { areaLabel } from "../../shared/areaLabel";
import { absoluteDate, ago } from "../../shared/time";
import { usePopover } from "../../shared/usePopover";
import { useKindLabel } from "./kinds";
import { PURPOSES } from "./model";
import { usePurposeLabel } from "./purposes";
import styles from "./Docs.module.css";

const text: Dict<
  | "generated" | "generatedFrom" | "generatedHelp" | "regenerate" | "regenerating" | "items_api" | "items_database" | "items_environment" | "items_cli" | "purpose" | "changePurpose" | "noPurpose" | "purposeWhy" | "about" | "type" | "unsorted" | "pickType" | "area" | "screens" | "noScreens" | "linkScreen" | "features" | "refs" | "changed" | "changeType" | "status" | "obsolete"
> = {
  en: {
    about: "About this doc",
    generated: "Generated",
    generatedFrom: "From {source}",
    generatedHelp: "Written from the code and rewritten when the code moves. Text between the markers is replaced; anything you add above or below them is kept.",
    regenerate: "Regenerate now",
    regenerating: "Reading the code…",
    items_api: "{n} endpoints",
    items_database: "{n} tables",
    items_environment: "{n} variables",
    items_cli: "{n} commands",
    purpose: "Purpose",
    changePurpose: "Change purpose",
    noPurpose: "Not for readers",
    purposeWhy: "Why: {reason}",
    type: "Type",
    unsorted: "Unsorted",
    pickType: "Pick a type",
    area: "Area",
    screens: "Screens",
    noScreens: "Not linked to a screen",
    linkScreen: "Link a screen",
    features: "Features",
    refs: "Points at",
    changed: "Last changed",
    changeType: "Change type",
    status: "Status",
    obsolete: "Obsolete",
  },
  ko: {
    about: "문서 정보",
    generated: "자동 생성",
    generatedFrom: "{source}에서",
    generatedHelp: "코드에서 만들고 코드가 바뀌면 다시 써요. 표시 사이 내용은 바뀌고, 위아래에 직접 쓴 내용은 그대로 남아요.",
    regenerate: "지금 다시 만들기",
    regenerating: "코드 읽는 중…",
    items_api: "엔드포인트 {n}개",
    items_database: "테이블 {n}개",
    items_environment: "변수 {n}개",
    items_cli: "명령 {n}개",
    purpose: "목적",
    changePurpose: "목적 바꾸기",
    noPurpose: "독자용 아님",
    purposeWhy: "이유: {reason}",
    type: "종류",
    unsorted: "미분류",
    pickType: "종류 고르기",
    area: "영역",
    screens: "화면",
    noScreens: "연결된 화면 없음",
    linkScreen: "화면 연결",
    features: "기능",
    refs: "가리키는 파일",
    changed: "마지막 수정",
    changeType: "종류 바꾸기",
    status: "상태",
    obsolete: "더 이상 맞지 않음",
  },
};

const MENU_GAP = 4;

/** Places a menu against its button, above it when there is no room below: the rail's properties scroll in their own box and would cut it. */
function usePlaced(open: boolean, button: { current: HTMLElement | null }) {
  const menu = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = menu.current;
    const at = button.current?.getBoundingClientRect();
    if (!open || !el || !at) return;
    const own = el.getBoundingClientRect();
    const below = at.bottom + MENU_GAP + own.height <= window.innerHeight - MENU_GAP;
    const top = below ? at.bottom + MENU_GAP : Math.max(MENU_GAP, at.top - MENU_GAP - own.height);
    const left = Math.max(MENU_GAP, Math.min(at.right - own.width, window.innerWidth - own.width - MENU_GAP));
    el.style.setProperty("--menu-x", `${left - own.left}px`);
    el.style.setProperty("--menu-y", `${top - own.top}px`);
  }, [open, button]);
  return menu;
}

function Menu({ label, current, items, onPick, disabled, hint }: { label: string; current: string; items: { key: string; label: string; group?: string; hint?: string }[]; onPick: (key: string) => void; disabled?: boolean; hint?: string }) {
  const { open, setOpen, root, button } = usePopover<HTMLDivElement>();
  const menu = usePlaced(open, button);
  return (
    <div className={styles.menuRoot} ref={root}>
      <button ref={button} className={styles.propButton} disabled={disabled} aria-haspopup="menu" aria-expanded={open} aria-label={label} title={hint} onClick={() => setOpen(!open)}>
        <span className={styles.ellipsis}>{current}</span>
        <Icon name="down" size={12} />
      </button>
      {open && (
        <div ref={menu} className={styles.propMenu} role="menu" aria-label={label}>
          {items.map((i, n) => (
            <div key={i.key} role="presentation">
              {i.group && i.group !== items[n - 1]?.group && <span className={styles.propMenuGroup}>{i.group}</span>}
              <button
                role="menuitem"
                className={styles.propMenuItem}
                title={i.hint ?? i.label}
                onClick={() => {
                  setOpen(false);
                  onPick(i.key);
                }}
              >
                <span className={styles.ellipsis}>{i.label}</span>
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

type Props = {
  doc: DocEntry;
  /** What the doc is made of, above its properties. */
  outline?: ReactNode;
  map: MapView | undefined;
  features: FeatureView[];
  busy: boolean;
  onFile: (place: { kind?: DocKind; screen?: string; purpose?: Purpose }) => void;
  onScreen: (id: string) => void;
  onFeature: (id: string) => void;
  /** Shown under the properties, such as the rules that apply to the doc. */
  footer?: ReactNode;
  generated?: GeneratedPage;
  regenerating?: boolean;
  onRegenerate?: () => void;
};

/** The doc's properties beside it: its type, area, the screens and features it covers, the files it points at. */
export function DocInfo({ doc, outline, map, features, busy, onFile, onScreen, onFeature, footer, generated, regenerating, onRegenerate }: Props) {
  const t = useT(text);
  const kindLabel = useKindLabel();
  const purposeLabel = usePurposeLabel();
  const lang = useLang((s) => s.lang);
  const screens = mapScreens(map?.map);
  const health = (id: string) => map?.screens.find((s) => s.id === id)?.health ?? "untested";
  const linked = doc.screens.map((id) => screens.find((s) => s.id === id)).filter((s): s is NonNullable<typeof s> => !!s);
  return (
    <aside className={styles.rail} aria-label={t("about")}>
      <div className={styles.railBody}>
      {outline}
      <div className={styles.railProps}>
      {doc.generated && (
        <div className={styles.propBlock} title={t("generatedHelp")}>
          <span className={styles.propLabel}>{t("generated")}</span>
          {generated && (
            <span className={styles.propValue}>
              {t("generatedFrom", { source: generated.source.replace(/`/g, "") })} · {t(`items_${generated.page}`, { n: generated.items.toLocaleString() })}
            </span>
          )}
          {onRegenerate && (
            <Button kind="ghost" className={styles.propAction} icon={<Icon name="rotate" size={12} />} disabled={regenerating} onClick={onRegenerate}>
              {regenerating ? t("regenerating") : t("regenerate")}
            </Button>
          )}
        </div>
      )}
      <div className={styles.prop}>
        <span className={styles.propLabel}>{t("type")}</span>
        <Menu
          label={t("changeType")}
          disabled={busy}
          current={doc.placed === "guess" ? t("pickType") : kindLabel(doc.kind, 1)}
          items={KINDS.map((k) => ({ key: k, label: kindLabel(k, 1) }))}
          onPick={(k) => onFile({ kind: k as DocKind })}
        />
      </div>
      <div className={styles.prop}>
        <span className={styles.propLabel}>{t("purpose")}</span>
        {doc.purpose ? (
          <Menu
            label={t("changePurpose")}
            disabled={busy}
            current={purposeLabel(doc.purpose, 1)}
            hint={doc.purpose_reason ? t("purposeWhy", { reason: doc.purpose_reason }) : undefined}
            items={PURPOSES.map((p) => ({ key: p, label: purposeLabel(p, 1), hint: purposeLabel.help(p) }))}
            onPick={(p) => onFile({ purpose: p as Purpose })}
          />
        ) : (
          <span className={styles.propNone}>{t("noPurpose")}</span>
        )}
      </div>
      {doc.obsolete && (
        <div className={styles.prop}>
          <span className={styles.propLabel}>{t("status")}</span>
          <span className={styles.propValue}>{t("obsolete")}</span>
        </div>
      )}
      {doc.areas.length > 0 && (
        <div className={styles.prop}>
          <span className={styles.propLabel}>{t("area")}</span>
          <span className={styles.propValue}>{doc.areas.map((a) => areaLabel(a, lang)).join(", ")}</span>
        </div>
      )}
      {doc.changed_ms ? (
        <div className={styles.prop}>
          <span className={styles.propLabel}>{t("changed")}</span>
          <span className={styles.propValue} title={absoluteDate(doc.changed_ms, { time: true })}>{ago(doc.changed_ms)}</span>
        </div>
      ) : null}
      {(screens.length > 0 || linked.length > 0) && (
      <div className={styles.propBlock}>
        <span className={styles.propLabel}>{t("screens")}</span>
        {linked.length === 0 && <span className={styles.propNone}>{t("noScreens")}</span>}
        <ul className={styles.propList}>
          {linked.map((s) => (
            <li key={s.id}>
              <button className={styles.propLink} title={`${s.area} · ${s.name} · ${s.route}`} onClick={() => onScreen(s.id)}>
                <span className={`${styles.health} ${styles[`health_${health(s.id)}`] ?? ""}`} aria-hidden />
                <span className={styles.ellipsis}>{s.name}</span>
                <span className={styles.propMeta}>{s.route}</span>
              </button>
            </li>
          ))}
        </ul>
        {screens.length > 0 && (
          <Menu label={t("linkScreen")} disabled={busy} current={t("linkScreen")} items={screens.filter((s) => !doc.screens.includes(s.id)).map((s) => ({ key: s.id, label: s.name, group: s.area }))} onPick={(id) => onFile({ screen: id })} />
        )}
      </div>
      )}
      {doc.features.length > 0 && (
        <div className={styles.propBlock}>
          <span className={styles.propLabel}>{t("features")}</span>
          <ul className={styles.propList}>
            {doc.features.map((id) => (
              <li key={id}>
                <button className={styles.propLink} onClick={() => onFeature(id)}>
                  <span className={styles.featureId}>{id}</span>
                  <span className={styles.ellipsis}>{features.find((f) => f.id === id)?.title ?? ""}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {doc.refs.length > 0 && (
        <div className={styles.propBlock}>
          <span className={styles.propLabel}>{t("refs")}</span>
          <CappedList
            className={styles.propList}
            items={doc.refs}
            limit={5}
            step={20}
            render={(r) => (
              <li key={r} className={styles.refRow}>
                <Truncate middle className={`${styles.ref} ${doc.stale?.files.includes(r) ? styles.refChanged : ""}`}>{r}</Truncate>
              </li>
            )}
          />
        </div>
      )}
      {footer}
      </div>
      </div>
    </aside>
  );
}
