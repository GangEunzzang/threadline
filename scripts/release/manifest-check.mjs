#!/usr/bin/env node
// After a release is published: the update manifests installed apps read point at it.
//   node scripts/release/manifest-check.mjs --tag v0.2.0 [--prerelease] [--repo owner/name] [--wait 600]
// update-manifests.yml rewrites the manifests when a release is published, so this waits up to --wait seconds for them to name the tag.
import { args, assert, Checks, until } from "./lib.mjs";

const opt = args();
assert(opt.tag, "name the release with --tag");
const repo = opt.repo ?? process.env.GITHUB_REPOSITORY ?? "GangEunzzang/threadline";
const version = opt.tag.replace(/^v/, "");
const base = `https://github.com/${repo}/releases/download`;
const channels = opt.prerelease ? ["beta"] : ["beta", "stable"];
const wait = Number(opt.wait ?? 600) * 1000;

async function get(url, as = "text") {
  const r = await fetch(url, { redirect: "follow", headers: { "cache-control": "no-cache" } });
  assert(r.ok, `${url} answered ${r.status}`);
  return as === "json" ? r.json() : r.text();
}

const c = new Checks(`Update manifests for ${opt.tag} (${channels.join(", ")})`);
for (const channel of channels) {
  let manifest;
  await c.check(`${channel}.json names ${version}`, async () => {
    manifest = await until(async () => {
      const m = await get(`${base}/update-manifests/${channel}.json?t=${Date.now()}`, "json");
      if (m.version !== version) throw new Error(`it names ${m.version}`);
      return m;
    }, `${channel}.json to name ${version}`, wait);
  });
  if (!manifest) continue;
  await c.check(`${channel}.json has Apple silicon and Intel builds of this release, each with its signature`, async () => {
    for (const platform of ["darwin-aarch64", "darwin-x86_64"]) {
      const p = manifest.platforms?.[platform];
      assert(p?.url && p?.signature, `${platform} is missing`);
      assert(p.url.startsWith(`${base}/${opt.tag}/`), `${platform} points at ${p.url}, not at ${opt.tag}`);
      const head = await fetch(p.url, { method: "HEAD", redirect: "follow" });
      assert(head.ok, `${p.url} answered ${head.status}`);
      const sig = (await get(`${p.url}.sig`)).trim();
      assert(sig === p.signature.trim(), `${platform}: the manifest's signature is not the one published beside the file`);
    }
  });
}
process.exit(c.done() ? 0 : 1);
