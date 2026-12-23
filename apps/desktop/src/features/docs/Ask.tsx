import type { AskPassage, AskSource } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import { Source } from "../../entities/source";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useAsk } from "./api";
import styles from "./Ask.module.css";

const text: Dict<
  | "title" | "help" | "label" | "placeholder" | "example" | "examples" | "ask" | "searching" | "answering" | "stop" | "notFound" | "notFoundBody" | "closest" | "sources" | "others" | "cite" | "save" | "saving" | "saved" | "savedBody"
  | "noAgent" | "noAgentBody" | "setUp" | "failed" | "answer" | "closePeek" | "src_doc" | "src_reference" | "src_wiki" | "src_rule" | "src_decision" | "src_code" | "open"
> = {
  en: {
    title: "Ask the docs",
    help: "Answers come only from this repository’s docs, rules, decisions and code, with a link to each source.",
    label: "Question",
    placeholder: "Ask about this repository",
    example: "How does the “{area}” area work?",
    examples: "Things you can ask",
    ask: "Ask",
    searching: "Looking through the docs and code…",
    answering: "Found {n} passages. {agent} is writing the answer…",
    stop: "Stop",
    notFound: "Not found in the docs or code",
    notFoundBody: "Nothing here answers that. Try other words, or the name of a file, screen or endpoint.",
    closest: "Closest passages",
    sources: "Sources",
    others: "Also found",
    cite: "Source {n}: {place}",
    save: "Save as a how-to",
    saving: "Starting the draft…",
    saved: "Drafting a how-to from this answer",
    savedBody: "It shows under To review when it’s ready. Nothing is added to the repository until you accept it.",
    noAgent: "Set up an agent for a written answer",
    noAgentBody: "No agent is installed on this Mac, so these are the passages that fit best. With Claude Code or Codex set up, you get an answer written from them.",
    setUp: "Set up an agent",
    failed: "The agent couldn’t answer",
    answer: "Answer",
    closePeek: "Close the code",
    src_doc: "Doc",
    src_reference: "Reference",
    src_wiki: "Wiki",
    src_rule: "Rule",
    src_decision: "Decision",
    src_code: "Code",
    open: "Open {place}",
  },
  ko: {
    title: "문서에 묻기",
    help: "이 저장소의 문서, 규칙, 결정, 코드에서만 답하고 근거마다 링크를 달아요.",
    label: "질문",
    placeholder: "이 저장소에 대해 물어보세요",
    example: "‘{area}’ 영역은 어떻게 동작하나요?",
    examples: "이렇게 물어볼 수 있어요",
    ask: "묻기",
    searching: "문서와 코드를 찾는 중…",
    answering: "관련 내용 {n}개를 찾았어요. {agent}이(가) 답을 쓰는 중…",
    stop: "멈추기",
    notFound: "문서와 코드에서 찾지 못했어요",
    notFoundBody: "이 질문에 답하는 내용이 없어요. 다른 낱말이나 파일, 화면, 엔드포인트 이름으로 물어봐 주세요.",
    closest: "가장 가까운 내용",
    sources: "출처",
    others: "함께 찾은 내용",
    cite: "출처 {n}: {place}",
    save: "방법 안내로 저장",
    saving: "초안을 시작하는 중…",
    saved: "이 답으로 방법 안내를 만드는 중",
    savedBody: "준비되면 검토할 변경에 나와요. 반영하기 전에는 저장소에 추가되지 않아요.",
    noAgent: "글로 쓴 답을 받으려면 에이전트를 설정해 주세요",
    noAgentBody: "이 Mac에 에이전트가 없어서 가장 잘 맞는 내용을 보여 드려요. Claude Code나 Codex를 설정하면 이 내용으로 쓴 답을 받아요.",
    setUp: "에이전트 설정",
    failed: "에이전트가 답하지 못했어요",
    answer: "답",
    closePeek: "코드 닫기",
    src_doc: "문서",
    src_reference: "레퍼런스",
    src_wiki: "위키",
    src_rule: "규칙",
    src_decision: "결정",
    src_code: "코드",
    open: "{place} 열기",
  },
};

export function place(p: AskPassage): string {
  return p.source !== "code" && p.heading ? `${p.path}:${p.start} · ${p.heading}` : `${p.path}:${p.start}-${p.end}`;
}

/** The answer's text with each `[n]` (or `[n, m]`) that names a passage turned into a button. */
export function withCitations(answer: string, known: Set<number>, cite: (n: number, key: string) => ReactNode): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /\[(\d+(?:\s*,\s*\d+)*)\]/g;
  let last = 0;
  for (let m = re.exec(answer); m; m = re.exec(answer)) {
    const nums = (m[1] ?? "").split(",").map((n) => Number(n.trim()));
    if (!nums.every((n) => known.has(n))) continue;
    if (m.index > last) out.push(answer.slice(last, m.index));
    nums.forEach((n, i) => out.push(cite(n, `${m.index}-${i}`)));
    last = m.index + m[0].length;
  }
  if (last < answer.length) out.push(answer.slice(last));
  return out;
}

type Props = {
  /** Area names to offer as example questions while nothing has been asked. */
  examples?: string[]; repo: string; question?: string; agentName: (id: string) => string; onOpenDoc: (path: string, anchor: string | null) => void; onSetUp: () => void };

