import { useQuery } from "@tanstack/react-query";
import { call, type Detection, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState, type ClipboardEvent, type KeyboardEvent } from "react";
import { elementLabel, fileLabel, refShots, refTarget, useComposerRefs, withRefs } from "../../shared/composerRefs";
import { useT, type Dict } from "../../shared/i18n";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { usePromptInsert, useRepoPrompts, type SavedPrompt } from "../../shared/savedPrompts";
import { nextAccount, useAccounts } from "../../entities/account";
import { LimitsChip, useUsage } from "../../entities/usage";
import { AccountPicker } from "./AccountPicker";
import { useDraft } from "../../shared/useDraft";
import { keys } from "../../shared/queryKeys";
import { isVoiceKey, spliceDictation } from "../../shared/voice";
import { DictationBar, useDictation, VoiceButton } from "./Dictation";
import {
  useAsk,
  useCancelQueued,
  useEditQueued,
  useMentionFiles,
  useModels,
  useReorderQueued,
  useSavePaste,
  useSend,
  useSendQueued,
  useSetDefaultModel,
  useStop,
  useThread,
} from "./api";
import { useSessionPanel } from "./panel";
import { earlierPrompts, recallStep, replaceTrigger, triggerAt, type Recall, type Trigger } from "./composerText";
import { currentChoice, optionsFor, useModelPick } from "./modelPick";
import { ContextGauge, ModelPicker } from "./ModelPicker";
import { PromptCacheTimer } from "./PromptCacheTimer";
import { QueuePanel } from "./QueuePanel";
import { agentLabel } from "./timeline";
import chat from "./Chat.module.css";
import styles from "./Composer.module.css";
import { usePopover } from "./usePopover";

const text: Dict<
  | "hintLive" | "hintQueue" | "hintReading" | "hintAsk" | "phAsk" | "askLabel" | "hintNewRound" | "hintSkipDesign" | "hintContinue" | "hintNew"
  | "attached" | "remove" | "messageAgent" | "phDesign" | "phChange" | "phFirst" | "attachFiles" | "attachFilesTitle"
  | "stop" | "send" | "hintTarget" | "refs" | "optionRef" | "phTarget" | "phElement" | "pasted" | "saving"
  | "files" | "loadingFiles" | "filesFailed" | "noFiles" | "prompts" | "noPrompts" | "noPromptsMatch" | "promptsTitle" | "savePrompt" | "saved"
  | "removePrompt" | "promptsEmpty" | "suggestions" | "loadingPrompts"
