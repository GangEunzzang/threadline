import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type Starter, type StarterKind } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Starters.module.css";

const text: Dict<
  | "body" | "loading" | "found" | "added" | "writes" | "runs" | "needs" | "unverified" | "file" | "useOnMap" | "add" | "confirm" | "write" | "writing"
  | "cancel" | "wrote" | "wroteMap" | "exists" | "stacks"
> = {
  en: {
    body: "The command the map runs for each screen. It saves a screenshot per step for Runs and the prototype.",
    loading: "Looking for your stack…",
    found: "Found",
    added: "Added",
    writes: "File",
    runs: "Journey command",
    needs: "Needs",
    unverified: "Not yet run on a device by Threadline. Run it once and check the screenshots.",
    file: "Show the file",
    useOnMap: "Use it for journeys without a command",
    add: "Add to repository…",
    confirm: "Write {path} into this repository?",
    write: "Write file",
    writing: "Writing…",
    cancel: "Cancel",
    wrote: "Wrote {path}.",
    wroteMap: "Wrote {path}. {n} journeys use it now.",
    exists: "Already in this repository.",
    stacks: "Stacks",
  },
  ko: {
    body: "지도가 화면마다 실행하는 명령. 단계마다 스크린샷을 남겨 실행 기록과 프로토타입에 써요.",
    loading: "스택을 찾는 중…",
    found: "찾음",
    added: "추가됨",
    writes: "파일",
    runs: "사용 흐름 명령",
    needs: "필요",
    unverified: "Threadline이 아직 기기에서 돌려 보지 않은 명령. 한 번 실행해 스크린샷 확인 필요.",
    file: "파일 내용 보기",
    useOnMap: "명령이 없는 사용 흐름에 쓰기",
    add: "저장소에 추가…",
    confirm: "{path} 파일을 이 저장소에 쓸까요?",
    write: "파일 쓰기",
    writing: "쓰는 중…",
    cancel: "취소",
    wrote: "{path} 파일 추가됨.",
    wroteMap: "{path} 파일 추가됨. 사용 흐름 {n}개가 이 명령 사용.",
    exists: "이 저장소에 이미 있음.",
    stacks: "스택",
  },
};

export function useStarters(repo: string) {
  return useQuery({ queryKey: ["starters", repo], queryFn: () => call("setup.starters", { repo }) });
}

/** Offers a journey command per stack and writes the chosen one into the repository after the person confirms. */
export function Starters({ repo }: { repo: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const starters = useStarters(repo);
  const [chosen, setChosen] = useState<StarterKind | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [useOnMap, setUseOnMap] = useState(true);
  const write = useMutation({
    mutationFn: (kind: StarterKind) => call("setup.write_starter", { repo, kind, use_on_map: useOnMap }),
    onSuccess: () => {
      setConfirming(false);
      void client.invalidateQueries({ queryKey: ["starters", repo] });
      void client.invalidateQueries({ queryKey: ["map", repo] });
    },
  });
  if (starters.error) return <Notice>{starters.error.message}</Notice>;
  if (!starters.data) return <span>{t("loading")}</span>;
  const s: Starter | undefined = starters.data.find((x) => x.kind === chosen) ?? starters.data[0];
  if (!s) return null;
  const pick = (kind: StarterKind) => {
    setChosen(kind);
    setConfirming(false);
    write.reset();
  };
  return (
    <>
      <span>{t("body")}</span>
      <span className={styles.chips} role="radiogroup" aria-label={t("stacks")}>
        {starters.data.map((x) => (
          <button key={x.kind} role="radio" aria-checked={x.kind === s.kind} className={styles.chip} onClick={() => pick(x.kind)}>
            <span className={styles.chipLabel}>{x.platform}</span>
            <span className={styles.chipSub}>{x.label}</span>
            {x.exists ? <span className={styles.tagOk}>{t("added")}</span> : x.found && <span className={styles.tag}>{t("found")}</span>}
          </button>
        ))}
      </span>
      <dl className={styles.facts}>
        {s.found && (
          <>
            <dt>{t("found")}</dt>
            <dd>
              <code>{s.found}</code>
            </dd>
          </>
        )}
        <dt>{t("writes")}</dt>
        <dd>
          <code>{s.path}</code>
        </dd>
        <dt>{t("runs")}</dt>
        <dd>
          <code>{s.command}</code>
        </dd>
        <dt>{t("needs")}</dt>
        <dd>
          <code>{s.needs}</code>
        </dd>
      </dl>
      {!s.verified && <span className={styles.warn}>{t("unverified")}</span>}
      <details className={styles.file} open={confirming}>
        <summary>{t("file")}</summary>
        <pre data-selectable>{s.body}</pre>
      </details>
      {write.error && <Notice onDismiss={() => write.reset()}>{write.error.message}</Notice>}
      {write.data && (
        <Notice tone="info" onDismiss={() => write.reset()}>
          {write.data.journeys > 0 ? t("wroteMap", { path: write.data.path, n: write.data.journeys }) : t("wrote", { path: write.data.path })}
        </Notice>
      )}
      {s.exists ? (
        !write.data && <span className={styles.hint}>{t("exists")}</span>
      ) : confirming ? (
        <span className={styles.confirm}>
          <span className={styles.confirmText}>{t("confirm", { path: s.path })}</span>
          <label className={styles.check}>
            <input type="checkbox" checked={useOnMap} onChange={(e) => setUseOnMap(e.target.checked)} />
            {t("useOnMap")}
          </label>
          <span className={styles.actions}>
            <Button kind="ghost" onClick={() => setConfirming(false)}>
              {t("cancel")}
            </Button>
            <Button kind="primary" disabled={write.isPending} onClick={() => write.mutate(s.kind)}>
              {write.isPending ? t("writing") : t("write")}
            </Button>
          </span>
        </span>
      ) : (
        <span>
          <Button onClick={() => setConfirming(true)}>{t("add")}</Button>
        </span>
      )}
    </>
  );
}
