import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { InlineMarkdown } from "../../shared/Markdown";
import { plainText } from "../../shared/plainText";
import { useRoute } from "../../shared/route";
import { Quote } from "../../shared/ui";
import styles from "./DecisionsHere.module.css";

const text: Dict<"here" | "review" | "said"> = {
  en: { here: "Decisions caught here", review: "Review", said: "As it was said" },
  ko: { here: "여기서 나온 결정", review: "검토", said: "말한 그대로" },
};

export function useDecisions(repo: string) {
  return useQuery({ queryKey: keys.decisions(repo), queryFn: () => call("decisions.get", { repo }), refetchOnWindowFocus: true, enabled: !!repo });
}

/** Decisions caught in one feature or thread, each a way to keep it on the Decisions screen. */
export function DecisionsHere({ repo, link }: { repo: string; link: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const q = useDecisions(repo);
  const mine = q.data?.proposals.filter((p) => p.link === link) ?? [];
  if (mine.length === 0) return null;
  return (
    <section className={styles.here} aria-label={t("here")}>
      <h3 className={styles.hereTitle}>{t("here")}</h3>
      <Quote as="block" label={t("said")}>
        <ul className={styles.hereList}>
          {mine.map((p) => (
            <li key={p.id} className={styles.hereItem}>
              <span className={styles.hereText} title={plainText(p.quote || p.title)}>
                <InlineMarkdown text={p.title} />
              </span>
              <Button kind="ghost" aria-label={`${t("review")}: ${p.title}`} onClick={() => go({ name: "decisions", id: p.id })}>
                {t("review")}
              </Button>
            </li>
          ))}
        </ul>
      </Quote>
    </section>
  );
}
