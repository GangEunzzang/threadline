import type { RepoInfo, Token } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useFixOffSystem, useSystem } from "./api";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

function TokenRow({ token }: { token: Token }) {
  return (
    <div className={styles.tokenRow}>
      <span className={styles.tokenName}>{token.name}</span>
      <span className={styles.tokenValue}>{token.value}</span>
      <span className={styles.uses}>{token.uses} uses</span>
    </div>
  );
}

export function SystemScreen({ repo }: { repo: RepoInfo }) {
  const system = useSystem(repo.path);
  const go = useRoute((s) => s.go);
  const fix = useFixOffSystem(repo.path);
  const v = system.data;
  const colors = v?.tokens.filter((t) => t.kind === "color") ?? [];
  const other = v?.tokens.filter((t) => t.kind !== "color") ?? [];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Designs", to: { name: "designs" } }, { label: "Design system" }]}
        right={
          <span className={styles.headerActions}>
            <Button kind="ghost" onClick={() => go({ name: "system-start" })}>
              Change starting point
            </Button>
            {v?.source.managed && (
              <Button kind="primary" onClick={() => go({ name: "system-edit" })}>
                Edit tokens
              </Button>
            )}
          </span>
        }
      />
      <div className={styles.body}>
        <div className={styles.main}>
          {system.error && <Notice>{system.error.message}</Notice>}
          {v && (
            <>
              <div className={styles.intro}>
                <h1 className={styles.title}>{v.source.name}</h1>
                <p className={styles.lead}>
                  {v.source.base ? `Forked from ${v.source.base.name} (${v.source.base.org}, ${v.source.base.license}). ` : ""}
                  {v.files.length > 0 ? (
                    <>
                      Tokens from{" "}
                      {v.files.map((f, i) => (
                        <span key={f}>
                          {i > 0 && ", "}
                          <code>{f}</code>
                        </span>
                      ))}
                      {v.components_dir && (
                        <>
                          {" "}and components in <code>{v.components_dir}</code>
                        </>
                      )}
                      . Agents read these before they design or build.
                    </>
                  ) : (
                    "No design tokens yet. Start from an open-source system or import a tokens file, and agents will design with it."
                  )}
                </p>
              </div>
              {v.tokens.length === 0 && (
                <div className={styles.emptyCard}>
                  <Icon name="image" size={20} color="var(--tl-muted)" />
                  <p>Pick a starting point to give every design the same colors, type and spacing.</p>
                  <Button kind="primary" onClick={() => go({ name: "system-start" })}>
                    Choose a starting point
                  </Button>
                </div>
              )}
              {colors.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>Colors · {colors.length}</h2>
                  <div className={styles.swatches}>
                    {colors.map((t) => (
                      <div key={t.name} className={styles.swatchCard}>
                        <Swatch color={t.value} large />
                        <span className={styles.tokenName}>{t.name}</span>
                        <span className={styles.uses}>
                          {t.value} · {t.uses} uses
                        </span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
              {other.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>Type, sizes and more · {other.length}</h2>
                  <div>
                    {other.map((t) => (
                      <TokenRow key={t.name} token={t} />
                    ))}
                  </div>
                </section>
              )}
              {v.components.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>Components · {v.components.length}</h2>
                  <div className={styles.components}>
                    {v.components.map((c) => (
                      <div key={c.file} className={styles.component} title={c.file}>
                        <span className={styles.componentName}>{c.name}</span>
                        <span className={styles.uses}>{c.uses} uses</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}
        </div>
        <aside className={styles.side} aria-label="Values outside the system">
          <h2 className={styles.sideTitle}>{v ? `${v.off_system.length}${v.off_system.length === 50 ? "+" : ""} value${v.off_system.length === 1 ? "" : "s"} outside the system` : "Checking…"}</h2>
          {v && v.off_system.length === 0 && <p className={styles.sideText}>Every color in your code comes from the design system.</p>}
          <ul className={styles.offList}>
            {v?.off_system.slice(0, 12).map((o) => (
              <li key={`${o.file}:${o.line}:${o.value}`} className={styles.off}>
                <span className={styles.offValue}>
                  <Swatch color={o.value} />
                  {o.value}
                </span>
                <span className={styles.offWhere}>
                  {o.file}:{o.line}
                </span>
                {o.nearest && <span className={styles.offNear}>Closest: {o.nearest}</span>}
              </li>
            ))}
          </ul>
          {v && v.off_system.length > 12 && <span className={styles.sideText}>And {v.off_system.length - 12} more.</span>}
          <span className={styles.spacer} />
          {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
          {v && v.off_system.length > 0 && (
            <>
              <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={fix.isPending} onClick={() => fix.mutate(undefined, { onSuccess: (f) => go({ name: "feature", id: f.id }) })}>
                Ask an agent to fix these
              </Button>
              <span className={styles.sideText}>Starts a feature that swaps them for the closest tokens.</span>
            </>
          )}
        </aside>
      </div>
    </>
  );
}
