import { useState } from "react";
import { isEmoji } from "./ItemIcon";
import styles from "./Notion.module.css";

/** A workspace's face: its own icon when Notion gave one that can be drawn, else the first letter of its name. Before one is connected there is no tile: the name carries the row. */
export function WorkspaceMark({ name, icon, small }: { name?: string | null; icon?: string | null; small?: boolean }) {
  const [broken, setBroken] = useState<string | null>(null);
  const cls = `${styles.workspaceMark} ${small ? styles.workspaceMarkSmall : ""}`;
  // Notion's own icons come as a path on its site.
  const src = icon?.startsWith("/") ? `https://www.notion.so${icon}` : icon;
  if (src && /^(https?:|data:)/.test(src) && broken !== src) return <img className={cls} src={src} alt="" onError={() => setBroken(src)} />;
  const letter = icon && isEmoji(icon) ? icon : [...(name ?? "").trim()][0]?.toUpperCase();
  if (!letter) return null;
  return (
    <span className={cls} aria-hidden="true">
      {letter}
    </span>
  );
}
