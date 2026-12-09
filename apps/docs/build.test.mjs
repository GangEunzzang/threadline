import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { build, PAGES, render, REPO, rewriteHref, slugify } from "./build.mjs";

test("slugs match GitHub heading anchors", () => {
  assert.equal(slugify("Your first five minutes"), "your-first-five-minutes");
  assert.equal(slugify("Minute 0 · Open your repository"), "minute-0--open-your-repository");
  assert.equal(slugify("What Threadline writes to your repository"), "what-threadline-writes-to-your-repository");
});

test("links between docs point at built pages", () => {
  assert.equal(rewriteHref("guide.md#troubleshooting", "docs/first-feature.md"), "guide.html#troubleshooting");
  assert.equal(rewriteHref("docs/guide.md", "README.md"), "guide.html");
  assert.equal(rewriteHref("../CONTRIBUTING.md", "docs/guide.md"), "contributing.html");
  assert.equal(rewriteHref("LICENSE", "README.md"), `${REPO}/blob/main/LICENSE`);
  assert.equal(rewriteHref("https://cli.github.com", "docs/guide.md"), "https://cli.github.com");
  assert.equal(rewriteHref("#install", "docs/guide.md"), "#install");
});

test("headings get ids and a table of contents", () => {
  const { html, title, toc } = render("# Guide\n\n## Install\n\n## Install\n\n| a |\n|---|\n| b |\n", "docs/guide.md");
  assert.equal(title, "Guide");
  assert.deepEqual(toc.map((h) => h.id), ["install", "install-1"]);
  assert.match(html, /<div class="table"><table>/);
});

test("builds every page", () => {
  build();
  const dist = join(dirname(fileURLToPath(import.meta.url)), "dist");
  for (const p of [...PAGES.map((p) => p.out), "index.html", "tokens.css", "style.css"]) assert.ok(existsSync(join(dist, p)), p);
  const guide = readFileSync(join(dist, "guide.html"), "utf8");
  assert.match(guide, /id="troubleshooting"/);
  assert.match(readFileSync(join(dist, "first-feature.html"), "utf8"), /<title>Your first feature in 10 minutes · Threadline<\/title>/);
});
