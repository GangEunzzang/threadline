import { useQuery } from "@tanstack/react-query";
import { call, type DesignRound, type DesignVariant, type FeatureView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRecordOnMac } from "../../shared/recordPlace";
import { NO_IMAGE, useImportDesign, useApproveDesign, useSkipDesign, useStartDesign, useReopenDesign } from "./api";
import { Board, BeforeAfter } from "./Board";
import { Canvas } from "./Canvas";
import { Compare } from "./Compare";
import { DesignEditor } from "./editor";
import { References } from "./References";
import { useImageDesign } from "../../shared/imageDesign";
import { RebuildingStrip, SourceCompare, WaitingImage } from "./FromImage";
import { ImageDropRow, useImageIntake, usePasteImage } from "./ImageDrop";
import { imageText } from "./imageText";
import { imageDesignText } from "../../shared/imageDesignText";
import { useDesignSets, usePickSet } from "./sets/api";
import sets from "./sets/Sets.module.css";
import styles from "./Design.module.css";
import { DesignFrame } from "./DesignFrame";

const text: Dict<
  | "stepRead" | "stepDraft" | "stepPick" | "stepBuild" | "progress" | "startTitle" | "lead" | "designSystem" | "componentsIn"
  | "noTokens" | "direction" | "optional" | "briefPlaceholder" | "draft3" | "addImage" | "skip" | "hint" | "approved"
  | "noDesigns" | "approveSpecFirst" | "approveSpecFirstTitle" | "skipped" | "rounds"
  | "isApproved" | "buildFollows" | "tellAgent" | "allOptions" | "approveThis" | "ownDesign" | "askedFor" | "saved" | "committed" | "notCommitted" | "tip"
  | "designAgain" | "designAgainHint" | "uiKit" | "rules" | "board" | "canvas" | "view" | "wider" | "narrower" | "edit" | "editTitle" | "notInCode" | "notInCodeOne" | "reviewEdits"
  | "designSet" | "designSetHint" | "drawnWith" | "nextRoundSet"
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
    noDesigns: "The agent didn’t write any designs this round. Ask again in the chat, or skip design.",
    approveSpecFirst: "Approve the spec first. Then the agent can draft designs for it.",
    approveSpecFirstTitle: "No designs yet",
    skipped: "Design was skipped for this feature.",
    designAgain: "Design again",
    uiKit: " · UI kit: ",
    rules: "· {n} design rule documents",
    designAgainHint: "Opens the design step again. When you approve a new design, the next build message tells the agent to follow it.",
    rounds: "Rounds",
    board: "Side by side",
    canvas: "Canvas",
    view: "View",
    wider: "Wider",
    narrower: "Show chat",
    isApproved: " is approved.",
    buildFollows: "The build follows it.",
    tellAgent: "Tell the agent to build it in the chat.",
    allOptions: "All options",
    approveThis: "Approve this design",
    ownDesign: "Your own design, added as an image.",
    askedFor: "Asked for: “{brief}”",
    saved: "Saved",
    committed: "Committed with this feature when you ship.",
    notCommitted: "Kept in the feature folder and left out of commits.",
    tip: "Pick an option, or describe what to change in the chat for another round.",
    edit: "Edit",
    editTitle: "Change this design by hand: move, resize, retype and restyle its layers",
    notInCode: "{n} hand edits are not in code yet.",
    notInCodeOne: "{n} hand edit is not in code yet.",
    reviewEdits: "Review and send",
    designSet: "Design set",
    designSetHint: "The design system the options are drawn with. A feature starts with the set of the app folder it works in, or the repository's default.",
    drawnWith: "Drawn with {name}.",
    nextRoundSet: "Design set for the next round",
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
    noDesigns: "이번 회차에 에이전트가 시안을 하나도 못 그렸어요. 채팅에서 다시 요청하거나 디자인을 건너뛰세요.",
    approveSpecFirst: "스펙을 먼저 승인하세요. 그러면 에이전트가 디자인 시안을 그려요.",
    approveSpecFirstTitle: "아직 시안이 없어요",
    skipped: "이 기능은 디자인을 건너뛰었어요.",
    designAgain: "디자인 다시 하기",
    uiKit: " · UI 키트: ",
    rules: "· 디자인 규칙 문서 {n}개",
    designAgainHint: "디자인 단계를 다시 열어요. 새 시안을 승인하면, 다음 빌드 메시지에서 에이전트가 그 시안을 따르게 해요.",
    rounds: "회차",
    board: "나란히",
    canvas: "캔버스",
    view: "보기",
    wider: "넓게",
    narrower: "채팅 보기",
    isApproved: " 시안을 승인했어요.",
    buildFollows: "빌드가 이 시안을 따라가요.",
    tellAgent: "채팅에서 에이전트에게 빌드하라고 말하세요.",
    allOptions: "전체 시안",
    approveThis: "이 디자인 승인",
    ownDesign: "직접 추가한 이미지 디자인이에요.",
    askedFor: "요청: “{brief}”",
    saved: "저장됨",
    committed: "출시할 때 이 기능과 함께 커밋돼요.",
    notCommitted: "기능 폴더에만 두고 커밋에는 넣지 않아요.",
    tip: "시안을 고르거나, 채팅에서 고칠 점을 말하면 한 번 더 그려요.",
    edit: "편집",
    editTitle: "이 디자인을 직접 고치기: 레이어 이동·크기·글자·스타일",
    notInCode: "직접 고친 {n}개가 아직 코드에 없어요.",
    notInCodeOne: "직접 고친 {n}개가 아직 코드에 없어요.",
    reviewEdits: "확인하고 보내기",
    designSet: "디자인 세트",
    designSetHint: "시안을 그릴 디자인 시스템. 기능이 고치는 앱 폴더의 세트, 없으면 저장소 기본 세트로 시작해요.",
    drawnWith: "{name} 세트로 그림.",
    nextRoundSet: "다음 회차의 디자인 세트",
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
  const openImage = useImageDesign((s) => s.open);
  const dialogOpen = useImageDesign((s) => s.request !== null);
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const tokens = setup.data?.design.tokens ?? [];
  const designSets = useDesignSets(repo, feature.id);
  const pickSet = usePickSet(repo, feature.id);
  const set = designSets.data?.for_feature ?? undefined;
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
      {(designSets.data?.sets.length ?? 0) > 1 && (
        <span className={sets.selectLabel} title={t("designSetHint")}>
          <span aria-hidden>{t("designSet")}</span>
          <select className={sets.select} aria-label={t("designSet")} value={set ?? ""} disabled={pickSet.isPending} onChange={(e) => pickSet.mutate(e.target.value)}>
            {designSets.data?.sets.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </select>
        </span>
      )}
      <References repo={repo} feature={feature} value={references} onChange={setReferences} />
      <WaitingImage repo={repo} feature={feature} ready />
      <ImageDropRow paste={!dialogOpen} onImage={(image) => openImage({ image, feature: feature.id })} />
      <div className={styles.startActions}>
        <Button kind="primary" icon={<Icon name="agents" size={14} />} disabled={start.isPending || pickSet.isPending} onClick={() => start.mutate({ brief, references, set })}>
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

type Editing = { round: number; key: string; replay?: boolean };

export function DesignPanel({ repo, feature, wide, onWide, onEditing }: { repo: string; feature: FeatureView; wide?: boolean; onWide?: (wide: boolean) => void; onEditing?: (on: boolean) => void }) {
  const t = useT(text);
  const onMac = useRecordOnMac(repo);
  const [view, setView] = useState<"board" | "canvas">("board");
  const [editing, setEditing] = useState<Editing | null>(null);
  const [assembling, setAssembling] = useState(false);
  const designSets = useDesignSets(repo, feature.id);
  const pickSet = usePickSet(repo, feature.id);
  const setName = (id: string | null | undefined) => designSets.data?.sets.find((s) => s.id === id)?.name;
  const wasWide = useRef(false);
  useEffect(() => () => onEditing?.(false), []); // eslint-disable-line react-hooks/exhaustive-deps -- tells the screen once, when the panel goes away
  const edit = (round: number, v: DesignVariant, replay = false) => {
    wasWide.current = !!wide;
    setEditing({ round, key: v.key, replay });
    onEditing?.(true);
    onWide?.(true);
  };
  const stopEditing = () => {
    setEditing(null);
    onEditing?.(false);
    onWide?.(wasWide.current);
  };
  const it = useT(imageText);
  const st = useT(imageDesignText);
  const openImage = useImageDesign((s) => s.open);
  const dialogOpen = useImageDesign((s) => s.request !== null);
  const design = feature.design;
  const rounds = design?.rounds ?? [];
  const pasteHere = feature.spec_approved && rounds.length > 0 && !editing && !dialogOpen && !feature.last_run?.running;
  const pasted = useImageIntake((image) => openImage({ image, feature: feature.id }));
  usePasteImage(pasteHere, pasted.take, it("pasted"));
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
      <div className={styles.panel}>
        <StateCard icon="image" title={t("approveSpecFirstTitle")}>
          {t("approveSpecFirst")}
        </StateCard>
        <WaitingImage repo={repo} feature={feature} ready={false} />
      </div>
    );
  }
  if (rounds.length === 0) {
    if (!designOpen) {
      return (
        <div className={styles.panel}>
          <StateCard
            icon="image"
            title={t("skipped")}
            actions={
              <Button icon={<Icon name="image" size={13} />} disabled={reopen.isPending || !!feature.last_run?.running} onClick={() => reopen.mutate(undefined)}>
                {t("designAgain")}
              </Button>
            }
          >
            {t("designAgainHint")}
          </StateCard>
          {reopen.error && <Notice onDismiss={() => reopen.reset()}>{reopen.error.message}</Notice>}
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

  const editRound = editing ? rounds.find((r) => r.round === editing.round) : undefined;
  const editVariant = editRound?.variants.find((v) => v.key === editing?.key);
  if (editing && editRound && editVariant) return <DesignEditor key={`${editing.round}-${editing.key}`} repo={repo} feature={feature} round={editRound} variant={editVariant} replay={editing.replay} onClose={stopEditing} />;
  const approvedRound = design?.approved ? rounds.find((r) => r.variants.some((v) => v.path === design.approved?.path)) : undefined;
  const notInCode = design?.approved && approvedRound && feature.build_started ? design.edits.filter((e) => e.round === approvedRound.round && e.key === design.approved?.key && !e.sent && e.after_build).length : 0;
  const canEdit = (r: DesignRound | undefined, v: DesignVariant) => !!r && !v.route && !r.running && r.revising !== v.key;

  return (
    <div className={styles.panel}>
      {locked && again}
      <div className={styles.toolbar}>
        <Progress feature={feature} />
        <span className={styles.spacer} />
        <span className={styles.versions} role="tablist" aria-label={t("view")}>
          <button role="tab" aria-selected={view === "board"} className={view === "board" ? styles.versionOn : styles.version} onClick={() => setView("board")}>
            {t("board")}
          </button>
          <button role="tab" aria-selected={view === "canvas"} className={view === "canvas" ? styles.versionOn : styles.version} onClick={() => setView("canvas")}>
            {t("canvas")}
          </button>
        </span>
        {!current?.running && (
          <Button kind="ghost" aria-label={st("fromImage")} title={st("fromImageTitle")} icon={<Icon name="image" size={14} />} disabled={!!feature.last_run?.running} onClick={() => openImage({ feature: feature.id })} />
        )}
        {onWide && (
          <Button kind="ghost" aria-pressed={!!wide} icon={<Icon name={wide ? "comment" : "splitRight"} size={14} />} onClick={() => onWide(!wide)}>
            {wide ? t("narrower") : t("wider")}
          </Button>
        )}
        {!locked && (designSets.data?.sets.length ?? 0) > 1 && (
          <select className={sets.select} aria-label={t("nextRoundSet")} title={t("nextRoundSet")} value={designSets.data?.for_feature ?? ""} disabled={pickSet.isPending || !!current?.running} onChange={(e) => pickSet.mutate(e.target.value)}>
            {designSets.data?.sets.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </select>
        )}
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
          <span className={styles.spacer} />
          {approvedRound && design.approved && canEdit(approvedRound, design.approved) && (
            <Button kind="ghost" title={t("editTitle")} icon={<Icon name="edit" size={13} />} onClick={() => edit(approvedRound.round, design.approved!)}>
              {t("edit")}
            </Button>
          )}
        </div>
      )}
      {notInCode > 0 && approvedRound && design?.approved && (
        <div className={styles.pending} role="status">
          <span className={styles.youDot} aria-hidden />
          <span>{t.plural(notInCode, "notInCodeOne", "notInCode", { n: notInCode })}</span>
          <span className={styles.spacer} />
          <Button onClick={() => edit(approvedRound.round, design.approved!)}>{t("reviewEdits")}</Button>
        </div>
      )}
      {design?.approved && <BeforeAfter repo={repo} feature={feature} />}
      {design?.approved && feature.build_started && <Compare repo={repo} feature={feature} />}

      {pasted.problem && <Notice onDismiss={pasted.clear}>{pasted.problem}</Notice>}
      {current?.source && current.running && <RebuildingStrip repo={repo} feature={feature} round={current} />}
      {current?.source && !current.running && !open && current.variants[0] && (
        <SourceCompare repo={repo} feature={feature} round={current} variant={current.variants[0]} onEdit={canEdit(current, current.variants[0]) ? () => edit(current.round, current.variants[0]!) : undefined} />
      )}
      {open ? (
        <div className={styles.focus}>
          <div className={styles.focusBar}>
            <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={() => setOpen(null)}>
              {t("allOptions")}
            </Button>
            <span className={styles.focusTitle}>{open.title}</span>
            <span className={styles.spacer} />
            {canEdit(current, open) && current && (
              <Button title={t("editTitle")} icon={<Icon name="edit" size={13} />} onClick={() => edit(current.round, open)}>
                {t("edit")}
              </Button>
            )}
            {!locked && current && (
              <Button kind="primary" icon={<Icon name="check" size={13} />} disabled={approve.isPending} onClick={() => approve.mutate({ round: current.round, key: open.key }, { onSuccess: () => setOpen(null) })}>
                {t("approveThis")}
              </Button>
            )}
          </div>
          <DesignFrame repo={repo} id={feature.id} path={open.path} title={open.title} version={feature.updated_ms} large />
        </div>
      ) : (
        current &&
        (!current.running && current.variants.length === 0 ? (
          <Notice>{t("noDesigns")}</Notice>
        ) : (
          view === "board" && !current.running && !assembling ? (
            <Board repo={repo} feature={feature} round={current} locked={locked} onOpen={setOpen} onEdit={(v) => edit(current.round, v)} onReplay={(v) => edit(current.round, v, true)} />
          ) : (
            <Canvas repo={repo} feature={feature} round={current} locked={locked} onOpen={setOpen} onEdit={(v) => edit(current.round, v)} onReplay={(v) => edit(current.round, v, true)} onAssembling={setAssembling} />
          )
        ))
      )}
      {current && !open && !(current.source && current.brief.startsWith("From ") && (designSets.data?.sets.length ?? 0) <= 1) && (current.brief || ((designSets.data?.sets.length ?? 0) > 1 && setName(current.set))) && (
        <p className={styles.brief2}>
          {current.brief && !(current.source && current.brief.startsWith("From ")) ? (current.brief.startsWith("Imported ") ? t("ownDesign") : t("askedFor", { brief: current.brief })) : ""}
          {(designSets.data?.sets.length ?? 0) > 1 && setName(current.set) ? ` ${t("drawnWith", { name: setName(current.set)! })}` : ""}
        </p>
      )}
      {(approve.error ?? skip.error) && <Notice onDismiss={() => (approve.reset(), skip.reset())}>{(approve.error ?? skip.error)?.message ?? ""}</Notice>}

      <footer className={styles.footer}>
        <span className={styles.saved}>
          <Icon name="check" size={12} /> {t("saved")}
        </span>
        <code className={styles.path}>
          threadline/designs/{design?.screen}/v{current?.round}/
        </code>
        <span className={styles.footNote}>{t(onMac ? "notCommitted" : "committed")}</span>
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
