import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { useState } from "react";
import { ago } from "../../shared/time";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { DesignFrame } from "./DesignFrame";
import { useCaptureFeature, useMatchDesign, useSignIn } from "./api";
import styles from "./Design.module.css";

const text: Dict<
  | "title" | "lead" | "address" | "capture" | "capturing" | "captureAgain" | "signIn" | "signInHint" | "design" | "built" | "notYet"
  | "shotAlt" | "match" | "matchHint" | "sent"
> = {
  en: {
    title: "Does the built screen match the design?",
    lead: "Capture the running app next to the approved design. The agent can't see your screen, so this is how it finds out.",
    address: "Page address",
    capture: "Capture and compare",
    capturing: "Capturing…",
    captureAgain: "Capture again",
    signIn: "Sign in to the page…",
    signInHint: "If the page needs a login, sign in once in the window that opens. It uses the preview’s browser profile, so the preview and later captures stay signed in.",
    design: "Approved design",
    built: "Running app",
    notYet: "Not captured yet",
    shotAlt: "The running app at {url}",
    match: "Ask the agent to match the design",
    matchHint: "Sends both to the agent with what to fix.",
    sent: "Sent. The agent is working on it in the chat.",
  },
  ko: {
    title: "만든 화면이 시안과 같나요?",
    lead: "실행 중인 앱을 캡처해 승인한 시안 옆에 놓아요. 에이전트는 화면을 볼 수 없어서, 이렇게 보여 줘야 차이를 알아요.",
    address: "페이지 주소",
    capture: "캡처해서 비교",
    capturing: "캡처하는 중…",
    captureAgain: "다시 캡처",
    signIn: "페이지 로그인…",
    signInHint: "로그인이 필요한 페이지면, 열리는 창에서 한 번 로그인하세요. 미리보기의 브라우저 프로필을 같이 써서 미리보기와 이후 캡처가 로그인된 상태로 열려요.",
    design: "승인한 시안",
    built: "실행 중인 앱",
    notYet: "아직 캡처 안 함",
    shotAlt: "{url}에서 실행 중인 앱",
    match: "시안대로 맞춰 달라고 하기",
    matchHint: "두 화면을 에이전트에게 보내고 고칠 점을 알려요.",
    sent: "보냈어요. 에이전트가 채팅에서 작업하고 있어요.",
  },
};

export function Compare({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const approved = feature.design?.approved;
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const last = useQuery({
    queryKey: ["designs.last_capture", repo, feature.design?.screen],
    queryFn: () => call("designs.last_capture", { repo, screen: feature.design?.screen ?? "" }),
    enabled: !!feature.design,
  });
  const [url, setUrl] = useState<string | null>(null);
  const address = url ?? last.data?.url ?? setup.data?.config.preview?.url ?? "http://localhost:3000";
  const capture = useCaptureFeature(repo, feature.id);
  const signIn = useSignIn(repo);
  const match = useMatchDesign(repo, feature.id);
  const shot = capture.data ?? last.data ?? null;
  if (!approved) return null;
  const running = !!feature.last_run?.running;
  return (
    <section className={styles.compare} aria-label={t("title")}>
      <h3 className={styles.compareTitle}>{t("title")}</h3>
      <p className={styles.refsLead}>{t("lead")}</p>
      <form
        className={styles.refCapture}
        onSubmit={(e) => {
          e.preventDefault();
          capture.mutate({ url: address, reference: false }, { onSuccess: () => void last.refetch() });
        }}
      >
        <input className={styles.refInput} aria-label={t("address")} value={address} onChange={(e) => setUrl(e.target.value)} spellCheck={false} />
        <Button type="submit" disabled={capture.isPending}>
          {capture.isPending ? t("capturing") : shot ? t("captureAgain") : t("capture")}
        </Button>
        <Button type="button" kind="ghost" title={t("signInHint")} disabled={signIn.isPending} onClick={() => signIn.mutate(address)}>
          {t("signIn")}
        </Button>
      </form>
      {(capture.error ?? signIn.error ?? match.error) && (
        <Notice onDismiss={() => (capture.reset(), signIn.reset(), match.reset())}>{(capture.error ?? signIn.error ?? match.error)?.message ?? ""}</Notice>
      )}
      <div className={styles.compareGrid}>
        <figure className={styles.compareCell}>
          <figcaption className={styles.compareCaption}>
            {t("design")} · {approved.title}
          </figcaption>
          <DesignFrame repo={repo} id={feature.id} path={approved.path} title={approved.title} version={feature.updated_ms} />
        </figure>
        <figure className={styles.compareCell}>
          <figcaption className={styles.compareCaption}>
            {t("built")}
            {shot && ` · ${shot.url} · ${ago(shot.at_ms)}`}
          </figcaption>
          {shot ? <img className={styles.compareShot} src={`data:image/png;base64,${shot.png_base64}`} alt={t("shotAlt", { url: shot.url })} /> : <p className={styles.refsNone}>{t("notYet")}</p>}
        </figure>
      </div>
      {shot && (
        <div className={styles.compareActions}>
          <Button
            kind="primary"
            icon={<Icon name="agents" size={13} />}
            disabled={match.isPending || running}
            onClick={() =>
              match.mutate({
                shot: shot.path,
                text: `The running screen doesn't match the approved design yet. The attached screenshot is the running app at ${shot.url}; the design is ${approved.path} (${approved.title}). Compare them region by region (layout, spacing, type sizes, colors, components) and change the code until the running screen matches the design. Use the app's existing components and tokens, and keep the surrounding app shell as it is.`,
              })
            }
          >
            {t("match")}
          </Button>
          <span className={styles.refsLead}>{match.isSuccess ? t("sent") : t("matchHint")}</span>
        </div>
      )}
    </section>
  );
}
