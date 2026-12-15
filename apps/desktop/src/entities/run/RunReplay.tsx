import { useQuery } from "@tanstack/react-query";
import { call, type MapRun } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Shot } from "./Runs";
import { shotIndexes } from "./runModel";
import styles from "./RunReplay.module.css";

const text: Dict<"replay" | "loading" | "play" | "pause" | "frames" | "step"> = {
  en: { replay: "Replay of the run", loading: "Loading the recording…", play: "Play", pause: "Pause", frames: "No recording, so the step screenshots play in order", step: "{n} of {total} · {name}" },
  ko: { replay: "실행 다시 보기", loading: "녹화 불러오는 중…", play: "재생", pause: "일시 정지", frames: "녹화가 없어 단계 스크린샷을 차례로 보여 줘요", step: "{total}장 중 {n} · {name}" },
};

/** A finished run played back: its recording, or its step screenshots one after another. */
export function RunReplay({ repo, run }: { repo: string; run: MapRun }) {
  const t = useT(text);
  const video = useQuery({ queryKey: ["runFile", repo, run.id, run.video], queryFn: () => call("map.run_file", { repo, run: run.id, name: run.video ?? "" }), enabled: Boolean(run.video), staleTime: Infinity });
  const shots = shotIndexes(run);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  const recorded = Boolean(run.video) && !video.isError;
  useEffect(() => {
    if (recorded || !playing || shots.length < 2) return;
    const id = window.setInterval(() => setFrame((f) => (f + 1) % shots.length), 1400);
    return () => window.clearInterval(id);
  }, [recorded, playing, shots.length]);
  if (recorded) {
    if (!video.data) return <div className={styles.waiting}>{t("loading")}</div>;
    return <video className={styles.media} src={video.data} controls muted playsInline aria-label={t("replay")} />;
  }
  const at = shots[frame % Math.max(1, shots.length)];
  const step = at !== undefined ? run.steps[at] : undefined;
  if (!step?.screenshot) return null;
  return (
    <div className={styles.flip}>
      <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.media} alt={step.name} />
      <span className={styles.bar}>
        {shots.length > 1 && (
          <Button kind="ghost" onClick={() => setPlaying(!playing)}>
            {playing ? t("pause") : t("play")}
          </Button>
        )}
        <span className={styles.meta}>{shots.length > 1 ? t("step", { n: (frame % shots.length) + 1, total: shots.length, name: step.name }) : step.name}</span>
      </span>
      <span className={styles.meta}>{t("frames")}</span>
    </div>
  );
}
