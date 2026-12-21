import { Icon } from "@threadline/ui";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import { showKeys } from "../../../shared/keymap";
import styles from "./Assembly.module.css";
import { SPEEDS, type Replay } from "./replay";
import { clock } from "./timeline";

const text: Dict<
  "replay" | "play" | "pause" | "again" | "back" | "forward" | "position" | "positionAt" | "speed" | "speedOf" | "layers" | "layersOne" | "edits" | "start" | "inOrder" | "inOrderHint" | "loading"
> = {
  en: {
    replay: "Replay",
    play: "Play",
    pause: "Pause",
    again: "Play again",
    back: "Back one layer",
    forward: "Forward one layer",
    position: "Position",
    positionAt: "{at} of {total}",
    speed: "Speed",
    speedOf: "{n}× speed",
    layers: "{n} of {total} layers",
    layersOne: "{n} of {total} layer",
    edits: "Edit {n} of {total}",
    start: "Start",
    inOrder: "In document order",
    inOrderHint: "Nobody was watching when this design was drawn, so its layers play in the order they are in the file.",
    loading: "Getting the replay ready…",
  },
  ko: {
    replay: "다시 보기",
    play: "재생",
    pause: "일시정지",
    again: "다시 재생",
    back: "한 레이어 뒤로",
    forward: "한 레이어 앞으로",
    position: "위치",
    positionAt: "{total} 중 {at}",
    speed: "속도",
    speedOf: "{n}배속",
    layers: "레이어 {total}개 중 {n}개",
    layersOne: "레이어 {total}개 중 {n}개",
    edits: "수정 {total}개 중 {n}번째",
    start: "시작",
    inOrder: "문서 순서로 재생",
    inOrderHint: "이 디자인을 그릴 때의 기록이 없어서, 파일에 적힌 순서대로 레이어를 보여 줘요.",
    loading: "다시 보기 준비 중…",
  },
};

/** Play, pause, scrub, step by layer and change speed while a design is played back. */
export function ReplayBar({ replay }: { replay: Replay }) {
  const t = useT(text);
  const s = useStore(replay.store);
  const ended = s.ms >= s.total && s.total > 0;
  const pct = s.total > 0 ? (s.ms / s.total) * 100 : 0;
  return (
    <div className={styles.replay} role="group" aria-label={t("replay")} data-replay>
      <span className={styles.transport}>
        <button className={styles.btn} aria-label={t("back")} title={`${t("back")} ${showKeys("ArrowLeft")}`} disabled={!s.ready || s.ms <= 0} onClick={() => replay.step(-1)}>
          <Icon name="stepBack" size={14} />
        </button>
        <button className={`${styles.btn} ${styles.playBtn}`} aria-label={s.playing ? t("pause") : ended ? t("again") : t("play")} title={`${s.playing ? t("pause") : ended ? t("again") : t("play")} ${showKeys("Space")}`} disabled={!s.ready} onClick={replay.toggle}>
          <Icon name={s.playing ? "pause" : ended ? "reload" : "play"} size={14} />
        </button>
        <button className={styles.btn} aria-label={t("forward")} title={`${t("forward")} ${showKeys("ArrowRight")}`} disabled={!s.ready || ended} onClick={() => replay.step(1)}>
          <Icon name="stepForward" size={14} />
        </button>
      </span>
      <span className={styles.scrub}>
        <input
          className={styles.range}
          type="range"
          aria-label={t("position")}
          aria-valuetext={t("positionAt", { at: clock(s.ms), total: clock(s.total) })}
          min={0}
          max={Math.max(1, Math.round(s.total))}
          step={1}
          value={Math.round(s.ms)}
          disabled={!s.ready}
          ref={(n) => void n?.style.setProperty("--at", `${pct}%`)}
          onChange={(e) => {
            replay.pause();
            replay.seek(Number(e.target.value));
          }}
          onKeyDown={(e) => {
            if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
            e.preventDefault();
            e.stopPropagation();
            replay.step(e.key === "ArrowRight" ? 1 : -1);
          }}
        />
      </span>
      <span className={styles.time}>
        {clock(s.ms)} / {clock(s.total)}
      </span>
      <span className={styles.what} role="status">
        <span className={styles.whatCount}>
          {!s.ready ? t("loading") : s.step > 0 ? t("edits", { n: s.step, total: s.steps }) : t.plural(s.layers, "layersOne", "layers", { n: s.shown, total: s.layers })}
        </span>
        {s.label && (
          <span className={styles.whatName} title={s.label}>
            {s.label}
          </span>
        )}
      </span>
      {s.ready && !s.recorded && (
        <span className={styles.source} title={t("inOrderHint")}>
          {t("inOrder")}
        </span>
      )}
      <span className={styles.speed} role="radiogroup" aria-label={t("speed")}>
        {SPEEDS.map((n) => (
          <button key={n} role="radio" aria-checked={s.speed === n} aria-label={t("speedOf", { n })} className={styles.speedItem} onClick={() => replay.setSpeed(n)}>
            {n}×
          </button>
        ))}
      </span>
    </div>
  );
}
