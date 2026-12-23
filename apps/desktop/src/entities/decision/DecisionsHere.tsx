import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { Truncate } from "../../shared/ui";
import styles from "./DecisionsHere.module.css";

const text: Dict<"here" | "review"> = {
  en: { here: "Decisions caught here", review: "Review" },
  ko: { here: "여기서 나온 결정", review: "검토" },
};

export function useDecisions(repo: string) {
  return useQuery({ queryKey: keys.decisions(repo), queryFn: () => call("decisions.get", { repo }), refetchOnWindowFocus: true, enabled: !!repo });
}

/**
 * Decisions caught in one feature or thread, each a way to keep it on the Decisions screen. A title is what was said in the
 * work, so it is drawn as a quote, in whatever language it was said.
 */
export function DecisionsHere({ repo, link, className }: { repo: string; link: string; className?: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const q = useDecisions(repo);
  const mine = q.data?.proposals.filter((p) => p.link === link) ?? [];
  if (mine.length === 0) return null;
  return (
    <section className={[styles.here, className].filter(Boolean).join(" ")} aria-label={t("here")}>
      <h3 className={styles.hereTitle}>{t("here")}</h3>
      <ul className={styles.hereList}>
        {mine.map((p) => (
          <li key={p.id} className={styles.hereItem} data-quoted>
            <Truncate className={styles.hereText} title={p.quote || p.title}>
              {p.title}
            </Truncate>
            <Button kind="ghost" aria-label={`${t("review")}: ${p.title}`} onClick={() => go({ name: "decisions", id: p.id })}>
              {t("review")}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
