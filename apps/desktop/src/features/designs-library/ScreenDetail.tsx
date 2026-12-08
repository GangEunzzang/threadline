import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type ScreenVersion, type ScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { DesignFrame } from "../../shared/DesignFrame";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago, relativeTime } from "../../shared/time";
import { useCapture, useLastCapture, useLibrary, useVersionHtml } from "./api";
import styles from "./Designs.module.css";
import { statusText, TONE } from "./status";

const text: Dict<
  | "runningApp" | "capturing" | "captureAgain" | "capture" | "designV" | "built" | "notCaptured" | "shotAlt" | "startApp" | "startAppWith"
  | "startAppWithEnd" | "startAppRest"
  | "matchDescription" | "loading" | "noDesigns" | "designs" | "versionsLabel" | "versionOne" | "versionMany" | "approved" | "optionOne"
  | "optionMany" | "about" | "file" | "madeIn" | "sideNote" | "askMatch" | "askMatchHint"
> = {
  en: {
    runningApp: "Running app",
    capturing: "Capturing…",
    captureAgain: "Capture again",
    capture: "Capture",
    designV: "Design · v{round}",
    built: "Built",
    notCaptured: "not captured yet",
    shotAlt: "The running app at {url}",
    startApp: "Start your app",
    startAppWith: " with ",
    startAppWithEnd: "",
    startAppRest: ", enter the page’s address above, and capture it to compare.",
    matchDescription:
      'Make the "{screen}" screen match its design\n\nThe design is {path} ({title}, from {feature}). Compare the running screen with it and change the code until they match. Keep using the project\'s components and design tokens.',
    loading: "Loading…",
    noDesigns: "This screen has no designs anymore.",
    designs: "Designs",
    versionsLabel: "Versions",
    versionOne: "{n} version",
    versionMany: "{n} versions",
    approved: "Approved",
    optionOne: "{n} option",
    optionMany: "{n} options",
    about: "About this version",
    file: "File",
    madeIn: "Made in",
    sideNote: "Its spec, chat and checks are in that feature.",
    askMatch: "Ask an agent to match this design",
    askMatchHint: "Starts a new feature with this design as its goal.",
  },
  ko: {
    runningApp: "실행 중인 앱",
    capturing: "캡처하는 중…",
    captureAgain: "다시 캡처",
    capture: "캡처",
    designV: "디자인 · v{round}",
    built: "빌드 결과",
    notCaptured: "아직 캡처 안 함",
    shotAlt: "{url}에서 실행 중인 앱",
    startApp: "앱을 실행하고",
    startAppWith: " (",
    startAppWithEnd: ")",
    startAppRest: " 위에 페이지 주소를 넣은 뒤 캡처하면 비교할 수 있어요.",
    matchDescription:
      '"{screen}" 화면을 디자인과 똑같이 맞춰 주세요\n\n디자인은 {path} ({title}, {feature}에서 나옴)예요. 실행 중인 화면과 비교해 같아질 때까지 코드를 고쳐 주세요. 프로젝트의 컴포넌트와 디자인 토큰을 계속 써 주세요.',
    loading: "불러오는 중…",
    noDesigns: "이 화면에는 이제 디자인이 없어요.",
    designs: "디자인",
    versionsLabel: "버전",
    versionOne: "버전 {n}개",
    versionMany: "버전 {n}개",
    approved: "승인됨",
    optionOne: "시안 {n}개",
    optionMany: "시안 {n}개",
    about: "이 버전 정보",
    file: "파일",
    madeIn: "만든 곳",
    sideNote: "스펙, 채팅, 점검은 그 기능에 있어요.",
    askMatch: "에이전트에게 이 디자인대로 맞추라고 하기",
    askMatchHint: "이 디자인을 목표로 새 기능을 시작해요.",
  },
};