> = {
  en: {
    hintLive: "Goes to {agent} now",
    hintQueue: "Sends when {agent} finishes",
    hintReading: "{agent} is reading the spec.",
    hintAsk: "Answers only. No file changes.",
    phAsk: "Ask the agent about the spec…",
    askLabel: "Ask about the spec",
    hintNewRound: "Starts a new design round",
    hintSkipDesign: "Skips design and builds",
    hintContinue: "Continues on this feature’s branch",
    hintNew: "Starts a new branch and folder for this feature",
    attached: "Attached files",
    remove: "Remove {name}",
    messageAgent: "Message the agent",
    phDesign: "Describe what to change in the designs…",
    phChange: "Tell the agent what to change… @ for files, / for prompts",
    phFirst: "What should the agent build first? @ for files, / for prompts",
    attachFiles: "Attach files",
    attachFilesTitle: "Attach files, paste an image, or drop them here",
    stop: "Stop",
    send: "Send (Enter)",
    hintTarget: "Revises option {key} only",
    refs: "What this message is about",
    optionRef: "Option {key}",
    phTarget: "What should change in option {key}?",
    phElement: "What about this element?",
    pasted: "Pasted image",
    saving: "Saving the pasted image…",
    files: "Files",
    loadingFiles: "Loading files…",
    filesFailed: "Couldn't list the files.",
    noFiles: "No matching files",
    prompts: "Saved prompts",
    noPrompts: "No saved prompts yet. Save one from the bookmark button.",
    noPromptsMatch: "No saved prompt matches “{query}”.",
    promptsTitle: "Saved prompts (/)",
    savePrompt: "Save this message as a prompt",
    saved: "Saved",
    removePrompt: "Remove {name}",
    promptsEmpty: "No saved prompts yet.",
    loadingPrompts: "Loading prompts…",
    suggestions: "Suggestions",
  },
  ko: {
    hintLive: "{agent}에게 바로 전달돼요",
    hintQueue: "{agent}이(가) 끝나면 보내요",
    hintReading: "{agent}이(가) 스펙을 읽고 있어요.",
    hintAsk: "답만 해요. 파일은 고치지 않아요.",
    phAsk: "스펙에 대해 에이전트에게 물어보세요…",
    askLabel: "스펙 질문",
    hintNewRound: "새 디자인 회차를 시작해요",
    hintSkipDesign: "디자인을 건너뛰고 빌드해요",
    hintContinue: "이 기능의 브랜치에서 이어서 작업해요",
    hintNew: "이 기능의 새 브랜치와 기능 폴더를 만들어요",
    attached: "첨부한 파일",
    remove: "{name} 빼기",
    messageAgent: "에이전트에게 메시지 보내기",
    phDesign: "디자인 시안에서 바꿀 점을 적어 주세요…",
    phChange: "에이전트에게 바꿀 점을 알려 주세요… @ 파일, / 저장한 프롬프트",
    phFirst: "에이전트가 먼저 무엇을 만들까요? @ 파일, / 저장한 프롬프트",
    attachFiles: "파일 첨부",
    attachFilesTitle: "파일을 첨부하거나, 이미지를 붙여넣거나, 여기에 끌어다 놓으세요",
    stop: "중지",
    send: "보내기 (Enter)",
    hintTarget: "시안 {key}만 고쳐요",
    refs: "이 메시지가 가리키는 것",
    optionRef: "시안 {key}",
    phTarget: "시안 {key}에서 무엇을 바꿀까요?",
    phElement: "이 요소에 대해 무엇을 할까요?",
    pasted: "붙여넣은 이미지",
    saving: "붙여넣은 이미지 저장 중…",
    files: "파일",
    loadingFiles: "파일 불러오는 중…",
    filesFailed: "파일 목록 불러오기 실패",
    noFiles: "맞는 파일이 없어요",
    prompts: "저장한 프롬프트",
    noPrompts: "저장한 프롬프트 없음 · 책갈피 버튼으로 저장",
    noPromptsMatch: "“{query}”에 맞는 프롬프트가 없어요",
    promptsTitle: "저장한 프롬프트 (/)",
    savePrompt: "이 메시지를 프롬프트로 저장",
    saved: "저장함",
    removePrompt: "{name} 삭제",
    promptsEmpty: "저장한 프롬프트가 없어요",
    loadingPrompts: "프롬프트 불러오는 중…",
    suggestions: "추천",
  },
};

const PASTE_DIR = "/.threadline/attachments/";

function toPngBase64(file: File): Promise<string> {
  return createImageBitmap(file).then(
    (bitmap) =>
      new Promise((resolve, reject) => {
        const canvas = document.createElement("canvas");
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        canvas.getContext("2d")?.drawImage(bitmap, 0, 0);
        canvas.toBlob((blob) => {
          if (!blob) return reject(new Error("png"));
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
          reader.onerror = () => reject(new Error("read"));
          reader.readAsDataURL(blob);
        }, "image/png");
      }),
  );
}

