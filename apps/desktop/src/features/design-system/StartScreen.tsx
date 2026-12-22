import { open } from "@tauri-apps/plugin-dialog";
import type { PresetInfo, RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useCreateSet, usePresets, useSets } from "./api";
import { usePickedSet } from "./picked";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

const text: Dict<
  | "systemFont" | "openSource" | "radius" | "dialogTitle" | "dialogFilter" | "designs" | "designSystem" | "startingPoint" | "title" | "lead"
  | "haveTokens" | "importBody" | "importFile" | "legal" | "fork" | "forkInto" | "nameIt" | "tokens" | "license" | "licenseKept"
  | "source" | "writtenTo" | "addedNext" | "forkAs" | "otherWays" | "learn" | "learnBody" | "learnAction" | "wholeRepo" | "duplicate" | "duplicateBody" | "duplicateAction"
  | "blank" | "blankBody" | "blankAction" | "blankName" | "copyOf" | "codeName" | "appFolder" | "setToCopy"
> = {
  en: {
    systemFont: "System font",
    openSource: "open source",
    radius: "radius {value}",
    dialogTitle: "Import design tokens",
    dialogFilter: "Design tokens",
    designs: "Designs",
    designSystem: "Design system",
    startingPoint: "Starting point",
    title: "Choose a starting point",
    lead: "Fork an open-source system and make it yours, or import a tokens file. Agents design and build with whatever you pick.",
    haveTokens: "Have tokens already?",
    importBody: " Import a CSS file with custom properties or a design tokens JSON file.",
    importFile: "Import a file…",
    legal: "Only token values are copied (colors, type, sizes), with each system’s license notice. Logos, icons and component code are not included, and forks are not affiliated with the original authors.",
    fork: "Fork",
    forkInto: "Fork {name} into this repository",
    nameIt: "Name your system",
    tokens: "Tokens",
    license: "License",
    licenseKept: "{license} notice kept",
    source: "Source",
    writtenTo: "Written to",
    addedNext: "It is added next to your other sets. The default stays as it is until you change it.",
    forkAs: "Fork {preset} as {name}",
    otherWays: "Other ways to start",
    learn: "Learn from code.",
    learnBody: " A set that reads an app folder’s own token files and follows them as they change.",
    learnAction: "Learn",
    wholeRepo: "Whole repository",
    duplicate: "Duplicate a set.",
    duplicateBody: " A copy of its tokens, themes and notes that you can change freely.",
    duplicateAction: "Duplicate",
    blank: "Start blank.",
    blankBody: " An empty set; add tokens one by one in the editor.",
    blankAction: "Create",
    blankName: "New set",
    copyOf: "{name} copy",
    codeName: "{name} code",
    appFolder: "App folder to learn from",
    setToCopy: "Set to duplicate",
  },
  ko: {
    systemFont: "시스템 글꼴",
    openSource: "오픈 소스",
    radius: "모서리 {value}",
    dialogTitle: "디자인 토큰 가져오기",
    dialogFilter: "디자인 토큰",
    designs: "디자인",
    designSystem: "디자인 시스템",
    startingPoint: "시작점",
    title: "시작점 고르기",
    lead: "오픈 소스 시스템을 포크해 내 것으로 만들거나, 토큰 파일을 가져오세요. 고른 걸로 에이전트가 디자인하고 빌드해요.",
    haveTokens: "이미 토큰이 있나요?",
    importBody: " 커스텀 속성이 든 CSS 파일이나 디자인 토큰 JSON 파일을 가져오세요.",
    importFile: "파일 가져오기…",
    legal: "토큰 값(색, 글자, 크기)과 각 시스템의 라이선스 고지만 복사해요. 로고, 아이콘, 컴포넌트 코드는 들어가지 않고, 포크는 원작자와 관련이 없어요.",
    fork: "포크",
    forkInto: "이 저장소에 {name} 포크",
    nameIt: "시스템 이름",
    tokens: "토큰",
    license: "라이선스",
    licenseKept: "{license} 고지 유지",
    source: "출처",
    writtenTo: "저장 위치",
    addedNext: "다른 세트 옆에 추가돼요. 기본 세트는 바꾸기 전까지 그대로예요.",
    forkAs: "{name} 이름으로 {preset} 포크",
    otherWays: "다른 시작 방법",
    learn: "코드에서 배우기.",
    learnBody: " 앱 폴더의 토큰 파일을 읽고, 파일이 바뀌면 따라가는 세트.",
    learnAction: "배우기",
    wholeRepo: "저장소 전체",
    duplicate: "세트 복제.",
    duplicateBody: " 토큰, 테마, 메모를 복사해 자유롭게 고칠 수 있는 세트.",
    duplicateAction: "복제",
    blank: "빈 세트로 시작.",
    blankBody: " 빈 세트. 편집기에서 토큰을 하나씩 추가.",
    blankAction: "만들기",
    blankName: "새 세트",
    copyOf: "{name} 복사본",
    codeName: "{name} 코드",
    appFolder: "배울 앱 폴더",
    setToCopy: "복제할 세트",
  },
};

