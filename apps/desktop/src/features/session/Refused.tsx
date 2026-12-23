import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { serverOf, toolLabel, type Refusal } from "./timeline";
import styles from "./Refused.module.css";

const text: Dict<"title" | "past" | "resolved" | "help" | "once" | "always" | "server" | "allowedOnce" | "allowedAlways" | "rule"> = {
  en: {
    title: "Not allowed yet",
    past: "Tools the agent was refused",
    resolved: "Tools you allowed",
    help: "Allowing one tells the agent to try again.",
    once: "Allow once",
    always: "Always in this repository",
    server: "All {server} tools, always",
    allowedOnce: "Allowed once",
    allowedAlways: "Always allowed",
    rule: "Rule: {rule}",
  },
  ko: {
    title: "아직 허용 안 된 도구",
    past: "에이전트가 쓰지 못한 도구",
    resolved: "허용한 도구",
    help: "허용하면 에이전트가 다시 시도해요.",
    once: "이번만 허용",
    always: "이 저장소에서 항상 허용",
    server: "{server} 도구 전부 항상 허용",
    allowedOnce: "이번만 허용함",
    allowedAlways: "항상 허용함",
    rule: "규칙: {rule}",
  },
};

export type ToolLink = { canAllow: boolean; allow: (rule: string, always: boolean) => void; pending: boolean };

export function Refused({ items, tools }: { items: Refusal[]; tools: ToolLink }) {
  const t = useT(text);
  const resolved = items.every((r) => r.allowed);
  const open = !resolved && tools.canAllow;
  const title = resolved ? t("resolved") : open ? t("title") : t("past");
  return (
    <div className={open ? styles.box : styles.boxDone} role="group" aria-label={title}>
      <span className={styles.title}>
        <Icon name="lock" size={12} />
        {title}
      </span>
      <ul className={styles.list}>
        {items.map((r) => (
          <li key={r.rule} className={styles.item}>
            <span className={styles.text} title={t("rule", { rule: r.rule })}>
              <span className={styles.tool}>{toolLabel(r.tool)}</span>
              {r.target && <span className={styles.target}>{r.target}</span>}
            </span>
            {r.allowed ? (
              <span className={styles.allowed}>
                <Icon name="check" size={11} />
                {t(r.allowed === "always" ? "allowedAlways" : "allowedOnce")}
              </span>
            ) : (
              tools.canAllow && (
                <span className={styles.actions}>
                  <Button onClick={() => tools.allow(r.rule, false)} disabled={tools.pending}>
                    {t("once")}
                  </Button>
                  <Button kind="ghost" onClick={() => tools.allow(r.rule, true)} disabled={tools.pending}>
                    {t("always")}
                  </Button>
                  {serverOf(r.tool) && (
                    <Button kind="ghost" onClick={() => tools.allow(serverOf(r.tool)!.rule, true)} disabled={tools.pending}>
                      {t("server", { server: serverOf(r.tool)!.name })}
                    </Button>
                  )}
                </span>
              )
            )}
          </li>
        ))}
      </ul>
      {open && <span className={styles.help}>{t("help")}</span>}
    </div>
  );
}