function PromptsMenu({
  prompts,
  loading,
  busy,
  draft,
  onPick,
  onSave,
  onRemove,
}: {
  prompts: SavedPrompt[];
  loading: boolean;
  busy: boolean;
  draft: string;
  onPick: (p: SavedPrompt) => void;
  onSave: () => void;
  onRemove: (p: SavedPrompt) => void;
}) {
  const t = useT(text);
  const { open: popOpen, setOpen, root: popRoot, button: popButton } = usePopover<HTMLDivElement>();
  const saved = !!draft.trim() && prompts.some((p) => p.text === draft.trim());
  return (
    <div className={styles.popRoot} ref={popRoot}>
      <button ref={popButton} type="button" className={chat.attach} aria-haspopup="dialog" aria-expanded={popOpen} aria-label={t("prompts")} title={t("promptsTitle")} onClick={() => setOpen(!popOpen)}>
        <Icon name="bookmark" size={13} />
      </button>
      {popOpen && (
        <div className={`${styles.menu} ${styles.menuStart}`} role="dialog" aria-label={t("prompts")}>
          <span className={styles.groupTitle}>{t("prompts")}</span>
          {loading ? (
            <p className={styles.menuNote}>{t("loadingPrompts")}</p>
          ) : prompts.length === 0 ? (
            <p className={styles.menuNote}>{t("promptsEmpty")}</p>
          ) : (
            <ul className={styles.promptList}>
              {prompts.map((p) => (
                <li key={p.id} className={styles.promptRow}>
                  <button
                    type="button"
                    className={styles.promptPick}
                    title={p.text}
                    onClick={() => {
                      onPick(p);
                      setOpen(false);
                    }}
                  >
                    {p.name}
                  </button>
                  <button type="button" className={styles.iconButton} aria-label={t("removePrompt", { name: p.name })} disabled={busy} onClick={() => onRemove(p)}>
                    <Icon name="x" size={11} />
                  </button>
                </li>
              ))}
            </ul>
          )}
          <div className={styles.menuFoot}>
            {saved ? (
              <span className={styles.menuNote}>
                <Icon name="check" size={11} /> {t("saved")}
              </span>
            ) : (
              <button type="button" className={styles.linkButton} disabled={!draft.trim() || busy} onClick={onSave}>
                <Icon name="plus" size={11} /> {t("savePrompt")}
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

type Suggestion = { key: string; label: string; detail?: string; insert: string };

export function Composer({
  repo,
  feature,
  agents,
  files,
  setFiles,
  commands,
  onPickFiles,
  onSent,
}: {
  repo: string;
  feature: FeatureView;
  agents: Detection[];
  files: string[];
  setFiles: (files: string[]) => void;
  commands: { on: boolean; set: (on: boolean) => void };
  onPickFiles: () => void;
  onSent: () => void;
}) {
  const t = useT(text);
  const thread = useThread(repo, feature.id);
  const running = !!feature.last_run?.running;
  const send = useSend(repo, feature.id);
  const ask = useAsk(repo, feature.id);
  const cancel = useCancelQueued(repo, feature.id);
  const editQueued = useEditQueued(repo, feature.id);
  const reorder = useReorderQueued(repo, feature.id);
  const sendQueued = useSendQueued(repo, feature.id);
  const stop = useStop(repo, feature.id);
  const paste = useSavePaste(repo, feature.id);
  const models = useModels(repo);
  const setDefault = useSetDefaultModel(repo);
  const saved = useRepoPrompts(repo);
  const error = send.error ?? ask.error ?? cancel.error ?? sendQueued.error ?? editQueued.error ?? reorder.error ?? paste.error ?? setDefault.error ?? saved.error;
  const asking = !feature.spec_approved;
  const runPurpose = feature.last_run?.purpose;
  const readingSpec = running && (runPurpose === "spec_review" || runPurpose === "spec_ask");
  const runAgent = agentLabel(feature.last_run?.agent ?? "claude_code");
  const [draft, setDraft, clearDraft] = useDraft(`chat:${repo}:${feature.id}`);
  const latest = useRef(draft);
  useLayoutEffect(() => {
    latest.current = draft;
  }, [draft]);
  const clearSent = (sent: string) => {
    if (latest.current.trim() === sent) clearDraft();
  };
  const installed = agents.filter((a) => a.installed);
  const allowCommands = commands.on;
  const usage = useUsage();
  const accounts = useAccounts();
  const input = useRef<HTMLTextAreaElement>(null);
  const refs = useComposerRefs((s) => s.byFeature[feature.id]) ?? [];
  const removeRef = useComposerRefs((s) => s.remove);
  const clearRefs = useComposerRefs((s) => s.clear);
  const shownRefs = asking ? refs.filter((r) => r.kind === "file") : refs;
  const target = refTarget(refs);
  const refill = useSessionPanel((s) => s.refill[feature.id]);
  const setRefill = useSessionPanel((s) => s.setRefill);
  useEffect(() => {
    if (refill === undefined) return;
    setDraft(refill);
    setRefill(feature.id, undefined);
    input.current?.focus();
  }, [refill, feature.id, setDraft, setRefill]);
  const prompts = saved.list;
  const pending = usePromptInsert((s) => s.pending);
  const takePending = usePromptInsert((s) => s.take);
  const pick = useModelPick((s) => s.byFeature[feature.id]);
  const setPick = useModelPick((s) => s.set);
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const configured = installed.find((a) => a.agent === setup.data?.config.agent)?.agent;
  const agent = pick?.agent ?? feature.last_run?.agent ?? configured ?? installed[0]?.agent ?? "claude_code";
  const setAgent = (next: string) => setPick(feature.id, { agent: next, choice: currentChoice(next, undefined, feature.last_run, models.data?.defaults ?? {}) });
  const agentModels = models.data?.agents.find((a) => a.agent === agent);
  const choice = currentChoice(agent, pick, feature.last_run, models.data?.defaults ?? {});
  const [caret, setCaret] = useState(0);
  const [dismissed, setDismissed] = useState<number | null>(null);
  const [active, setActive] = useState(0);
  const recall = useRef<Recall>({ index: null, stash: "" });
  const nextCaret = useRef<number | null>(null);

  const found = triggerAt(draft, caret);
  const trigger: Trigger | null = !asking && found && found.start !== dismissed ? found : null;
  const fileList = useMentionFiles(repo, feature.id, trigger?.kind === "@" ? trigger.query : "", trigger?.kind === "@");
  const suggestions: Suggestion[] = !trigger
    ? []
    : trigger.kind === "@"
      ? (fileList.data ?? []).map(({ path: f }) => ({ key: f, label: f.split("/").pop() ?? f, detail: f.includes("/") ? f : undefined, insert: `@${f}` }))
      : prompts
          .filter((p) => !trigger.query || `${p.name}\n${p.text}`.toLowerCase().includes(trigger.query.toLowerCase()))
          .slice(0, 8)
          .map((p) => ({ key: p.id, label: p.name, insert: p.text }));
  const activeIndex = Math.min(active, Math.max(0, suggestions.length - 1));

  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [draft]);

  useLayoutEffect(() => {
    const el = input.current;
    if (el && nextCaret.current !== null) {
      el.focus();
      el.setSelectionRange(nextCaret.current, nextCaret.current);
      setCaret(nextCaret.current);
      nextCaret.current = null;
    }
  }, [draft]);

  const put = (value: string, at: number) => {
    nextCaret.current = at;
    setDraft(value);
    if (value === draft) {
      input.current?.focus();
      input.current?.setSelectionRange(at, at);
      setCaret(at);
      nextCaret.current = null;
    }
  };

  const insertText = (insert: string) => {
    const el = input.current;
    const from = el?.selectionStart ?? draft.length;
    const to = el?.selectionEnd ?? draft.length;
    put(draft.slice(0, from) + insert + draft.slice(to), from + insert.length);
  };


  const sendDictated = useRef(false);
  const dictation = useDictation((words, send) => {
    const el = input.current;
    const from = el?.selectionStart ?? draft.length;
    const to = el?.selectionEnd ?? draft.length;
    const next = spliceDictation(draft.slice(0, from), words, draft.slice(to));
    sendDictated.current = send && !!words.trim();
    put(next.text, next.caret);
  });
  const choose = (s: Suggestion | undefined) => {
    if (!s || !trigger) return;
    const next = replaceTrigger(draft, trigger, s.insert);
    put(next.text, next.caret);
    setActive(0);
  };

  const submit = (text = draft) => {
    const message = text.trim();
    if (!message || readingSpec || send.isPending || ask.isPending) return;
    recall.current = { index: null, stash: "" };
    if (asking) {
      ask.mutate(withRefs(message, shownRefs), {
        onSuccess: () => {
          clearSent(message);
          shownRefs.forEach((r) => removeRef(feature.id, r.id));
          onSent();
        },
      });
      return;
    }
    send.mutate(
      { text: withRefs(message, refs), agent, allowCommands, attachments: [...files, ...refShots(refs)], target, model: choice },
      {
        onSuccess: () => {
          clearSent(message);
          setFiles([]);
          clearRefs(feature.id);
          onSent();
        },
      },
    );
  };

  useEffect(() => {
    if (pending?.feature !== feature.id) return;
    const next = takePending(feature.id);
    if (!next) return;
    if (next.send && !draft.trim()) submit(next.text);
    else insertText(next.text);
  });
  useEffect(() => {
    if (!sendDictated.current) return;
    sendDictated.current = false;
    submit();
  });

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    if (isVoiceKey(e)) {
      e.preventDefault();
      if (!e.repeat) dictation.press();
      return;
    }
    if (e.key === "Escape" && dictation.active) {
      e.preventDefault();
      e.stopPropagation();
      dictation.cancel();
      return;
    }
    if (trigger) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        if (suggestions.length === 0) return;
        e.preventDefault();
        setActive((activeIndex + (e.key === "ArrowDown" ? 1 : suggestions.length - 1)) % suggestions.length);
        return;
      }
      if ((e.key === "Enter" || e.key === "Tab") && !e.shiftKey && suggestions.length > 0) {
        e.preventDefault();
        choose(suggestions[activeIndex]);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setDismissed(trigger.start);
        return;
      }
    }
    if (isSendKey(e)) {
      e.preventDefault();
      submit();
      return;
    }
    const el = e.currentTarget;
    const collapsed = el.selectionStart === el.selectionEnd;
    const atStart = collapsed && el.selectionStart === 0;
    const atEnd = collapsed && el.selectionEnd === el.value.length;
    if ((e.key === "ArrowUp" && atStart) || (e.key === "ArrowDown" && atEnd && recall.current.index !== null)) {
      if (e.altKey || e.metaKey || e.shiftKey) return;
      const step = recallStep(recall.current, e.key === "ArrowUp" ? "up" : "down", earlierPrompts(thread.data ?? []), draft);
      if (!step) return;
      e.preventDefault();
      recall.current = step.state;
      put(step.text, e.key === "ArrowUp" ? 0 : step.text.length);
    }
  };

  const onPaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    if (asking) return;
    const data = e.clipboardData;
    if (data.getData("text/plain")) return;
    const images = Array.from(data.files).filter((f) => f.type.startsWith("image/"));
    if (images.length === 0) return;
    e.preventDefault();
    paste.reset();
    void Promise.all(images.map((f) => toPngBase64(f).then((b64) => paste.mutateAsync(b64))))
      .then((paths) => setFiles([...files, ...paths.filter((p) => !files.includes(p))].slice(0, 10)))
      .catch(() => undefined);
  };

  const designStatus = feature.stages.find((s) => s.id === "design")?.status;
  const designOpen = designStatus === "needs_you" || designStatus === "failed";
  const live = !!agents.find((a) => a.agent === feature.last_run?.agent)?.live_input && files.length === 0;
  const hint = readingSpec
    ? t("hintReading", { agent: runAgent })
    : asking
      ? t("hintAsk")
      : running
        ? t(live ? "hintLive" : "hintQueue", { agent: runAgent })
        : designOpen && target
          ? t("hintTarget", { key: target.key })
          : designOpen && feature.design
            ? t("hintNewRound")
            : designOpen
              ? t("hintSkipDesign")
              : feature.last_run
                ? t("hintContinue")
                : t("hintNew");
  const fileName = (f: string) => (f.includes(PASTE_DIR) ? t("pasted") : (f.split("/").pop() ?? f));

  return (
    <>
      {error && (
        <div className={chat.noticeWrap}>
          <Notice
            onDismiss={() => {
              [send, ask, cancel, sendQueued, editQueued, reorder, paste, setDefault, saved.save, saved.remove].forEach((m) => m.reset());
            }}
          >
            {error.message}
          </Notice>
        </div>
      )}
      <div className={`${chat.composerWrap} ${asking ? chat.composerAsk : ""}`} data-find-skip>
        {!asking && (
          <QueuePanel
            queued={feature.queued}
            running={running}
            live={!!agents.find((a) => a.agent === feature.last_run?.agent)?.live_input}
            agent={runAgent}
            actions={{
              edit: (seq, value) => editQueued.mutateAsync({ seq, text: value }),
              remove: (seq) => cancel.mutate(seq),
              reorder: (seqs) => reorder.mutate(seqs),
              sendNow: () => sendQueued.mutate(),
              busy: cancel.isPending || reorder.isPending || sendQueued.isPending || editQueued.isPending,
            }}
          />
        )}
        <div className={`${chat.composer} ${styles.anchor}`}>
          {trigger && (
            <div className={styles.suggest} role="listbox" id="composer-suggest" aria-label={trigger.kind === "@" ? t("files") : t("prompts")}>
              <span className={styles.groupTitle}>{trigger.kind === "@" ? t("files") : t("prompts")}</span>
              {trigger.kind === "@" && fileList.isPending && <p className={styles.menuNote}>{t("loadingFiles")}</p>}
              {trigger.kind === "@" && fileList.isError && <p className={styles.menuNote}>{t("filesFailed")}</p>}
              {suggestions.length === 0 && !(trigger.kind === "@" && (fileList.isPending || fileList.isError)) && (
                <p className={styles.menuNote}>
                  {trigger.kind === "@"
                    ? t("noFiles")
                    : saved.loading
                      ? t("loadingPrompts")
                      : prompts.length === 0
                        ? t("noPrompts")
                        : t("noPromptsMatch", { query: trigger.query })}
                </p>
              )}
              {suggestions.map((s, i) => (
                <div
                  key={s.key}
                  id={`composer-suggest-${i}`}
                  role="option"
                  aria-selected={i === activeIndex}
                  className={styles.suggestion}
                  onMouseDown={(e) => {
                    e.preventDefault();
                    choose(s);
                  }}
                  onMouseEnter={() => setActive(i)}
                >
                  <span className={styles.suggestionLabel}>{s.label}</span>
                  {s.detail && <span className={styles.suggestionDetail}>{s.detail}</span>}
                </div>
              ))}
            </div>
          )}
          {shownRefs.length > 0 && (
            <ul className={chat.attachments} aria-label={t("refs")}>
              {shownRefs.map((r) => {
                const label = r.kind === "variant" ? t("optionRef", { key: r.key }) : r.kind === "file" ? fileLabel(r) : elementLabel(r);
                const title = r.kind === "variant" ? r.title : r.kind === "file" ? r.path : `${r.selector}\n${r.url}`;
                return (
                  <li key={r.id} className={`${chat.attachment} ${chat.ref}`} title={title}>
                    <Icon name={r.kind === "variant" ? "image" : r.kind === "file" ? "docs" : "search"} size={12} />
                    <span className={chat.fileName}>{label}</span>
                    <button className={chat.fileRemove} aria-label={t("remove", { name: label })} onClick={() => removeRef(feature.id, r.id)}>
                      <Icon name="x" size={10} />
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          {(files.length > 0 || paste.isPending) && (
            <ul className={chat.attachments} aria-label={t("attached")}>
              {files.map((f) => (
                <li key={f} className={chat.attachment} title={f}>
                  <Icon name={f.includes(PASTE_DIR) ? "image" : "docs"} size={12} />
                  <span className={chat.fileName}>{fileName(f)}</span>
                  <button className={chat.fileRemove} aria-label={t("remove", { name: fileName(f) })} onClick={() => setFiles(files.filter((x) => x !== f))}>
                    <Icon name="x" size={10} />
                  </button>
                </li>
              ))}
              {paste.isPending && (
                <li className={`${chat.attachment} ${styles.saving}`} role="status">
                  {t("saving")}
                </li>
              )}
            </ul>
          )}
          <DictationBar d={dictation} />
          <label htmlFor="composer" className="tl-sr-only">
            {asking ? t("askLabel") : t("messageAgent")}
          </label>
          <textarea
            id="composer"
            ref={input}
            rows={2}
            className={chat.input}
            value={draft}
            role="combobox"
            aria-expanded={!!trigger}
            aria-controls={trigger ? "composer-suggest" : undefined}
            aria-activedescendant={trigger && suggestions.length ? `composer-suggest-${activeIndex}` : undefined}
            aria-autocomplete="list"
            placeholder={
              asking
                ? t("phAsk")
                : designOpen && target
                  ? t("phTarget", { key: target.key })
                  : refs.some((r) => r.kind === "element")
                    ? t("phElement")
                    : designOpen && feature.design
                      ? t("phDesign")
                      : feature.last_run
                        ? t("phChange")
                        : t("phFirst")
            }
            onChange={(e) => {
              recall.current = { index: null, stash: "" };
              setDraft(e.target.value);
              setCaret(e.target.selectionStart);
              setActive(0);
              if (dismissed !== null && triggerAt(e.target.value, e.target.selectionStart)?.start !== dismissed) setDismissed(null);
            }}
            onSelect={(e) => setCaret(e.currentTarget.selectionStart)}
            onBlur={() => setDismissed(found?.start ?? null)}
            onFocus={() => setDismissed(null)}
            onKeyDown={onKeyDown}
            onKeyUp={(e) => {
              if (e.code === "Space" || e.key === " " || e.key === "Alt") dictation.release();
            }}
            onPaste={onPaste}
          />
          <div className={chat.barBox}>
          <div className={chat.status}>
            <span className={chat.hint} title={feature.last_run && !running ? `${hint}\n${feature.last_run.branch}` : hint}>
              {hint}
            </span>
            {!asking && <ContextGauge context={feature.context} window={optionsFor(agentModels, choice).window} />}
            {!asking && !running && agent === "claude_code" && <PromptCacheTimer cache={feature.prompt_cache} />}
          </div>
          <div className={chat.bar}>
            {!asking && (
              <>
                <button type="button" className={chat.attach} onClick={onPickFiles} aria-label={t("attachFiles")} title={t("attachFilesTitle")}>
                  <Icon name="plus" size={13} />
                </button>
                <PromptsMenu
                  prompts={prompts}
                  loading={saved.loading}
                  busy={saved.save.isPending || saved.remove.isPending}
                  draft={draft}
                  onPick={(p) => insertText(p.text)}
                  onSave={() => saved.save.mutate(draft)}
                  onRemove={(p) => saved.remove.mutate(p.id)}
                />
              </>
            )}
            <VoiceButton d={dictation} />
            {!asking && (
              <ModelPicker
                agents={installed.length > 1 && !running ? { list: installed, current: agent, set: setAgent } : null}
                models={agentModels}
                loading={models.isPending}
                choice={choice}
                repoDefault={models.data?.defaults[agent]}
                saving={setDefault.isPending}
                commands={agent === "claude_code" ? commands : null}
                onChange={(next) => setPick(feature.id, { agent, choice: next })}
                onMakeDefault={() => setDefault.mutate({ agent, choice })}
              />
            )}
            <span className={chat.barSpace} />
            {!asking && <LimitsChip agent={agent} label={agentLabel(agent)} report={nextAccount(accounts.data, feature, agent)?.usage ?? usage.data?.find((r) => r.agent === agent)} />}
            {!asking && <AccountPicker repo={repo} feature={feature} agent={agent} agentLabel={agentLabel(agent)} />}
            {running && (
              <Button icon={<Icon name="stop" size={13} />} onClick={() => stop.mutate()} disabled={stop.isPending}>
                {t("stop")}
              </Button>
            )}
            <button className={chat.send} aria-label={t("send")} onClick={() => submit()} disabled={!draft.trim() || readingSpec || send.isPending || ask.isPending}>
              <Icon name="send" size={14} />
            </button>
          </div>
          </div>
        </div>
      </div>
    </>
  );
}
