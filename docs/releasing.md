# Releasing

How a version of Threadline gets from `main` to people's Macs.

## 1. Cut a release

1. Move the **Unreleased** section of `CHANGELOG.md` under the new version and merge that.
2. Run **Actions → Release → Run workflow** with the version (for example `0.1.0`).
3. The workflow builds the app for Apple silicon and Intel and drafts a GitHub release with both DMGs. Check the draft, then publish it.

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

Not wired in yet. To turn it on:

1. Run `pnpm tauri signer generate` and keep the private key as the `TAURI_SIGNING_PRIVATE_KEY` secret.
2. Add `tauri-plugin-updater` with the public key and `https://github.com/<owner>/threadline/releases/latest/download/latest.json` as its endpoint.
3. Set `createUpdaterArtifacts` in the bundle config so releases include the update files.
