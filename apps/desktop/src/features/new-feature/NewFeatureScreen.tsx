import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { useDraft } from "../../shared/useDraft";
import { BranchFrom, startParams } from "./BranchFrom";
import { IssuePicker } from "./IssuePicker";
import styles from "./NewFeature.module.css";

type Step = "spec" | "design" | "build" | "checks" | "ship";

const copy: Dict<
  | Step | `${Step}Text` | "features" | "newFeature" | "title" | "lead" | "startFrom" | "describe" | "fromIssue" | "label" | "placeholder"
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
    startFrom: "Start from",
    describe: "Describe it",
    fromIssue: "From an issue",
    label: "Describe the feature",
    placeholder: "Let customers pick a reason when they cancel an order\nOps should see which reasons come up most",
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
    startFrom: "시작 방법",
    describe: "직접 설명",
    fromIssue: "이슈에서 시작",
    label: "기능 설명",
    placeholder: "주문을 취소할 때 고객이 이유를 고를 수 있게 해 주세요\n운영팀은 어떤 이유가 많은지 봐야 해요",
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
  const [mode, setMode] = useState<"write" | "issue">(start ?? "write");
  const [from, setFrom] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => input.current?.focus(), []);

  const create = useMutation({
    mutationFn: () => call("feature.create", { repo: repo.path, description: text, ...startParams(from) }),
    onSuccess: (feature) => {
      if (!/^## /m.test(text)) void call("spec.draft", { repo: repo.path, id: feature.id }).then((v) => client.setQueryData(keys.feature(repo.path, feature.id), v), () => undefined);
      clear();
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: feature.id });
    },
  });

  const submit = () => {
    if (text.trim() && !create.isPending) create.mutate();
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("features"), to: { name: "features" } }, { label: t("newFeature") }]} />
      <div className={screenStyles.body}>
        <div className={styles.wrap}>
          <div className={styles.column}>
            <div className={styles.heading}>
              <h1 className={styles.title}>{t("title")}</h1>
              <p className={styles.lead}>{t("lead")}</p>
            </div>
            <div className={styles.startRow}>
            <span className={styles.modes} role="tablist" aria-label={t("startFrom")}>
              <button role="tab" aria-selected={mode === "write"} className={mode === "write" ? styles.modeOn : styles.mode} onClick={() => setMode("write")}>
                {t("describe")}
              </button>
              <button role="tab" aria-selected={mode === "issue"} className={mode === "issue" ? styles.modeOn : styles.mode} onClick={() => setMode("issue")}>
                {t("fromIssue")}
              </button>
            </span>
            <BranchFrom repo={repo.path} value={from} onChange={setFrom} />
            </div>
            {mode === "issue" ? (
              <IssuePicker repo={repo} from={from} />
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
              <div className={styles.actions}>
                <span className={styles.hint}>
                  {text ? t("draftSaved") : ""}
                  <Kbd>⌘</Kbd> <Kbd>Enter</Kbd>
                  {t("toStart")}
                </span>
                <Button kind="primary" icon={<Icon name="send" size={14} />} disabled={!text.trim() || create.isPending} onClick={submit}>
                  {create.isPending ? t("starting") : t("startSpec")}
                </Button>
              </div>
            </div>
            )}
            {create.error && <Notice onDismiss={() => create.reset()}>{create.error.message}</Notice>}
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
          </div>
        </div>
      </div>
    </>
  );
}
