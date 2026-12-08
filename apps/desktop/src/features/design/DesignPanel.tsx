import { useQuery } from "@tanstack/react-query";
import { call, type DesignRound, type DesignVariant, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useImportDesign, useApproveDesign, useLiveVariants, useSkipDesign, useStartDesign } from "./api";
import styles from "./Design.module.css";
import { DesignFrame } from "./DesignFrame";

const STEPS = ["Read design system", "Draft options", "Pick one", "Build it"] as const;

function stepIndex(f: FeatureView): number {
  const design = f.design;
  if (design?.approved) return f.build_started ? 4 : 3;
  const last = design?.rounds[design.rounds.length - 1];
  if (last?.running) return last.variants.length > 0 ? 1 : 0;
  if (last && last.variants.length > 0) return 2;
  return -1;
}

function Progress({ feature }: { feature: FeatureView }) {
  const at = stepIndex(feature);
  return (
    <ol className={styles.steps} aria-label="Design progress">
      {STEPS.map((s, i) => (
        <li key={s} className={i < at ? styles.stepDone : i === at ? styles.stepNow : styles.stepTodo} aria-current={i === at ? "step" : undefined}>
          <span className={styles.stepDot} />
          {s}
        </li>
      ))}
    </ol>
  );
}

function Start({ repo, feature }: { repo: string; feature: FeatureView }) {
  const [brief, setBrief] = useState("");
  const start = useStartDesign(repo, feature.id);
  const skip = useSkipDesign(repo, feature.id);
  const importDesign = useImportDesign(repo, feature.id);
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const tokens = setup.data?.design.tokens ?? [];
  return (
    <div className={styles.start}>
      <h2 className={styles.startTitle}>See it before it’s built</h2>
      <p className={styles.lead}>
        The agent drafts 3 different designs for this feature, using your design system. You pick one, or ask for changes, and the build follows it.
      </p>
      <p className={styles.sources}>
        {tokens.length > 0 ? (
          <>
            Design system: {tokens.map((t, i) => (
              <span key={t}>
                {i > 0 && ", "}
                <code>{t}</code>
              </span>
            ))}
            {setup.data?.design.components && (
              <>
                {" "}· components in <code>{setup.data.design.components}</code>
              </>
            )}
          </>
        ) : (
          "No design tokens found. The agent will match your existing screens."
        )}
      </p>
      <label className={styles.label} htmlFor="design-brief">
        Direction <span className={styles.optional}>optional</span>
      </label>
      <textarea
        id="design-brief"
        className={styles.brief}
        rows={3}
        value={brief}
        onChange={(e) => setBrief(e.target.value)}
        placeholder="e.g. Keep it calm. Most people use this on a laptop. Paste a Figma link to follow it."
      />
      <div className={styles.startActions}>
        <Button kind="primary" icon={<Icon name="agents" size={14} />} disabled={start.isPending} onClick={() => start.mutate(brief)}>
          Draft 3 designs
        </Button>
        <Button disabled={importDesign.isPending} onClick={() => importDesign.mutate(undefined)}>
          Add an image
        </Button>
        <Button kind="ghost" disabled={skip.isPending} onClick={() => skip.mutate(undefined)}>
          Skip design
        </Button>
      </div>
      <p className={styles.hint}>Already have a mockup? Add a screenshot or a Figma export as an option, then approve it like any other.</p>
      {(start.error ?? skip.error ?? (importDesign.error?.message !== "No image picked." ? importDesign.error : null)) && (
        <Notice onDismiss={() => (start.reset(), skip.reset(), importDesign.reset())}>{(start.error ?? skip.error ?? importDesign.error)?.message ?? ""}</Notice>
      )}
    </div>
  );
}

function Round({ repo, feature, round, onOpen }: { repo: string; feature: FeatureView; round: DesignRound; onOpen: (v: DesignVariant) => void }) {
  const live = useLiveVariants(repo, feature.id, round.round, round.running);
  const variants = round.running ? (live.data ?? []) : round.variants;
  const pending = round.running ? Math.max(0, 3 - variants.length) : 0;
  const approved = feature.design?.approved?.path;
  return (
    <div className={styles.grid}>
      {variants.map((v) => (
        <figure key={v.path} className={`${styles.card} ${approved === v.path ? styles.cardApproved : ""}`}>
          <figcaption className={styles.cardHead}>
            <span className={styles.cardTitle}>{v.title}</span>
            {approved === v.path ? (
              <span className={styles.ok}>
                <Icon name="check" size={12} /> Approved
              </span>
            ) : (
              <span className={styles.ready}>Ready</span>
            )}
          </figcaption>
          <button className={styles.open} onClick={() => onOpen(v)} aria-label={`Open ${v.title}`}>
            <DesignFrame repo={repo} id={feature.id} path={v.path} title={v.title} version={feature.updated_ms} />
          </button>
          {feature.criteria.length > 0 && v.covers.length > 0 && (
            <p className={styles.covers} title={feature.criteria.map((c, i) => `${v.covers.includes(i + 1) ? "✓" : "–"} ${c}`).join("\n")}>
              Shows {v.covers.filter((n) => n >= 1 && n <= feature.criteria.length).length} of {feature.criteria.length} done-when items
              {v.covers.length < feature.criteria.length && (
                <span className={styles.missing}>
                  {" "}· misses {feature.criteria.filter((_, i) => !v.covers.includes(i + 1)).map((c) => `“${c}”`).join(", ")}
                </span>
              )}
            </p>
          )}
        </figure>
      ))}
      {Array.from({ length: pending }, (_, i) => (
        <figure key={`p${i}`} className={`${styles.card} ${styles.cardDrafting}`}>
          <figcaption className={styles.cardHead}>
            <span className={styles.cardTitle}>Option {String.fromCharCode(65 + variants.length + i)}</span>
            <span className={styles.drafting}>
              <span className={styles.pulse} /> Drafting
            </span>
          </figcaption>
          <div className={styles.placeholder} aria-hidden />
        </figure>
      ))}
      {!round.running && variants.length === 0 && <Notice>The agent didn’t write any designs this round. Ask again in the chat, or skip design.</Notice>}
    </div>
  );
}

