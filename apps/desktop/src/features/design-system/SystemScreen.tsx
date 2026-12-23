import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import type { DesignSystemView, RepoInfo, SetInfo, Token, TokenGroup } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { usePopover } from "../../shared/usePopover";
import { OFF_SCAN_CAP, offSystemValues } from "./model";
import { usePickedSet } from "./picked";
import { useCreateSet, useDefaultSet, useDeleteSet, useExportSet, useFixOffSystem, useRenameSet, useSetApp, useSetNotes, useSets, useSystem } from "./api";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

const text: Dict<
  | "usesOne" | "uses" | "designs" | "designSystem" | "changeStart" | "editTokens" | "forkedFrom" | "tokensFrom" | "componentsIn" | "agentsRead"
  | "noTokens" | "pickStart" | "chooseStart" | "colors" | "other" | "components" | "outsideLabel" | "outsideOne" | "outsideMany" | "checking"
  | "allInSystem" | "closest" | "more" | "askFix" | "askFixHint" | "placesOne" | "placesMany"
  | "sets" | "newSet" | "isDefault" | "fromCode" | "fromCodeIn" | "tokensOne" | "tokensMany" | "more2" | "rename" | "duplicate" | "makeDefault" | "exportJson" | "delete"
  | "deleteTitle" | "deleteBody" | "deleteAction" | "copyOf" | "name" | "save" | "cancel" | "appFolder" | "appNone" | "appHint" | "theme" | "base" | "themeValues"
  | "notes" | "notesHint" | "notesPlaceholder" | "notesSaved" | "followsCode" | "exported" | "exportTitle" | "groupColor" | "groupType" | "groupSpace" | "groupRadius"
  | "groupShadow" | "groupSize" | "groupOther" | "setOptions" | "noTokensSet"
