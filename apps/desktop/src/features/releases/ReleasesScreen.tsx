import type { EnvView, RepoInfo, ReleasesView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict, type T } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { Page, PageTitle } from "../../shared/ui";
import { useSetupDialog } from "../../shared/setupDialog";
import { ago } from "../../shared/time";
import { useReleases } from "./api";
import { activeRelease } from "./model";
import { NewRelease, PreviewBranch } from "./NewRelease";
import { ReleaseNotes } from "./ReleaseNotes";
import { ReleaseCard } from "./ReleaseCard";
import styles from "./Releases.module.css";

const text: Dict<
  | "releases"
  | "lede"
  | "newRelease"
  | "preview"
  | "editEnvs"
  | "heroEmpty"
  | "emptyHelp"
  | "emptyAction"
  | "environments"
  | "history"
  | "noHistory"
  | "nothingLive"
  | "live"
  | "preview_kind"
  | "staging"
  | "production"
  | "reload"
  | "now"
  | "smoke"
  | "smokeOne"
  | "noSmoke"
  | "stepBuild"
  | "stepDeploy"
  | "stepHealth"
  | "stepSmoke"
  | "stepApprove"
> = {
  en: {
    releases: "Releases",
    lede: "Deploy with your own commands and keep the release notes.",
    newRelease: "New release",
    preview: "Preview a branch",
    editEnvs: "Edit environments",
    heroEmpty: "No environments yet",
    emptyHelp: "Add one and Threadline runs your deploy command for it, then asks before production. Your app stays where it is hosted.",
    emptyAction: "Set up environments",
    environments: "Environments",
    history: "History",
    noHistory: "No releases yet. Start one to deploy the last commit and check it.",
    nothingLive: "Nothing deployed yet",
    live: "Release {n} · {commit} · {when}",
    preview_kind: "Branch preview",
    staging: "Staging",
    production: "Production",
    reload: "Reload",
    now: "Now",
    smoke: "Smoke runs use {n} map screens with journey commands.",
    smokeOne: "Smoke runs use {n} map screen with a journey command.",
    noSmoke: "No smoke run: no map screen has a journey command yet.",
    stepBuild: "build",
    stepDeploy: "deploy to {env}",
    stepHealth: "health check",
    stepSmoke: "smoke run",
    stepApprove: "your approval, then {env}",
  },
  ko: {
    releases: "릴리스",
    lede: "내 배포 명령으로 배포하고 릴리스 노트를 남겨요.",
    newRelease: "새 릴리스",
    preview: "브랜치 미리보기",
    editEnvs: "환경 고치기",
    heroEmpty: "아직 배포 환경 없음",
    emptyHelp: "환경을 추가하면 내 배포 명령으로 배포하고, 프로덕션 전에 물어봐요. 앱은 지금 호스팅하는 곳에 그대로 있어요.",
    emptyAction: "환경 설정하기",
    environments: "환경",
    history: "기록",
    noHistory: "아직 릴리스가 없어요. 릴리스를 시작하면 마지막 커밋을 배포하고 확인해요.",
    nothingLive: "아직 배포한 게 없어요",
    live: "릴리스 {n} · {commit} · {when}",
    preview_kind: "브랜치 미리보기",
    staging: "스테이징",
    production: "프로덕션",
    reload: "다시 불러오기",
    now: "진행 중",
    smoke: "스모크 점검은 사용 흐름 명령이 있는 지도 화면 {n}개로 해요.",
    smokeOne: "스모크 점검은 사용 흐름 명령이 있는 지도 화면 {n}개로 해요.",
    noSmoke: "스모크 점검 없음: 사용 흐름 명령이 있는 지도 화면이 아직 없어요.",
    stepBuild: "빌드",
    stepDeploy: "{env} 배포",
    stepHealth: "상태 확인",
    stepSmoke: "스모크 점검",
    stepApprove: "승인 후 {env}",
  },
};

function EnvCard({ env }: { env: EnvView }) {
  const t = useT(text);
  const e = env.environment;
  const kind = e.kind === "preview" ? t("preview_kind") : t(e.kind);
  return (
    <li className={styles.env}>
      <span className={styles.envHead}>
        <span className={styles.envName} title={e.name}>
          {e.name}
        </span>
        <span className={styles.envKind}>{kind}</span>
      </span>
      {env.url.includes("{branch}") && (
        <span className={styles.template} title={env.url}>
          {env.url}
        </span>
      )}
      {env.url && !env.url.includes("{branch}") && (
        <a className={styles.url} href={env.url} target="_blank" rel="noreferrer" title={env.url}>
          {env.url}
        </a>
      )}
      <span className={env.live ? styles.envLive : styles.hint}>{env.live != null ? t("live", { n: env.live, commit: (env.live_commit ?? "").slice(0, 7), when: ago(env.live_ms ?? 0) }) : t("nothingLive")}</span>
    </li>
  );
}