export function Ask({ repo, question, agentName, examples = [], onOpenDoc, onSetUp }: Props) {
  const t = useT(text);
  const { start, ask, stop, save } = useAsk(repo);
  const [value, setValue] = useState(question ?? "");
  const [peek, setPeek] = useState<AskPassage | null>(null);
  const sent = useRef<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const send = start.mutate;
  useEffect(() => {
    const q = question?.trim();
    if (q && sent.current !== q) {
      sent.current = q;
      setValue(q);
      setPeek(null);
      send(q);
    }
  }, [question, send]);
  useEffect(() => inputRef.current?.focus(), []);

  const open = (p: AskPassage) => {
    if (p.source === "code") setPeek(p);
    else onOpenDoc(p.path, p.anchor);
  };
  const byN = new Map((ask?.passages ?? []).map((p) => [p.n, p]));
  const cited = (ask?.cited ?? []).map((n) => byN.get(n)).filter((p): p is AskPassage => !!p);
  const rest = (ask?.passages ?? []).filter((p) => !ask?.cited.includes(p.n));
  const answered = !!ask && ask.state === "done" && ask.answer !== "";
  const row = (p: AskPassage) => (
    <li key={p.n}>
      <button className={styles.source} aria-current={peek?.n === p.n ? "true" : undefined} aria-label={t("open", { place: place(p) })} onClick={() => open(p)}>
        <span className={styles.num}>{p.n}</span>
        <span className={styles.sourceText}>
          <span className={styles.sourceHead}>
            <code className={styles.place}>{place(p)}</code>
            <span className={styles.kind}>{t(`src_${p.source as AskSource}`)}</span>
          </span>
          <span className={styles.snippet}>{p.snippet}</span>
        </span>
      </button>
    </li>
  );

  return (
    <div className={styles.ask}>
      <header className={styles.head}>
        <h1 className={styles.title}>{t("title")}</h1>
        <p className={styles.help}>{t("help")}</p>
      </header>
      <form
        className={styles.form}
        onSubmit={(e) => {
          e.preventDefault();
          const q = value.trim();
          if (!q || start.isPending) return;
          sent.current = q;
          setPeek(null);
          send(q);
        }}
      >
        <Icon name="help" size={14} />
        <input ref={inputRef} className={styles.input} value={value} placeholder={t("placeholder")} aria-label={t("label")} onChange={(e) => setValue(e.target.value)} />
        <Button kind="primary" type="submit" disabled={!value.trim() || start.isPending}>
          {t("ask")}
        </Button>
      </form>
      {!ask && !start.isPending && examples.length > 0 && (
        <ul className={styles.examples} aria-label={t("examples")}>
          {examples.map((area) => (
            <li key={area}>
              <button type="button" className={styles.example} onClick={() => (setValue(t("example", { area })), inputRef.current?.focus())}>
                {t("example", { area })}
              </button>
            </li>
          ))}
        </ul>
      )}
      {start.error && <Notice onDismiss={() => start.reset()}>{start.error.message}</Notice>}
      {(save.error ?? stop.error) && <Notice onDismiss={() => (save.reset(), stop.reset())}>{(save.error ?? stop.error)?.message ?? ""}</Notice>}
      {start.isPending && (
        <p className={styles.working} role="status">
          {t("searching")}
        </p>
      )}
      {ask?.state === "answering" && (
        <div className={styles.status} role="status">
          <span className={styles.working}>{t("answering", { n: ask.passages.length, agent: agentName(ask.agent ?? "") })}</span>
          <Button kind="ghost" disabled={stop.isPending} onClick={() => stop.mutate()}>
            {t("stop")}
          </Button>
        </div>
      )}
      {ask && ask.state !== "answering" && ask.not_found && (
        <StateCard icon="search" title={t("notFound")} size="inline">
          {t("notFoundBody")}
        </StateCard>
      )}
      {ask?.state === "failed" && (
        <StateCard icon="alert" tone="bad" title={t("failed")} size="inline" role="alert">
          {ask.note}
        </StateCard>
      )}
      {ask?.no_agent && (
        <StateCard icon="agents" tone="you" title={t("noAgent")} size="inline" actions={<Button onClick={onSetUp}>{t("setUp")}</Button>}>
          {t("noAgentBody")}
        </StateCard>
      )}
      {answered && ask && (
        <section className={styles.answer} aria-label={t("answer")}>
          {ask.answer.split(/\n{2,}/).map((para, i) => (
            <p key={i} className={styles.para}>
              {withCitations(para, new Set(byN.keys()), (n, key) => {
                const p = byN.get(n);
                return p ? (
                  <button key={key} className={styles.cite} aria-label={t("cite", { n, place: place(p) })} title={place(p)} onClick={() => open(p)}>
                    {n}
                  </button>
                ) : (
                  <Fragment key={key} />
                );
              })}
            </p>
          ))}
          <div className={styles.actions}>
            {ask.saved_as ? (
              <span className={styles.saved} role="status" title={t("savedBody")}>
                <Icon name="check" size={12} />
                {t("saved")}
              </span>
            ) : (
              <Button icon={<Icon name="docs" size={14} />} disabled={save.isPending} onClick={() => save.mutate()}>
                {save.isPending ? t("saving") : t("save")}
              </Button>
            )}
          </div>
        </section>
      )}
      {ask && ask.state !== "answering" && cited.length > 0 && (
        <section className={styles.sources} aria-label={t("sources")}>
          <h2 className={styles.sectionTitle}>{t("sources")}</h2>
          <ul className={styles.list}>{cited.map(row)}</ul>
        </section>
      )}
      {ask && ask.state !== "answering" && rest.length > 0 && (
        <section className={styles.sources} aria-label={answered ? t("others") : t("closest")}>
          <h2 className={styles.sectionTitle}>{answered ? t("others") : t("closest")}</h2>
          <ul className={styles.list}>{rest.map(row)}</ul>
        </section>
      )}
      {peek && (
        <div className={styles.peek}>
          <button className={styles.peekClose} aria-label={t("closePeek")} onClick={() => setPeek(null)}>
            <Icon name="x" size={12} />
          </button>
          <Source repo={repo} path={peek.path} line={peek.start} />
        </div>
      )}
    </div>
  );
}
