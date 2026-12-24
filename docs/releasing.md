# Releasing

How a version of Threadline gets from `main` to people's Macs.

## 1. Cut a release

1. Run the real-use harness with the real agent on a copy of a repository you know well, and read its findings ([Testing](testing.md)): `node apps/desktop/e2e/realuse/realuse.mjs --repo <path> --agent claude`. CI runs it only with the stand-in agent on a fixture.
2. Move the **Unreleased** section of `CHANGELOG.md` under the new version and merge that.
3. Run **Actions → Release → Run workflow** with the version (for example `0.1.0`).
4. The workflow builds the app for Apple silicon and Intel, runs the **release gate** on the built bundles (below), and only when both pass drafts a GitHub release with both DMGs. Check the draft, then publish it.
   - Each app also carries the background service and the `threadline` command built for Linux (`threadline-daemon-linux-x86_64`, `threadline-linux-x86_64` and their `aarch64` twins, static musl builds made with `cargo zigbuild`), next to its own in `Contents/MacOS`. It installs them on Linux SSH hosts. CI builds both on main when Rust changed, and every night, so they keep compiling.
   - The version you type becomes the app's version and the one the background service and the command report (`THREADLINE_VERSION` at build time, read as `tl_core::VERSION`).
5. Publishing runs **Release smoke** (below) and **Update manifests**.

### Release gate

A failed gate stops the run before a draft exists. It never opens a window: it runs the bundle's background service and command on a private HOME and data folder.

| Step | What it checks |
|---|---|
| Bundle | `Info.plist` has the version; the app, `threadline-daemon`, `threadline` and `threadline-voice` are inside and built for the chip; the four Linux files are inside, static, for the right machines; the phone companion's pages are inside; the Developer ID signature holds for the app and each helper with the hardened runtime, and the notarization ticket is stapled (both required whenever the Apple secrets are set) |
| Service and command | The bundle's service starts on an empty data folder and reports the release's version; opens a repository and a sparse one; takes a feature from one line to a finished build with the stand-in agents; reads the map and docs back; the bundled command lists, creates, approves, runs and diffs a feature; everything is still there after a restart; `daemon.shutdown` exits cleanly with no crash in the log |
| Golden journeys | The ten UI journeys in `threadline/golden-journeys.json`, driven in headless Chromium against the bundle's service and command (Apple silicon build) |
| Upgrade | A data folder written by the latest published release's own service, and the committed copy of what v0.1.1 wrote, are opened by the new build: every repository, feature, event, pin, prompt, variable, key binding, preference, project, automation, map and doc is still there, a second start reads the same, and the folder still takes writes |

The Intel build gets the bundle checks and, under Rosetta, the service and command checks; its UI journeys are not run.

Run the same gate by hand:

```sh
node scripts/release-gate.mjs --app target/release/bundle/macos/Threadline.app --version 0.2.0
node scripts/release-gate.mjs --daemon target/debug/threadline-daemon --cli target/debug/threadline   # a build outside a bundle
node scripts/upgrade-check.mjs --old <old Threadline.app>/Contents/MacOS/threadline-daemon --new target/debug/threadline-daemon
node scripts/upgrade-check.mjs --fixture          # the committed v0.1.1 data folder; this one runs on pull requests
node scripts/release-gate.mjs --check             # every golden journey is on the map
```

`threadline/golden-journeys.json` is the list: one journey per thing a release must never break, each with its reason, between 5 and 12 so the gate stays short. Change it there.

The committed data folder is `scripts/release/fixtures/data-v0.1.1` (databases as JSON, the repositories as git bundles, every path under a neutral root). Regenerate it with `node scripts/upgrade-check.mjs --write-fixture --old <v0.1.1 threadline-daemon>`; add a folder for a newer release the same way when the record's format changes. The check moves the repositories to a new place first, as someone who moved a folder would, so it also covers `repo.relocate`.

### Release smoke

