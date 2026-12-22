import { useQuery } from "@tanstack/react-query";
import { call, type RepoLayout } from "@threadline/api-client";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./NewFeature.module.css";

const text: Dict<"only" | "big" | "files" | "file" | "folders" | "note" | "none"> = {
  en: {
    only: "Check out only some folders",
    big: "{n} files here. A partial checkout makes the feature folder quicker to create and lighter on disk.",
    files: "{n} files",
    file: "1 file",
    folders: "Folders to check out",
    note: "Files at the top of the repository always come along. Check out everything later from Build → Commit.",
    none: "Pick at least one folder.",
  },
  ko: {
    only: "일부 폴더만 체크아웃",
    big: "파일 {n}개. 일부만 체크아웃하면 기능 폴더를 더 빨리 만들고 디스크를 덜 씀",
    files: "파일 {n}개",
    file: "파일 1개",
    folders: "체크아웃할 폴더",
    note: "저장소 맨 위 파일은 항상 포함. 나중에 빌드 → 커밋에서 전체 체크아웃 가능",
    none: "폴더를 하나 이상 골라 주세요.",
  },
};

/** Picked folders, or null for a full checkout. */
export function usePartialChoice() {
  return useState<string[] | null>(null);
}

export function PartialCheckout({ repo, value, onChange, disabled }: { repo: string; value: string[] | null; onChange: (v: string[] | null) => void; disabled: boolean }) {
  const t = useT(text);
  const layout = useQuery({ queryKey: ["repo-layout", repo], queryFn: () => call("repo.layout", { repo }), staleTime: 300_000 });
  const l: RepoLayout | undefined = layout.data;
  const [chosen, setPicked] = useState<string[] | null>(null);
  if (!l?.large) return null;
  const picked = chosen ?? l.suggested;
  const on = value !== null;
  const toggle = (path: string) => {
    const next = picked.includes(path) ? picked.filter((p) => p !== path) : [...picked, path];
    setPicked(next);
    onChange(next);
  };
  const folders = l.folders.filter((f) => f.path !== "threadline");
  return (
    <div className={styles.partial}>
      <label className={styles.partialToggle}>
        <input type="checkbox" checked={on} disabled={disabled} onChange={(e) => onChange(e.target.checked ? picked : null)} />
        <span className={styles.partialText}>
          <span className={styles.partialTitle}>{t("only")}</span>
          <span className={styles.branchNote}>{t("big", { n: l.files.toLocaleString() })}</span>
        </span>
      </label>
      {on && (
        <>
          <ul className={styles.folders} aria-label={t("folders")}>
            {folders.map((f) => (
              <li key={f.path}>
                <label className={f.path.includes("/") ? styles.folderNested : styles.folder}>
                  <input type="checkbox" checked={picked.includes(f.path)} disabled={disabled} onChange={() => toggle(f.path)} />
                  <span className={styles.folderPath} title={f.path}>
                    {f.path}
                  </span>
                  <span className={styles.folderCount}>{f.files === 1 ? t("file") : t("files", { n: f.files.toLocaleString() })}</span>
                </label>
              </li>
            ))}
          </ul>
          <span className={styles.branchNote}>{picked.length ? t("note") : t("none")}</span>
        </>
      )}
    </div>
  );
}
