import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { Marked } from "marked";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const out = join(here, "dist");
export const REPO = "https://github.com/GangEunzzang/threadline";

export const PAGES = [
  { src: "docs/first-feature.md", out: "first-feature.html", nav: "First feature in 10 minutes" },
  { src: "docs/guide.md", out: "guide.html", nav: "User guide" },
  { src: "docs/features.md", out: "features.html", nav: "Features" },
  { src: "docs/agents.md", out: "agents.html", nav: "For agents" },
  { src: "docs/plugins.md", out: "plugins.html", nav: "Plugins" },
  { src: "docs/architecture.md", out: "architecture.html", nav: "Architecture" },
  { src: "CONTRIBUTING.md", out: "contributing.html", nav: "Contributing" },
];

export function slugify(text) {
  return text
    .toLowerCase()
    .replace(/<[^>]+>/g, "")
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .trim()
    .replace(/\s/g, "-");
}

/** Links between docs point at the built pages; anything else in the repository points at GitHub. */
export function rewriteHref(href, from) {
  if (!href || /^[a-z][a-z0-9+.-]*:/i.test(href) || href.startsWith("#") || href.startsWith("//")) return href;
  const [path, hash] = href.split("#");
  const target = posix.normalize(posix.join(posix.dirname(from), path));
  const page = PAGES.find((p) => p.src === target) ?? (target === "README.md" ? { out: "index.html" } : null);
  if (page) return hash ? `${page.out}#${hash}` : page.out;
  return `${REPO}/blob/main/${target}${hash ? `#${hash}` : ""}`;
}

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function render(markdown, from) {
  const seen = new Map();
  const toc = [];
  let title = "";
  const marked = new Marked({
    gfm: true,
    walkTokens(token) {
      if ((token.type === "link" || token.type === "image") && token.href) token.href = rewriteHref(token.href, from);
    },
    renderer: {
      heading({ tokens, depth, text }) {
        const html = this.parser.parseInline(tokens);
        const base = slugify(text);
        const n = seen.get(base) ?? 0;
        seen.set(base, n + 1);
        const id = n ? `${base}-${n}` : base;
        if (depth === 1 && !title) title = html.replace(/<[^>]+>/g, "");
        if (depth === 2) toc.push({ id, text: html.replace(/<[^>]+>/g, "") });
        return `<h${depth} id="${id}"><a class="anchor" href="#${id}" aria-hidden="true">#</a>${html}</h${depth}>\n`;
      },
    },
  });
  const html = marked.parse(markdown).replace(/<table>/g, "<div class=\"table\"><table>").replace(/<\/table>/g, "</table></div>");
  return { html, title, toc };
}

function layout({ title, body, toc, current, src }) {
  const nav = [{ out: "index.html", nav: "Home" }, ...PAGES]
    .map((p) => `<a href="${p.out}"${p.out === current ? ' aria-current="page"' : ""}>${escape(p.nav)}</a>`)
    .join("");
  const onThisPage = toc.length > 1
    ? `<aside class="toc" aria-label="On this page"><p>On this page</p>${toc.map((h) => `<a href="#${h.id}">${escape(h.text)}</a>`).join("")}</aside>`
    : "";
  const edit = src ? `<a href="${REPO}/edit/main/${src}">Edit this page on GitHub</a>` : `<a href="${REPO}">Threadline on GitHub</a>`;
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)}${current === "index.html" ? "" : " · Threadline"}</title>
<meta name="description" content="Threadline keeps one thread per feature, from spec to shipped code, with the AI coding agents you already use.">
<link rel="stylesheet" href="tokens.css">
<link rel="stylesheet" href="style.css">
</head>
<body>
<header class="top">
  <a class="brand" href="index.html"><span class="logo" aria-hidden="true"></span>Threadline <span class="tag">Docs</span></a>
  <a class="gh" href="${REPO}">GitHub</a>
</header>
<div class="frame">
  <nav class="side" aria-label="Pages">${nav}</nav>
  <main class="doc">${body}<footer class="foot">${edit}</footer></main>
  ${onThisPage}
</div>
</body>
</html>
`;
}

function home() {
  const readme = readFileSync(join(root, "README.md"), "utf8");
  const intro = readme.split(/\n## /)[0];
  const { html } = render(intro, "README.md");
  const body = `<section class="hero">${html}<p class="cta"><a class="primary" href="first-feature.html">Your first feature in 10 minutes</a><a class="secondary" href="guide.html">Read the user guide</a></p></section>`;
  return layout({ title: "Threadline docs", body, toc: [], current: "index.html", src: null });
}

export function build() {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  copyFileSync(join(root, "packages", "ui", "src", "tokens.css"), join(out, "tokens.css"));
  copyFileSync(join(here, "style.css"), join(out, "style.css"));
  writeFileSync(join(out, "index.html"), home());
  for (const page of PAGES) {
    const { html, title, toc } = render(readFileSync(join(root, page.src), "utf8"), page.src);
    writeFileSync(join(out, page.out), layout({ title: title || page.nav, body: html, toc, current: page.out, src: page.src }));
  }
  writeFileSync(join(out, ".nojekyll"), "");
  return PAGES.length + 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const n = build();
  console.log(`Built ${n} pages into ${posix.join("apps", "docs", "dist")}`);
}
