import type { FeatureId, QuickSource } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useQuickCommands, type QuickItem, type QuickWhere } from "../../shared/quickCommands";
import styles from "./Terminal.module.css";

const text: Dict<
  | "commands" | "title" | "saved" | "package" | "make" | "just" | "empty" | "runHere" | "runSplit" | "remove" | "name" | "command" | "save" | "variables"
  | "loading" | "saveTitle"
> = {
  en: {
    commands: "Commands",
    title: "Quick commands (⇧⌘P)",
    saved: "Saved for this repository",
    package: "package.json",
    make: "Makefile",
    just: "justfile",
    empty: "Nothing saved yet, and this folder declares no scripts.",
    runHere: "Run in the focused pane",
    runSplit: "Run in a new pane",
    remove: "Remove",
    name: "Name",
    command: "Command",
    save: "Save",
    saveTitle: "Save a command",
    variables: "Filled in per feature: {branch} {worktree} {feature} {repo} {base}",
    loading: "Loading…",
  },
  ko: {
    commands: "명령",
    title: "빠른 명령 (⇧⌘P)",
    saved: "이 저장소에 저장됨",
    package: "package.json",
    make: "Makefile",
    just: "justfile",
    empty: "저장된 명령 없음 · 이 폴더에 스크립트 없음",
    runHere: "선택된 창에서 실행",
    runSplit: "새 창에서 실행",
    remove: "삭제",
    name: "이름",
    command: "명령",
    save: "저장",
    saveTitle: "명령 저장",
    variables: "기능마다 채워짐: {branch} {worktree} {feature} {repo} {base}",
    loading: "불러오는 중…",
  },
};

const GROUPS: QuickSource[] = ["saved", "package", "make", "just"];

type Props = { repo: string; feature: FeatureId; open: boolean; onOpen: (open: boolean) => void; onRun: (run: string, where: QuickWhere) => void };

export function QuickMenu({ repo, feature, open, onOpen, onRun }: Props) {
  const t = useT(text);
  const quick = useQuickCommands(repo, feature, open);
  const root = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [name, setName] = useState("");
  const [command, setCommand] = useState("");

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) onOpen(false);
    };
    const esc = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      onOpen(false);
      button.current?.focus();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc, true);
    requestAnimationFrame(() => root.current?.querySelector<HTMLElement>("[data-row]")?.focus());
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc, true);
    };
  }, [open, onOpen]);

  const run = (item: QuickItem, where: QuickWhere) => {
    onOpen(false);
    onRun(item.run, where);
  };
  const save = (e: FormEvent) => {
    e.preventDefault();
    if (!command.trim()) return;
    quick.save.mutate(
      { name: name.trim(), command: command.trim() },
      {
        onSuccess: () => {
          setName("");
          setCommand("");
        },
      },
    );
  };
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const rows = [...(e.currentTarget.querySelectorAll<HTMLElement>("[data-row]") ?? [])];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    if (at < 0 && e.target instanceof HTMLInputElement) return;
    e.preventDefault();
    rows[(at + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length]?.focus();
  };

  const items = quick.view.items;
  return (
    <span className={styles.quick} ref={root}>
      <button ref={button} className={`${styles.barBtn} ${open ? styles.barBtnOn : ""}`} title={t("title")} aria-label={t("commands")} aria-haspopup="dialog" aria-expanded={open} onClick={() => onOpen(!open)}>
        <Icon name="play" size={13} />
        <span className={styles.barLabel}>{t("commands")}</span>
      </button>
      {open && (
        <div className={styles.quickMenu} role="dialog" aria-label={t("commands")} onKeyDown={move}>
          <div className={styles.quickList}>
            {quick.loading && <p className={styles.quickEmpty}>{t("loading")}</p>}
            {!quick.loading && items.length === 0 && <p className={styles.quickEmpty}>{t("empty")}</p>}
            {GROUPS.map((source) => {
              const rows = items.filter((i) => i.source === source);
              if (rows.length === 0) return null;
              return (
                <section key={source} className={styles.quickGroup} aria-label={t(source)}>
                  <h3 className={styles.quickHead}>{t(source)}</h3>
                  {rows.map((item) => (
                    <div key={item.id} className={styles.quickRow}>
                      <button data-row className={styles.quickRun} title={`${t("runHere")}\n${item.run}`} onClick={() => run(item, "focused")}>
                        <span className={styles.quickName}>{item.name}</span>
                        <span className={styles.quickCommand}>{item.run}</span>
                      </button>
                      <span className={styles.quickActions}>
                        <button className={styles.rowBtn} title={t("runSplit")} aria-label={`${t("runSplit")}: ${item.name}`} onClick={() => run(item, "split")}>
                          <Icon name="splitRight" size={13} />
                        </button>
                        {item.source === "saved" && (
                          <button className={styles.rowBtn} title={t("remove")} aria-label={`${t("remove")}: ${item.name}`} disabled={quick.remove.isPending} onClick={() => quick.remove.mutate(item.id)}>
                            <Icon name="trash" size={13} />
                          </button>
                        )}
                      </span>
                    </div>
                  ))}
                </section>
              );
            })}
          </div>
          {quick.error && <Notice>{quick.error.message}</Notice>}
          <form className={styles.quickForm} aria-label={t("saveTitle")} onSubmit={save}>
            <div className={styles.quickFields}>
              <input className={styles.quickInput} value={name} placeholder={t("name")} aria-label={t("name")} maxLength={48} spellCheck={false} onChange={(e) => setName(e.target.value)} />
              <input className={`${styles.quickInput} ${styles.quickInputWide}`} value={command} placeholder="git log {base}..{branch}" aria-label={t("command")} spellCheck={false} onChange={(e) => setCommand(e.target.value)} />
              <Button type="submit" disabled={!command.trim() || quick.save.isPending}>
                {t("save")}
              </Button>
            </div>
            <p className={styles.quickHint}>{t("variables")}</p>
          </form>
        </div>
      )}
    </span>
  );
}
