# Releasing

How a version of Threadline gets from `main` to people's Macs.

## 1. Cut a release

1. Move the **Unreleased** section of `CHANGELOG.md` under the new version and merge that.
2. Run **Actions → Release → Run workflow** with the version (for example `0.1.0`).
3. The workflow builds the app for Apple silicon and Intel and drafts a GitHub release with both DMGs. Check the draft, then publish it.
   - Each app also carries the background service built for Linux (`threadline-daemon-linux-x86_64` and `-linux-aarch64`, static musl builds made with `cargo zigbuild`), next to its own in `Contents/MacOS`. It installs them on Linux SSH hosts. CI builds both on every pull request so they keep compiling.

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

`packaging/homebrew/threadline.rb` is a cask template.

1. Create a tap repository, for example `homebrew-tap`.
2. Copy the cask in as `Casks/threadline.rb`.
3. Fill in the version and each DMG's sha256 (`shasum -a 256 <file>`).

People then install with `brew install --cask <owner>/tap/threadline`.

## 4. Automatic updates

Installed apps check `stable.json` or `beta.json` on the rolling **update-manifests** release, depending on Settings → Updates → Version track. A pill at the bottom of the sidebar shows a found update, download progress and 「Restart to update」; Settings → Updates has the same state with the changelog.

- The Release workflow signs the update files with the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets and attaches `latest.json` to the draft. The public key is in `apps/desktop/src-tauri/tauri.conf.json` under `plugins.updater`.
- Choose **channel: beta** to draft a prerelease that only Beta apps take. **stable** drafts a normal release.
- **Publishing** the draft runs `update-manifests.yml`: every published release becomes `beta.json`; a non-prerelease also becomes `stable.json`. Until something is published, no app sees the update.
- Keep the private key. Apps only accept updates signed with it; losing it means everyone reinstalls once by hand.

### Update from source

An app installed with `pnpm app:install` records the checkout it was built from (`THREADLINE_SOURCE_DIR`, set by `app:build`). It ignores the channels and instead compares that checkout with `origin/main`. Update fast-forwards it (a detached checkout follows `origin/main`; a dirty checkout or another branch is left alone), runs `pnpm install --frozen-lockfile` and `pnpm app:install`, and restarts.

### Restarting

Downloading or building never waits; only the restart does. It waits while an agent or a journey run is working, and 「Not this time」 leaves the update ready in the sidebar. When it restarts, Threadline asks the background service to stop, then relaunches; the new app starts the new background service and reopens the repository and screen you were on.