`release-smoke.yml` runs when a release is published, or from **Actions → Release smoke → Run workflow** with a tag. It downloads the published update file and both DMGs, runs the gate on what people actually get (signature and notarization required unless the repository variable `RELEASE_UNSIGNED` is `true`), opens the v0.1.1 data folder with the published service, and waits for `beta.json` (and `stable.json` for a normal release) to name the tag, point at its files and carry the signatures published beside them. A red Release smoke means: unpublish, fix, release again.

### If the draft step fails

The gated bundles are kept as workflow artifacts (`bundle-<target>`) for 7 days; re-run the failed `draft` job. It uploads those files as they are; nothing is rebuilt.

## 2. Signing and notarization

Without these, the app is unsigned and macOS asks people to allow it in **System Settings → Privacy & Security** the first time. To sign and notarize, add these repository secrets. The workflow picks them up automatically.

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | A Developer ID Application certificate exported as .p12, base64-encoded |
| `APPLE_CERTIFICATE_PASSWORD` | The password of that .p12 |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | The Apple ID used for notarization |
| `APPLE_PASSWORD` | An app-specific password for that Apple ID |
| `APPLE_TEAM_ID` | Your team ID |

These need an Apple Developer Program membership.

## 3. Homebrew

The casks live in the [GangEunzzang/homebrew-tap](https://github.com/GangEunzzang/homebrew-tap) repository:

```sh
brew install --cask gangeunzzang/tap/threadline        # stable
brew install --cask gangeunzzang/tap/threadline@beta   # prereleases too
```

Nothing to do per release. The tap's **Bump casks** workflow runs every 6 hours (or from its Actions tab) and:

- moves `threadline` to the newest published release that is not a prerelease,
- moves `threadline@beta` to the newest published release, prereleases included,

downloading both DMGs for their sha256 and committing to the tap's main. It reads releases tagged `vX.Y.Z` or `vX.Y.Z-pre` and expects `Threadline_<version>_aarch64.dmg` and `Threadline_<version>_x64.dmg`, which the Release workflow produces. Drafts are ignored, so a cask moves only once the release is published. After each bump, the tap's **Audit casks** workflow runs `brew style`, `brew audit --online` and `brew livecheck`.

## 4. Automatic updates

Installed apps check `stable.json` or `beta.json` on the rolling **update-manifests** release, depending on Settings → Updates → Version track. A pill at the bottom of the sidebar shows a found update, download progress and 「Restart to update」; Settings → Updates has the same state with the changelog.

- The Release workflow signs the update files with the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets and attaches `latest.json` to the draft. The public key is in `apps/desktop/src-tauri/tauri.conf.json` under `plugins.updater`.
- Choose **channel: beta** to draft a prerelease that only Beta apps take. **stable** drafts a normal release.
- **Publishing** the draft runs `update-manifests.yml`: every published release becomes `beta.json`; a non-prerelease also becomes `stable.json`. Until something is published, no app sees the update.
- Keep the private key. Apps only accept updates signed with it; losing it means everyone reinstalls once by hand.

### Update from source

An app installed with `pnpm app:install` records the checkout and the commit it was built from (`THREADLINE_SOURCE_DIR` and `THREADLINE_SOURCE_COMMIT`, set by `scripts/app-build.sh`) and carries the last release's version; Settings → Updates shows it with the commits added since. It ignores the channels and instead compares its own commit with `origin/main`, so a checkout that moved on while its build failed still shows the update. A version that failed to build is not built again on its own. Update fast-forwards it (a detached checkout follows `origin/main`; a dirty checkout or another branch is left alone), runs `pnpm install --frozen-lockfile` and `pnpm app:install`, and restarts. `pnpm app:install` signs with the local identity from `scripts/local-signing.sh` (see CONTRIBUTING.md → Run from source), so the update keeps the Mac's privacy permissions.

### Restarting

Downloading or building never waits; only the restart does. It waits while an agent or a journey run is working, and 「Not this time」 leaves the update ready in the sidebar. When it restarts, Threadline asks the background service to stop, then relaunches; the new app starts the new background service and reopens the repository and screen you were on.
