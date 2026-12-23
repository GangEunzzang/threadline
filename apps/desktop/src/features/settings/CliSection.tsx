import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { Path } from "../../shared/ui";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  "title" | "tool" | "installed" | "notInstalled" | "install" | "remove" | "checking" | "missing" | "notOnPath" | "help" | "agents"
> = {
  en: {
    title: "Command line",
    tool: "threadline command",
    installed: "Installed",
    notInstalled: "Not installed. Installing puts it here:",
    install: "Install command-line tool",
    remove: "Remove",
    checking: "Checking…",
    missing: "This copy of Threadline has no command-line tool. Build it with cargo build -p tl-cli, or use a released app.",
    notOnPath: "Its folder isn’t on your PATH yet. Add it in your shell profile to run threadline from any terminal.",
    help: "Run threadline --help in a terminal: features, runs, checks, ship, workers and waiting, from scripts or other tools.",
    agents: "Agents in Threadline runs always have it, with a short guide, so they can start worker features and ask you things.",
  },
  ko: {
    title: "명령줄",
    tool: "threadline 명령",
    installed: "설치됨",
    notInstalled: "설치 안 됨. 설치하면 여기에 둬요.",
    install: "명령줄 도구 설치",
    remove: "제거",
    checking: "확인 중…",
    missing: "이 Threadline에는 명령줄 도구가 없어요. cargo build -p tl-cli로 만들거나 배포된 앱을 써 주세요.",
    notOnPath: "이 폴더가 아직 PATH에 없어요. 어느 터미널에서나 쓰려면 셸 설정에 추가해 주세요.",
    help: "터미널에서 threadline --help를 실행해 보세요. 기능, 실행, 점검, 출시, 워커, 기다리기를 스크립트나 다른 도구에서 다룰 수 있어요.",
    agents: "Threadline 실행 중인 에이전트는 짧은 안내와 함께 항상 이 명령을 써요. 워커 기능을 시작하고 질문할 수 있어요.",
  },
};

export function CliSection() {
  const t = useT(text);
  const client = useQueryClient();
  const status = useQuery({ queryKey: keys.cli, queryFn: () => call("cli.status"), staleTime: 60_000 });
  const change = useMutation({
    mutationFn: (install: boolean) => call(install ? "cli.install" : "cli.uninstall"),
    onSuccess: (s) => client.setQueryData(keys.cli, s),
  });
  const s = status.data;
  return (
    <section className={styles.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {(status.error ?? change.error) && <Notice onDismiss={() => change.reset()}>{(change.error ?? status.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("tool")}</span>
            <span className={styles.rowMetaWrap}>
              {!s ? t("checking") : !s.bundled ? t("missing") : s.installed ? t("installed") : t("notInstalled")}
            </span>
            {s?.bundled && <Path value={s.installed ?? s.target} />}
            {s?.installed && !s.on_path && <span className={styles.rowMetaWrap}>{t("notOnPath")}</span>}
          </span>
          {s?.installed ? (
            <Button disabled={change.isPending} onClick={() => change.mutate(false)}>
              {t("remove")}
            </Button>
          ) : (
            <Button disabled={!s?.bundled || change.isPending} onClick={() => change.mutate(true)}>
              {t("install")}
            </Button>
          )}
        </div>
      </div>
      <p className={styles.help}>{t("help")}</p>
      <p className={styles.help}>{t("agents")}</p>
    </section>
  );
}
