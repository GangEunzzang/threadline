import { Icon, type IconName } from "@threadline/ui";
import { useState } from "react";
import styles from "./Notion.module.css";

const isPicture = (icon: string) => /^(https?:|data:)/.test(icon);
/** An emoji, not an address or a path Notion sent in place of one. */
export const isEmoji = (icon: string) => !/[/.:]/.test(icon) && [...icon].length <= 8;

/** A page's or database's icon from Notion: its picture, its emoji, or a plain glyph. An address that can't be drawn is never shown as text. */
export function ItemIcon({ icon, fallback = "docs", size = 14 }: { icon?: string | null; fallback?: IconName; size?: number }) {
  const [broken, setBroken] = useState<string | null>(null);
  if (icon && isPicture(icon) && broken !== icon) return <img className={styles.itemIconImg} src={icon} alt="" width={size} height={size} onError={() => setBroken(icon)} />;
  if (icon && isEmoji(icon)) return <span className={styles.itemIconEmoji}>{icon}</span>;
  return <Icon name={fallback} size={size} />;
}
