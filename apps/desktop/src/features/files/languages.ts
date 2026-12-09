import type { Extension } from "@codemirror/state";

type Lang = { name: string; load: () => Promise<Extension> };

type Parser = Parameters<typeof import("@codemirror/language").StreamLanguage.define>[0];

const stream = <T>(mod: Promise<T>, pick: (m: T) => Parser) =>
  Promise.all([import("@codemirror/language"), mod]).then(([l, m]) => l.StreamLanguage.define(pick(m)));

const js = (o: { jsx?: boolean; typescript?: boolean }) => () => import("@codemirror/lang-javascript").then((m) => m.javascript(o));

const BY_EXT: Record<string, Lang> = {
  js: { name: "JavaScript", load: js({}) },
  mjs: { name: "JavaScript", load: js({}) },
  cjs: { name: "JavaScript", load: js({}) },
  jsx: { name: "JavaScript React", load: js({ jsx: true }) },
  ts: { name: "TypeScript", load: js({ typescript: true }) },
  mts: { name: "TypeScript", load: js({ typescript: true }) },
  cts: { name: "TypeScript", load: js({ typescript: true }) },
  tsx: { name: "TypeScript React", load: js({ jsx: true, typescript: true }) },
  json: { name: "JSON", load: () => import("@codemirror/lang-json").then((m) => m.json()) },
  jsonc: { name: "JSON", load: () => import("@codemirror/lang-json").then((m) => m.json()) },
  py: { name: "Python", load: () => import("@codemirror/lang-python").then((m) => m.python()) },
  rs: { name: "Rust", load: () => import("@codemirror/lang-rust").then((m) => m.rust()) },
  css: { name: "CSS", load: () => import("@codemirror/lang-css").then((m) => m.css()) },
  scss: { name: "SCSS", load: () => import("@codemirror/lang-css").then((m) => m.css()) },
  html: { name: "HTML", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  htm: { name: "HTML", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  vue: { name: "Vue", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  svelte: { name: "Svelte", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  svg: { name: "SVG", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  xml: { name: "XML", load: () => import("@codemirror/lang-html").then((m) => m.html()) },
  md: { name: "Markdown", load: () => import("@codemirror/lang-markdown").then((m) => m.markdown()) },
  mdx: { name: "Markdown", load: () => import("@codemirror/lang-markdown").then((m) => m.markdown()) },
  markdown: { name: "Markdown", load: () => import("@codemirror/lang-markdown").then((m) => m.markdown()) },
  yml: { name: "YAML", load: () => import("@codemirror/lang-yaml").then((m) => m.yaml()) },
  yaml: { name: "YAML", load: () => import("@codemirror/lang-yaml").then((m) => m.yaml()) },
  sql: { name: "SQL", load: () => import("@codemirror/lang-sql").then((m) => m.sql()) },
  java: { name: "Java", load: () => import("@codemirror/lang-java").then((m) => m.java()) },
  go: { name: "Go", load: () => import("@codemirror/lang-go").then((m) => m.go()) },
  c: { name: "C", load: () => import("@codemirror/lang-cpp").then((m) => m.cpp()) },
  h: { name: "C", load: () => import("@codemirror/lang-cpp").then((m) => m.cpp()) },
  cc: { name: "C++", load: () => import("@codemirror/lang-cpp").then((m) => m.cpp()) },
  cpp: { name: "C++", load: () => import("@codemirror/lang-cpp").then((m) => m.cpp()) },
  hpp: { name: "C++", load: () => import("@codemirror/lang-cpp").then((m) => m.cpp()) },
  m: { name: "Objective-C", load: () => stream(import("@codemirror/legacy-modes/mode/clike"), (m) => m.objectiveC) },
  sh: { name: "Shell", load: () => stream(import("@codemirror/legacy-modes/mode/shell"), (m) => m.shell) },
  bash: { name: "Shell", load: () => stream(import("@codemirror/legacy-modes/mode/shell"), (m) => m.shell) },
  zsh: { name: "Shell", load: () => stream(import("@codemirror/legacy-modes/mode/shell"), (m) => m.shell) },
  toml: { name: "TOML", load: () => stream(import("@codemirror/legacy-modes/mode/toml"), (m) => m.toml) },
  swift: { name: "Swift", load: () => stream(import("@codemirror/legacy-modes/mode/swift"), (m) => m.swift) },
  kt: { name: "Kotlin", load: () => stream(import("@codemirror/legacy-modes/mode/clike"), (m) => m.kotlin) },
  kts: { name: "Kotlin", load: () => stream(import("@codemirror/legacy-modes/mode/clike"), (m) => m.kotlin) },
  rb: { name: "Ruby", load: () => stream(import("@codemirror/legacy-modes/mode/ruby"), (m) => m.ruby) },
  lua: { name: "Lua", load: () => stream(import("@codemirror/legacy-modes/mode/lua"), (m) => m.lua) },
  dockerfile: { name: "Dockerfile", load: () => stream(import("@codemirror/legacy-modes/mode/dockerfile"), (m) => m.dockerFile) },
};

const BY_NAME: Record<string, string> = { Dockerfile: "dockerfile", Makefile: "sh", ".bashrc": "sh", ".zshrc": "sh", ".env": "sh" };

export function languageOf(path: string): Lang | null {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const named = BY_NAME[name];
  if (named) return BY_EXT[named] ?? null;
  const dot = name.lastIndexOf(".");
  return dot > 0 ? (BY_EXT[name.slice(dot + 1).toLowerCase()] ?? null) : null;
}