export function DesignPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const design = feature.design;
  const rounds = design?.rounds ?? [];
  const [picked, setPicked] = useState<number | null>(null);
  const [open, setOpen] = useState<DesignVariant | null>(null);
  const approve = useApproveDesign(repo, feature.id);
  const skip = useSkipDesign(repo, feature.id);
  const current = rounds.find((r) => r.round === picked) ?? rounds[rounds.length - 1];
  const locked = !!design?.approved || feature.build_started;

  if (!feature.spec_approved) {
    return (
      <div className={styles.empty}>
        <Icon name="image" size={20} color="var(--tl-muted)" />
        <p>Approve the spec first. Then the agent can draft designs for it.</p>
      </div>
    );
  }
  if (rounds.length === 0) {
    if (design?.skipped || feature.build_started) {
      return (
        <div className={styles.empty}>
          <Icon name="image" size={20} color="var(--tl-muted)" />
          <p>Design was skipped for this feature.</p>
        </div>
      );
    }
    return (
      <div className={styles.panel}>
        <Progress feature={feature} />
        <Start repo={repo} feature={feature} />
      </div>
    );
  }

  return (
    <div className={styles.panel}>
      <div className={styles.toolbar}>
        <Progress feature={feature} />
        <span className={styles.spacer} />
        {rounds.length > 1 && (
          <span className={styles.versions} role="group" aria-label="Rounds">
            {rounds.map((r) => (
              <button key={r.round} className={r.round === current?.round ? styles.versionOn : styles.version} aria-pressed={r.round === current?.round} onClick={() => (setPicked(r.round), setOpen(null))}>
                v{r.round}
              </button>
            ))}
          </span>
        )}
      </div>

      {design?.approved && (
        <div className={styles.approved}>
          <Icon name="check" size={14} />
          <span>
            <strong>{design.approved.title}</strong> is approved.{" "}
            {feature.build_started ? "The build follows it." : "Tell the agent to build it in the chat."}
          </span>
        </div>
      )}

      {open ? (
        <div className={styles.focus}>
          <div className={styles.focusBar}>
            <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={() => setOpen(null)}>
              All options
            </Button>
            <span className={styles.focusTitle}>{open.title}</span>
            <span className={styles.spacer} />
            {!locked && current && (
              <Button kind="primary" icon={<Icon name="check" size={13} />} disabled={approve.isPending} onClick={() => approve.mutate({ round: current.round, key: open.key }, { onSuccess: () => setOpen(null) })}>
                Approve this design
              </Button>
            )}
          </div>
          <DesignFrame repo={repo} id={feature.id} path={open.path} title={open.title} version={feature.updated_ms} large />
        </div>
      ) : (
        current && <Round repo={repo} feature={feature} round={current} onOpen={setOpen} />
      )}
      {current?.brief && !open && <p className={styles.brief2}>{current.brief.startsWith("Imported ") ? "Your own design, added as an image." : `Asked for: “${current.brief}”`}</p>}
      {(approve.error ?? skip.error) && <Notice onDismiss={() => (approve.reset(), skip.reset())}>{(approve.error ?? skip.error)?.message ?? ""}</Notice>}

      <footer className={styles.footer}>
        <span className={styles.saved}>
          <Icon name="check" size={12} /> Saved
        </span>
        <code className={styles.path}>
          threadline/designs/{design?.screen}/v{current?.round}/
        </code>
        <span className={styles.footNote}>Committed with this feature when you ship.</span>
        <span className={styles.spacer} />
        {!locked && !current?.running && (
          <Button kind="ghost" disabled={skip.isPending} onClick={() => skip.mutate(undefined)}>
            Skip design
          </Button>
        )}
      </footer>
      {!locked && !current?.running && !open && <p className={styles.tip}>Open an option to approve it, or describe what to change in the chat for another round.</p>}
    </div>
  );
}
