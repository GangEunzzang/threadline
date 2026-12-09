# Changelog

All notable changes are listed here. Threadline follows [semantic versioning](https://semver.org/) once it reaches 1.0.

## Unreleased

## 0.1.0

### Added

- Spec → design → build → checks → ship for each feature, with Claude Code or Codex working on its own branch and folder.
- Agent spec review with questions to click, done-when progress, and an agent check against the spec.
- Design stage: three options per round, a designs library per repository, and a design system you can learn from code, fork from Material 3, Carbon, Primer, Fluent 2 or Ant Design, and edit.
- Preview, terminal, diff line comments and file attachments in the workspace.
- Pull request text drafted from the work, CI and review feedback sent back to the agent, a ready-to-merge checklist and a timeline.
- Settings, an agents page with spend, feature folder housekeeping, and clone from GitHub.
- Features from GitHub, Linear and Jira issues.
- A feature map of screens, journeys and health.
- Screen checks on a feature's Checks step: the journeys of the screens it changes run in its folder, with every step's screenshot.
- Auto-runs (off by default): after the agent builds, changed screens run one at a time in a per-repository queue you can stop or trim; a failure warns before ship and doesn't block it.
- Compare a run with the last passing run of the same screen, side by side, with a "changed" tag on each step that differs.
- ⌘K palette, light and dark themes, notifications and a Dock badge.
- Automatic updates with Stable and Beta channels, and updates from source for apps built with `pnpm app:install`.
