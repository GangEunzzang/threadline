# Security

## Reporting a problem

Please don't open a public issue for a security problem. Use GitHub's **Report a vulnerability** on the Security tab of this repository. Include what you found, how to reproduce it, and what it lets someone do.

You'll get an answer within a week. Once it's fixed, you're credited in the release notes unless you'd rather not be.

## What Threadline trusts

- Threadline runs agent CLIs (Claude Code, Codex) that you installed and signed in to. They run with your permissions in a separate folder for each feature. "Can run commands" lets an agent run shell commands there.
- The background daemon listens only on a Unix socket in your user's application support folder.
- Credentials for Linear and Jira are kept in the macOS keychain. GitHub access goes through the GitHub CLI.
- Designs from agents are shown in a sandboxed frame without scripts from other origins.

## Supported versions

Only the latest release gets fixes while Threadline is below 1.0.
