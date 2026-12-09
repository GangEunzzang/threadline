import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import css from "highlight.js/lib/languages/css";
import diff from "highlight.js/lib/languages/diff";
import go from "highlight.js/lib/languages/go";
import ini from "highlight.js/lib/languages/ini";
import java from "highlight.js/lib/languages/java";
import javascript from "highlight.js/lib/languages/javascript";
import json from "highlight.js/lib/languages/json";
import kotlin from "highlight.js/lib/languages/kotlin";
import python from "highlight.js/lib/languages/python";
import rust from "highlight.js/lib/languages/rust";
import sql from "highlight.js/lib/languages/sql";
import swift from "highlight.js/lib/languages/swift";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import yaml from "highlight.js/lib/languages/yaml";

const languages = { bash, css, diff, go, ini, java, javascript, json, kotlin, python, rust, sql, swift, typescript, xml, yaml };
for (const [name, lang] of Object.entries(languages)) hljs.registerLanguage(name, lang);
hljs.registerAliases(["sh", "shell", "zsh", "console"], { languageName: "bash" });
hljs.registerAliases(["toml"], { languageName: "ini" });

/** A run of code text, with the highlight.js scope it belongs to (e.g. "keyword", "title function_"). */
export type CodePart = { scope: string | null; text: string; parts?: CodePart[] };

function walk(node: Node): CodePart[] {
  const out: CodePart[] = [];
  node.childNodes.forEach((child) => {
    if (child.nodeType === Node.TEXT_NODE) out.push({ scope: null, text: child.textContent ?? "" });
    else if (child instanceof HTMLElement) {
      const scope = [...child.classList].map((c) => c.replace(/^hljs-/, "")).join(" ") || null;
      out.push({ scope, text: "", parts: walk(child) });
    }
  });
  return out;
}

/** Coloured runs for a fenced block, or null when the language isn't one Threadline knows. Read from highlight.js output as data, never inserted as HTML. */
export function highlightCode(code: string, lang: string | undefined): CodePart[] | null {
  const name = (lang ?? "").trim().split(/\s+/)[0]?.toLowerCase();
  if (!name || !hljs.getLanguage(name)) return null;
  const html = hljs.highlight(code, { language: name, ignoreIllegals: true }).value;
  const doc = new DOMParser().parseFromString(`<pre>${html}</pre>`, "text/html");
  const pre = doc.querySelector("pre");
  return pre ? walk(pre) : null;
}

/** A run of one line, with every highlight.js scope it sits in. */
export type LinePart = { scopes: string[]; text: string };

const EXTENSIONS: Record<string, string> = {
  ts: "typescript", tsx: "typescript", mts: "typescript", cts: "typescript",
  js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript",
  py: "python", rs: "rust", go: "go", java: "java", kt: "kotlin", kts: "kotlin", swift: "swift",
  css: "css", scss: "css", json: "json", yml: "yaml", yaml: "yaml", toml: "ini", ini: "ini",
  sh: "bash", bash: "bash", zsh: "bash", sql: "sql", html: "xml", htm: "xml", xml: "xml", svg: "xml", vue: "xml",
};

export function languageOf(path: string): string | null {
  const name = path.split("/").pop() ?? "";
  if (!name.includes(".")) return null;
  return EXTENSIONS[name.split(".").pop()?.toLowerCase() ?? ""] ?? null;
}

const MAX_CHARS = 400_000;

/** The code coloured whole and cut into lines, so strings and comments that span lines keep their colour. Null for unknown languages or very large files. */
export function highlightLines(code: string, lang: string | null): LinePart[][] | null {
  if (!lang || !hljs.getLanguage(lang) || code.length > MAX_CHARS) return null;
  const html = hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
  const pre = new DOMParser().parseFromString(`<pre>${html}</pre>`, "text/html").querySelector("pre");
  if (!pre) return null;
  const lines: LinePart[][] = [[]];
  const visit = (node: Node, scopes: string[]) => {
    node.childNodes.forEach((child) => {
      if (child.nodeType === Node.TEXT_NODE) {
        (child.textContent ?? "").split("\n").forEach((text, i) => {
          if (i > 0) lines.push([]);
          if (text) lines[lines.length - 1]!.push({ scopes, text });
        });
      } else if (child instanceof HTMLElement) {
        const own = [...child.classList].map((c) => c.replace(/^hljs-/, "")).filter(Boolean);
        visit(child, [...scopes, ...own]);
      }
    });
  };
  visit(pre, []);
  return lines;
}
