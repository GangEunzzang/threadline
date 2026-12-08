# UX principles

Usability comes first. Every PR that touches the UI is checked against this page. When a rule here conflicts with a feature, the rule wins and the feature changes.

## 1. Never lose work

- Everything typed is saved as you type: specs, chat drafts, comments and answers. There is no "Save" button for text.
- Agent runs live in the daemon. Closing the window, quitting or a crash in the UI never stops them (APP-7).
- Destructive actions can be undone for 10 seconds:
  - deleting a feature
  - discarding comments
  - cleaning up folders
- Confirmation dialogs are only for actions that can't be undone: merge, deploy to production, and permanent delete.
- Leaving a half-written answer to an agent keeps it as a draft, with a dot on the composer.

## 2. You always know what the agents are doing

- Every running agent has a visible state in four places: the sidebar dot, the feature row, the thread and the Dock badge.
- "Needs you" reaches you within 1 second: an OS notification, the inbox, and an orange state everywhere it shows.
- A paused run always says why, in words. For example: "Waiting for your answer", "Hit the rate limit, resumes 14:20", or "Codex not signed in".
- Nothing spins without a reason. A spinner that lasts more than 2 seconds gets a line of text saying what it is waiting for.

## 3. Speed budgets

| Moment | Budget |
|---|---|
| App start to usable list | < 800 ms (warm), < 1.5 s (cold) |
| ⌘K opens | < 50 ms |
| Switch between features | < 100 ms, from cache |
| Keystroke to screen | < 16 ms, with 100k lines of logs open |
| Idle CPU with no runs | ~0 % |

Budgets are measured in CI on the dogfood repo. A PR that breaks one must fix it or say why.

## 4. Keyboard first, mouse friendly

- Every action is in ⌘K with its shortcut shown. Menus and tooltips show shortcuts too.
- Focus is always visible and never lost after a dialog closes. Esc closes the topmost layer.
- **Korean, Japanese and Chinese input:** Enter while the IME is composing never sends the message. This is tested in CI.
- Drag and drop works wherever a file makes sense: chat, design variants and issue text.

## 5. One clear next step per screen

- Each screen has at most one primary button: the next step of the thread.
- Color means state only. Blue means an agent is working, orange means you are needed, green means done, and red means failed. These match the Foundations board.
- Use plain words, not git words: "feature folder", not "worktree"; "send back to the agent", not "re-dispatch".

## 6. Every state is designed

No screen ships until all of these exist, in light and dark:

- Empty: first time, with one action to get started.
- Loading: a skeleton in the final layout, never a blank page.
- Error: what happened, what we kept, and the next action. Never a raw stack trace.
- Offline or no agent: the guided fix, for example "Install Codex" or "Sign in again".
- Long content: names truncate with the full text on hover; tables scroll sideways instead of squeezing.
- 1280, 1440 and 1920 px wide.

## 7. Respect the machine

- A limit on parallel agents (default 3) that queues the rest and shows the queue.
- Old feature folders are cleaned up on a schedule (WS-7). The disk space used is always visible.
- No telemetry unless the user turns it on (OPS-4).

## 8. Accessibility

- Text contrast is at least 4.5:1 in both themes. Focus rings are visible.
- Every icon-only button has a label. Live regions announce agent state changes.
- With reduced motion turned on, animation is replaced by fades.

## 9. Detail checklist for every UI PR

- [ ] Hover, focus, active, disabled and loading states
- [ ] Empty, error and long-text cases
- [ ] Light and dark mode
- [ ] Widths of 1280, 1440 and 1920 px
- [ ] Keyboard only: reachable, visible focus, Esc
- [ ] IME composition in every text field
- [ ] Copy reviewed against §5 (plain words, one primary action)
- [ ] Screenshot of each state attached to the PR
