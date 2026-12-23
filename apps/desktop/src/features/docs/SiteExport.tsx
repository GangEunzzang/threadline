import { useMutation, useQuery } from "@tanstack/react-query";
import { call, type SiteTool } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./SiteExport.module.css";

const text: Dict<
  "title" | "help" | "close" | "tool" | "folder" | "folderHint" | "choose" | "pick" | "summary" | "summaryOne" | "preview" | "previewHint" | "loading" | "export" | "exporting" | "done" | "next" | "again" | "never" | "more"
> = {
  en: {
    title: "Export a docs site",
    help: "Writes the docs, the generated reference and the wiki as a ready-to-build site, with a sidebar grouped by what each page is for. Nothing is built or deployed.",
    close: "Close",
    tool: "Site tool",
    folder: "Folder",
    folderHint: "A folder of its own, such as ../acme-docs",
    choose: "Choose…",
    pick: "Choose a folder for the site",
    summary: "{n} pages in {groups}",
    summaryOne: "1 page in {groups}",
    preview: "Preview",
    previewHint: "The same pages and sidebar, shown without installing anything. Diagrams are drawn in the built site.",
    loading: "Reading the docs…",
    export: "Export",
    exporting: "Writing…",
    done: "Wrote {pages} pages ({files} files, {size}) to {dir}",
    next: "To see it and build it, run in that folder:",
    again: "Export again",
    never: "Threadline never deploys the site. Open preview.html in that folder to see it in any browser.",
    more: "and {n} more",
  },
  ko: {
    title: "문서 사이트 내보내기",
    help: "문서, 자동 생성 레퍼런스, 위키를 바로 빌드할 수 있는 사이트로 써요. 사이드바는 문서의 목적별로 묶어요. 빌드하거나 배포하지 않아요.",
    close: "닫기",
    tool: "사이트 도구",
    folder: "폴더",
    folderHint: "../acme-docs 같은 전용 폴더",
    choose: "고르기…",
    pick: "사이트를 둘 폴더 고르기",
    summary: "{groups}에 {n}쪽",
    summaryOne: "{groups}에 1쪽",
    preview: "미리보기",
    previewHint: "설치 없이 같은 문서와 사이드바를 보여 줘요. 그림은 빌드한 사이트에서 그려져요.",
    loading: "문서를 읽는 중…",
    export: "내보내기",
    exporting: "쓰는 중…",
    done: "{dir}에 {pages}쪽({files}개 파일, {size})을(를) 썼어요",
    next: "보고 빌드하려면 그 폴더에서 실행해 주세요:",
    again: "다시 내보내기",
    never: "Threadline은 사이트를 배포하지 않아요. 그 폴더의 preview.html을 브라우저로 열면 볼 수 있어요.",
    more: "외 {n}개",
  },
};

const TOOLS: [SiteTool, string][] = [
  ["starlight", "Starlight"],
  ["docusaurus", "Docusaurus"],
  ["mkdocs", "MkDocs"],
];
const TOOL = "threadline.docs.site.tool";
const DIR = "threadline.docs.site.dir";

async function pickFolder(title: string): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const folder = await open({ directory: true, multiple: false, title });
    return typeof folder === "string" ? folder : null;
  } catch {
    return null;
  }
}

export function sizeText(bytes: number): string {
  return bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function SiteExport({ repo, onClose }: { repo: string; onClose: () => void }) {
  const t = useT(text);
  const id = useId();
  const ref = useRef<HTMLDialogElement>(null);
  const [tool, setTool] = useState<SiteTool>(() => (localStorage.getItem(TOOL) as SiteTool | null) ?? "starlight");
  const [dir, setDir] = useState(() => localStorage.getItem(`${DIR}.${repo}`) ?? "");
  const plan = useQuery({ queryKey: ["doc-site", repo, tool], queryFn: () => call("docs.site_plan", { repo, tool }), staleTime: 5_000 });
  const run = useMutation({ mutationFn: () => call("docs.site_export", { repo, tool, dir }), onSuccess: () => localStorage.setItem(`${DIR}.${repo}`, dir) });
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const pick = (next: SiteTool) => {
    localStorage.setItem(TOOL, next);
    setTool(next);
    run.reset();
  };
  const groups = plan.data?.groups ?? [];
  const names = groups.map((g) => g.label);
  const shown = names.slice(0, 4).join(", ") + (names.length > 4 ? ` ${t("more", { n: names.length - 4 })}` : "");
  const done = run.data;
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby={id}>
      <header className={styles.head}>
        <span className={styles.headText}>
          <h2 id={id} className={styles.title}>
            {t("title")}
          </h2>
          <p className={styles.help}>{t("help")}</p>
        </span>
        <Button kind="ghost" aria-label={t("close")} title={t("close")} icon={<Icon name="x" size={14} />} onClick={() => ref.current?.close()} />
      </header>
      <div className={styles.body}>
        {(plan.error ?? run.error) && <Notice onDismiss={() => run.reset()}>{(plan.error ?? run.error)?.message ?? ""}</Notice>}
        <div className={styles.row}>
          <span className={styles.label}>{t("tool")}</span>
          <div className={styles.seg} role="radiogroup" aria-label={t("tool")}>
            {TOOLS.map(([k, label]) => (
              <button key={k} role="radio" aria-checked={tool === k} className={styles.segItem} onClick={() => pick(k)}>
                {label}
              </button>
            ))}
          </div>
        </div>
        <div className={styles.row}>
          <label className={styles.label} htmlFor={`${id}-dir`}>
            {t("folder")}
          </label>
          <input id={`${id}-dir`} className={styles.input} value={dir} placeholder={t("folderHint")} spellCheck={false} onChange={(e) => (setDir(e.target.value), run.reset())} />
          <Button onClick={() => void pickFolder(t("pick")).then((f) => f && (setDir(f), run.reset()))}>{t("choose")}</Button>
        </div>
        <section className={styles.preview} aria-label={t("preview")}>
          <div className={styles.bar}>
            <span className={styles.dots} aria-hidden>
              <i />
              <i />
              <i />
            </span>
            <span className={styles.address}>{dir.trim() ? `${dir.trim().replace(/\/$/, "")}/preview.html` : "preview.html"}</span>
            <span className={styles.count}>{plan.data ? t.plural(plan.data.pages, "summaryOne", "summary", { groups: shown }) : t("loading")}</span>
          </div>
          {plan.data ? <iframe className={styles.frame} srcDoc={plan.data.preview} sandbox="" title={t("preview")} /> : <div className={styles.frame} aria-busy="true" />}
        </section>
        <p className={styles.hint}>{t("previewHint")}</p>
        {done && (
          <section className={styles.done} role="status">
            <span className={styles.doneLine}>
              <Icon name="check" size={12} />
              {t("done", { pages: done.pages, files: done.files, size: sizeText(done.bytes), dir: done.dir })}
            </span>
            <span className={styles.hint}>{t("next")}</span>
            <pre className={styles.commands}>{done.commands.join("\n")}</pre>
          </section>
        )}
      </div>
      <footer className={styles.foot}>
        <span className={styles.footNote}>{t("never")}</span>
        <Button kind="primary" disabled={!dir.trim() || !plan.data || run.isPending} onClick={() => run.mutate()}>
          {run.isPending ? t("exporting") : done ? t("again") : t("export")}
        </Button>
      </footer>
    </dialog>
  );
}
