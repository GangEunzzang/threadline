import type { RepoInfo, TokenValue } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useSaveTokens, useSystem } from "./api";
import { contrast, darkenUntil, parseHex } from "./contrast";
import styles from "./System.module.css";

function Preview({ tokens }: { tokens: TokenValue[] }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    for (const t of tokens) el.style.setProperty(t.name, t.value);
  }, [tokens]);
  return (
    <div ref={ref} className={styles.previewStage}>
      <div className={styles.sample} role="img" aria-label="Sample form drawn with these tokens">
        <span className={styles.sampleTitle}>Shipping address</span>
        <span className={styles.sampleField}>
          <span className={styles.sampleLabel}>Postcode</span>
          <span className={styles.sampleInput}>06236</span>
        </span>
        <span className={styles.sampleField}>
          <span className={styles.sampleLabel}>Road address</span>
          <span className={styles.sampleInput}>Teheran-ro 152, Gangnam-gu</span>
        </span>
        <span className={styles.sampleActions}>
          <span className={styles.sampleSecondary}>Back</span>
          <span className={styles.samplePrimary}>Continue to payment</span>
        </span>
        <span className={styles.sampleError}>Enter a postcode to continue.</span>
      </div>
    </div>
  );
}

export function EditorScreen({ repo }: { repo: RepoInfo }) {
  const system = useSystem(repo.path);
  const save = useSaveTokens(repo.path);
  const go = useRoute((s) => s.go);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [filter, setFilter] = useState("");
  const v = system.data;
  const tokens: TokenValue[] = useMemo(() => (v?.tokens ?? []).map((t) => ({ name: t.name, value: edits[t.name] ?? t.value })), [v, edits]);
  const value = (n: string) => tokens.find((t) => t.name === n)?.value ?? "";
  const base = v?.source.base;
  const changed = base ? tokens.filter((t) => base.tokens.find((b) => b.name === t.name)?.value !== t.value) : [];
  const dirty = Object.keys(edits).length > 0;
  const brandOnWhite = contrast(value("--color-brand"), value("--color-on-brand") || "#FFFFFF");
  const textOnSurface = contrast(value("--color-text"), value("--color-surface") || "#FFFFFF");
  const fixBrand = brandOnWhite != null && brandOnWhite < 4.5 ? darkenUntil(value("--color-brand"), value("--color-on-brand") || "#FFFFFF") : null;

  if (system.error) return <Notice>{system.error.message}</Notice>;
  if (!v) return null;
  if (!v.source.managed) {
    return (
      <div className={styles.emptyCard}>
        <p>Edit tokens after you fork a system or import a tokens file. Threadline doesn’t rewrite your own token files.</p>
        <Button kind="primary" onClick={() => go({ name: "system-start" })}>
          Choose a starting point
        </Button>
      </div>
    );
  }
  const shown = v.tokens.filter((t) => t.name.includes(filter.trim()));
  const groups: [string, typeof shown][] = [
    ["Color", shown.filter((t) => t.kind === "color")],
    ["Type", shown.filter((t) => t.kind === "font" || t.name.startsWith("--text"))],
    ["Shape and space", shown.filter((t) => t.kind !== "color" && t.kind !== "font" && !t.name.startsWith("--text"))],
  ];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Designs", to: { name: "designs" } }, { label: "Design system", to: { name: "system" } }, { label: v.source.name }]}
        right={base && <span className={styles.baseBadge}>Forked from {base.name} · {base.license}</span>}
      />
      <div className={styles.body}>
        <nav className={styles.tokenList} aria-label="Tokens">
          <input className={styles.input} placeholder="Filter tokens" value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Filter tokens" />
          {groups.map(([title, list]) =>
            list.length === 0 ? null : (
              <section key={title} className={styles.tokenGroup}>
                <h2 className={styles.sectionTitle}>{title}</h2>
                {list.map((t) => {
                  const current = edits[t.name] ?? t.value;
                  const isColor = t.kind === "color" && parseHex(current);
                  return (
                    <label key={t.name} className={styles.editRow}>
                      {isColor ? (
                        <input type="color" className={styles.picker} value={current.slice(0, 7)} onChange={(e) => setEdits({ ...edits, [t.name]: e.target.value.toUpperCase() })} aria-label={`${t.name} color`} />
                      ) : (
                        <span className={styles.pickerSpace} />
                      )}
                      <span className={styles.tokenName}>{t.name}</span>
                      <input className={current !== t.value ? styles.valueChanged : styles.valueInput} value={current} onChange={(e) => setEdits({ ...edits, [t.name]: e.target.value })} spellCheck={false} />
                    </label>
                  );
                })}
              </section>
            ),
          )}
        </nav>
        <div className={styles.previewCol}>
          <div className={styles.previewHead}>
            <span className={styles.previewTitle}>Live preview</span>
            <span className={styles.uses}>Drawn with your tokens</span>
          </div>
          <Preview tokens={tokens} />
        </div>
        <aside className={styles.side} aria-label="Changes and checks">
          {base && (
            <>
              <h2 className={styles.sideTitle}>
                {changed.length} token{changed.length === 1 ? "" : "s"} changed from {base.name}
              </h2>
              {changed.slice(0, 8).map((t) => (
                <div key={t.name} className={styles.diffRow}>
                  <span className={styles.tokenName}>{t.name}</span>
                  <span className={styles.uses}>
                    {base.tokens.find((b) => b.name === t.name)?.value ?? "new"} → <span className={styles.ink}>{t.value}</span>
                  </span>
                </div>
              ))}
            </>
          )}
          <h2 className={styles.sideTitle}>Contrast</h2>
          {brandOnWhite != null && (
            <div className={styles.diffRow}>
              <span>Text on --color-brand</span>
              <span className={brandOnWhite >= 4.5 ? styles.pass : styles.fail}>
                {brandOnWhite.toFixed(1)}:1 · {brandOnWhite >= 4.5 ? "passes" : "fails body text"}
              </span>
            </div>
          )}
          {textOnSurface != null && (
            <div className={styles.diffRow}>
              <span>--color-text on surface</span>
              <span className={textOnSurface >= 4.5 ? styles.pass : styles.fail}>
                {textOnSurface.toFixed(1)}:1 · {textOnSurface >= 4.5 ? "passes" : "fails"}
              </span>
            </div>
          )}
          {fixBrand && (
            <button className={styles.link} onClick={() => setEdits({ ...edits, "--color-brand": fixBrand })}>
              Darken --color-brand to {fixBrand} so it passes
            </button>
          )}
          <span className={styles.spacer} />
          {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
          {save.isSuccess && !dirty && <span className={styles.pass}>Saved. Agents use it from the next design.</span>}
          <span className={styles.sideText}>
            Saved to <code>threadline/design-system/tokens.css</code>.
          </span>
          <Button kind="primary" disabled={!dirty || save.isPending} onClick={() => save.mutate(tokens, { onSuccess: () => setEdits({}) })}>
            {dirty ? "Save to repository" : "No changes"}
          </Button>
        </aside>
      </div>
    </>
  );
}