> = {
  en: {
    usesOne: "{n} use",
    uses: "{n} uses",
    designs: "Designs",
    designSystem: "Design system",
    changeStart: "Change starting point",
    editTokens: "Edit tokens",
    forkedFrom: "Forked from {name} ({org}, {license}). ",
    tokensFrom: "Tokens from ",
    componentsIn: " and components in ",
    agentsRead: ". Agents read these before they design or build.",
    noTokens: "No design tokens yet. Start from an open-source system or import a tokens file, and agents will design with it.",
    pickStart: "Pick a starting point to give every design the same colors, type and spacing.",
    chooseStart: "Choose a starting point",
    colors: "Colors · {n}",
    other: "Type, sizes and more · {n}",
    components: "Components · {n}",
    outsideLabel: "Values outside the system",
    outsideOne: "{n} value outside the system",
    outsideMany: "{n} values outside the system",
    checking: "Checking…",
    allInSystem: "No color in your code sits outside the design system.",
    closest: "Closest: {value}",
    more: "And {n} more.",
    placesOne: "{n} place",
    placesMany: "{n} places",
    askFix: "Ask an agent to fix these",
    askFixHint: "Starts a feature that swaps them for the closest tokens.",
    sets: "Design sets",
    newSet: "New set",
    isDefault: "Default",
    fromCode: "From code",
    fromCodeIn: "From code · {app}",
    tokensOne: "{n} token",
    tokensMany: "{n} tokens",
    more2: "More for {name}",
    rename: "Rename…",
    duplicate: "Duplicate",
    makeDefault: "Set as default",
    exportJson: "Export as JSON…",
    delete: "Delete…",
    deleteTitle: "Delete {name}?",
    deleteBody: "Its tokens, themes and notes are removed from this repository. Designs drawn with it keep the values written into them.",
    deleteAction: "Delete set",
    copyOf: "{name} copy",
    name: "Set name",
    save: "Save",
    cancel: "Cancel",
    appFolder: "App folder",
    appNone: "Whole repository",
    appHint: "Features that change files in this folder design with this set.",
    theme: "Theme",
    base: "Base",
    themeValues: "{n} values differ in {theme}",
    notes: "Component notes",
    notesHint: "What an agent should know about this set’s components: sizes, when to use which, what never to do.",
    notesPlaceholder: "e.g. Buttons are 40px tall. One primary button per screen. Cards never nest.",
    notesSaved: "Saved",
    followsCode: "Follows the code: it changes when the token files do. Duplicate it to edit a copy here.",
    exported: "Exported to {file}",
    exportTitle: "Export design set",
    groupColor: "Colors · {n}",
    groupType: "Type · {n}",
    groupSpace: "Spacing · {n}",
    groupRadius: "Radius · {n}",
    groupShadow: "Shadows · {n}",
    groupSize: "Sizes · {n}",
    groupOther: "Other · {n}",
    setOptions: "Set options",
    noTokensSet: "No tokens",
  },
  ko: {
    usesOne: "{n}곳에서 사용",
    uses: "{n}곳에서 사용",
    designs: "디자인",
    designSystem: "디자인 시스템",
    changeStart: "시작점 바꾸기",
    editTokens: "토큰 고치기",
    forkedFrom: "{name}({org}, {license})에서 포크했어요. ",
    tokensFrom: "토큰 위치 ",
    componentsIn: ", 컴포넌트 위치 ",
    agentsRead: ". 에이전트가 디자인하거나 빌드하기 전에 읽어요.",
    noTokens: "아직 디자인 토큰이 없어요. 오픈 소스 시스템에서 시작하거나 토큰 파일을 가져오면 에이전트가 그걸로 디자인해요.",
    pickStart: "시작점을 고르면 모든 디자인이 같은 색, 글자, 간격을 써요.",
    chooseStart: "시작점 고르기",
    colors: "색 · {n}",
    other: "글자, 크기 등 · {n}",
    components: "컴포넌트 · {n}",
    outsideLabel: "시스템 밖 값",
    outsideOne: "시스템 밖 값 {n}개",
    outsideMany: "시스템 밖 값 {n}개",
    checking: "확인하는 중…",
    allInSystem: "코드에 디자인 시스템 밖의 색이 없어요.",
    closest: "가장 가까운 값: {value}",
    more: "{n}개 더 있어요.",
    placesOne: "{n}곳",
    placesMany: "{n}곳",
    askFix: "에이전트에게 고쳐 달라고 하기",
    askFixHint: "가장 가까운 토큰으로 바꾸는 기능을 시작해요.",
    sets: "디자인 세트",
    newSet: "새 세트",
    isDefault: "기본",
    fromCode: "코드에서",
    fromCodeIn: "코드에서 · {app}",
    tokensOne: "토큰 {n}개",
    tokensMany: "토큰 {n}개",
    more2: "{name} 더 보기",
    rename: "이름 바꾸기…",
    duplicate: "복제",
    makeDefault: "기본으로 지정",
    exportJson: "JSON으로 내보내기…",
    delete: "삭제…",
    deleteTitle: "{name} 세트를 삭제할까요?",
    deleteBody: "토큰, 테마, 메모가 이 저장소에서 지워져요. 이 세트로 그린 디자인에는 적힌 값이 그대로 남아요.",
    deleteAction: "세트 삭제",
    copyOf: "{name} 복사본",
    name: "세트 이름",
    save: "저장",
    cancel: "취소",
    appFolder: "앱 폴더",
    appNone: "저장소 전체",
    appHint: "이 폴더의 파일을 고치는 기능은 이 세트로 디자인해요.",
    theme: "테마",
    base: "기본",
    themeValues: "{theme}에서 다른 값 {n}개",
    notes: "컴포넌트 메모",
    notesHint: "에이전트가 이 세트의 컴포넌트에 대해 알아야 할 것: 크기, 언제 무엇을 쓰는지, 하면 안 되는 것.",
    notesPlaceholder: "예: 버튼 높이 40px. 화면마다 주요 버튼 하나. 카드 안에 카드 금지.",
    notesSaved: "저장됨",
    followsCode: "코드를 따라가요: 토큰 파일이 바뀌면 같이 바뀌어요. 여기서 고치려면 복제하세요.",
    exported: "{file}(으)로 내보냄",
    exportTitle: "디자인 세트 내보내기",
    groupColor: "색 · {n}",
    groupType: "글자 · {n}",
    groupSpace: "간격 · {n}",
    groupRadius: "모서리 · {n}",
    groupShadow: "그림자 · {n}",
    groupSize: "크기 · {n}",
    groupOther: "기타 · {n}",
    setOptions: "세트 옵션",
    noTokensSet: "토큰 없음",
  },
};

