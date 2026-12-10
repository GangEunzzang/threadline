# Operations plan

How Threadline gets built, signed, released and supported as an open-source project. Feature IDs point to [features.md](features.md). Ideas borrowed from Orca are noted in [benchmark-orca.md](benchmark-orca.md).

## OPS-1 · Releases

- A GitHub Actions workflow started by hand. Inputs: channel (`beta` or `stable`) and bump (`patch`, `minor`, `major`).
- It refuses a version lower than or equal to the last release on that channel.
- It tags the commit, then builds macOS (arm64 and x64), Windows and Linux in parallel from that tag.
- Artifacts go to a GitHub Release. The release body comes from CHANGELOG.md (OPS-9).
- Beta first. A beta that runs a week without a blocking bug is promoted to stable with the same build.

## OPS-2 · Signing

- macOS: Developer ID signing and notarization in CI, using App Store Connect API keys stored as repository secrets.
- Windows: apply to the SignPath Foundation, which signs open-source projects for free.
- Linux: AppImage and .deb, with a published SHA-256 for each file.

## OPS-3 · Updates (UI: board 28)

- Tauri's updater, reading a signed manifest per channel.
- It installs only when no agent is running, or asks first.

## OPS-4, OPS-5 · Telemetry and crashes (UI: board 28)

- Both are off until the user turns them on. `DO_NOT_TRACK=1` overrides both.
- A public list of what is never sent: code, file names, specs, chats, prompts, repo and branch names, paths, accounts and keys.
- Crash reports are scrubbed of paths and names. By default the user sees each report before it is sent.

## OPS-6 · Community files

- Issue templates. The bug form asks for the OS, Threadline version, agent and agent version, and steps. Blank issues are off.
- SECURITY.md, with a private email for reports.
- CONTRIBUTING.md covering setup, how to run it, and PR rules. Every PR names a feature ID from features.md.
- Dependabot for Cargo, npm and GitHub Actions.

## OPS-7 · Homebrew

- A `threadline` cask, plus a `threadline@beta` cask, in [GangEunzzang/homebrew-tap](https://github.com/GangEunzzang/homebrew-tap).
- The tap's own workflow commits the version bump after each published release (see [releasing.md](releasing.md#3-homebrew)).

## OPS-8 · Docs site (UI: board 29)

- Lives in `docs/site`, deployed on every push to main.
- The first page is "Your first feature in 10 minutes".

## OPS-9 · Changelog

- CHANGELOG.md is written by hand, one section per release, grouped as Added, Changed and Fixed. Each line carries its feature ID.
- Threadline's own release notes (SH-4) can draft it. A person edits it before release.
