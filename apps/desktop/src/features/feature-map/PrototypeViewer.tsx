import { useMutation, useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type MouseEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { Shot } from "../../entities/run";
import { flatten, goBack, goNext, goPrev, goTo, inside, journeyStart, linksOf, screenStart, startNav, type Nav } from "./prototypeModel";
import styles from "./PrototypeViewer.module.css";

const text: Dict<
  | "title" | "loading" | "empty" | "back" | "prev" | "next" | "of" | "end" | "restart" | "close" | "export" | "exporting" | "saved" | "missing"
  | "hint" | "fileName" | "htmlFiles" | "screens" | "leadsTo" | "reachedFrom" | "goesTo"
> = {
  en: {
    title: "Prototype",
    loading: "Putting the screens together…",
    empty: "No screens yet. Run a screen’s journeys; once a run passes with screenshots, its steps show up here.",
    back: "Back",
    prev: "Previous step",
    next: "Next step",
    of: "{n} of {total}",
    end: "End of the prototype",
    restart: "Start over",
    close: "Close",
    export: "Export HTML",
    exporting: "Exporting…",
    saved: "Saved to {path}",
    missing: "Not in it yet, no passing run with screenshots: {names}",
    hint: "Click the screen to go to the next step.",
    fileName: "prototype.html",
    htmlFiles: "Web page",
    screens: "Screens",
    leadsTo: "Leads to",
    reachedFrom: "Reached from",
    goesTo: "Opens {screen}",
  },
  ko: {
    title: "프로토타입",
    loading: "화면을 모으는 중…",
    empty: "아직 화면 없음. 스크린샷을 남기고 통과한 실행이 있어야 단계가 보임.",
    back: "뒤로",
    prev: "이전 단계",
    next: "다음 단계",
    of: "{total}장 중 {n}",
    end: "프로토타입 끝",
    restart: "처음부터",
    close: "닫기",
    export: "HTML 내보내기",
    exporting: "내보내는 중…",
    saved: "저장됨: {path}",
    missing: "빠진 화면(통과한 실행 없음): {names}",
    hint: "화면을 누르면 다음 단계",
    fileName: "prototype.html",
    htmlFiles: "웹 페이지",
    screens: "화면",
    leadsTo: "다음 화면",
    reachedFrom: "이전 화면",
    goesTo: "{screen} 열기",
  },
};

const PAD = 0.006;

/** The map's last passing runs as a click-through prototype: click the screen or its hotspot to go on. */
export function PrototypeViewer({ repo, onClose }: { repo: string; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const proto = useQuery({ queryKey: ["prototype", repo], queryFn: () => call("map.prototype", { repo }) });
  const [nav, setNav] = useState<Nav>(startNav);
  const [flash, setFlash] = useState(false);
  const exported = useMutation({
    mutationFn: async () => {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({ title: t("export"), defaultPath: t("fileName"), filters: [{ name: t("htmlFiles"), extensions: ["html"] }] });
      return path ? call("map.prototype_export", { repo, path }) : null;
    },
  });
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  useEffect(() => {
    if (!flash) return;
    const id = window.setTimeout(() => setFlash(false), 400);
    return () => window.clearTimeout(id);
  }, [flash]);

  const spots = proto.data ? flatten(proto.data) : [];
  const total = spots.length;
  const spot = spots[nav.at];
  const screen = spot && proto.data?.screens[spot.screen];
  const journey = spot && screen?.journeys[spot.journey];

  const nameOf = (id: string) => proto.data?.screens.find((s) => s.id === id)?.name ?? id;
  const links = screen && proto.data ? linksOf(proto.data, screen.id) : { out: [], in: [] };
  const target = spot?.data.go ? screenStart(spots, proto.data, spot.data.go) : -1;

  const onFrame = (e: MouseEvent<HTMLButtonElement>) => {
    const h = spot?.data.hotspot;
    if (h && e.detail > 0) {
      const box = e.currentTarget.getBoundingClientRect();
      if (!inside(h, (e.clientX - box.left) / box.width, (e.clientY - box.top) / box.height)) {
        setFlash(true);
        setNav((n) => goNext(n, total));
        return;
      }
    }
    setNav((n) => (target >= 0 ? goTo(n, target, total) : goNext(n, total)));
  };

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      onClose={onClose}
      aria-label={t("title")}
      onKeyDown={(e) => {
        if (e.target instanceof HTMLInputElement) return;
        if (e.key === "ArrowRight") setNav((n) => goNext(n, total));
        if (e.key === "ArrowLeft") setNav((n) => goPrev(n, total));
        if (e.key === "Backspace") setNav(goBack);
      }}
    >
      <header className={styles.head}>
        <span className={styles.title}>{t("title")}</span>
        <Button kind="ghost" disabled={nav.back.length === 0} onClick={() => setNav(goBack)}>
          {t("back")}
        </Button>
        <span className={styles.where}>
          {screen && journey && !nav.ended && (
            <>
              <b>{screen.name}</b> · {journey.name} · {t("of", { n: (spot?.frame ?? 0) + 1, total: spot?.count ?? 0 })}
            </>
          )}
        </span>
        <Button kind="ghost" aria-label={t("prev")} disabled={total === 0 || (!nav.ended && nav.at === 0)} onClick={() => setNav((n) => goPrev(n, total))}>
          <Icon name="back" />
        </Button>
        <Button kind="ghost" aria-label={t("next")} disabled={total === 0 || nav.ended} onClick={() => setNav((n) => goNext(n, total))}>
          <Icon name="chev" />
        </Button>
        <Button disabled={total === 0 || exported.isPending} onClick={() => exported.mutate()}>
          {exported.isPending ? t("exporting") : t("export")}
        </Button>
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("close")}
        </Button>
      </header>
      {exported.error && <Notice onDismiss={() => exported.reset()}>{exported.error.message}</Notice>}
      {exported.data && (
        <Notice tone="info" onDismiss={() => exported.reset()}>
          {t("saved", { path: exported.data })}
        </Notice>
      )}
      <div className={styles.body}>
        {proto.data && total > 0 && (
          <nav className={styles.nav} aria-label={t("screens")}>
            {proto.data.screens.map((s, si) => (
              <div key={s.id} className={styles.screen}>
                <span className={styles.screenName}>{s.name}</span>
                <code className={styles.route}>{s.route}</code>
                {s.journeys.map((j, ji) => (
                  <button
                    key={`${ji}-${j.name}`}
                    className={styles.journey}
                    aria-current={!nav.ended && spot?.screen === si && spot.journey === ji}
                    onClick={() => setNav((n) => goTo(n, journeyStart(spots, si, ji), total))}
                  >
                    <span>{j.name}</span>
                    <span className={styles.count}>{j.frames.length}</span>
                  </button>
                ))}
              </div>
            ))}
            {proto.data.missing.length > 0 && <p className={styles.missing}>{t("missing", { names: proto.data.missing.join(", ") })}</p>}
          </nav>
        )}
        <div className={styles.stage}>
          {proto.error && <Notice>{proto.error.message}</Notice>}
          {!proto.data && !proto.error && <p className={styles.help}>{t("loading")}</p>}
          {proto.data && total === 0 && (
            <div className={styles.empty}>
              <p className={styles.help}>{t("empty")}</p>
              {proto.data.missing.length > 0 && <p className={styles.help}>{t("missing", { names: proto.data.missing.join(", ") })}</p>}
            </div>
          )}
          {nav.ended && total > 0 && (
            <div className={styles.end}>
              <p>{t("end")}</p>
              <Button kind="primary" onClick={() => setNav((n) => goTo(n, 0, total))}>
                {t("restart")}
              </Button>
            </div>
          )}
          {spot && !nav.ended && (
            <>
              <button className={`${styles.frame} ${flash ? styles.flash : ""}`} title={t("hint")} aria-label={`${spot.data.name || journey?.name || ""} · ${t("next")}`} onClick={onFrame}>
                <Shot key={`${spot.data.run}/${spot.data.screenshot}`} repo={repo} run={spot.data.run} name={spot.data.screenshot} className={styles.shot} alt={spot.data.name} />
                {spot.data.hotspot && (
                  <svg className={styles.spots} viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden>
                    <rect x={spot.data.hotspot.x - PAD} y={spot.data.hotspot.y - PAD} width={spot.data.hotspot.w + 2 * PAD} height={spot.data.hotspot.h + 2 * PAD} rx={0.01} />
                  </svg>
                )}
              </button>
              <div className={styles.caption}>
                {spot.data.name && <b>{spot.data.name}</b>}
                {spot.data.detail && <span>{spot.data.detail}</span>}
                {target >= 0 && spot.data.go && <span>{t("goesTo", { screen: nameOf(spot.data.go) })}</span>}
              </div>
              {(links.out.length > 0 || links.in.length > 0) && (
                <div className={styles.links}>
                  {([["leadsTo", links.out], ["reachedFrom", links.in]] as const).map(
                    ([label, list]) =>
                      list.length > 0 && (
                        <span key={label} className={styles.linkRow}>
                          <span className={styles.linkLabel}>{t(label)}</span>
                          {list.map((l) => {
                            const id = label === "leadsTo" ? l.to : l.from;
                            const at = screenStart(spots, proto.data, id);
                            return (
                              <Button key={`${l.from}-${l.to}`} kind="ghost" disabled={at < 0} onClick={() => setNav((n) => goTo(n, at, total))}>
                                {nameOf(id)} · {l.via}
                              </Button>
                            );
                          })}
                        </span>
                      ),
                  )}
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </dialog>
  );
}
