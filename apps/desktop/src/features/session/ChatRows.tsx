import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { useT, type Dict } from "../../shared/i18n";
import { useFork, useUndoRewind } from "./api";
import { useSessionPanel, type RewindMode } from "./panel";
import chat from "./Chat.module.css";
import styles from "./Session.module.css";
import type { CompactItem, RewoundItem } from "./timeline";

const UNDO_MS = 10 * 60 * 1000;

const text: Dict<
  | "rewindTitle" | "rewindTo" | "chat" | "chatNote" | "both" | "bothNote" | "files" | "filesNote" | "noFiles" | "busy"
  | "fork" | "forkTitle" | "copy" | "copied" | "compacted" | "compactedTokens" | "compacting" | "youTyped" | "summary" | "showEarlier" | "hideEarlier"
  | "rewound" | "rewound_chat" | "rewound_both" | "rewound_files" | "showRewound" | "hideRewound" | "undo" | "open"
> = {
  en: {
    rewindTitle: "Rewind to before this message",
    rewindTo: "Rewind to before this message",
    chat: "Chat only",
    chatNote: "Keep the files as they are now",
    both: "Chat and files",
    bothNote: "Undo the file changes made after it",
    files: "Files only",
    filesNote: "Keep the chat, undo the changes",
    noFiles: "The files from then weren’t saved",
    busy: "Wait for the agent to finish",
    fork: "Fork from here",
    forkTitle: "Start a new feature that goes on from this reply, in its own folder and branch",
    copy: "Copy",
    copied: "Copied",
    compacted: "Chat compacted",
    compactedTokens: "{before} → {after} tokens",
    compacting: "Compacting the chat…",
    youTyped: "you typed {command}",
    summary: "Summary",
    showEarlier: "Show the full earlier chat",
    hideEarlier: "Hide the earlier chat",
    rewound: "Rewound {mode} to before “{text}”",
    rewound_chat: "the chat",
    rewound_both: "chat and files",
    rewound_files: "the files",
    showRewound: "Show what was rewound",
    hideRewound: "Hide what was rewound",
    undo: "Undo",
    open: "Open",
  },
  ko: {
    rewindTitle: "이 메시지 전으로 되감기",
    rewindTo: "이 메시지 전으로 되감기",
    chat: "대화만",
    chatNote: "파일은 지금 그대로",
    both: "대화와 파일",
    bothNote: "이후의 파일 변경을 되돌림",
    files: "파일만",
    filesNote: "대화는 두고 변경만 되돌림",
    noFiles: "그때의 파일이 저장되지 않음",
    busy: "에이전트가 끝날 때까지 기다려 주세요",
    fork: "여기서 포크",
    forkTitle: "이 답장부터 이어 가는 새 기능을 자기 폴더와 브랜치에서 시작",
    copy: "복사",
    copied: "복사함",
    compacted: "대화 줄임",
    compactedTokens: "토큰 {before} → {after}",
    compacting: "대화를 줄이는 중…",
    youTyped: "{command} 입력",
    summary: "요약",
    showEarlier: "이전 대화 전체 보기",
    hideEarlier: "이전 대화 숨기기",
    rewound: "{mode} “{text}” 전으로 되감음",
    rewound_chat: "대화를",
    rewound_both: "대화와 파일을",
    rewound_files: "파일을",
    showRewound: "되감은 내용 보기",
    hideRewound: "되감은 내용 숨기기",
    undo: "취소",
    open: "열기",
  },
};

function tokens(n: number | null): string {
  if (n == null) return "?";
  return n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);
}

