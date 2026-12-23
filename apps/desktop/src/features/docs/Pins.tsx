import type { DocPinOp, DocPins, DocPinSuggestion, DocPinView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { CappedList } from "../../shared/ui";
import { useMemo, useState, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { lineDiff } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "changedTitle" | "missingTitle" | "showChange" | "hideChange" | "keep" | "keepHelp" | "rewrite" | "unpin" | "pinnedTo" | "moved" | "before" | "after"
  | "pins" | "pinsHelp" | "suggested" | "pin" | "pinAll" | "stateFresh" | "stateMoved" | "stateChanged" | "stateMissing" | "drafting"
> = {
  en: {
    changedTitle: "The code this paragraph describes changed",
    missingTitle: "The code this paragraph is pinned to is gone",
    showChange: "Show the change",
    hideChange: "Hide the change",
    keep: "Still true",
    keepHelp: "Keep the paragraph as it is and pin it to the code as it is now",
    rewrite: "Draft rewrite",
    unpin: "Unpin",
    pinnedTo: "Pinned to {target}",
    moved: "now in {target}",
    before: "Before",
    after: "Now",
    pins: "Paragraphs pinned to code",
    pinsHelp: "Paragraphs held to the code they describe. When it changes, the paragraph is flagged.",
    suggested: "Code this doc names",
    pin: "Pin",
    pinAll: "Pin all {n}",
    stateFresh: "Up to date",
    stateMoved: "Code moved, still the same",
    stateChanged: "Code changed",
    stateMissing: "Code is gone",
    drafting: "Drafting…",
  },
  ko: {
    changedTitle: "이 문단이 설명하는 코드가 바뀌었어요",
    missingTitle: "이 문단이 묶인 코드가 없어졌어요",
    showChange: "바뀐 내용 보기",
    hideChange: "바뀐 내용 숨기기",
    keep: "그대로 맞음",
    keepHelp: "문단은 그대로 두고 지금 코드에 다시 묶어요",
    rewrite: "수정안 만들기",
    unpin: "고정 풀기",
    pinnedTo: "{target}에 고정",
    moved: "지금은 {target}",
    before: "전",
    after: "지금",
    pins: "코드에 고정한 문단",
    pinsHelp: "문단을 그것이 설명하는 코드에 고정해 두면, 코드가 바뀔 때 그 문단을 알려 줘요.",
    suggested: "이 문서가 말하는 코드",
    pin: "고정",
    pinAll: "{n}개 모두 고정",
    stateFresh: "최신",
    stateMoved: "코드가 옮겨졌지만 같음",
    stateChanged: "코드가 바뀜",
    stateMissing: "코드가 없어짐",
    drafting: "만드는 중…",
  },
};

export function target(p: { file: string; symbol: string | null; start: number; end: number }) {
  return p.symbol ? `${p.file}#${p.symbol}` : `${p.file}:${p.start}-${p.end}`;
}

function CodeDiff({ before, after }: { before: string; after: string }) {
  const t = useT(text);
  const rows = lineDiff(before, after);
  return (
    <div className={styles.codeDiff} role="table" aria-label={`${t("before")} → ${t("after")}`}>
      {rows.map((r, i) => (
        <div key={i} role="row" className={`${styles.diffRow} ${r.kind === "add" ? styles.diffAdd : r.kind === "remove" ? styles.diffRemove : ""}`}>
          <span className={styles.diffSign} aria-hidden>
            {r.kind === "add" ? "+" : r.kind === "remove" ? "−" : " "}
          </span>
          <code role="cell" className={styles.diffText}>
            {r.text || " "}
          </code>
        </div>
      ))}
    </div>
  );
}

function PinFlag({ pin, busy, drafting, onOp }: { pin: DocPinView; busy: boolean; drafting: boolean; onOp: (op: DocPinOp) => void }) {
  const t = useT(text);
  const [open, setOpen] = useState(true);
  const changed = pin.state === "changed";
  const now = pin.now_file && pin.now_file !== pin.file ? pin.now_file : null;
  return (
    <section className={styles.pinFlag} aria-label={changed ? t("changedTitle") : t("missingTitle")}>
      <div className={styles.pinFlagHead}>
        <span className={styles.calloutIcon} aria-hidden>
          <Icon name="pin" size={14} />
        </span>
        <span className={styles.pinFlagText}>
          <span className={styles.calloutTitle}>{changed ? t("changedTitle") : t("missingTitle")}</span>
          <code className={styles.ref} title={target(pin)}>
            {target(pin)}
            {now ? ` · ${t("moved", { target: now })}` : ""}
          </code>
        </span>
        <span className={styles.calloutActions}>
          {changed && pin.before != null && pin.after != null && (
            <Button kind="ghost" onClick={() => setOpen(!open)}>
              {open ? t("hideChange") : t("showChange")}
            </Button>
          )}
          {changed ? (
            <Button kind="ghost" disabled={busy} title={t("keepHelp")} onClick={() => onOp({ op: "keep", id: pin.id })}>
              {t("keep")}
            </Button>
          ) : (
            <Button kind="ghost" disabled={busy} onClick={() => onOp({ op: "remove", id: pin.id })}>
              {t("unpin")}
            </Button>
          )}
          {changed && (
            <Button disabled={busy || drafting} onClick={() => onOp({ op: "rewrite", id: pin.id })}>
              {drafting ? t("drafting") : t("rewrite")}
            </Button>
          )}
        </span>
      </div>
      {changed && open && pin.before != null && pin.after != null && <CodeDiff before={pin.before} after={pin.after} />}
    </section>
  );
}

const collapse = (s: string) => s.split(/\s+/).filter(Boolean).join(" ");

/** What goes after each pinned block: the flag for a stale one, a quiet pin for one that holds. */
export function usePinMarks(pins: DocPins | undefined, busy: boolean, drafting: boolean, onOp: (op: DocPinOp) => void): ((raw: string) => ReactNode) | undefined {
  const t = useT(text);
  return useMemo(() => {
    if (!pins || pins.pins.length === 0) return undefined;
    return (raw: string) => {
      const mine = pins.pins.filter((p) => {
        const b = collapse(p.block);
        return raw === b || (b.length > 12 && raw.includes(b));
      });
      if (mine.length === 0) return null;
      const stale = mine.filter((p) => p.state === "changed" || p.state === "missing");
      if (stale.length > 0) return stale.map((p) => <PinFlag key={p.id} pin={p} busy={busy} drafting={drafting} onOp={onOp} />);
      return (
        <span className={styles.pinMark} title={mine.map((p) => t("pinnedTo", { target: target(p) })).join("\n")} aria-label={t("pinnedTo", { target: target(mine[0]!) })}>
          <Icon name="pin" size={12} />
        </span>
      );
    };
  }, [pins, busy, drafting, onOp, t]);
}

const stateKey = { fresh: "stateFresh", moved: "stateMoved", changed: "stateChanged", missing: "stateMissing" } as const;

/** The rail's list of a doc's pins and the pins its text suggests. */
export function PinsRail({ pins, busy, onOp, onJump }: { pins: DocPins | undefined; busy: boolean; onOp: (op: DocPinOp) => void; onJump: (p: DocPinView | DocPinSuggestion) => void }) {
  const t = useT(text);
  if (!pins || (pins.pins.length === 0 && pins.suggested.length === 0)) return null;
  return (
    <div className={styles.propBlock} aria-label={t("pins")}>
      {pins.pins.length > 0 && (
        <span className={styles.propLabel} title={t("pinsHelp")}>
          {t("pins")}
        </span>
      )}
      <ul className={styles.propList}>
        {pins.pins.map((p) => (
          <li key={p.id}>
            <button className={styles.propLink} title={`${p.block}\n${target(p)} · ${t(stateKey[p.state])}`} onClick={() => onJump(p)}>
              <span className={`${styles.health} ${p.state === "changed" || p.state === "missing" ? styles.health_changing : styles.health_passing}`} aria-hidden />
              <span className={styles.ellipsis}>{p.symbol ?? `${p.start}-${p.end}`}</span>
              <span className={styles.propMeta}>{p.file.split("/").pop()}</span>
            </button>
          </li>
        ))}
      </ul>
      {pins.suggested.length > 0 && (
        <>
          <span className={pins.pins.length > 0 ? styles.propHint : styles.propLabel} title={t("pinsHelp")}>
            {t("suggested")}
          </span>
          <CappedList
            className={styles.propList}
            items={pins.suggested}
            limit={5}
            step={20}
            render={(s) => (
              <li key={s.id} className={styles.suggestRow}>
                <button className={styles.propLink} title={`${s.block}\n${target(s)}`} onClick={() => onJump(s)}>
                  <span className={styles.ellipsis}>{s.symbol ?? `${s.file.split("/").pop()}:${s.start}-${s.end}`}</span>
                </button>
                <Button kind="ghost" className={styles.suggestPin} disabled={busy} onClick={() => onOp({ op: "add", id: s.id })}>
                  {t("pin")}
                </Button>
              </li>
            )}
          />
          {pins.suggested.length > 1 && (
            <Button kind="ghost" className={styles.propAction} icon={<Icon name="pin" size={12} />} disabled={busy} onClick={() => onOp({ op: "add_all" })}>
              {t("pinAll", { n: pins.suggested.length })}
            </Button>
          )}
        </>
      )}
    </div>
  );
}
