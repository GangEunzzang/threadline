import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { LinkStart, pastedLink } from "../../entities/link";
import { usePendingLink } from "../../shared/pendingLink";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { homeRelative } from "../../shared/pathText";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { Page, PageTitle, Path, Segmented } from "../../shared/ui";
import { useDraft } from "../../shared/useDraft";
import { BranchFrom, startParams } from "./BranchFrom";
import { IssuePicker } from "./IssuePicker";
import { RepoPicker } from "./RepoPicker";
import { useRepoChoice } from "./repoChoice";
import { PartialCheckout, usePartialChoice } from "./PartialCheckout";
import styles from "./NewFeature.module.css";

type Step = "spec" | "design" | "build" | "checks" | "ship";

const copy: Dict<
  | "titleIssue" | "leadIssue" | "titleQuick" | "leadQuick" | "titleWorktree" | "leadWorktree"
  | Step | `${Step}Text` | "features" | "newFeature" | "title" | "lead" | "startFrom" | "describe" | "fromIssue" | "label" | "placeholder"
  | "copyCheckout" | "external" | "managed" | "copyHint" | "dirty" | "loadingTrees" | "criterion" | "defaultAgent" | "quick" | "worktree" | "startTask" | "existing" | "noWorktrees" | "isolated" | "startFailed" | "agent"
  | "draftSaved" | "toStart" | "starting" | "startSpec" | "how" | "agentDoes" | "youDecide"
> = {
  en: {
    spec: "Spec",
    specText: "You describe it. The agent asks about gaps, then you approve.",
    design: "Design",
    designText: "The agent drafts three options. Pick one, or skip.",
    build: "Build",
    buildText: "The agent codes on its own branch while you chat.",
    checks: "Checks",
    checksText: "Run your tests, or have the agent check each done-when item.",
    ship: "Ship",
    shipText: "Merge it, or open a pull request.",
    features: "Features",
    newFeature: "New feature",
    title: "What do you want to build?",
    lead: "Describe it like you would to a teammate. The first line becomes the title.",
    titleIssue: "Which issue do you start from?",
    leadIssue: "The issue becomes the spec, and the feature stays linked to it.",
    titleQuick: "What should the agent do right away?",
    leadQuick: "A small job with no spec step: the agent starts at once in a folder of its own.",
    titleWorktree: "Which work folder do you open?",
    leadWorktree: "Carry on in a feature folder, or copy a Git work folder into a new feature.",
    startFrom: "Start from",
    describe: "Describe it",
    fromIssue: "From an issue",
    quick: "Quick task",
    worktree: "Existing worktree",
    startTask: "Start task",
    existing: "Open worktree",
    noWorktrees: "No feature worktrees in this repository yet.",
    isolated: "Starts the agent in a new worktree. Your current checkout stays open.",
    startFailed: "The task was created, but the agent didn’t start: {error}",
    agent: "Agent",
    defaultAgent: "Repository default",
    criterion: "Done when (optional)",
    copyCheckout: "Copy and start task",
    external: "Git checkouts",
    managed: "Threadline worktrees",
    dirty: "Has local changes",
    copyHint: "Copies the branch and its local changes into a new worktree.",
    loadingTrees: "Loading worktrees…",
    label: "Describe the feature",
    placeholder: "What should change, in a line\nWho needs it and why, and anything that must stay as it is",
    draftSaved: "Draft saved · ",
    toStart: " to start",
    starting: "Starting…",
    startSpec: "Start spec",
    how: "How a feature moves",
    agentDoes: "Agent does it",
    youDecide: "You decide",
  },
  ko: {
    spec: "스펙",
    specText: "내가 설명하면 에이전트가 빠진 부분을 묻고, 내가 승인해요.",
    design: "디자인",
    designText: "에이전트가 디자인 시안 3개를 그려요. 하나를 고르거나 건너뛰어요.",
    build: "빌드",
    buildText: "채팅하는 동안 에이전트가 자기 브랜치에서 코드를 짜요.",
    checks: "점검",
    checksText: "테스트를 실행하거나, 에이전트에게 완료 조건을 하나씩 확인하게 해요.",
    ship: "출시",
    shipText: "병합하거나 PR을 열어요.",
    features: "기능",
    newFeature: "새 기능",
    title: "무엇을 만들고 싶나요?",
    lead: "동료에게 말하듯 설명해 주세요. 첫 줄이 제목이 돼요.",
    titleIssue: "어느 이슈에서 시작할까요?",
    leadIssue: "이슈가 스펙이 되고, 기능은 그 이슈에 연결돼요.",
    titleQuick: "에이전트에게 바로 무엇을 시킬까요?",
    leadQuick: "스펙 단계 없이 하는 작은 작업이에요. 에이전트가 새 작업 폴더에서 바로 시작해요.",
    titleWorktree: "어느 작업 폴더를 열까요?",
    leadWorktree: "기능 작업 폴더에서 이어 가거나, Git 작업 폴더를 새 기능으로 복사해요.",
    startFrom: "시작 방법",
    describe: "직접 설명",
    fromIssue: "이슈에서 시작",
    quick: "빠른 작업",
    worktree: "기존 작업 폴더",
    startTask: "작업 시작",
    existing: "작업 폴더 열기",
    noWorktrees: "이 저장소에 아직 열 수 있는 기능 작업 폴더가 없어요.",
    isolated: "새 작업 폴더에서 에이전트를 실행해요. 현재 체크아웃은 그대로 열려 있어요.",
    startFailed: "작업은 만들었지만 에이전트를 시작하지 못했어요: {error}",
    agent: "에이전트",
    defaultAgent: "저장소 기본값",
    criterion: "완료 기준 (선택)",
    copyCheckout: "복사해서 작업 시작",
    external: "Git 작업 폴더",
    managed: "Threadline 작업 폴더",
    dirty: "로컬 변경 있음",
    copyHint: "브랜치와 로컬 변경을 새 작업 폴더에 복사해요.",
    loadingTrees: "작업 폴더 불러오는 중…",
    label: "기능 설명",
    placeholder: "무엇이 어떻게 바뀌면 좋을지 한 줄로 적어 주세요\n누가 왜 필요한지, 그대로 두어야 할 것도 적어 주세요",
    draftSaved: "초안 저장됨 · ",
    toStart: "로 시작",
    starting: "시작하는 중…",
    startSpec: "스펙 시작",
    how: "기능이 진행되는 순서",
    agentDoes: "에이전트가 해요",
    youDecide: "내가 정해요",
  },
};