const OFF_SHOWN = 12;

function TokenRow({ token, value }: { token: Token; value: string }) {
  const t = useT(text);
  return (
    <div className={styles.tokenRow}>
      <span className={styles.tokenName}>{token.name}</span>
      <span className={styles.tokenValue}>{value}</span>
      <span className={styles.uses}>{t.plural(token.uses, "usesOne", "uses")}</span>
    </div>
  );
}

const GROUPS: [TokenGroup, "groupType" | "groupSpace" | "groupRadius" | "groupShadow" | "groupSize" | "groupOther"][] = [
  ["type", "groupType"],
  ["space", "groupSpace"],
  ["radius", "groupRadius"],
  ["shadow", "groupShadow"],
  ["size", "groupSize"],
  ["other", "groupOther"],
];

function SetRow({ set, current, isDefault, onPick }: { set: SetInfo; current: boolean; isDefault: boolean; onPick: () => void }) {
  const t = useT(text);
  const meta = [isDefault ? t("isDefault") : null, set.kind === "code" ? (set.app ? t("fromCodeIn", { app: set.app }) : t("fromCode")) : set.base, set.tokens > 0 ? t.plural(set.tokens, "tokensOne", "tokensMany", { n: set.tokens }) : t("noTokensSet")].filter(Boolean).join(" · ");
  return (
    <button className={styles.setRow} aria-current={current ? "true" : undefined} onClick={onPick}>
      <span className={styles.setName}>{set.name}</span>
      <span className={styles.setDots} aria-hidden>
        {set.colors.slice(0, 5).map((c, i) => (
          <Swatch key={i} color={c} />
        ))}
      </span>
      <span className={styles.setMeta}>{meta}</span>
    </button>
  );
}

