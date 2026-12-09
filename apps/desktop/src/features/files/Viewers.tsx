import { Button } from "@threadline/ui";
import { useEffect, useMemo, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useTheme } from "../../shared/theme";
import { detectDelimiter, parseCsv } from "./csv";
import { PanZoom } from "./Inspect";
import { sized } from "./panzoom";
import styles from "./Files.module.css";

const text: Dict<"more" | "shown" | "diagramFailed" | "drawing" | "pdf" | "empty"> = {
  en: {
    more: "Show {n} more",
    shown: "Showing {shown} of {total} rows",
    diagramFailed: "Couldn’t draw this diagram: {error}",
    drawing: "Drawing…",
    pdf: "PDF preview",
    empty: "This file is empty.",
  },
  ko: {
    more: "{n}행 더 보기",
    shown: "{total}행 중 {shown}행 표시",
    diagramFailed: "다이어그램을 그리지 못함: {error}",
    drawing: "그리는 중…",
    pdf: "PDF 미리보기",
    empty: "빈 파일",
  },
};

export function ImageView({ src, name }: { src: string; name: string }) {
  return (
    <div className={styles.imageWrap}>
      <img className={styles.image} src={src} alt={name} />
    </div>
  );
}

export function PdfView({ src }: { src: string }) {
  const t = useT(text);
  const url = useMemo(() => {
    const base64 = src.slice(src.indexOf(",") + 1);
    const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
    return URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
  }, [src]);
  useEffect(() => () => URL.revokeObjectURL(url), [url]);
  return <iframe className={styles.pdf} src={url} title={t("pdf")} />;
}

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

let diagrams = 0;


export function MermaidView({ source }: { source: string }) {
  const t = useT(text);
  const theme = useTheme((s) => s.theme);
  const [result, setResult] = useState<{ svg: string } | { error: string } | null>(null);
  const [scheme, setScheme] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const q = matchMedia("(prefers-color-scheme: dark)");
    const on = () => setScheme(q.matches);
    q.addEventListener("change", on);
    return () => q.removeEventListener("change", on);
  }, []);
  useEffect(() => {
    let alive = true;
    void import("mermaid")
      .then(async ({ default: mermaid }) => {
        mermaid.initialize({
          startOnLoad: false,
          securityLevel: "strict",
          theme: "base",
          fontFamily: cssVar("--tl-font"),
          themeVariables: {
            background: cssVar("--tl-panel"),
            primaryColor: cssVar("--tl-panel"),
            primaryTextColor: cssVar("--tl-ink"),
            primaryBorderColor: cssVar("--tl-line-strong"),
            secondaryColor: cssVar("--tl-accent-soft"),
            tertiaryColor: cssVar("--tl-sunken"),
            lineColor: cssVar("--tl-muted"),
            textColor: cssVar("--tl-ink"),
            mainBkg: cssVar("--tl-panel"),
            nodeBorder: cssVar("--tl-line-strong"),
            clusterBkg: cssVar("--tl-sunken"),
            edgeLabelBackground: cssVar("--tl-panel"),
          },
        });
        const { svg } = await mermaid.render(`tl-diagram-${++diagrams}`, source);
        if (alive) setResult({ svg: sized(svg) });
      })
      .catch((e: unknown) => {
        if (alive) setResult({ error: e instanceof Error ? e.message : String(e) });
      });
    return () => {
      alive = false;
    };
  }, [source, theme, scheme]);
  if (!result) return <p className={styles.viewerNote}>{t("drawing")}</p>;
  if ("error" in result) return <p className={styles.viewerError}>{t("diagramFailed", { error: result.error.split("\n")[0] ?? "" })}</p>;
  return (
    <PanZoom fitKey={result.svg}>
      <div className={styles.diagram} dangerouslySetInnerHTML={{ __html: result.svg }} />
    </PanZoom>
  );
}

const PAGE = 500;

export function useCsv(source: string, path: string) {
  return useMemo(() => parseCsv(source, detectDelimiter(source, path)), [source, path]);
}

export function CsvView({ rows }: { rows: string[][] }) {
  const t = useT(text);
  const [limit, setLimit] = useState(PAGE);
  const [head, ...body] = rows;
  if (!head) return <p className={styles.viewerNote}>{t("empty")}</p>;
  const shown = body.slice(0, limit);
  const width = Math.max(head.length, ...shown.slice(0, 50).map((r) => r.length));
  const cols = Array.from({ length: width }, (_, i) => i);
  return (
    <div className={styles.csvWrap}>
      <table className={styles.csv}>
        <thead>
          <tr>
            {cols.map((i) => (
              <th key={i}>{head[i] ?? ""}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {shown.map((r, i) => (
            <tr key={i}>
              {cols.map((c) => (
                <td key={c}>{r[c] ?? ""}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {body.length > limit && (
        <div className={styles.csvMore}>
          <span>{t("shown", { shown: limit.toLocaleString(), total: body.length.toLocaleString() })}</span>
          <Button onClick={() => setLimit(limit + PAGE * 4)}>{t("more", { n: Math.min(PAGE * 4, body.length - limit).toLocaleString() })}</Button>
        </div>
      )}
    </div>
  );
}
