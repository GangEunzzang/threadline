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