/** Notes save a moment after typing stops; there is no Save button for text. */
function Notes({ repo, view }: { repo: string; view: DesignSystemView }) {
  const t = useT(text);
  const save = useSetNotes(repo);
  const [value, setValue] = useState(view.notes);
  const [saved, setSaved] = useState(view.notes);
  useEffect(() => {
    if (value === saved) return;
    const timer = window.setTimeout(() => save.mutate({ set: view.id, notes: value }, { onSuccess: () => setSaved(value) }), 600);
    return () => window.clearTimeout(timer);
  }, [value, saved, view.id]); // eslint-disable-line react-hooks/exhaustive-deps -- saves what was typed, once typing stops
  return (
    <section className={styles.section}>
      <h2 className={styles.sectionTitle}>
        <label htmlFor="set-notes">{t("notes")}</label>
        {save.isSuccess && value === saved && <span className={styles.savedNote}>{t("notesSaved")}</span>}
      </h2>
      <textarea id="set-notes" className={styles.notes} rows={4} value={value} placeholder={t("notesPlaceholder")} onChange={(e) => setValue(e.target.value)} />
      <span className={styles.sideText}>{t("notesHint")}</span>
      {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
    </section>
  );
}

export function SystemScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const set = usePickedSet((s) => s.byRepo[repo.path]);
  const pickSet = usePickedSet((s) => s.pick);
  const show = (id: string) => pickSet(repo.path, id);
  const sets = useSets(repo.path);
  const picked = sets.data?.sets.find((s) => s.id === set)?.id ?? sets.data?.default ?? null;
  const system = useSystem(repo.path, picked);
  const go = useRoute((s) => s.go);
  const fix = useFixOffSystem(repo.path);
  const create = useCreateSet(repo.path);
  const rename = useRenameSet(repo.path);
  const remove = useDeleteSet(repo.path);
  const makeDefault = useDefaultSet(repo.path);
  const setApp = useSetApp(repo.path);
  const exportSet = useExportSet(repo.path);
  const { open: menuOpen, setOpen: setMenuOpen, root: menuRoot, button: menuButton } = usePopover<HTMLSpanElement>();
  const [renaming, setRenaming] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [theme, setTheme] = useState<string | null>(null);
  const [exported, setExported] = useState<string | null>(null);
  const v = system.data && system.data.id === (picked ?? system.data.id) ? system.data : undefined;
  const info = sets.data?.sets.find((s) => s.id === picked);
  const shownTheme = v?.themes.find((th) => th.name === theme) ?? null;
  const valueOf = (tok: Token) => shownTheme?.tokens.find((x) => x.name === tok.name)?.value ?? tok.value;
  const colors = v?.tokens.filter((tok) => tok.group === "color") ?? [];
  const outside = offSystemValues(v?.off_system ?? []);
  const capped = (v?.off_system.length ?? 0) >= OFF_SCAN_CAP;
  const names = sets.data?.sets.map((s) => s.name.toLowerCase()) ?? [];
  const copyName = (name: string) => {
    let next = t("copyOf", { name });
    for (let n = 2; names.includes(next.toLowerCase()); n++) next = `${t("copyOf", { name })} ${n}`;
    return next;
  };
  const error = system.error ?? sets.error ?? create.error ?? rename.error ?? remove.error ?? makeDefault.error ?? setApp.error ?? exportSet.error;
  const reset = () => (create.reset(), rename.reset(), remove.reset(), makeDefault.reset(), setApp.reset(), exportSet.reset());
  const act = (fn: () => void) => () => {
    setMenuOpen(false);
    fn();
  };
  const exportJson = async () => {
    if (!v) return;
    const file = await saveDialog({ title: t("exportTitle"), defaultPath: `${v.id}.tokens.json`, filters: [{ name: "JSON", extensions: ["json"] }] });
    if (typeof file === "string") exportSet.mutate({ set: v.id, file }, { onSuccess: () => setExported(file) });
  };

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("designs"), to: { name: "designs" } }, { label: t("designSystem") }]}
        right={
          <span className={styles.headerActions}>
            <Button kind="ghost" icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "system-start" })}>
              {t("newSet")}
            </Button>
            {v && (
              <span ref={menuRoot} className={styles.menuRoot}>
                <Button ref={menuButton} kind="ghost" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t("more2", { name: v.source.name })} title={t("setOptions")} icon={<Icon name="more" size={14} />} onClick={() => setMenuOpen(!menuOpen)} />
                {menuOpen && (
                  <div className={styles.menu} role="menu" aria-label={t("setOptions")}>
                    <button role="menuitem" className={styles.menuItem} onClick={act(() => setRenaming(v.source.name))}>
                      {t("rename")}
                    </button>
                    <button role="menuitem" className={styles.menuItem} onClick={act(() => create.mutate({ name: copyName(v.source.name), from: { from: "copy", set: v.id } }, { onSuccess: (c) => show(c.id) }))}>
                      {t("duplicate")}
                    </button>
                    <button role="menuitem" className={styles.menuItem} disabled={sets.data?.default === v.id} onClick={act(() => makeDefault.mutate(v.id))}>
                      {t("makeDefault")}
                    </button>
                    <button role="menuitem" className={styles.menuItem} onClick={act(() => void exportJson())}>
                      {t("exportJson")}
                    </button>
                    <span className={styles.menuRule} />
                    <button role="menuitem" className={styles.menuItem} disabled={(sets.data?.sets.length ?? 1) < 2} onClick={act(() => setDeleting(true))}>
                      {t("delete")}
                    </button>
                  </div>
                )}
              </span>
            )}
            {v?.source.managed && v.tokens.length > 0 && (
              <Button kind="primary" onClick={() => (show(v.id), go({ name: "system-edit" }))}>
                {t("editTokens")}
              </Button>
            )}
          </span>
        }
      />
      <div className={styles.body}>
        <nav className={styles.rail} aria-label={t("sets")}>
          <h2 className={styles.railTitle}>
            {t("sets")} <span className={styles.railCount}>{sets.data?.sets.length ?? ""}</span>
          </h2>
          {sets.data?.sets.map((s) => (
            <SetRow key={s.id} set={s} current={s.id === picked} isDefault={s.id === sets.data.default} onPick={() => (setTheme(null), show(s.id))} />
          ))}
        </nav>
        <div className={`${styles.main} ${styles.column}`}>
          {error && <Notice onDismiss={reset}>{error.message}</Notice>}
          {exported && (
            <Notice tone="info" onDismiss={() => setExported(null)}>
              {t("exported", { file: exported })}
            </Notice>
          )}
          {v && (
            <>
              <div className={styles.intro}>
                {renaming != null ? (
                  <form
                    className={styles.renameRow}
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (renaming.trim() && renaming.trim() !== v.source.name) rename.mutate({ set: v.id, name: renaming }, { onSuccess: () => setRenaming(null) });
                      else setRenaming(null);
                    }}
                  >
                    <input className={styles.renameInput} autoFocus aria-label={t("name")} value={renaming} onChange={(e) => setRenaming(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setRenaming(null)} />
                    <Button type="submit" disabled={rename.isPending}>
                      {t("save")}
                    </Button>
                    <Button kind="ghost" onClick={() => setRenaming(null)}>
                      {t("cancel")}
                    </Button>
                  </form>
                ) : (
                  <h1 className={styles.title}>
                    {v.source.name}
                    {sets.data?.default === v.id && (sets.data?.sets.length ?? 0) > 1 && <span className={styles.defaultTag}>{t("isDefault")}</span>}
                  </h1>
                )}
                <p className={styles.lead}>
                  {v.source.base ? t("forkedFrom", { name: v.source.base.name, org: v.source.base.org, license: v.source.base.license }) : ""}
                  {v.files.length > 0 ? (
                    <>
                      {t("tokensFrom")}
                      {v.files.map((f, i) => (
                        <span key={f}>
                          {i > 0 && ", "}
                          <code>{f}</code>
                        </span>
                      ))}
                      {v.components_dir && (
                        <>
                          {t("componentsIn")}
                          <code>{v.components_dir}</code>
                        </>
                      )}
                      {t("agentsRead")}
                    </>
                  ) : (
                    t("noTokens")
                  )}
                </p>
                {!v.source.managed && v.tokens.length > 0 && <p className={styles.sideText}>{t("followsCode")}</p>}
              </div>
              {v.tokens.length === 0 && (
                <div className={styles.emptyCard}>
                  <StateCard
                    size="inline"
                    icon="image"
                    title={t("noTokensSet")}
                    actions={
                      <Button kind="primary" onClick={() => (show(v.id), go(v.source.managed ? { name: "system-edit" } : { name: "system-start" }))}>
                        {v.source.managed ? t("editTokens") : t("chooseStart")}
                      </Button>
                    }
                  >
                    {t("pickStart")}
                  </StateCard>
                </div>
              )}
              {v.tokens.length > 0 && (
                <div className={styles.props}>
                  <label className={styles.prop}>
                    <span className={styles.propLabel}>{t("appFolder")}</span>
                    <select className={styles.select} value={info?.app ?? ""} title={t("appHint")} onChange={(e) => setApp.mutate({ set: v.id, app: e.target.value || null })}>
                      <option value="">{t("appNone")}</option>
                      {[...new Set([...(sets.data?.apps ?? []), ...(info?.app ? [info.app] : [])])].map((a) => (
                        <option key={a} value={a}>
                          {a}
                        </option>
                      ))}
                    </select>
                  </label>
                  {v.themes.length > 0 && (
                    <span className={styles.prop}>
                      <span className={styles.propLabel}>{t("theme")}</span>
                      <span className={styles.seg} role="tablist" aria-label={t("theme")}>
                        <button role="tab" aria-selected={!shownTheme} className={styles.segItem} onClick={() => setTheme(null)}>
                          {t("base")}
                        </button>
                        {v.themes.map((th) => (
                          <button key={th.name} role="tab" aria-selected={shownTheme?.name === th.name} className={styles.segItem} onClick={() => setTheme(th.name)}>
                            {th.name}
                          </button>
                        ))}
                      </span>
                      {shownTheme && <span className={styles.uses}>{t("themeValues", { n: shownTheme.tokens.length, theme: shownTheme.name })}</span>}
                    </span>
                  )}
                </div>
              )}
              {colors.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("colors", { n: colors.length })}</h2>
                  <div className={styles.swatches}>
                    {colors.map((tok) => (
                      <div key={tok.name} className={styles.swatchCard}>
                        <Swatch color={valueOf(tok)} large />
                        <span className={styles.tokenName}>{tok.name}</span>
                        <span className={styles.uses}>
                          {valueOf(tok)} · {t.plural(tok.uses, "usesOne", "uses")}
                        </span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
              {GROUPS.map(([group, label]) => {
                const list = v.tokens.filter((tok) => tok.group === group);
                return list.length === 0 ? null : (
                  <section key={group} className={styles.section}>
                    <h2 className={styles.sectionTitle}>{t(label, { n: list.length })}</h2>
                    <div>
                      {list.map((tok) => (
                        <TokenRow key={tok.name} token={tok} value={valueOf(tok)} />
                      ))}
                    </div>
                  </section>
                );
              })}
              <Notes key={v.id} repo={repo.path} view={v} />
              {v.components.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("components", { n: v.components.length })}</h2>
                  <div className={styles.components}>
                    {v.components.map((c) => (
                      <div key={c.file} className={styles.component} title={c.file}>
                        <span className={styles.componentName}>{c.name}</span>
                        <span className={styles.uses}>{t.plural(c.uses, "usesOne", "uses")}</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}
        </div>
        <aside className={styles.side} aria-label={t("outsideLabel")}>
          <h2 className={styles.sideTitle}>
            {outside.length > 0 && <span className={styles.offDot} aria-hidden />}
            {v ? t.plural(outside.length, "outsideOne", "outsideMany", { n: `${outside.length}${capped ? "+" : ""}` }) : t("checking")}
          </h2>
          {v && outside.length === 0 && <p className={styles.sideText}>{t("allInSystem")}</p>}
          <ul className={styles.offList}>
            {outside.slice(0, OFF_SHOWN).map((o) => (
              <li key={o.value} className={styles.off}>
                <span className={styles.offValue}>
                  <Swatch color={o.value} />
                  {o.value}
                  {o.places > 1 && <span className={styles.offCount}>{t.plural(o.places, "placesOne", "placesMany")}</span>}
                </span>
                <span className={styles.offWhere}>
                  {o.file}:{o.line}
                </span>
                {o.nearest && <span className={styles.offNear}>{t("closest", { value: o.nearest })}</span>}
              </li>
            ))}
          </ul>
          {outside.length > OFF_SHOWN && <span className={styles.sideText}>{t("more", { n: outside.length - OFF_SHOWN })}</span>}
          {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
          {outside.length > 0 && (
            <div className={styles.sideAction}>
              <Button icon={<Icon name="agents" size={14} />} disabled={fix.isPending} onClick={() => fix.mutate(undefined, { onSuccess: (f) => go({ name: "feature", id: f.id }) })}>
                {t("askFix")}
              </Button>
              <span className={styles.sideText}>{t("askFixHint")}</span>
            </div>
          )}
        </aside>
      </div>
      {deleting && v && (
        <ConfirmDialog title={t("deleteTitle", { name: v.source.name })} action={t("deleteAction")} danger busy={remove.isPending} onClose={() => setDeleting(false)} onConfirm={() => remove.mutate(v.id, { onSuccess: (c) => (setDeleting(false), show(c.id)) })}>
          {t("deleteBody")}
        </ConfirmDialog>
      )}
    </>
  );
}
