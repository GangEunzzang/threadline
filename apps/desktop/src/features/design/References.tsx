import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { pickImages, useCaptureFeature, useSignIn } from "./api";
import styles from "./Design.module.css";

const text: Dict<
  | "title" | "lead" | "addImages" | "pickTitle" | "address" | "capture" | "capturing" | "signIn" | "signInHint" | "remove" | "none"
> = {
  en: {
    title: "Existing screens to match",
    lead: "Add screenshots of nearby screens, or capture one from the running app. The agent draws the options to look like them.",
    addImages: "Add screenshots",
    pickTitle: "Screenshots of existing screens",
    address: "Page address",
    capture: "Capture",
    capturing: "Capturing…",
    signIn: "Sign in to the page…",
    signInHint: "If the page needs a login, sign in once in the window that opens. It uses the preview’s browser profile, so the preview and later captures stay signed in.",
    remove: "Remove {name}",
    none: "None yet. The agent still reads the closest screens in the code.",
  },
  ko: {
    title: "맞춰야 할 기존 화면",
    lead: "비슷한 기존 화면의 스크린샷을 넣거나, 실행 중인 앱에서 캡처하세요. 에이전트가 그 화면처럼 보이게 시안을 그려요.",
    addImages: "스크린샷 추가",
    pickTitle: "기존 화면 스크린샷",
    address: "페이지 주소",
    capture: "캡처",
    capturing: "캡처하는 중…",
    signIn: "페이지 로그인…",
    signInHint: "로그인이 필요한 페이지면, 열리는 창에서 한 번 로그인하세요. 미리보기의 브라우저 프로필을 같이 써서 미리보기와 이후 캡처가 로그인된 상태로 열려요.",
    remove: "{name} 빼기",
    none: "아직 없어요. 그래도 에이전트가 코드에서 가장 가까운 화면을 찾아 읽어요.",
  },
};

const fileName = (path: string) => path.split("/").pop() ?? path;

export function References({ repo, feature, value, onChange }: { repo: string; feature: FeatureView; value: string[]; onChange: (next: string[]) => void }) {
  const t = useT(text);
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const [url, setUrl] = useState<string | null>(null);
  const address = url ?? setup.data?.config.preview?.url ?? "http://localhost:3000";
  const capture = useCaptureFeature(repo, feature.id);
  const signIn = useSignIn(repo);
  const add = (paths: string[]) => onChange([...value, ...paths.filter((p) => !value.includes(p))]);
  return (
    <section className={styles.refs} aria-label={t("title")}>
      <span className={styles.label}>{t("title")}</span>
      <p className={styles.refsLead}>{t("lead")}</p>
      {value.length === 0 ? (
        <p className={styles.refsNone}>{t("none")}</p>
      ) : (
        <ul className={styles.refList}>
          {value.map((p) => (
            <li key={p} className={styles.refItem}>
              <code>{fileName(p)}</code>
              <button className={styles.refRemove} aria-label={t("remove", { name: fileName(p) })} onClick={() => onChange(value.filter((v) => v !== p))}>
                <Icon name="x" size={11} />
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        className={styles.refCapture}
        onSubmit={(e) => {
          e.preventDefault();
          capture.mutate({ url: address, reference: true }, { onSuccess: (c) => add([c.path]) });
        }}
      >
        <Button type="button" onClick={() => void pickImages(t("pickTitle")).then(add)}>
          {t("addImages")}
        </Button>
        <input className={styles.refInput} aria-label={t("address")} value={address} onChange={(e) => setUrl(e.target.value)} spellCheck={false} />
        <Button type="submit" disabled={capture.isPending}>
          {capture.isPending ? t("capturing") : t("capture")}
        </Button>
        <Button type="button" kind="ghost" title={t("signInHint")} disabled={signIn.isPending} onClick={() => signIn.mutate(address)}>
          {t("signIn")}
        </Button>
      </form>
      {(capture.error ?? signIn.error) && <Notice onDismiss={() => (capture.reset(), signIn.reset())}>{(capture.error ?? signIn.error)?.message ?? ""}</Notice>}
    </section>
  );
}
