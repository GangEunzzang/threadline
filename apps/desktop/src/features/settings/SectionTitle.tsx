import { createContext, useContext, type ReactNode } from "react";
import styles from "./Settings.module.css";

/** The headline of the settings page being shown, so a group with the same name does not say it twice. */
export const SettingsPageTitle = createContext<string | null>(null);

/** A group's label inside a settings page. `aside` holds the group's one action. */
export function SectionTitle({ children, id, aside }: { children: string; id?: string; aside?: ReactNode }) {
  const page = useContext(SettingsPageTitle);
  const same = page === children;
  if (same && !aside) return null;
  return (
    <div className={styles.sectionHead}>
      {same ? (
        <span className={styles.grow} />
      ) : (
        <h2 id={id} className={styles.sectionTitle}>
          {children}
        </h2>
      )}
      {aside}
    </div>
  );
}
