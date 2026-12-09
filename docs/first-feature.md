# Your first feature in 10 minutes

This page takes one small change in your own repository from a sentence to merged code. You decide what gets built; an agent you already use does the typing.

Pick something small for the first run, such as "Show the app version in the footer" or "Add a Copy link button to the share menu". A change of one or two files finishes well inside 10 minutes.

## Before you start (once)

You need:

- macOS 12 or later, and git
- [Claude Code](https://docs.claude.com/en/docs/claude-code) or [Codex](https://github.com/openai/codex), signed in once from a terminal. Check with `claude --version` or `codex --version`.
- A git repository with at least one commit, and a clean working tree

Install Threadline:

```sh
git clone https://github.com/GangEunzzang/threadline
cd threadline
pnpm install
pnpm app:install   # builds Threadline.app into ~/Applications
```

Open **Threadline** from Applications or Spotlight. Not ready to touch your own code yet? Choose **Try it with a sample project** on the welcome screen and follow the same steps there.

## Minute 0 · Open your repository

1. Choose **Open a repository** (or press **⌘O**) and pick your project folder.
2. **Repository setup** opens and fills in what it found: the agent, the command that runs your checks (such as `npm test`), and how to start your app for the preview. Fix anything that looks wrong and continue.

The setup is saved to `threadline/config.json`, so your team gets the same defaults when you commit it.

## Minute 1 · Describe it

1. Press **⌘N** for a new feature.
2. Write what you want in one or two sentences, the way you'd say it to a teammate. Then choose **Start spec**.
3. Threadline drafts a spec with a **Done when** list and an **Out of scope** list. Edit them until "done" means what you mean.
4. Choose **Ask the agent to review**. It reads the spec and your code and asks up to 5 questions, each with answers to click. Your answers are added to the spec under **Decisions**.
5. Choose **Approve spec**. Nothing is built before this.

## Minute 3 · Design it, or skip

For a small change, choose **Skip design**.

For a new screen, choose **Draft 3 designs**. The agent reads your design system and writes three options. Open one to see it full size, then **Approve this design**, or ask for changes in the chat.

## Minute 4 · Build it

1. In the chat on the left, tell the agent to build it. For example: "Build it. Keep the change small."
2. The agent works in its own folder on its own branch (`thread/feat-1-…`), so your checkout is untouched. Each changed file and its diff appears on the **Build** step as it finishes.
3. Keep talking to it while it works. **Stop** ends the run; whatever it changed so far stays.
4. Press **Preview** at the top right to run your app from the feature's folder and see the change.

You can switch to another app. Threadline sends a notification when the agent finishes.

## Minute 7 · Check it

1. Open the **Checks** step and choose **Run checks**. It runs your checks command on the feature's branch.
2. Something failed? **Ask the agent to fix it** sends the command and its output back to the agent. Run the checks again when it's done.
3. Choose **Check against the spec**. The agent goes through each Done-when item. When all of them pass, the step turns green.

## Minute 9 · Ship it

Open the **Ship** step. **Ready to merge** lists the spec, the design, each Done-when item and the checks.

- **Merge into main** commits the work and merges it on your machine. Nothing is pushed.
- **Open pull request** pushes the branch and opens a pull request with the title and description drafted from the spec. Edit them first if you like. CI results and review comments then show up on the same step, and **Send to the agent** hands them over in one message.

That's one feature, from a sentence to merged code, with the spec, the decisions and every agent run kept in its thread. **How it got here** on the Ship step shows the whole history.

## If you got stuck

- **"No agent found"**: check that `claude --version` works in a new terminal window, then quit and reopen Threadline.
- **The agent says a command needs approval**: turn on **Can run commands** in the agent and model menu next to the send button.
- **Merge is disabled**: your main checkout has uncommitted changes, or isn't on a branch. Commit or stash them, then try again.
- More answers are in the [user guide](guide.md#troubleshooting).

## Next

- Start the next feature from an issue: **New feature → From an issue** (GitHub, Linear or Jira).
- Pin the features you're working on: **Pin** at the top of a feature keeps it in the sidebar under the repository.
- Draft a **Map** of your app's screens so checks can run real user journeys.
- Read the [user guide](guide.md) for everything else.
