import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type MapView, type PhotosView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { photosAsk } from "./photosModel";
import styles from "./Photos.module.css";

const text: Dict<"offer" | "offerHelp" | "take" | "again" | "starting" | "taking" | "stop" | "signIn" | "signInHelp" | "openSignIn" | "opening" | "signedIn" | "failed" | "doneOne" | "doneMany" | "missedOne" | "missedMany" | "ok"> = {
  en: {
    offer: "See the real screens here",
    offerHelp: "Threadline starts your web app and photographs each page. It only opens them; nothing is clicked.",
    take: "Take photos",
    again: "Take again",
    starting: "Starting your web app…",
    taking: "Taking photos · {done} of {total} · {name}",
    stop: "Stop",
    signIn: "Every page looks the same, so the app is probably asking to sign in",
    signInHelp: "Sign in once in the browser that opens, then take the photos again. Threadline never sees the password.",
    openSignIn: "Open the sign-in browser",
    opening: "Opening…",
    signedIn: "I signed in, take again",
    failed: "Couldn’t take the photos",
    doneOne: "Photographed {n} screen",
    doneMany: "Photographed {n} screens",
    missedOne: "{n} didn’t open or led to another page: {names}",
    missedMany: "{n} didn’t open or led to another page: {names}",
    ok: "OK",
  },
  ko: {
    offer: "실제 화면을 여기서 볼 수 있어요",
    offerHelp: "Threadline이 웹을 켜고 페이지를 하나씩 열어 사진을 찍어요. 열기만 하고 아무것도 누르지 않아요.",
    take: "실제 화면 찍기",
    again: "다시 찍기",
    starting: "웹을 켜는 중…",
    taking: "화면 찍는 중 · {total}개 중 {done}개 · {name}",
    stop: "멈추기",
    signIn: "모든 페이지가 똑같이 보여요. 로그인이 필요한 것 같아요",
    signInHelp: "열리는 브라우저에서 한 번만 로그인한 뒤 다시 찍으세요. 비밀번호는 Threadline에 보이지 않아요.",
    openSignIn: "로그인 창 열기",
    opening: "여는 중…",
    signedIn: "로그인했어요, 다시 찍기",
    failed: "화면을 찍지 못했어요",
    doneOne: "화면 {n}개를 찍었어요",
    doneMany: "화면 {n}개를 찍었어요",
    missedOne: "열리지 않거나 다른 페이지로 넘어간 화면 {n}개: {names}",
    missedMany: "열리지 않거나 다른 페이지로 넘어간 화면 {n}개: {names}",
    ok: "확인",
  },
};

export function useTakePhotos(repo: string) {
  const client = useQueryClient();
  const put = (photos: PhotosView | null) => client.setQueryData<MapView>(["map", repo], (old) => (old ? { ...old, photos } : old));
  const take = useMutation({ mutationFn: () => call("map.photos_take", { repo, screen: null }), onSuccess: put });
  const stop = useMutation({ mutationFn: () => call("map.photos_stop", { repo }), onSuccess: put });
  return { take, stop };
}

/** A screen as it was last photographed in the running app. */
export function ScreenPhoto({ repo, screen, at, full = false, className, alt }: { repo: string; screen: string; at: number; full?: boolean; className?: string; alt: string }) {
  const photo = useQuery({ queryKey: ["mapPhoto", repo, screen, at, full], queryFn: () => call("map.photo", { repo, screen, full }), staleTime: Infinity });
  return photo.data ? <img className={className} src={photo.data} alt={alt} /> : <span className={className} aria-hidden />;
}

/** Offers photos of the real pages, then says how taking them goes. */
export function PhotosStrip({ repo, view, take, stop }: { repo: string; view: MapView } & ReturnType<typeof useTakePhotos>) {
  const t = useT(text);
  const signIn = useMutation({ mutationFn: () => call("map.photos_sign_in", { repo }) });
  const ask = photosAsk(view);
  const p = view.photos;
  const error = take.error ?? signIn.error;
  if (!ask) return null;
  const again = (
    <Button kind={ask === "offer" ? "primary" : "secondary"} disabled={take.isPending} onClick={() => take.mutate()}>
      {t(ask === "offer" ? "take" : ask === "sign_in" ? "signedIn" : "again")}
    </Button>
  );
  const taken = p ? p.done - p.missed.length : 0;
  return (
    <section className={styles.strip} aria-label={t("take")}>
      <div className={styles.words} role="status">
        <strong>
          {ask === "offer" && t("offer")}
          {ask === "going" && p && (p.phase === "starting" ? t("starting") : t("taking", { done: p.done, total: p.total, name: p.current ?? "" }))}
          {ask === "sign_in" && t("signIn")}
          {ask === "failed" && t("failed")}
          {ask === "done" && t.plural(taken, "doneOne", "doneMany")}
        </strong>
        {ask === "offer" && <span className={styles.help}>{t("offerHelp")}</span>}
        {ask === "sign_in" && <span className={styles.help}>{t("signInHelp")}</span>}
        {ask === "failed" && p?.error && <span className={styles.error}>{p.error}</span>}
        {ask === "done" && p && p.missed.length > 0 && <span className={styles.help}>{t.plural(p.missed.length, "missedOne", "missedMany", { names: p.missed.join(", ") })}</span>}
        {ask === "going" && p && <progress className={styles.bar} max={p.total} value={p.done} />}
      </div>
      <span className={styles.actions}>
        {ask === "sign_in" && (
          <Button kind="primary" disabled={signIn.isPending} onClick={() => signIn.mutate()}>
            {signIn.isPending ? t("opening") : t("openSignIn")}
          </Button>
        )}
        {(ask === "offer" || ask === "sign_in" || ask === "failed") && again}
        {(ask === "going" || ask === "done") && (
          <Button kind="ghost" disabled={stop.isPending} onClick={() => stop.mutate()}>
            {t(ask === "going" ? "stop" : "ok")}
          </Button>
        )}
      </span>
      {error && <Notice onDismiss={() => (take.reset(), signIn.reset())}>{error.message}</Notice>}
    </section>
  );
}
