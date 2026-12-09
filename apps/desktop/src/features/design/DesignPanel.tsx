import { useQuery } from "@tanstack/react-query";
import { call, type DesignRound, type DesignVariant, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { NO_IMAGE, useImportDesign, useApproveDesign, useLiveVariants, useSkipDesign, useStartDesign, useReopenDesign } from "./api";
import { Compare } from "./Compare";
import { References } from "./References";
import styles from "./Design.module.css";
import { DesignFrame } from "./DesignFrame";

const text: Dict<
  | "stepRead" | "stepDraft" | "stepPick" | "stepBuild" | "progress" | "startTitle" | "lead" | "designSystem" | "componentsIn"
  | "noTokens" | "direction" | "optional" | "briefPlaceholder" | "draft3" | "addImage" | "skip" | "hint" | "approved" | "ready"
  | "open" | "covers" | "misses" | "option" | "drafting" | "noDesigns" | "approveSpecFirst" | "skipped" | "rounds"
  | "isApproved" | "buildFollows" | "tellAgent" | "allOptions" | "approveThis" | "ownDesign" | "askedFor" | "saved" | "committed" | "tip"
  | "designAgain" | "designAgainHint" | "uiKit" | "rules"
> = {
  en: {
    stepRead: "Read design system",
    stepDraft: "Draft options",
    stepPick: "Pick one",
    stepBuild: "Build it",
    progress: "Design progress",
    startTitle: "See it before it’s built",
    lead: "The agent drafts 3 different designs for this feature, using your design system. You pick one, or ask for changes, and the build follows it.",
    designSystem: "Design system: ",
    componentsIn: "· components in ",
    noTokens: "No design tokens found. The agent will match your existing screens.",
    direction: "Direction",
    optional: "optional",
    briefPlaceholder: "e.g. Keep it calm. Most people use this on a laptop. Paste a Figma link to follow it.",
    draft3: "Draft 3 designs",
    addImage: "Add an image",
    skip: "Skip design",
    hint: "Already have a mockup? Add a screenshot or a Figma export as an option, then approve it like any other.",
    approved: "Approved",
    ready: "Ready",
    open: "Open {title}",
    covers: "Shows {n} of {total} done-when items",
    misses: " · misses {list}",
    option: "Option {letter}",
    drafting: "Drafting",
    noDesigns: "The agent didn’t write any designs this round. Ask again in the chat, or skip design.",
    approveSpecFirst: "Approve the spec first. Then the agent can draft designs for it.",
    skipped: "Design was skipped for this feature.",
    designAgain: "Design again",
    uiKit: " · UI kit: ",
    rules: "· {n} design rule documents",
    designAgainHint: "Opens the design step again. When you approve a new design, the next build message tells the agent to follow it.",
    rounds: "Rounds",
    isApproved: " is approved.",
    buildFollows: "The build follows it.",
    tellAgent: "Tell the agent to build it in the chat.",
    allOptions: "All options",
    approveThis: "Approve this design",
    ownDesign: "Your own design, added as an image.",
    askedFor: "Asked for: “{brief}”",
    saved: "Saved",
    committed: "Committed with this feature when you ship.",
    tip: "Open an option to approve it, or describe what to change in the chat for another round.",
  },
  ko: {
    stepRead: "디자인 시스템 읽기",
    stepDraft: "시안 그리기",
    stepPick: "하나 고르기",
    stepBuild: "빌드",
    progress: "디자인 진행 상황",
    startTitle: "만들기 전에 먼저 보세요",
    lead: "에이전트가 디자인 시스템으로 이 기능의 디자인 시안을 3개 그려요. 하나를 고르거나 고칠 점을 말하면, 빌드가 그 시안을 따라가요.",
    designSystem: "디자인 시스템: ",
    componentsIn: "· 컴포넌트 위치 ",
    noTokens: "디자인 토큰이 없어요. 에이전트가 지금 화면에 맞춰 그려요.",
    direction: "방향",
    optional: "선택",
    briefPlaceholder: "예: 차분하게. 대부분 노트북에서 써요. Figma 링크를 붙이면 그대로 따라가요.",
    draft3: "시안 3개 그리기",
    addImage: "이미지 추가",
    skip: "디자인 건너뛰기",
    hint: "이미 목업이 있나요? 스크린샷이나 Figma 내보내기를 시안으로 추가하고, 다른 시안처럼 승인하면 돼요.",
    approved: "승인됨",
    ready: "준비됨",
    open: "{title} 열기",
    covers: "완료 조건 {total}개 중 {n}개를 보여줘요",
    misses: " · 빠진 것 {list}",
    option: "시안 {letter}",
    drafting: "그리는 중",
    noDesigns: "이번 회차에 에이전트가 시안을 하나도 못 그렸어요. 채팅에서 다시 요청하거나 디자인을 건너뛰세요.",
    approveSpecFirst: "스펙을 먼저 승인하세요. 그러면 에이전트가 디자인 시안을 그려요.",
    skipped: "이 기능은 디자인을 건너뛰었어요.",
    designAgain: "디자인 다시 하기",
    uiKit: " · UI 키트: ",
    rules: "· 디자인 규칙 문서 {n}개",
    designAgainHint: "디자인 단계를 다시 열어요. 새 시안을 승인하면, 다음 빌드 메시지에서 에이전트가 그 시안을 따르게 해요.",
    rounds: "회차",
    isApproved: " 시안을 승인했어요.",
    buildFollows: "빌드가 이 시안을 따라가요.",
    tellAgent: "채팅에서 에이전트에게 빌드하라고 말하세요.",
    allOptions: "전체 시안",
    approveThis: "이 디자인 승인",
    ownDesign: "직접 추가한 이미지 디자인이에요.",
    askedFor: "요청: “{brief}”",
    saved: "저장됨",
    committed: "출시할 때 이 기능과 함께 커밋돼요.",
    tip: "시안을 열어 승인하거나, 채팅에서 고칠 점을 말하면 한 번 더 그려요.",
  },
};

const STEPS = ["stepRead", "stepDraft", "stepPick", "stepBuild"] as const;

function stepIndex(f: FeatureView): number {
  const design = f.design;
  if (design?.approved) return f.build_started ? 4 : 3;
  const last = design?.rounds[design.rounds.length - 1];
  if (last?.running) return last.variants.length > 0 ? 1 : 0;
  if (last && last.variants.length > 0) return 2;
  return -1;
}

function Progress({ feature }: { feature: FeatureView }) {
  const t = useT(text);
  const at = stepIndex(feature);
  return (
    <ol className={styles.steps} aria-label={t("progress")}>
      {STEPS.map((s, i) => (
        <li key={s} className={i < at ? styles.stepDone : i === at ? styles.stepNow : styles.stepTodo} aria-current={i === at ? "step" : undefined}>
          <span className={styles.stepDot} />
          {t(s)}
        </li>
      ))}
    </ol>
  );
}

function Start({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const [brief, setBrief] = useState("");
  const [references, setReferences] = useState<string[]>([]);
  const start = useStartDesign(repo, feature.id);
  const skip = useSkipDesign(repo, feature.id);
  const importDesign = useImportDesign(repo, feature.id);
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const tokens = setup.data?.design.tokens ?? [];
  return (
    <div className={styles.start}>
      <h2 className={styles.startTitle}>{t("startTitle")}</h2>
      <p className={styles.lead}>{t("lead")}</p>
      <p className={styles.sources}>
        {tokens.length > 0 || (setup.data?.design.libraries.length ?? 0) > 0 ? (
          <>
            {t("designSystem")}
            {tokens.map((tok, i) => (
              <span key={tok}>
                {i > 0 && ", "}
                <code>{tok}</code>
              </span>
            ))}
            {(setup.data?.design.libraries.length ?? 0) > 0 && (
              <>
                {" "}{t("uiKit")}<code>{setup.data?.design.libraries.join(", ")}</code>
              </>
            )}
            {((setup.data?.design.guides.length ?? 0) > 0 || (setup.data?.config.design_guides?.length ?? 0) > 0) && (
              <>
                {" "}{t("rules", { n: (setup.data?.design.guides.length ?? 0) + (setup.data?.config.design_guides?.length ?? 0) })}
              </>
            )}
            {setup.data?.design.components && (
              <>
                {" "}{t("componentsIn")}<code>{setup.data.design.components}</code>
              </>
            )}
          </>
        ) : (
          t("noTokens")
        )}
      </p>
      <label className={styles.label} htmlFor="design-brief">
        {t("direction")} <span className={styles.optional}>{t("optional")}</span>
      </label>
      <textarea
        id="design-brief"
        className={styles.brief}
        rows={3}
        value={brief}
        onChange={(e) => setBrief(e.target.value)}
        placeholder={t("briefPlaceholder")}
      />
      <References repo={repo} feature={feature} value={references} onChange={setReferences} />
      <div className={styles.startActions}>
        <Button kind="primary" icon={<Icon name="agents" size={14} />} disabled={start.isPending} onClick={() => start.mutate({ brief, references })}>
          {t("draft3")}
        </Button>
        <Button disabled={importDesign.isPending} onClick={() => importDesign.mutate(undefined)}>
          {t("addImage")}
        </Button>
        <Button kind="ghost" disabled={skip.isPending} onClick={() => skip.mutate(undefined)}>
          {t("skip")}
        </Button>
      </div>
      <p className={styles.hint}>{t("hint")}</p>
      {(start.error ?? skip.error ?? (importDesign.error?.message !== NO_IMAGE ? importDesign.error : null)) && (
        <Notice onDismiss={() => (start.reset(), skip.reset(), importDesign.reset())}>{(start.error ?? skip.error ?? importDesign.error)?.message ?? ""}</Notice>
      )}
    </div>
  );
}

function Round({ repo, feature, round, onOpen }: { repo: string; feature: FeatureView; round: DesignRound; onOpen: (v: DesignVariant) => void }) {
  const t = useT(text);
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
                <Icon name="check" size={12} /> {t("approved")}
              </span>
            ) : (
              <span className={styles.ready}>{t("ready")}</span>
            )}
          </figcaption>
          <button className={styles.open} onClick={() => onOpen(v)} aria-label={t("open", { title: v.title })}>
            <DesignFrame repo={repo} id={feature.id} path={v.path} title={v.title} version={feature.updated_ms} />
          </button>
          {feature.criteria.length > 0 && v.covers.length > 0 && (
            <p className={styles.covers} title={feature.criteria.map((c, i) => `${v.covers.includes(i + 1) ? "✓" : "–"} ${c}`).join("\n")}>
              {t("covers", { n: v.covers.filter((n) => n >= 1 && n <= feature.criteria.length).length, total: feature.criteria.length })}
              {v.covers.length < feature.criteria.length && (
                <span className={styles.missing}>
                  {t("misses", { list: feature.criteria.filter((_, i) => !v.covers.includes(i + 1)).map((c) => `“${c}”`).join(", ") })}
                </span>
              )}
            </p>
          )}
        </figure>
      ))}
      {Array.from({ length: pending }, (_, i) => (
        <figure key={`p${i}`} className={`${styles.card} ${styles.cardDrafting}`}>
          <figcaption className={styles.cardHead}>
            <span className={styles.cardTitle}>{t("option", { letter: String.fromCharCode(65 + variants.length + i) })}</span>
            <span className={styles.drafting}>
              <span className={styles.pulse} /> {t("drafting")}
            </span>
          </figcaption>
          <div className={styles.placeholder} aria-hidden />
        </figure>
      ))}
      {!round.running && variants.length === 0 && <Notice>{t("noDesigns")}</Notice>}
    </div>
  );
}