function Skeleton() {
  return (
    <div className={styles.skeleton} aria-hidden>
      <span className={styles.bone} />
      <span className={styles.bone} />
      <span className={styles.bone} />
    </div>
  );
}

function pipelineSteps(view: ReleasesView, t: T<keyof (typeof text)["en"]>): string {
  const envs = view.config.environments;
  const parts: string[] = [];
  if (view.config.build) parts.push(t("stepBuild"));
  for (const e of envs.filter((x) => x.kind === "staging")) {
    parts.push(t("stepDeploy", { env: e.name }));
    if (e.health) parts.push(t("stepHealth"));
    if (view.smoke_screens > 0) parts.push(t("stepSmoke"));
  }
  const prod = envs.find((x) => x.kind === "production");
  if (prod) parts.push(t("stepApprove", { env: prod.name }));
  return parts.join(" → ");
}

export function ReleasesScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const releases = useReleases(repo.path);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const [opened, setOpened] = useState<{ repo: string; kind: "release" | "preview" } | null>(null);
  const composer = opened?.repo === repo.path ? opened.kind : null;
  const setComposer = (kind: "release" | "preview" | null) => setOpened(kind && { repo: repo.path, kind });
  const v = releases.data;
  const configured = (v?.config.environments.length ?? 0) > 0;
  const active = v ? activeRelease(v) : undefined;
  const hasPreview = v?.environments.some((e) => e.environment.kind === "preview");
  const hasRelease = v?.environments.some((e) => e.environment.kind !== "preview");

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("releases") }]}
        tools={
          configured && (
            <span className={styles.headActions}>
              <Button kind="ghost" onClick={() => openSetup(true)}>
                {t("editEnvs")}
              </Button>
              {hasPreview && (
                <Button kind="ghost" onClick={() => setComposer("preview")} disabled={active?.state === "running"}>
                  {t("preview")}
                </Button>
              )}
            </span>
          )
        }
        primary={
          configured &&
          hasRelease && (
            <Button kind={active?.state === "waiting_for_user" ? "secondary" : "primary"} onClick={() => setComposer("release")} disabled={active?.state === "running"}>
              {t("newRelease")}
            </Button>
          )
        }
      />
      <div className={styles.scroll}>
        <Page>
          {releases.error && (
            <div className={styles.errorBox}>
              <Notice>{releases.error.message}</Notice>
              <Button onClick={() => void releases.refetch()}>{t("reload")}</Button>
            </div>
          )}
          <PageTitle title={t("releases")} sub={t("lede")} />
          {releases.isLoading && <Skeleton />}
          {v && !configured && (
            <section className={styles.card} aria-label={t("heroEmpty")}>
              <div className={styles.cardHead}>
                <span className={styles.cardText}>
                  <h2 className={styles.cardTitle}>{t("heroEmpty")}</h2>
                  <p className={styles.cardHelp}>{t("emptyHelp")}</p>
                </span>
                <Button kind="primary" onClick={() => openSetup(true)}>
                  {t("emptyAction")}
                </Button>
              </div>
            </section>
          )}
          {v && <ReleaseNotes repo={repo.path} />}
          {v && configured && (
            <>
              {composer === "release" && <NewRelease repo={repo.path} steps={pipelineSteps(v, t)} onDone={() => setComposer(null)} />}
              {composer === "preview" && <PreviewBranch repo={repo.path} view={v} onDone={() => setComposer(null)} />}
              {active && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("now")}</h2>
                  <ReleaseCard key={`active-${active.id}`} repo={repo.path} release={active} view={v} open primary />
                </section>
              )}
              <section className={styles.section}>
                <h2 className={styles.sectionTitle}>{t("environments")}</h2>
                <ul className={styles.envs}>
                  {v.environments.map((e) => (
                    <EnvCard key={e.environment.name} env={e} />
                  ))}
                </ul>
                <p className={styles.hint}>{v.smoke_screens > 0 ? t.plural(v.smoke_screens, "smokeOne", "smoke") : t("noSmoke")}</p>
              </section>
              <section className={styles.section}>
                <h2 className={styles.sectionTitle}>{t("history")}</h2>
                {v.releases.filter((r) => r.id !== active?.id).length === 0 ? (
                  <p className={styles.hint}>{t("noHistory")}</p>
                ) : (
                  <div className={styles.history}>
                    {v.releases
                      .filter((r) => r.id !== active?.id)
                      .map((r) => (
                        <ReleaseCard key={r.id} repo={repo.path} release={r} view={v} />
                      ))}
                  </div>
                )}
              </section>
            </>
          )}
        </Page>
      </div>
    </>
  );
}
