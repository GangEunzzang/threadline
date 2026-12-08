import { open } from "@tauri-apps/plugin-dialog";
import type { PresetInfo, RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useFork, useImport, usePresets, useSystem } from "./api";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

const value = (p: PresetInfo, name: string) => p.tokens.find((t) => t.name === name)?.value ?? "";
const fontName = (stack: string) => {
  const first = stack.split(",")[0]?.replaceAll("'", "").trim() ?? "";
  return first.startsWith("-apple-system") || first === "system-ui" ? "System font" : first;
};
const SWATCHES = ["--color-brand", "--color-text", "--color-text-muted", "--color-surface-alt", "--color-danger"];

function PresetCard({ preset, selected, onSelect }: { preset: PresetInfo; selected: boolean; onSelect: () => void }) {
  return (
    <button className={selected ? styles.presetOn : styles.preset} aria-pressed={selected} onClick={onSelect}>
      <span className={styles.strip}>
        {SWATCHES.map((n) => (
          <Swatch key={n} color={value(preset, n)} />
        ))}
      </span>
      <span className={styles.presetName}>{preset.name}</span>
      <span className={styles.presetMeta}>
        {preset.org} · open source · {preset.license}
      </span>
      <span className={styles.presetMeta}>
        {fontName(value(preset, "--font-sans"))} · radius {value(preset, "--radius-control")}
      </span>
    </button>
  );
}

export function StartScreen({ repo }: { repo: RepoInfo }) {
  const presets = usePresets();
  const system = useSystem(repo.path);
  const go = useRoute((s) => s.go);
  const fork = useFork(repo.path);
  const importFile = useImport(repo.path);
  const [picked, setPicked] = useState<string>("carbon");
  const [name, setName] = useState("");
  const preset = presets.data?.find((p) => p.id === picked);

  const pickFile = async () => {
    const file = await open({ title: "Import design tokens", filters: [{ name: "Design tokens", extensions: ["css", "scss", "json"] }] });
    if (typeof file === "string") importFile.mutate(file, { onSuccess: () => go({ name: "system-edit" }) });
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Designs", to: { name: "designs" } }, { label: "Design system", to: { name: "system" } }, { label: "Starting point" }]} />
      <div className={styles.body}>
        <div className={styles.main}>
          <div className={styles.intro}>
            <h1 className={styles.title}>Choose a starting point</h1>
            <p className={styles.lead}>Fork an open-source system and make it yours, or import a tokens file. Agents design and build with whatever you pick.</p>
          </div>
          <div className={styles.presets}>
            {presets.data?.map((p) => (
              <PresetCard key={p.id} preset={p} selected={p.id === picked} onSelect={() => setPicked(p.id)} />
            ))}
          </div>
          <div className={styles.importRow}>
            <span>
              <strong>Have tokens already?</strong> Import a CSS file with custom properties or a design tokens JSON file.
            </span>
            <Button onClick={() => void pickFile()} disabled={importFile.isPending}>
              Import a file…
            </Button>
          </div>
          {importFile.error && <Notice onDismiss={() => importFile.reset()}>{importFile.error.message}</Notice>}
          <p className={styles.legal}>Only token values are copied (colors, type, sizes), with each system’s license notice. Logos, icons and component code are not included, and forks are not affiliated with the original authors.</p>
        </div>
        <aside className={styles.side} aria-label="Fork">
          {preset && (
            <>
              <h2 className={styles.forkTitle}>Fork {preset.name} into this repository</h2>
              <label className={styles.field}>
                <span>Name your system</span>
                <input className={styles.input} value={name} onChange={(e) => setName(e.target.value)} placeholder={`${repo.name} UI`} />
              </label>
              <dl className={styles.facts}>
                <dt>Tokens</dt>
                <dd>{preset.tokens.length}</dd>
                <dt>License</dt>
                <dd>{preset.license} notice kept</dd>
                <dt>Source</dt>
                <dd>
                  <a href={preset.url} target="_blank" rel="noreferrer">
                    {preset.org}
                  </a>
                </dd>
              </dl>
              <span className={styles.sideTitle}>Written to</span>
              <code className={styles.path}>threadline/design-system/tokens.css</code>
              <code className={styles.path}>threadline/design-system/tokens.json</code>
              <code className={styles.path}>threadline/design-system/NOTICE</code>
              {system.data?.source.managed && <p className={styles.warn}>This replaces {system.data.source.name} in threadline/design-system.</p>}
              {!system.data?.source.managed && system.data && system.data.files.length > 0 && <p className={styles.sideText}>Your own token files stay as they are.</p>}
              <span className={styles.spacer} />
              {fork.error && <Notice onDismiss={() => fork.reset()}>{fork.error.message}</Notice>}
              <Button kind="primary" disabled={fork.isPending} onClick={() => fork.mutate({ preset: preset.id, name: name || `${repo.name} UI` }, { onSuccess: () => go({ name: "system-edit" }) })}>
                Fork {preset.name} as {name || `${repo.name} UI`}
              </Button>
            </>
          )}
        </aside>
      </div>
    </>
  );
}