export function DesignPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const design = feature.design;
  const rounds = design?.rounds ?? [];
  const [picked, setPicked] = useState<number | null>(null);
  const [open, setOpen] = useState<DesignVariant | null>(null);
  const approve = useApproveDesign(repo, feature.id);
  const skip = useSkipDesign(repo, feature.id);
  const current = rounds.find((r) => r.round === picked) ?? rounds[rounds.length - 1];
  const reopen = useReopenDesign(repo, feature.id);
  const stage = feature.stages.find((s) => s.id === "design")?.status;
  const designOpen = stage === "needs_you" || stage === "failed" || stage === "active";
  const locked = !designOpen;
  const again = (
    <div className={styles.again}>
      <Button icon={<Icon name="image" size={13} />} disabled={reopen.isPending || !!feature.last_run?.running} onClick={() => reopen.mutate(undefined)}>
        {t("designAgain")}
      </Button>
      <span className={styles.againHint}>{t("designAgainHint")}</span>
      {reopen.error && <Notice onDismiss={() => reopen.reset()}>{reopen.error.message}</Notice>}
    </div>
  );

  if (!feature.spec_approved) {
    return (
      <div className={styles.empty}>
        <Icon name="image" size={20} color="var(--tl-muted)" />
        <p>{t("approveSpecFirst")}</p>
      </div>
    );
  }
  if (rounds.length === 0) {
    if (!designOpen) {
      return (
        <div className={styles.empty}>
          <Icon name="image" size={20} color="var(--tl-muted)" />
          <p>{t("skipped")}</p>
          {again}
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
      {locked && again}
      <div className={styles.toolbar}>
        <Progress feature={feature} />
        <span className={styles.spacer} />
        {rounds.length > 1 && (
          <span className={styles.versions} role="group" aria-label={t("rounds")}>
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
            <strong>{design.approved.title}</strong>
            {t("isApproved")} {feature.build_started ? t("buildFollows") : t("tellAgent")}
          </span>
        </div>
      )}
      {design?.approved && feature.build_started && <Compare repo={repo} feature={feature} />}

      {open ? (
        <div className={styles.focus}>
          <div className={styles.focusBar}>
            <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={() => setOpen(null)}>
              {t("allOptions")}
            </Button>
            <span className={styles.focusTitle}>{open.title}</span>
            <span className={styles.spacer} />
            {!locked && current && (
              <Button kind="primary" icon={<Icon name="check" size={13} />} disabled={approve.isPending} onClick={() => approve.mutate({ round: current.round, key: open.key }, { onSuccess: () => setOpen(null) })}>
                {t("approveThis")}
              </Button>
            )}
          </div>
          <DesignFrame repo={repo} id={feature.id} path={open.path} title={open.title} version={feature.updated_ms} large />
        </div>
      ) : (
        current && <Round repo={repo} feature={feature} round={current} onOpen={setOpen} />
      )}
      {current?.brief && !open && <p className={styles.brief2}>{current.brief.startsWith("Imported ") ? t("ownDesign") : t("askedFor", { brief: current.brief })}</p>}
      {(approve.error ?? skip.error) && <Notice onDismiss={() => (approve.reset(), skip.reset())}>{(approve.error ?? skip.error)?.message ?? ""}</Notice>}

      <footer className={styles.footer}>
        <span className={styles.saved}>
          <Icon name="check" size={12} /> {t("saved")}
        </span>
        <code className={styles.path}>
          threadline/designs/{design?.screen}/v{current?.round}/
        </code>
        <span className={styles.footNote}>{t("committed")}</span>
        <span className={styles.spacer} />
        {!locked && !current?.running && (
          <Button kind="ghost" disabled={skip.isPending} onClick={() => skip.mutate(undefined)}>
            {t("skip")}
          </Button>
        )}
      </footer>
      {!locked && !current?.running && !open && <p className={styles.tip}>{t("tip")}</p>}
    </div>
  );
}
