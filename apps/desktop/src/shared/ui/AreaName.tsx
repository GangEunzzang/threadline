import { areaLabel, isCodeArea } from "../areaLabel";
import { useLang } from "../i18n";
import styles from "./ui.module.css";

/** An area's name wherever it shows: Threadline's own groups in the app's language, a name taken from the code as a quiet code label. */
export function AreaName({ name, className }: { name: string; className?: string }) {
  const lang = useLang((s) => s.lang);
  const code = isCodeArea(name);
  return (
    <span className={[code ? styles.areaCode : undefined, className].filter(Boolean).join(" ") || undefined} data-area-name={code ? "code" : "words"}>
      {areaLabel(name, lang)}
    </span>
  );
}