const value = (p: PresetInfo, name: string) => p.tokens.find((t) => t.name === name)?.value ?? "";
const fontName = (stack: string, systemFont: string) => {
  const first = stack.split(",")[0]?.replaceAll("'", "").trim() ?? "";
  return first.startsWith("-apple-system") || first === "system-ui" ? systemFont : first;
};
const SWATCHES = ["--color-brand", "--color-text", "--color-text-muted", "--color-surface-alt", "--color-danger"];

function PresetCard({ preset, selected, onSelect }: { preset: PresetInfo; selected: boolean; onSelect: () => void }) {
  const t = useT(text);
  return (
    <button className={selected ? styles.presetOn : styles.preset} aria-pressed={selected} onClick={onSelect}>
      <span className={styles.strip}>
        {SWATCHES.map((n) => (
          <Swatch key={n} color={value(preset, n)} />
        ))}
      </span>
      <span className={styles.presetName}>{preset.name}</span>
      <span className={styles.presetMeta}>
        {preset.org} · {t("openSource")} · {preset.license}
      </span>
      <span className={styles.presetMeta}>
        {fontName(value(preset, "--font-sans"), t("systemFont"))} · {t("radius", { value: value(preset, "--radius-control") })}
      </span>
    </button>
  );
}

export function StartScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const presets = usePresets();
  const sets = useSets(repo.path);
  const go = useRoute((s) => s.go);
  const create = useCreateSet(repo.path);
  const [picked, setPicked] = useState<string>("carbon");
  const [name, setName] = useState("");
  const [app, setApp] = useState("");
  const [copy, setCopy] = useState("");
  const preset = presets.data?.find((p) => p.id === picked);
  const taken = (sets.data?.sets ?? []).map((s) => s.name.toLowerCase());
  const free = (base: string) => {
    let next = base;
    for (let n = 2; taken.includes(next.toLowerCase()); n++) next = `${base} ${n}`;
    return next;
  };
  const defaultName = free(`${repo.name} UI`);
  const real = (sets.data?.sets ?? []).filter((s) => s.tokens > 0);
  const source = real.find((s) => s.id === copy) ?? real[0];
  const pickSet = usePickedSet((s) => s.pick);
  const edit = (c: { id: string }) => (pickSet(repo.path, c.id), go({ name: "system-edit" }));
  const show = (c: { id: string }) => (pickSet(repo.path, c.id), go({ name: "system" }));

  const pickFile = async () => {
    const file = await open({ title: t("dialogTitle"), filters: [{ name: t("dialogFilter"), extensions: ["css", "scss", "json"] }] });
    if (typeof file === "string") create.mutate({ name: "", from: { from: "file", file } }, { onSuccess: edit });
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("designs"), to: { name: "designs" } }, { label: t("designSystem"), to: { name: "system" } }, { label: t("startingPoint") }]} />
      <div className={styles.body}>
        <div className={styles.main}>
          <div className={styles.intro}>
            <h1 className={styles.title}>{t("title")}</h1>
            <p className={styles.lead}>{t("lead")}</p>
          </div>
          <div className={styles.presets}>
            {presets.data?.map((p) => (
              <PresetCard key={p.id} preset={p} selected={p.id === picked} onSelect={() => setPicked(p.id)} />
            ))}
          </div>
          <div className={styles.importRow}>
            <span>
              <strong>{t("haveTokens")}</strong>
              {t("importBody")}
            </span>
            <Button onClick={() => void pickFile()} disabled={create.isPending}>
              {t("importFile")}
            </Button>
          </div>
          <h2 className={styles.sectionTitle}>{t("otherWays")}</h2>
          <div className={styles.importRow}>
            <span>
              <strong>{t("learn")}</strong>
              {t("learnBody")}
            </span>
            <span className={styles.rowActions}>
              <select className={styles.select} aria-label={t("appFolder")} value={app} onChange={(e) => setApp(e.target.value)}>
                <option value="">{t("wholeRepo")}</option>
                {sets.data?.apps.map((a) => (
                  <option key={a} value={a}>
                    {a}
                  </option>
                ))}
              </select>
              <Button disabled={create.isPending} onClick={() => create.mutate({ name: free(t("codeName", { name: app ? (app.split("/").pop() ?? app) : repo.name })), from: { from: "code", app: app || null } }, { onSuccess: show })}>
                {t("learnAction")}
              </Button>
            </span>
          </div>
          {source && (
            <div className={styles.importRow}>
              <span>
                <strong>{t("duplicate")}</strong>
                {t("duplicateBody")}
              </span>
              <span className={styles.rowActions}>
                <select className={styles.select} aria-label={t("setToCopy")} value={source.id} onChange={(e) => setCopy(e.target.value)}>
                  {real.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.name}
                    </option>
                  ))}
                </select>
                <Button disabled={create.isPending} onClick={() => create.mutate({ name: free(t("copyOf", { name: source.name })), from: { from: "copy", set: source.id } }, { onSuccess: edit })}>
                  {t("duplicateAction")}
                </Button>
              </span>
            </div>
          )}
          <div className={styles.importRow}>
            <span>
              <strong>{t("blank")}</strong>
              {t("blankBody")}
            </span>
            <Button disabled={create.isPending} onClick={() => create.mutate({ name: free(t("blankName")), from: { from: "blank" } }, { onSuccess: edit })}>
              {t("blankAction")}
            </Button>
          </div>
          {create.error && <Notice onDismiss={() => create.reset()}>{create.error.message}</Notice>}
          <p className={styles.legal}>{t("legal")}</p>
        </div>
        <aside className={styles.side} aria-label={t("fork")}>
          {preset && (
            <>
              <h2 className={styles.forkTitle}>{t("forkInto", { name: preset.name })}</h2>
              <label className={styles.field}>
                <span>{t("nameIt")}</span>
                <input className={styles.input} value={name} onChange={(e) => setName(e.target.value)} placeholder={defaultName} />
              </label>
              <dl className={styles.facts}>
                <dt>{t("tokens")}</dt>
                <dd>{preset.tokens.length}</dd>
                <dt>{t("license")}</dt>
                <dd>{t("licenseKept", { license: preset.license })}</dd>
                <dt>{t("source")}</dt>
                <dd>
                  <a href={preset.url} target="_blank" rel="noreferrer">
                    {preset.org}
                  </a>
                </dd>
              </dl>
              <span className={styles.sideTitle}>{t("writtenTo")}</span>
              <code className={styles.path}>threadline/design-sets/…/tokens.css</code>
              <code className={styles.path}>threadline/design-sets/…/tokens.json</code>
              <code className={styles.path}>threadline/design-sets/…/NOTICE</code>
              {real.length > 0 && <p className={styles.sideText}>{t("addedNext")}</p>}
              <span className={styles.spacer} />
              <Button kind="primary" disabled={create.isPending} onClick={() => create.mutate({ name: name || defaultName, from: { from: "preset", preset: preset.id } }, { onSuccess: edit })}>
                {t("forkAs", { preset: preset.name, name: name || defaultName })}
              </Button>
            </>
          )}
        </aside>
      </div>
    </>
  );
}