export function UserRow({ feature, seq, text: message, children }: { feature: FeatureView; seq: number; text: string; children: ReactNode }) {
  const t = useT(text);
  const open = useSessionPanel((s) => s.open);
  const [menu, setMenu] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const turn = feature.session.turns.find((x) => x.seq === seq);
  const busy = !!feature.last_run?.running;
  useEffect(() => {
    if (!menu) return;
    const away = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setMenu(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMenu(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);
  if (!turn) return <>{children}</>;
  const pick = (mode: RewindMode) => {
    setMenu(false);
    open(feature.id, { kind: "rewind", seq, text: message, mode });
  };
  const options: { mode: RewindMode; label: "chat" | "both" | "files"; note: "chatNote" | "bothNote" | "filesNote"; files: boolean }[] = [
    { mode: "chat", label: "chat", note: "chatNote", files: false },
    { mode: "both", label: "both", note: "bothNote", files: true },
    { mode: "files", label: "files", note: "filesNote", files: true },
  ];
  return (
    <div className={`${styles.userTurn} ${menu ? styles.userTurnOpen : ""}`} ref={box}>
      <div className={styles.hoverBar}>
        <button className={styles.iconButton} aria-label={t("rewindTitle")} title={busy ? t("busy") : t("rewindTitle")} aria-expanded={menu} disabled={busy} onClick={() => setMenu(!menu)}>
          <Icon name="back" size={13} />
        </button>
      </div>
      {children}
      {menu && (
        <div className={styles.menu} role="menu" aria-label={t("rewindTo")}>
          <span className={styles.menuTitle}>{t("rewindTo")}</span>
          {options.map((o) => (
            <button key={o.mode} role="menuitem" className={styles.menuItem} disabled={o.files && !turn.files} onClick={() => pick(o.mode)}>
              <span className={styles.menuLabel}>{t(o.label)}</span>
              <span className={styles.menuNote}>{o.files && !turn.files ? t("noFiles") : t(o.note)}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function ReplyActions({ repo, feature, turn, reply }: { repo: string; feature: FeatureView; turn: number; reply: string }) {
  const t = useT(text);
  const fork = useFork(repo, feature.id);
  const go = useRoute((s) => s.go);
  const [copied, setCopied] = useState(false);
  if (!feature.session.turns.some((x) => x.seq === turn)) return null;
  return (
    <>
      <div className={`${styles.replyActions} ${chat.turnActions}`}>
        <button
          className={styles.textButton}
          onClick={() => {
            void navigator.clipboard.writeText(reply).then(() => setCopied(true));
          }}
        >
          <Icon name="copy" size={12} />
          {copied ? t("copied") : t("copy")}
        </button>
        <button className={styles.textButton} title={t("forkTitle")} disabled={fork.isPending} onClick={() => fork.mutate(turn, { onSuccess: (f) => go({ name: "feature", id: f.id }) })}>
          <Icon name="branch" size={12} />
          {t("fork")}
        </button>
      </div>
      {fork.error && <Notice onDismiss={() => fork.reset()}>{fork.error.message}</Notice>}
    </>
  );
}

export function CompactCard({ item, render }: { item: CompactItem; render: (items: CompactItem["earlier"]) => ReactNode }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  if (item.state === "running")
    return (
      <span className={styles.compacting} role="status">
        <span className={styles.markRunning} aria-hidden />
        {t("compacting")}
      </span>
    );
  if (item.state === "failed") return <span className={styles.compactFailed}>{item.summary}</span>;
  return (
    <>
      {open && render(item.earlier)}
      <div className={styles.compact}>
        <span className={styles.compactHead}>
          <Icon name="down" size={12} />
          <span className={styles.compactTitle}>{t("compacted")}</span>
          <span className={styles.panelMeta}>
            {[item.before != null && t("compactedTokens", { before: tokens(item.before), after: tokens(item.after) }), t("youTyped", { command: item.command })].filter(Boolean).join(" · ")}
          </span>
        </span>
        {item.summary && <p className={styles.compactSummary}>{item.summary}</p>}
        {item.earlier.length > 0 && (
          <button className={styles.linkButton} onClick={() => setOpen(!open)}>
            {open ? t("hideEarlier") : t("showEarlier")}
          </button>
        )}
      </div>
    </>
  );
}

export function RewoundRow({ repo, feature, item, render }: { repo: string; feature: FeatureView; item: RewoundItem; render: (items: RewoundItem["hidden"]) => ReactNode }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const undo = useUndoRewind(repo, feature.id);
  const last = feature.session.undo;
  const [now, setNow] = useState(0);
  useEffect(() => {
    const tick = () => setNow(Date.now());
    const first = setTimeout(tick, 0);
    const every = setInterval(tick, 15_000);
    return () => {
      clearTimeout(first);
      clearInterval(every);
    };
  }, []);
  const canUndo = last?.seq === item.seq && now > 0 && now - last.at_ms < UNDO_MS && !feature.last_run?.running;
  const mode = item.chat && item.files ? "both" : item.chat ? "chat" : "files";
  const short = item.to.length > 60 ? `${item.to.slice(0, 60).trimEnd()}…` : item.to;
  return (
    <div className={styles.rewound}>
      <span className={styles.rewoundLine}>
        <Icon name="back" size={12} />
        <span className={styles.rewoundText}>
          {t("rewound", { text: short, mode: t(`rewound_${mode}`) })}
        </span>
        {canUndo && (
          <button className={styles.linkButton} onClick={() => undo.mutate()} disabled={undo.isPending}>
            {t("undo")}
          </button>
        )}
        {item.hidden.length > 0 && (
          <button className={styles.linkButton} onClick={() => setOpen(!open)}>
            {open ? t("hideRewound") : t("showRewound")}
          </button>
        )}
      </span>
      {undo.error && <Notice onDismiss={() => undo.reset()}>{undo.error.message}</Notice>}
      {open && <div className={styles.rewoundBody}>{render(item.hidden)}</div>}
    </div>
  );
}

export function FeatureLink({ id }: { id: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  return (
    <button className={styles.linkButton} onClick={() => go({ name: "feature", id })}>
      {t("open")}
    </button>
  );
}
