import { open } from "@tauri-apps/plugin-dialog";
import type { PresetInfo, RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useFork, useImport, usePresets, useSystem } from "./api";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

const text: Dict<
  | "systemFont" | "openSource" | "radius" | "dialogTitle" | "dialogFilter" | "designs" | "designSystem" | "startingPoint" | "title" | "lead"
  | "haveTokens" | "importBody" | "importFile" | "legal" | "fork" | "forkInto" | "nameIt" | "tokens" | "license" | "licenseKept"
  | "source" | "writtenTo" | "replaces" | "ownStay" | "forkAs"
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
    replaces: "This replaces {name} in threadline/design-system.",
    ownStay: "Your own token files stay as they are.",
    forkAs: "Fork {preset} as {name}",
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
    replaces: "threadline/design-system에 있던 {name} 대신 들어가요.",
    ownStay: "직접 만든 토큰 파일은 그대로 둬요.",
    forkAs: "{name} 이름으로 {preset} 포크",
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
  const system = useSystem(repo.path);
  const go = useRoute((s) => s.go);
  const fork = useFork(repo.path);
  const importFile = useImport(repo.path);
  const [picked, setPicked] = useState<string>("carbon");
  const [name, setName] = useState("");
  const preset = presets.data?.find((p) => p.id === picked);
  const defaultName = `${repo.name} UI`;

  const pickFile = async () => {
    const file = await open({ title: t("dialogTitle"), filters: [{ name: t("dialogFilter"), extensions: ["css", "scss", "json"] }] });
    if (typeof file === "string") importFile.mutate(file, { onSuccess: () => go({ name: "system-edit" }) });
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
            <Button onClick={() => void pickFile()} disabled={importFile.isPending}>
              {t("importFile")}
            </Button>
          </div>
          {importFile.error && <Notice onDismiss={() => importFile.reset()}>{importFile.error.message}</Notice>}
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
              <code className={styles.path}>threadline/design-system/tokens.css</code>
              <code className={styles.path}>threadline/design-system/tokens.json</code>
              <code className={styles.path}>threadline/design-system/NOTICE</code>
              {system.data?.source.managed && <p className={styles.warn}>{t("replaces", { name: system.data.source.name })}</p>}
              {!system.data?.source.managed && system.data && system.data.files.length > 0 && <p className={styles.sideText}>{t("ownStay")}</p>}
              <span className={styles.spacer} />
              {fork.error && <Notice onDismiss={() => fork.reset()}>{fork.error.message}</Notice>}
              <Button kind="primary" disabled={fork.isPending} onClick={() => fork.mutate({ preset: preset.id, name: name || defaultName }, { onSuccess: () => go({ name: "system-edit" }) })}>
                {t("forkAs", { preset: preset.name, name: name || defaultName })}
              </Button>
            </>
          )}
        </aside>
      </div>
    </>
  );
}
