import { useEffect, useState } from "react";

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

let diagrams = 0;

/** Draws Mermaid source as SVG in the app's tokens, again when the theme changes; null while drawing. */
export function useMermaid(source: string): { svg: string } | { error: string } | null {
  const [result, setResult] = useState<{ svg: string } | { error: string } | null>(null);
  const [theme, setTheme] = useState(0);
  useEffect(() => {
    const bump = () => setTheme((n) => n + 1);
    const q = matchMedia("(prefers-color-scheme: dark)");
    q.addEventListener("change", bump);
    const seen = new MutationObserver(bump);
    seen.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "style", "class"] });
    return () => {
      q.removeEventListener("change", bump);
      seen.disconnect();
    };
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
            attributeBackgroundColorOdd: cssVar("--tl-panel"),
            attributeBackgroundColorEven: cssVar("--tl-sunken"),
          },
        });
        const { svg } = await mermaid.render(`tl-diagram-${++diagrams}`, source);
        if (alive) setResult({ svg });
      })
      .catch((e: unknown) => {
        if (alive) setResult({ error: e instanceof Error ? e.message : String(e) });
      });
    return () => {
      alive = false;
    };
  }, [source, theme]);
  return result;
}
