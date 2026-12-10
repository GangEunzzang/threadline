import { call, type FeatureId, type FileContent } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { lazy, Suspense, useRef, useState, type ReactNode } from "react";
import { useComposerRefs } from "../../shared/composerRefs";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useBaseFile, useFile, useFileDir, useSaveFile } from "./api";
import { ImageCompare } from "../../shared/ImageCompare";
import type { Selection } from "./CodeEditor";
import { baseName, dirtyKey, formatSize, useFiles, viewerFor } from "./model";
import { CsvView, ImageView, MermaidView, PdfView, useCsv } from "./Viewers";
import styles from "./Files.module.css";

const text: Dict<
  | "loading" | "addToChat" | "addTitle" | "askAbout" | "preview" | "diagram" | "table" | "source"
  | "large" | "truncated" | "binary" | "tooLarge" | "pages" | "pagesOne" | "rows" | "rowsOne"
> = {
  en: {
    loading: "Opening…",
    addToChat: "Add to chat",
    addTitle: "Ask the agent about this file, or the selected lines",
    askAbout: "Ask about this",
    preview: "Preview",
    diagram: "Diagram",
    table: "Table",
    source: "Source",
    large: "Large file ({size}). Opens read-only.",
    truncated: "Showing the first {size} only.",
    binary: "Binary file · {size}. It can’t be shown here.",
    tooLarge: "Too large to preview here ({size}).",
    pages: "{n} pages",
    pagesOne: "{n} page",
    rows: "{n} rows",
    rowsOne: "{n} row",
  },
  ko: {
    loading: "여는 중…",
    addToChat: "채팅에 추가",
    addTitle: "이 파일이나 선택한 줄에 대해 에이전트에게 묻기",
    askAbout: "이것에 대해 묻기",
    preview: "미리보기",
    diagram: "다이어그램",
    table: "표",
    source: "소스",
    large: "큰 파일({size}) · 읽기 전용",
    truncated: "앞부분 {size}만 표시",
    binary: "바이너리 파일 · {size} · 여기서 표시 불가",
    tooLarge: "미리보기에 너무 큰 파일({size})",
    pages: "{n}쪽",
    pagesOne: "{n}쪽",
    rows: "{n}행",
    rowsOne: "{n}행",
  },
};

export type MarkdownRenderer = (props: { source: string; path: string; open: (path: string) => void; image: (path: string) => Promise<string>; scope: string }) => ReactNode;

const MAX_SNIPPET = 6000;

const CodeEditor = lazy(() => import("./CodeEditor").then((m) => ({ default: m.CodeEditor })));

type Props = { repo: string; id: FeatureId; fileKey: string; path: string; renderMarkdown: MarkdownRenderer; onOpen: (path: string) => void };

export function FileView({ repo, id, fileKey, path, renderMarkdown, onOpen }: Props) {
  const t = useT(text);
  const file = useFile(repo, id, path);
  if (file.error) return <div className={styles.fileError}><Notice>{file.error.message}</Notice></div>;
  if (!file.data) return <p className={styles.viewerNote}>{t("loading")}</p>;
  return <Loaded repo={repo} id={id} fileKey={fileKey} path={path} renderMarkdown={renderMarkdown} onOpen={onOpen} file={file.data} />;
}

