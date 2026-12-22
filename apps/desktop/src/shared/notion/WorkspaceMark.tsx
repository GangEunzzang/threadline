import styles from "./Notion.module.css";

/** A workspace's face: its own icon when Notion gave one, else the first letter of its name. Before one is connected, Notion's own N. */
export function WorkspaceMark({ name, icon, small }: { name?: string | null; icon?: string | null; small?: boolean }) {
  const cls = `${styles.workspaceMark} ${small ? styles.workspaceMarkSmall : ""}`;
  if (icon && /^(https?:|data:)/.test(icon)) return <img className={cls} src={icon} alt="" />;
  return (
    <span className={cls} aria-hidden="true">
      {icon || ([...(name ?? "").trim()][0]?.toUpperCase() ?? "N")}
    </span>
  );
}
