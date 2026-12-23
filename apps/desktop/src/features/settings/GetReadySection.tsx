import type { RepoInfo } from "@threadline/api-client";
import { useReadySettings, useSetReadySettings } from "../../entities/blocker";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";
import { Toggle } from "./Toggle";
import { SectionTitle } from "./SectionTitle";

const text: Dict<"title" | "fix" | "fixMeta" | "install" | "installMeta" | "loading" | "help"> = {
  en: {
    title: "Before map runs",
    fix: "Fix the Mac without asking",
    fixMeta: "Starts Docker Desktop, restarts helpers and stops this project’s server running from another checkout. Also when one dies during a run.",
    install: "Install missing tools without asking",
    installMeta: "Installs what a run needs right away. Off: asks first.",
    loading: "Loading…",
    help: "For this repository only. A program from another project is never stopped.",
  },
  ko: {
    title: "지도 실행 전 준비",
    fix: "묻지 않고 Mac 준비",
    fixMeta: "Docker Desktop을 켜고, 도우미를 다시 시작하고, 다른 폴더에서 돌고 있는 이 프로젝트 서버를 멈춰요. 실행 중에 꺼졌을 때도 그렇게 해요.",
    install: "묻지 않고 도구 설치",
    installMeta: "필요한 도구를 바로 설치해요. 끄면 먼저 물어봐요.",
    loading: "불러오는 중…",
    help: "이 저장소에만 적용돼요. 다른 프로젝트의 프로그램은 멈추지 않아요.",
  },
};

/** What getting ready may do on this Mac without asking, for this repository. */
export function GetReadySection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const settings = useReadySettings(repo.path);
  const save = useSetReadySettings(repo.path);
  const s = settings.data;
  const error = save.error ?? settings.error;
  return (
    <section className={styles.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {error && <Notice onDismiss={() => save.reset()}>{error.message}</Notice>}
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("fix")}</span>
            <span className={styles.rowMetaWrap}>{s ? t("fixMeta") : t("loading")}</span>
          </span>
          <Toggle on={s?.fix_without_asking ?? false} disabled={!s || save.isPending} label={t("fix")} onChange={(v) => s && save.mutate({ ...s, fix_without_asking: v })} />
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("install")}</span>
            <span className={styles.rowMetaWrap}>{t("installMeta")}</span>
          </span>
          <Toggle on={s?.install_without_asking ?? false} disabled={!s || save.isPending} label={t("install")} onChange={(v) => s && save.mutate({ ...s, install_without_asking: v })} />
        </div>
      </div>
      <p className={styles.help}>{t("help")}</p>
    </section>
  );
}
