import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Setup.module.css";

const text: Dict<"body" | "none" | "forget" | "loading" | "failed"> = {
  en: {
    body: "Desktop apps agents may drive here without asking first. Agents ask for any other app in the chat.",
    none: "None yet. Choose “Always in this repository” when an agent asks to use an app.",
    forget: "Ask again for {app}",
    loading: "Loading…",
    failed: "Couldn’t read the list.",
  },
  ko: {
    body: "에이전트가 묻지 않고 조작해도 되는 데스크톱 앱이에요. 다른 앱은 채팅에서 먼저 물어봐요.",
    none: "아직 없어요. 에이전트가 앱 사용을 물을 때 ‘이 저장소에서 항상 허용’을 고르면 여기에 추가돼요.",
    forget: "{app} 다시 묻기",
    loading: "불러오는 중…",
    failed: "목록을 읽지 못했어요.",
  },
};

const key = (repo: string) => ["computer-always", repo] as const;

/** Apps agents may use with computer use in this repository, with a way to take each back. */
export function ComputerApps({ repo }: { repo: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const apps = useQuery({ queryKey: key(repo), queryFn: () => call("computer.always", { repo }) });
  const forget = useMutation({ mutationFn: (app: string) => call("computer.forget", { repo, app }), onSuccess: (list) => client.setQueryData(key(repo), list) });
  return (
    <>
      <span>{t("body")}</span>
      {apps.isPending && <span className={styles.hint}>{t("loading")}</span>}
      {apps.isError && <Notice>{t("failed")}</Notice>}
      {apps.data && apps.data.length === 0 && <span className={styles.hint}>{t("none")}</span>}
      {apps.data && apps.data.length > 0 && (
        <span className={styles.chips}>
          {apps.data.map((app) => (
            <span key={app} className={styles.chip}>
              {app}
              <Button kind="ghost" aria-label={t("forget", { app })} title={t("forget", { app })} icon={<Icon name="x" size={12} />} disabled={forget.isPending} onClick={() => forget.mutate(app)} />
            </span>
          ))}
        </span>
      )}
      {forget.error && <Notice>{forget.error.message}</Notice>}
    </>
  );
}