function Compare({ repo, screen, version }: { repo: RepoInfo; screen: ScreenView; version: ScreenVersion }) {
  const t = useT(text);
  const html = useVersionHtml(repo.path, version.feature, version.path);
  const last = useLastCapture(repo.path, screen.screen);
  const setup = useQuery({ queryKey: keys.setup(repo.path), queryFn: () => call("repo.setup", { repo: repo.path }), staleTime: 60_000 });
  const capture = useCapture(repo.path, screen.screen);
  const [url, setUrl] = useState<string | null>(null);
  const value = url ?? last.data?.url ?? setup.data?.config.preview?.url ?? "http://localhost:3000";
  const built = last.data;
  return (
    <div className={styles.compare}>
      <form
        className={styles.captureBar}
        onSubmit={(e) => {
          e.preventDefault();
          capture.mutate(value);
        }}
      >
        <label className={styles.captureLabel} htmlFor="capture-url">
          {t("runningApp")}
        </label>
        <input id="capture-url" className={styles.captureInput} value={value} onChange={(e) => setUrl(e.target.value)} spellCheck={false} />
        <Button type="submit" disabled={capture.isPending}>
          {capture.isPending ? t("capturing") : built ? t("captureAgain") : t("capture")}
        </Button>
      </form>
      {capture.error && <Notice onDismiss={() => capture.reset()}>{capture.error.message}</Notice>}
      <div className={styles.pair}>
        <figure className={styles.side2}>
          <figcaption className={styles.pairHead}>
            <span>{t("designV", { round: version.round })}</span>
            <span className={styles.muted}>{version.feature}</span>
          </figcaption>
          <DesignFrame html={html.data} title={version.title} large error={html.error?.message} />
        </figure>
        <figure className={styles.side2}>
          <figcaption className={styles.pairHead}>
            <span>{t("built")}</span>
            <span className={styles.muted}>{built ? `${built.url} · ${ago(built.at_ms)}` : t("notCaptured")}</span>
          </figcaption>
          {built ? (
            <img className={styles.shot} src={`data:image/png;base64,${built.png_base64}`} alt={t("shotAlt", { url: built.url })} />
          ) : (
            <div className={styles.noShot}>
              <p>
                {t("startApp")}
                {setup.data?.config.preview?.command ? (
                  <>
                    {t("startAppWith")}
                    <code>{setup.data.config.preview.command}</code>
                    {t("startAppWithEnd")}
                  </>
                ) : null}
                {t("startAppRest")}
              </p>
            </div>
          )}
        </figure>
      </div>
    </div>
  );
}

export function ScreenDetail({ repo, screen: name }: { repo: RepoInfo; screen: string }) {
  const t = useT(text);
  const st = useT(statusText);
  const library = useLibrary(repo.path);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const [picked, setPicked] = useState<number>(0);
  const screen = library.data?.find((s) => s.screen === name);
  const match = useMutation({
    mutationFn: (version: ScreenVersion) =>
      call("feature.create", {
        repo: repo.path,
        description: t("matchDescription", { screen: screen?.title ?? "", path: version.path, title: version.title, feature: version.feature }),
      }),
    onSuccess: (feature) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: feature.id });
    },
  });

  if (library.error) return <Notice>{library.error.message}</Notice>;
  if (!library.data) return <p className={styles.loading}>{t("loading")}</p>;
  if (!screen) return <Notice>{t("noDesigns")}</Notice>;
  const version = screen.versions[picked] ?? screen.latest;

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("designs"), to: { name: "designs" } }, { label: screen.title }]}
        right={
          <span className={`${styles.status} ${styles[TONE[screen.status]]}`}>
            <span className={styles.dot} />
            {st(screen.status)}
          </span>
        }
      />
      <div className={styles.body}>
        <nav className={styles.versions} aria-label={t("versionsLabel")}>
          <span className={styles.versionsTitle}>
            {t.plural(screen.versions.length, "versionOne", "versionMany")}
          </span>
          <ol className={styles.versionList}>
            {screen.versions.map((v, i) => (
              <li key={`${v.feature}-${v.round}`}>
                <button className={i === picked ? styles.versionOn : styles.version} aria-current={i === picked} onClick={() => setPicked(i)}>
                  <span className={styles.versionTitle}>
                    v{v.round} · {v.title}
                  </span>
                  <span className={styles.versionMeta}>
                    {v.feature} · {relativeTime(v.at_ms)}
                  </span>
                  <span className={v.approved ? styles.versionApproved : styles.versionMeta}>{v.approved ? t("approved") : t.plural(v.options, "optionOne", "optionMany")}</span>
                </button>
              </li>
            ))}
          </ol>
        </nav>
        <div className={styles.center}>
          <Compare key={`${version.feature}-${version.round}`} repo={repo} screen={screen} version={version} />
        </div>
        <aside className={styles.side} aria-label={t("about")}>
          <h2 className={styles.sideTitle}>{t("file")}</h2>
          <code className={styles.path}>{version.path}</code>
          <h2 className={styles.sideTitle}>{t("madeIn")}</h2>
          <button className={styles.link} onClick={() => go({ name: "feature", id: version.feature })}>
            {version.feature} · {version.feature_title}
          </button>
          <p className={styles.sideNote}>{t("sideNote")}</p>
          <span className={styles.spacer} />
          {match.error && <Notice onDismiss={() => match.reset()}>{match.error.message}</Notice>}
          <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={match.isPending} onClick={() => match.mutate(version)}>
            {t("askMatch")}
          </Button>
          <span className={styles.hint}>{t("askMatchHint")}</span>
        </aside>
      </div>
    </>
  );
}