function Loaded({ repo, id, fileKey, path, file, renderMarkdown, onOpen }: Props & { file: FileContent }) {
  const t = useT(text);
  const save = useSaveFile(repo, id);
  const addRef = useComposerRefs((s) => s.add);
  const reveal = useFiles((s) => s.reveal);
  const viewer = viewerFor(path, file.kind);
  const changed = useFileDir(repo, id, "").data?.changes.find((c) => c.path === path)?.status;
  const before = useBaseFile(repo, id, path, viewer === "image" && changed === "modified");
  const beforeSrc = before.data?.kind === "image" ? before.data.body : null;
  const rich = viewer === "markdown" || viewer === "mermaid" || viewer === "csv";
  const [mode, setMode] = useState<"view" | "source">("view");
  const showSource = rich && mode === "source";
  const selectionRef = useRef<() => Selection>(() => null);
  const csv = useCsv(viewer === "csv" ? (file.body ?? "") : "", path);

  const addToChat = (sel: Selection) => {
    const tooLong = sel ? sel.text.length > MAX_SNIPPET : false;
    addRef(id, {
      kind: "file",
      id: `file:${path}:${sel?.from ?? ""}-${sel?.to ?? ""}`,
      path,
      from: sel?.from ?? null,
      to: sel?.to ?? null,
      text: sel && !tooLong ? sel.text : null,
    });
    document.getElementById("composer")?.focus();
  };

  const notices: string[] = [];
  if (file.kind === "text" && file.size > 1024 * 1024) notices.push(t("large", { size: formatSize(file.size) }));
  if (file.kind === "text" && file.truncated) notices.push(t("truncated", { size: formatSize(file.body?.length ?? 0) }));

  const meta =
    viewer === "pdf" && file.pages
      ? t.plural(file.pages, "pagesOne", "pages", { n: file.pages })
      : viewer === "csv" && !showSource
        ? t.plural(Math.max(0, csv.length - 1), "rowsOne", "rows", { n: Math.max(0, csv.length - 1).toLocaleString() })
        : formatSize(file.size);

  const toolbar = (
    <div className={styles.toolbar}>
      <span className={styles.crumb} title={path}>
        {path.includes("/") && <span className={styles.crumbDir}>{path.slice(0, path.lastIndexOf("/") + 1)}</span>}
        <span className={styles.crumbName}>{baseName(path)}</span>
        <span className={styles.crumbMeta}>{meta}</span>
      </span>
      {rich && (
        <span className={styles.segment} role="group">
          <button aria-pressed={!showSource} className={!showSource ? styles.segOn : styles.seg} onClick={() => setMode("view")}>
            {viewer === "mermaid" ? t("diagram") : viewer === "csv" ? t("table") : t("preview")}
          </button>
          <button aria-pressed={showSource} className={showSource ? styles.segOn : styles.seg} onClick={() => setMode("source")}>
            {t("source")}
          </button>
        </span>
      )}
      <Button
        kind="ghost"
        icon={<Icon name="send" size={14} />}
        title={t("addTitle")}
        onClick={() => addToChat(selectionRef.current())}
      >
        {viewer === "csv" && !showSource ? t("askAbout") : t("addToChat")}
      </Button>
    </div>
  );

  if (viewer === "code" || showSource) {
    return (
      <div className={styles.fileBody}>
        {notices.map((n) => (
          <div key={n} className={styles.fileNotice}>
            <Notice tone="info">{n}</Notice>
          </div>
        ))}
        <Suspense fallback={<p className={styles.viewerNote}>{t("loading")}</p>}>
          <CodeEditor
            sessionKey={dirtyKey(fileKey, path)}
            file={file}
            readOnly={file.read_only}
            reveal={reveal}
            toolbar={toolbar}
            selectionRef={selectionRef}
            onSave={(body, version) => save.mutateAsync({ path, text: body, version })}
          />
        </Suspense>
      </div>
    );
  }

  return (
    <div className={styles.fileBody}>
      {toolbar}
      <div className={styles.viewer}>
        {viewer === "binary" && <p className={styles.viewerNote}>{t("binary", { size: formatSize(file.size) })}</p>}
        {(viewer === "image" || viewer === "pdf") && !file.body && <p className={styles.viewerNote}>{t("tooLarge", { size: formatSize(file.size) })}</p>}
        {viewer === "image" && file.body && (beforeSrc ? <ImageCompare before={beforeSrc} after={file.body} name={baseName(path)} fill /> : <ImageView src={file.body} name={baseName(path)} />)}
        {viewer === "pdf" && file.body && <PdfView src={file.body} />}
        {viewer === "mermaid" && <MermaidView source={file.body ?? ""} />}
        {viewer === "csv" && <CsvView rows={csv} />}
        {viewer === "markdown" && (
          <div className={styles.markdown}>
            {renderMarkdown({
              source: file.body ?? "",
              path,
              scope: `${repo}#${id}`,
              open: onOpen,
              image: (p) => call("files.read", { repo, id, path: p }).then((f) => f.body ?? Promise.reject(new Error(p))),
            })}
          </div>
        )}
      </div>
    </div>
  );
}