const STEPS: { name: Step; agent: boolean }[] = [
  { name: "spec", agent: false },
  { name: "design", agent: true },
  { name: "build", agent: true },
  { name: "checks", agent: false },
  { name: "ship", agent: false },
];

export function NewFeatureScreen({ repo, from: start }: { repo: RepoInfo; from?: "issue" }) {
  const t = useT(copy);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const [text, setText, clear] = useDraft(`new:${repo.path}`);
  const [mode, setMode] = useState<"write" | "issue" | "quick" | "worktree">(start ?? "write");
  const [from, setFrom] = useState("");
  const [criterion, setCriterion] = useState("");
  const [agent, setAgent] = useState("");
  const [picked, setPicked] = useState<FeatureId | "">("");
  const [created, setCreated] = useState<FeatureId | null>(null);
  const [only, setOnly] = usePartialChoice();
  const choice = useRepoChoice(repo.path);
  const repos = choice.picks.length ? { repos: choice.picks } : {};
  const worktrees = useQuery({
    queryKey: ["worktrees", repo.path],
    queryFn: () => call("worktrees.list", { repo: repo.path }),
    staleTime: 0,
    enabled: mode === "worktree",
  });
  const checkouts = useQuery({
    queryKey: ["checkouts", repo.path],
    queryFn: () => call("worktrees.checkouts", { repo: repo.path }),
    staleTime: 0,
    enabled: mode === "worktree",
  });
  const agents = useQuery({
    queryKey: keys.agents,
    queryFn: () => call("agents.detect"),
    staleTime: 300_000,
    enabled: mode === "quick",
  });
  const available = worktrees.data?.filter((tree) => tree.exists) ?? [];
  const external = checkouts.data ?? [];
  const copied = external.find((tree) => tree.path === picked) ?? (!picked && !available.length ? external[0] : undefined);
  const selected = copied ? undefined : available.find((tree) => tree.feature === picked) ?? available[0];
  const quick = mode === "quick" || (mode === "worktree" && !!copied);
  const input = useRef<HTMLTextAreaElement>(null);
  const linked = mode === "write" && !created && pastedLink(text);

  useEffect(() => input.current?.focus(), []);
  const link = usePendingLink((s) => s.link);
  useEffect(() => {
    if (!link) return;
    setText(link);
    usePendingLink.getState().clear();
  }, [link, setText]);

  const create = useMutation({
    mutationFn: async () => {
      const description = quick && criterion.trim() && !/^## /m.test(text)
        ? `${text.trim()}\n\n## Done when\n- ${criterion.trim()}`
        : text;
      const feature = created
        ? await call("feature.get", { repo: repo.path, id: created })
        : copied && mode === "worktree"
          ? await call("worktrees.copy", { repo: repo.path, path: copied.path, description })
          : await call("feature.create", { repo: repo.path, description, ...startParams(from), ...(only?.length ? { only } : {}), ...repos });
      setCreated(feature.id);
      client.setQueryData(keys.feature(repo.path, feature.id), feature);
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      if (quick) {
        if (feature.last_run) return feature;
        await call("spec.approve", { repo: repo.path, id: feature.id });
        return call("message.send", { repo: repo.path, id: feature.id, text: text.trim(), agent: agent || null, allow_commands: null, attachments: [] });
      }
      if (!/^## /m.test(text)) {
        void call("spec.draft", { repo: repo.path, id: feature.id }).then((view) => client.setQueryData(keys.feature(repo.path, feature.id), view), () => undefined);
      }
      return feature;
    },
    onSuccess: (feature) => {
      client.setQueryData(keys.feature(repo.path, feature.id), feature);
      clear();
      go({ name: "feature", id: feature.id });
    },
  });

  const switchMode = (next: typeof mode) => {
    if (!created && !create.isPending) setMode(next);
  };

  const partialEmpty = only !== null && only.length === 0;
  const submit = () => {
    if (text.trim() && !create.isPending && !partialEmpty) create.mutate();
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("features"), to: { name: "features" } }, { label: t("newFeature") }]} />
      <div className={screenStyles.body}>
        <Page width="narrow">
            <PageTitle
              title={t(mode === "issue" ? "titleIssue" : mode === "quick" ? "titleQuick" : mode === "worktree" ? "titleWorktree" : "title")}
              sub={t(mode === "issue" ? "leadIssue" : mode === "quick" ? "leadQuick" : mode === "worktree" ? "leadWorktree" : "lead")}
            />
            <div className={styles.startRow}>
              <Segmented
                label={t("startFrom")}
                value={mode}
                onChange={switchMode}
                options={[
                  { value: "write", label: t("describe") },
                  { value: "issue", label: t("fromIssue") },
                  { value: "quick", label: t("quick") },
                  { value: "worktree", label: t("worktree") },
                ]}
              />
              {mode !== "worktree" && !created && choice.members.length === 0 && <BranchFrom repo={repo.path} value={from} onChange={setFrom} />}
            </div>
            {mode === "issue" && <RepoPicker repo={repo} choice={choice} from={from} onFrom={setFrom} disabled={false} />}
            {mode === "worktree" ? (
              <div className={styles.box}>
                <div className={styles.startRow}>
                  <select className={styles.branchSelect} aria-label={t("worktree")} value={copied?.path ?? selected?.feature ?? ""} onChange={(e) => setPicked(e.target.value)} disabled={create.isPending || !!created}>
                    {!copied && !selected && <option value="">{worktrees.isPending || checkouts.isPending ? t("loadingTrees") : t("noWorktrees")}</option>}
                    {available.length > 0 && (
                      <optgroup label={t("managed")}>
                        {available.map((tree) => <option key={tree.feature} value={tree.feature}>{tree.feature} · {tree.title} · {tree.branch}</option>)}
                      </optgroup>
                    )}
                    {external.length > 0 && (
                      <optgroup label={t("external")}>
                        {external.map((tree) => <option key={tree.path} value={tree.path}>{tree.branch} · {homeRelative(tree.path)}</option>)}
                      </optgroup>
                    )}
                  </select>
                  {selected && <Button onClick={() => go({ name: "feature", id: selected.feature })}>{t("existing")}</Button>}
                </div>
                {worktrees.error && <Notice>{worktrees.error.message}</Notice>}
                {checkouts.error && <Notice>{checkouts.error.message}</Notice>}
                {(copied || selected) && <Path value={(copied || selected)?.path ?? ""} />}
                {copied && (
                  <>
                    <p className={styles.branchNote}>{copied.dirty && <strong>{t("dirty")} · </strong>}{t("copyHint")}</p>
                    <label htmlFor="checkout-idea" className="tl-sr-only">{t("label")}</label>
                    <textarea id="checkout-idea" className={styles.input} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("placeholder")} />
                    <div className={styles.actions}>
                      <Button disabled={!text.trim() || create.isPending} onClick={submit}>
                        {create.isPending ? t("starting") : t("copyCheckout")}
                      </Button>
                    </div>
                  </>
                )}
              </div>
            ) : mode === "issue" ? (
              <IssuePicker repo={repo} from={from} repos={choice.picks} />
            ) : (
              <div className={styles.box}>
                <label htmlFor="idea" className="tl-sr-only">
                  {t("label")}
                </label>
                <textarea
                  id="idea"
                  ref={input}
                  className={styles.input}
                  value={text}
                  placeholder={t("placeholder")}
                  onChange={(e) => setText(e.target.value)}
                  onKeyDown={(e) => {
                    if (isSendKey(e) && (e.metaKey || e.ctrlKey)) {
                      e.preventDefault();
                      submit();
                    }
                  }}
                />
                {mode === "quick" && (
                  <>
                    {!/^## /m.test(text) && !created && (
                      <input className={styles.criterion} value={criterion} onChange={(e) => setCriterion(e.target.value)}
                        aria-label={t("criterion")} placeholder={t("criterion")} />
                    )}
                    <div className={styles.startRow}>
                      <span className={styles.branchNote}>{t("isolated")}</span>
                      <label className={styles.branch}>
                        {t("agent")}
                        <select className={styles.branchSelect} value={agent} onChange={(e) => setAgent(e.target.value)}>
                          <option value="">{t("defaultAgent")}</option>
                          {agents.data?.filter((item) => item.installed).map((item) => <option key={item.agent} value={item.agent}>{item.label}</option>)}
                        </select>
                      </label>
                    </div>
                  </>
                )}
                {!created && <RepoPicker repo={repo} choice={choice} from={from} onFrom={setFrom} disabled={create.isPending} inset />}
                {!created && <PartialCheckout repo={repo.path} value={only} onChange={setOnly} disabled={create.isPending} />}
                <div className={styles.actions}>
                  <span className={styles.hint}>
                    {text ? t("draftSaved") : ""}
                    <Kbd>⌘</Kbd> <Kbd>Enter</Kbd>
                    {t("toStart")}
                  </span>
                  <Button kind={linked ? "secondary" : "primary"} icon={<Icon name="send" size={14} />} disabled={!text.trim() || create.isPending || partialEmpty} onClick={submit}>
                    {create.isPending ? t("starting") : t(mode === "quick" ? "startTask" : "startSpec")}
                  </Button>
                </div>
              </div>
            )}
            {linked && <LinkStart repo={repo.path} link={text} onStarted={clear} />}
            {create.error && <Notice onDismiss={() => create.reset()}>{created ? t("startFailed", { error: create.error.message }) : create.error.message}</Notice>}
            {create.error && created && <Button kind="ghost" onClick={() => go({ name: "feature", id: created })}>{t("existing")}</Button>}
            {(mode === "write" || mode === "issue") && (
              <ol className={styles.steps} aria-label={t("how")}>
                {STEPS.map((s, i) => (
                  <li key={s.name} className={styles.step}>
                    <span className={`${styles.num} ${s.agent ? styles.numAgent : styles.numYou}`}>
                      {i + 1}
                    </span>
                    <span className={styles.stepName}>{t(s.name)}</span>
                    <span className={styles.stepText}>{t(`${s.name}Text`)}</span>
                    <span className={`${styles.who} ${s.agent ? styles.whoAgent : styles.whoYou}`}>
                      {s.agent ? t("agentDoes") : t("youDecide")}
                    </span>
                  </li>
                ))}
              </ol>
            )}
        </Page>
      </div>
    </>
  );
}
