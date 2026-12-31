# Design

How Threadline looks and behaves. This page is the source of truth for the interface: tokens live in `packages/ui/src/tokens.css`, shared components in `packages/ui`, and every screen follows what is written here. When a screen and this page disagree, change the screen or change this page in the same pull request.

Contents: [Direction](#direction) · [Principles](#principles) · [Tokens](#tokens) · [Layout and app shell](#layout-and-app-shell) · [Components](#components) · [Reading](#reading) · [Shared UI](#shared-ui) · [States](#states) · [Keyboard](#keyboard) · [Copy](#copy) · [Light and dark](#light-and-dark) · [Accessibility](#accessibility) · [Speed and the machine](#speed-and-the-machine) · [Do and don't](#do-and-dont) · [Checklist for UI pull requests](#checklist-for-ui-pull-requests)

## Direction

Threadline is a tool people keep open all day next to their editor, so it should feel like Linear: dense, calm and quick, with nothing on screen that doesn't help.

- **Neutral greys, one accent.** Surfaces are near-neutral greys. The accent (indigo-violet) is used for the primary action, focus, selection in pickers and agent activity. Everything else is grey.
- **Hairlines, not shadows.** Surfaces are separated by 1px lines and a small step in lightness. Real shadows are only for things that float: menus, popovers, dialogs, toasts.
- **Inter-style type at 13px.** Pretendard (Inter's Latin with Korean glyphs), a tight scale, medium weights (510 and 590 rather than 500 and 700) and tabular numbers.
- **Compact rows.** 28–32px controls and rows, a quiet hover fill and a slightly stronger selected fill. No cards inside cards.
- **Keyboard first.** ⌘K reaches everything, and shortcuts are printed next to the actions they trigger.
- **Crisp focus.** A 2px accent ring on whatever has keyboard focus, always.
- **Quick motion.** 120–200ms with a standard ease. Nothing bounces. Reduced motion turns movement off.
- **Dark first, light equal.** Dark mode is designed, not inverted. Light mode gets the same care.

## Principles

1. **Never lose work.** Text saves as you type: specs, chat drafts, comments, answers. There is no Save button for text. Agent runs live in the background service, so closing the window or a UI crash never stops them. Deleting a feature, discarding comments and cleaning up folders can be undone for 10 seconds. Confirmation dialogs are only for actions that can't be undone: merge, deploy to production, permanent delete. A half-written answer to an agent stays as a draft, with a dot on the composer.
2. **You always know what the agents are doing.** A running agent shows its state in four places: the sidebar, the feature row, the thread and the Dock badge. "Needs you" reaches you within a second: an OS notification, the inbox, and orange everywhere it shows. A paused run says why in words ("Waiting for your answer", "Hit the rate limit, resumes 14:20"). A spinner that lasts more than 2 seconds gets a line saying what it waits for.
3. **One thing to do, at the top.** Every screen opens with what needs you: the count on Features, the Next step card on a feature. Each screen has at most one primary button: the next step.
4. **Say it once.** The same item never appears twice on one screen.
5. **State in words and color, not decoration.** Text color shows state. No colored stripes on the left edge of rows. Color means state only: accent means an agent is working, orange means you are needed, green means done, red means failed.
6. **Plain words.** "feature folder", not "worktree"; "send back to the agent", not "re-dispatch". See [Copy](#copy).
7. **Every state is designed.** Empty, loading, error, offline and long content, in light and dark. See [States](#states).

## Tokens

All values are CSS custom properties on `:root`. Components and screens use tokens only; a raw hex, px font size or px radius in a module is a bug. Themes (Settings → Appearance, imported themes) override the color tokens and nothing else.

### Color

| Token | Light | Dark | Use |
|---|---|---|---|
| `--tl-chrome` | `#ececf0` | `#08080a` | The sidebar and the window behind the main panel: one step darker than the panel |
| `--tl-panel` | `#ffffff` | `#151518` | The main panel, lists, cards |
| `--tl-sunken` | `#fafafa` | `#111114` | Secondary columns, wells, code blocks |
| `--tl-raised` | `#ffffff` | `#1c1c20` | Buttons, inputs, menus, dialogs, toasts |
| `--tl-soft` | `#f1f1f3` | `#232327` | Quiet fills: segmented-control tracks, skeletons, chips |
| `--tl-line` | `#e7e7ea` | `#26262b` | Hairlines and dividers |
| `--tl-line-strong` | `#d4d4d9` | `#34343a` | Control borders, empty knots |
| `--tl-ink` | `#1b1b1f` | `#ededef` | Primary text |
| `--tl-sub` | `#4e4e56` | `#b0b0b8` | Secondary text, idle nav items |
| `--tl-muted` | `#62626b` | `#8c8c96` | Metadata, placeholders, hints |
| `--tl-accent` | `#5b56d6` | `#8b87ff` | Primary buttons, focus, agent activity, links |
| `--tl-accent-ink` | `#ffffff` | `#08080a` | Text and icons on `--tl-accent` |
| `--tl-accent-soft` / `-deep` | `#eeedfc` / `#4540b5` | `#1f1e3b` / `#b9b6ff` | Accent tint and the text that sits on it |
| `--tl-you` / `-soft` / `-line` | `#bd410c` … | `#f9934a` … | Waiting on you |
| `--tl-ok` / `-soft` | `#17744a` … | `#4cc38a` … | Done, passed |
| `--tl-bad` / `-soft` | `#c4292f` … | `#ff6b70` … | Failed, destructive |
| `--tl-hover` | ink at 5% | ink at 5% | Hover fill on rows and quiet buttons |
| `--tl-selected` | ink at 8% | ink at 8% | Current nav item, selected row, highlighted menu item |
| `--tl-focus` | accent | accent | Focus ring |
| `--tl-scrim` | | | Behind dialogs |
| `--tl-term-*` | | | Terminal and log output, the same in both themes |

`--tl-hover` and `--tl-selected` are mixed from `--tl-ink`, so every theme, including imported ones, gets them for free.

A document's own colours are the one exception to "colour means state": a Notion page's coloured text, backgrounds, callouts and database tags keep the colour their author gave them. They are mixed from the tokens above (`--n-<colour>` and `--n-<colour>-bg` in `DocMarkdown.module.css`), so they follow every theme, and they appear only inside a document.

### Type

`--tl-font` is Pretendard Variable, bundled with the app (no network). Its Latin glyphs are Inter. `--tl-mono` is JetBrains Mono Variable, also bundled, for code, paths, branches and commands. Numbers are tabular everywhere (set on `body`).

| Token | Size | Use |
|---|---|---|
| `--tl-size-micro` | 11px | Badges, counts, shortcut hints, group labels |
| `--tl-size-meta` | 12px | Metadata, secondary lines, hints |
| `--tl-size-body` | 13px | Body text, rows, controls (the base) |
| `--tl-size-doc` | 14px | Reading text in a panel, such as a spec; a doc page is one pixel larger (see [Reading](#reading)) |
| `--tl-size-section` | 14px | Panel and section titles (with `--tl-weight-strong`) |
| `--tl-size-title` | 18px | Screen headlines |
| `--tl-size-display` | 24px | Welcome and big empty states only |

| Token | Weight | Use |
|---|---|---|
| (none) | 400 | Body text |
| `--tl-weight-medium` | 510 | Labels, rows, buttons, nav |
| `--tl-weight-strong` | 590 | Titles, emphasis, the current item |

Line height is 1.5 for text and 1 inside controls. Letter spacing is a hair negative (−0.006em) for the UI and −0.01em to −0.02em for titles. No uppercase labels.

### Spacing

A 4px grid: `--tl-space-1` 2 · `-2` 4 · `-3` 6 · `-4` 8 · `-5` 12 · `-6` 16 · `-7` 20 · `-8` 24 · `-9` 32 · `-10` 48. Inside a row, 8px between icon and text and 12px between groups. Screen content uses `--tl-page-pad` (28px top, 32px sides, 48px bottom) and is centred at `--tl-page` (1040px) for lists and dashboards (Brief, All work, Done, Features, Map, Releases, Automations, Sessions, Agents, Resources, Ports) or `--tl-page-narrow` (760px) for settings, forms and New feature. Sections inside a page are `--tl-space-8` apart. Library screens (Designs, Docs) and the feature screen fill the panel instead.

### Size

| Token | Value | Use |
|---|---|---|
| `--tl-control` | 28px | Buttons, inputs, nav items, segmented controls |
| `--tl-control-lg` | 34px | The one large call to action on an empty or welcome screen |
| `--tl-row` | 30px | Dense list rows; rows with two lines grow to 40–44px |
| `--tl-header` | 44px | Every screen header, and the head of side panels such as the guide |
| `--tl-page` / `--tl-page-narrow` | 1040px / 760px | Content width of list screens / settings and forms |
| Sidebar | 232px | Fixed width |

### Radius

| Token | Value | Use |
|---|---|---|
| `--tl-radius-sm` | 4px | Kbd, small tags, segment items, icon buttons under 24px |
| `--tl-radius-control` | 6px | Buttons, inputs, rows, nav items, menu items |
| `--tl-radius-card` | 8px | Cards, popovers, menus, the composer |
| `--tl-radius-lg` | 12px | The main panel, dialogs, the palette |
| `999px` / `50%` | | Badges, switches, avatars, dots |

### Elevation

| Level | Token | Looks like | Use |
|---|---|---|---|
| 0 | none | Flat on its parent | Rows, sections |
| 1 | `--tl-shadow` | A 1px hairline (plus a 2px shadow in light) | Cards, the main panel, the search field |
| 2 | `--tl-shadow-pop` | Hairline and a soft, wide shadow | Menus, popovers, dialogs, toasts |

Don't stack a `border` and `--tl-shadow` on the same element: the token already draws the line. Floating surfaces use `--tl-raised`.

### Motion

| Token | Value | Use |
|---|---|---|
| `--tl-dur-fast` | 120ms | Hover, press, color changes |
| `--tl-dur` | 160ms | Dialogs and popovers appearing, toggles |
| `--tl-dur-slow` | 200ms | Larger panels, content swaps |
| `--tl-ease` | `cubic-bezier(0.2, 0, 0, 1)` | Default |
| `--tl-ease-out` | `cubic-bezier(0, 0, 0.2, 1)` | Things entering |

Animate `opacity`, `transform`, `background-color`, `color` and `box-shadow` only. Dialogs fade in and rise 4px. With reduced motion turned on, durations drop to near zero, so things appear without moving.

### Icons

One set, in `packages/ui/src/Icon.tsx`: 16px grid, 1.5px stroke that stays 1.5px at every size, round caps and joins, `currentColor`. Use 16px in nav and buttons, 14px inside compact controls, 12px inline with meta text, 20px in empty states. An icon shares its text's color; an idle nav icon is `--tl-muted` and turns `--tl-ink` on hover or when current. One meaning per icon: don't reuse `docs` for Settings.

## Layout and app shell

```
┌──────────┬───────────────────────────────────────────────┐
│ sidebar  │ ┌ header 44px: crumbs · · · · · tools · primary┐│
│ 232px    │ │                                             ││
│ chrome   │ │ screen body (panel)                         ││
│          │ │                                             ││
│          │ └─────────────────────────────────────────────┘│
└──────────┴───────────────────────────────────────────────┘
```

- **Sidebar** on `--tl-chrome`: **Brief** and **All work** (across every repository), the Jump to… field (⌘K), then repositories, then the current repository's pages in three groups: **Work** (Features, Issues, Designs, Releases), **Knowledge** (Map, Docs, Rules, Decisions) and **History** (Sessions, Automations), then plugin panels, and one status row at the bottom with a gear beside it. A group has a 24px label in `--tl-size-micro`, `--tl-muted`, sentence case; **Work** carries a 22px **+** at its right, which starts a new feature. Nav items are 28px, `--tl-sub` text; hover is `--tl-hover`; the current item is `--tl-selected` with `--tl-ink` text and icon. Counts sit at the right in `--tl-size-micro`. A row that only matters when it has something is shown only then: **Done** (끝난 작업) appears under All work while finished work is unreviewed (and while you are on it); otherwise it is **Done inbox** in All work's header. It holds runs that ended, failed ones included, so it is never called "completed"; the tab of All work that lists features that landed is **Shipped**. A page opened from another one keeps its parent lit in the sidebar (Ports and Report under All work; Agents, Resources, Agent tools and Shortcuts under the gear). The gear opens one menu upwards with what is opened now and then: Settings, Agents, Repository setup, Shortcuts and Getting started.
- **Repository rows** show the name and, under it, the checked-out branch or the short commit of a detached checkout (never a bare `HEAD`). A repository whose folder is gone or is no longer a git repository gets a muted name, a 12px icon and "Folder not found" under it; nothing is asked of it until it is found again: while it is the current repository its page groups leave the sidebar and the main panel shows the one `RepoUnavailable` card. Switching to a repository lands on that repository's last page, never on a page that belongs to no repository (Settings, Agents).
- **Status row**: one 28px line at the very bottom with a dot and the agents that are ready: the agent's name when there is one ("Claude Code ready"), the count when there are more ("2 agents ready"), so the line is never cut. It carries no icon: the gear beside it is the only one. Clicking it opens the details (which agents, Threadline's CPU and memory, keep-awake), each a link to its screen. The memory warning replaces the line only when it is actionable: the Mac is short of memory *and* Threadline holds something it could stop or put to sleep. Otherwise the Mac's pressure is a quiet note in the details. Resources shows its warning card on the same condition (`memoryAlert`), and the same quiet note under Memory otherwise. The row's accessible name is the line it shows.
- **Star card**: the one card that floats at the bottom right (24px in, 320px wide, `--tl-raised`): title with a star, one sentence, **Later** and one primary. It follows Orca's: asked after work that went well, never over a feature, and quiet for two weeks after **Later**.
- **Menu bar item**: a monochrome template image of the mark (18pt, drawn from `icons/tray.svg`), with the number waiting on you as plain text beside it and nothing at zero. No colour, no popover: a native menu whose first line says the counts in words. It never opens or focuses a window; only a click on a menu row does.
- **Repository setup** on a repository that is already set up is a page in the main panel (crumbs **Settings / Repository setup**, the save state, **Read the guide** and **Close** as header tools) at `--tl-page-narrow`; only a first setup takes the whole window, with its two start buttons. A row is a 22px mark (check, `!`, or a dashed ring with the word **Optional** beside the title), the title, its switch or button at the right, then the body across the full width so every input ends on the same edge. Inputs that sit side by side have a label above each (a placeholder is an example, never the label); values a person types or reads literally (`{title}`, `THREADLINE_ENV`, a branch name) are code chips on `--tl-soft`, never bare text in a sentence.
- **Getting started** is a 280px side panel. It opens on its own only for someone with nothing yet (no feature in any sidebar repository and no repository with history); after that it stays collapsed until opened from the sidebar, and the person's own open or close is remembered. Steps are marked done from the furthest feature in the repository (or the open feature); only the current step shows its explanation.
- **Main panel** is inset 8px from the window edge, `--tl-panel`, `--tl-radius-lg`, `--tl-shadow`.
- **Header**: 44px, hairline under it, breadcrumbs on the left (current crumb in `--tl-ink`), tools on the right, at most one primary button, last. Tools are ghost buttons with a 14px icon and a label; a toggled tool (a panel that is open) shows `--tl-selected`. Things that take turns in the same place are one segmented control, things that only matter with a count are a chip that shows when the count is above zero, and what is opened now and then lives in one ⋯ overflow menu at the end. Menu groups are split by a hairline.
- **Feature header**: the title, then (only when there is one) the linked issue, the lead, and 24px hairline chips for **Workers** and **Ports** with their counts; then the pane switcher, a segmented control for what the right side shows: **Stage** (the five stage tabs), Preview, Browser, Device, Terminal and Files. Its items are toggle buttons (`aria-pressed`) in a labelled group, because the stage bar under it is the tab list; pressing the current pane again goes back to Stage. An agent driving the browser or the device shows the accent pulse on that item. Then **Open in …** and ⋯: Links, Runs, Workers, Ports and Cloud, then Hand off…, Try several ways and Collected history, then Pin and Mute. Under 900px of header the Open in label folds to its icon, and under 780px the switcher shows icons only; the title truncates last.
- **Feature screen**: the chat column on the left and the stage column on the right on `--tl-sunken`; the stage is always the wide side. The chat opens at 400px (440px on a wide window), is dragged between 360 and 640px, and never takes the stage below 560px; in a window too narrow for both (1024px) the chat gives way first. A width saved outside those bounds is dropped. The stage holds the stage bar (five tabs on `--tl-panel` with a hairline under them; mark, label and a one-line muted note; the current tab is `--tl-selected`; under 760px of stage the note goes and the label stays, a tab is never a bare mark), then, inside the scrolling body so nothing is clipped under them, the Next step card and the behind-main line (a raised line with the branch icon in `--tl-you`, never a tinted box), then the stage's own panel. The stage bar is one tab stop and ← → move between stages. A pane from the header (Preview, Browser, Device, Terminal, Files and the ones in ⋯) replaces the stage bar and everything under it. A feature opens on the stage that needs you; the tab you picked holds while the feature still waits on the same thing. **Where the primary is**: the Next step card carries it when the step is on another stage (it takes you there); on the step's own stage the card is only the headline and the panel's main action is the one primary (Approve spec, Run checks, Ask the agent to fix it). Merging and opening a pull request are never primary, and while a check before merge fails the option says so. **Ship** paints what it knows first: the gate, then the branch and the two ways to ship (a skeleton of their height while the branch is read), and only then the cards that arrive later (docs to update, what the change reaches in other repositories, five rows then **Show n more**), so nothing is pushed down after first paint. A stage tab always opens at its top. Nothing in the stage scrolls inside the scroll: long output, source and lists show a first part and **Show all**. No text sits under a control: an action row is a text block that wraps or truncates and a fixed cell for its button; branches are cut in the middle with the whole name on hover. **Build** has three views behind one `Segmented` (Progress, Changes, Commit). Progress and Commit scroll with the stage body like every other stage: the run (who, how long, what was asked, the plan, the last five steps and **Show all n steps**), the changed files as 24px rows (name, then its folder in `--tl-muted`, counts at the right; twelve rows, then **Show all n files**; a row opens the diff on that file) with **See the changes** in the card’s head, done when, and last one folded usage line for the whole feature that opens into the runs table. Changes is the one view that takes the whole stage, because a diff needs the height: one line stays above it (the views, then the next step as a 6px dot, its headline and its button) and the Next step card and the behind-main line are left on the other views. Commit puts the message and its button right under the branch, the files after it, and offers **Amend the last commit** only when there is one. Before the first build the tab is one `StateCard`; a card with nothing in it (“0 steps”) is never drawn. The Next step card’s headline says what to do (“Fix the checks that failed”), while a row or a tab says the state (“Checks failed”).
- **Chat timeline**: everything is left-aligned except your own messages (right, accent tint, drawn by the one Markdown renderer with your line breaks kept). System lines are muted text with a 12px marker: a check (ok), a cross (bad) or a small ring; the same line twice in a row is one line with a count, and the done-when count is said again only when it changes. A message Threadline sent for you (draft the spec, fix the failed checks, an allowed tool, go on) is a system line in the app's language, folded when it carries output, never your bubble. Tool calls are one row everywhere: the tool's name, then the target in `--tl-mono`, one line, the whole command on hover; a run of them folds into **Worked through n steps**. A turn's changed files are a count line (`72 files changed +427`) and six chips (folder/name, cut in the middle), the rest behind **Show n more**; a later turn lists only files whose numbers moved. A turn's **Copy** and **Fork from here** are quiet text buttons on its finished line, shown on hover and focus. A refused tool is a raised card with the lock in `--tl-you` only while you can still allow it; afterwards it is a quiet record. A run that did not finish says why it ended, and only a failure is a failure: “The run failed.” with the cross and the agent’s words under it as a `Quote`; “You stopped the run.”, “Threadline stopped the run.” (it quit, restarted, or a plan limit ran out) and “The run ended early.” (a run from before the reason was recorded) are neutral lines with the ring. Never a red sentence. A reply that says the same thing in two languages shows the half in the app’s language, with the other half folded behind **Show original**. **Jump to latest** has its own strip under the chat and never covers it. Only the latest 40 items are mounted; **Show n earlier messages** adds 40 more and find-in-chat mounts everything. The composer: the text, a status line (what sending does on the left; context use and the prompt-cache clock, each labelled, on the right), then one row with attach, saved prompts and dictation as ghost icons, the agent and model picker, the plan-limit chip and Send at the far right. The chip always names its window (“5-hour 51%”, and “5-hour limit 51% · Weekly 20%” when the composer is wider than 430px), never a bare percent; on hover and focus it opens a 264px popover with each window’s bar and when it resets.
- **Library screens** (Designs, a screen page) share one left tree, 232px on `--tl-sunken`: Everything, then each map area with its screens (a 6px health dot and a count; a screen with 0 is `--tl-muted`), then Unsorted, then **Hide empty screens**. Names truncate with the full name on hover; the tree never scrolls sideways. Filters sit above the content: a feature select and segmented controls for status and date. When the picked screen or the filters leave nothing, the list shows a compact empty state at the top (a dashed hairline box with the reason and the way out: show all, file one here, or clear filters), never a blank column.
- **Issues** (Linear) fills the panel like Linear does: the header (when it was last read, search, **Filter**, a List · Board segmented control, ⋯, **New issue** as the one primary), a 40px bar of view tabs (`--tl-selected` for the current one) with filter chips and the count, then the list or the board. The list is groups with a 34px sticky head on `--tl-sunken` (status glyph, name, count, +) over 36px rows in fixed columns: priority, key in `--tl-mono`, status, title, labels (hairline pills with an 8px dot), project, cycle, estimate, assignee (an 18px initials disc) and age. The keyboard's row is `--tl-selected` with a 2px accent edge. The board is 296px columns on `--tl-sunken` with cards on `--tl-panel`; a column a card can be dropped on turns `--tl-selected`. Status glyphs are Linear's own shapes (dashed ring for backlog, ring for todo, a pie while started, filled check or cross when closed). A status's and a label's colour comes from Linear and shows only in the glyph or the dot, mixed with `--tl-ink` so it holds in every theme; text never takes it. Property menus (`S`, `A`, `P`, `L`) are one 340px command menu 18vh from the top: a filter field, 28px options, a check on what is set and digits for the first nine. An issue opens as a page: the title at `--tl-size-display` as a field with no box, the description in the block editor at 760px with its headings one step smaller than in Docs and a `--tl-size-micro` save line under it (a 6px dot: `--tl-ok` saved, `--tl-muted` saving, `--tl-bad` not saved), then sections with a hairline under their head and a + at the right (sub-issues, relations and links as 32px rows), then Activity: history as one muted line each with a 6px ring, comments as raised cards with replies split by a hairline and their actions shown on hover and focus, and the comment box last. **In Threadline** is the first section: features with their `StatusIcon`, collected threads with theirs, pull requests with the CI dot, each a 32px row. The header's one primary is **Start work** (or **Open feature**). Where Threadline's work shows an issue (a feature's header, a thread's header) it is a quiet 28px button: Linear's status glyph, the key in `--tl-mono` and the status in `--tl-muted`. The 264px rail of property rows sits on `--tl-sunken`.
- **Rules** is a list page at `--tl-page` with a `PageTitle` (one muted line: what the page is and how many rule files the repository has). It is about the repository, so the order is: **To settle n** (shown only above zero), then **This repository**, then enforced rules, then **Your agent setup**, then the session-start setting. **To settle** holds the findings the repository can fix (a broken pointer, files that disagree or repeat each other), three at a time with **Show n more**; with none, the page opens on the repository's rules. **This repository** is one group per layer (Team, Personal, Skills, Subagents, Commands) of two-line rows in four fixed columns (file, key rules, applies to, changed as a short age or date in a 96px cell), twelve rows a group and then **Show n more**, with the documents a layer points to folded under it. **Your agent setup** is the person's own files on this Mac (global instructions, skills, subagents, commands, the documents they point to): one folded row with its count, a hairline tag **Personal · not part of this repository** and a one-line tally at the right; opened (remembered) it holds what was found between those files, the same groups, and **Outside the repository** (folders being read or left out with **Stop reading** / **Ask again**, and the never-read list, five rows each). Folders outside the repository that rule files point into are never a card and never a primary on the page: they are one quiet line (a 14px folder icon, "35 documents in 20 folders outside this repository are not read yet.", a ghost **Review**) under **Your agent setup**, or at the end of **This repository** when one of the repository's own files points out. **Review** opens a `Dialog`: one sentence of what would be read, the lock note, the folders on `--tl-sunken` five at a time (the folder as a `Path`, how many documents and where it is named, **Leave out** and **Allow** as ghost buttons), and **Leave them unread** / **Allow reading** in the footer. Only a document or a path written as a folder is ever offered; a token, key, password or settings file, a tool's hidden folder, a bare name and a placeholder path (`<slug>.md`, `{id}/`, `YYYYMM`) are never offered and never reported as broken. The sidebar badge and the **To settle** count are one number (`rulesWaiting` in `shared/ruleCounts.ts`): findings the repository can settle; folders that wait for an answer and findings between two of the person's own files are not counted. A repository with no rule files gets the shared `StateCard` (inline, as wide as the list) with **Draft AGENTS.md** at normal size. A rule opens like a doc: the text, and a 236px **About this rule** rail.
- **Decisions** is a list page at `--tl-page`: **Caught in your work** (a section title with its count, one muted line under it saying where a kept decision is written), then one raised card per caught decision: the title, a meta line (where it was said, how long ago, the area chip), the record's parts as rows under a hairline (**Question** for a spec answer, otherwise **Context**; **Decision** only when it says more than the title; **Consequences**), and its actions under the text, left: **Keep as a decision** (secondary), **Edit** and **Don't keep** (ghost). No icon on the card. Then the timeline: search, a status segmented control, the area select, and 40px rows by month.
- **Automations** is a list page at `--tl-page`, and a list beside its editor once one is open: the title with one muted line, then rows (name with the next run, when, agent, last run with a 6px dot), and the agents-at-once setting as the last row once there is an automation. **New automation** lives in the header: the primary while there are none, a ghost tool after that. None yet is the shared `StateCard` (inline) with examples.
- **Docs** has its own layout: a 36px health strip under the header with three things: the score, **Health n** with a 6px dot in its band's colour (`--tl-ok` from 80, `--tl-you` from 50, else `--tl-bad`), which toggles the health view; **To review n**, shown only above zero, which opens a menu of what needs a look (out of date, paragraphs whose code changed, unsorted, duplicates, screens without docs, a source that needs attention), each row filtering the list or going to its place, with a `--tl-you` dot when something is out of date and a neutral one otherwise; and **Ask** at the right. Between them one muted line counts the docs and the pages read from Notion and Confluence. The header holds **New page**, the tidy suggestions count while there are any, and ⋯: Tidy, Sort with agent, Export site and Show repo meta, then one line per outside source with its sync, a 288px nav (the search and a Type · Purpose · Site · Folders · Wiki segmented control stay put at its top; under them the list scrolls: collapsible groups whose 28px heads stick while their docs pass and whose folded state is remembered, area sub-heads, a 6px `--tl-you` dot on stale docs, one indent in every grouping (a group head's or folder's chevron at 4px, its docs at 26px, 14px more per level), and the parts of a split reference page folded under it behind a count), the doc, and a 236px **About this doc** rail: **On this page** (see [Reading](#reading)), then property rows whose hairline runs the full height (label in `--tl-muted`, value or menu, screens with their health dot only when the map has screens; long lists show five rows and **Show n more**). The doc, the health view and Ask share one left edge. A doc's path sits at the left of its first line and its actions (Edit, Move to Notion, Open in Notion; an icon and a label each) at the right; its type is in the rail only. Every count on the screen (the strip, the To review menu, the group heads) is counted from one list. A long doc never mounts whole: text past 20 KB is cut into pieces at headings, each parsed when it comes near the viewport, a link or a search hit mounts the piece it lands in, a table shows 60 rows and **Show n more rows**, a large Mermaid block waits behind **Draw it**, and click-to-edit is off for generated and very long docs (the **Edit** button still opens the editor). Inline code is neutral (`--tl-soft`, `--tl-ink`), never a status colour; in a table, code and paths don't break mid-word and the table scrolls inside itself. A stale doc opens with one raised callout (clock icon in `--tl-you`, **Draft update** as the screen's one primary). The rail drops under the doc when the pane is narrower than 820px. The health view takes the doc's place at the same width: the score at `--tl-size-display` with its band word, the five parts as 32px rows (label, a 4px neutral bar on `--tl-soft`, points, a muted line), then one card of gaps grouped by what is missing, worst first ("Domains with no overview or how-to · 22", then stale docs, broken links and copies): a group is a 36px row that opens (open already when it holds three areas or fewer) to its areas, weakest first, eight at a time, each one 32px row (a checkbox, the area, its dot with the score in words, and a ghost action per missing piece: **Draft overview**, **Draft how-to**, **Draft update** for a stale doc, **Fix the links**); **Choose all** and a secondary **Draft for the n chosen** appear above the rows of a group whose pieces can be drafted; findings say their rule in words and the line, never a rule id; bars never take a status colour. In a doc, an HTTP method is a neutral chip (`--tl-soft`, a hairline, `--tl-mono` at `--tl-size-micro`) before the path, never a coloured badge; code blocks have a head with their language and a 24px copy button; Mermaid blocks are drawn in the theme's tokens; a generated page carries a **Generated** tag next to its type. A paragraph whose pinned code changed is followed by one raised card (pin icon in `--tl-you`, what changed and where, **Show the change**, **Still true** and **Draft rewrite**) with the code change as a line diff on `--tl-sunken`; a pin that holds shows only a 12px muted pin in the margin.
- **Endpoint lists** (Docs): a table that lists endpoints (a group of the generated API reference, a wiki page's entry points) is drawn as a list, the way Swagger UI, Redoc and Scalar list operations, never as a wide table: one row per endpoint, at least `--tl-row` tall, with hairlines between rows. A row is the 52px neutral method chip, the whole path in `--tl-mono` on one line (cut in the middle when it can't fit, whole on hover; it links to the endpoint's section), then what the row says about it (summary, or handler and file) in `--tl-sub`: beside the path from 640px of list, under it below that, wrapping at word boundaries. 60 rows, then **Show n more**. The list never scrolls sideways.
- **Field lists** (Docs): the columns of a table in the generated database reference are a list in the same hand as the endpoint list, the way Stripe and Mintlify list an object's fields: one row per column, at least `--tl-row` tall with hairlines between rows, with the name in `--tl-mono` and `--tl-weight-medium`, the type in `--tl-mono` and `--tl-muted`, then only the facts that exist as neutral code tags (`PK`, `unique`, `FK` → the table as a link, `nullable`, the default). A plain column is just its name and type; there are no empty cells and no header row. The facts sit beside the type from 520px of list and under the name below that; names are cut in the middle with the whole name on hover; 30 rows, then **Show n more**. A reference with more than 150 tables or endpoints is an index and a page per group; the parts fold under the page in the nav and are one document in every count. Tables whose columns can't be read are one folded list at the end of their page, and a temporary table's marker is a tag, never part of its name.
- **Docs nav lists**: a group, a folder and the parts of a split reference page show 30 rows, then **Show n more** (the shared `CappedList`; the row that is open is always inside the cut). The Notion and Confluence section head is one full-width 28px button that sticks to the top of the list like a group head. **Rules that apply here** lists a file from the person's own setup (home folder, an allowed folder) only when the scope it declares covers the place; naming a path or an area is enough only for the repository's own files.
- **Docs numbers**: the strip's muted line is the one count of documents ("122 docs · Notion 29"); the health view names that number and how many of them are scored, including the ones read from Notion or Confluence, and every part of the score counts over the scored docs. In the gaps card an area's 6px dot sits beside its score, never alone beside the name, and each missing piece is one row with its own action named after it (**Draft overview**, **Draft reference**, **Draft how-to**; **Draft this** when the area has no docs at all), the way GitHub's community-standards checklist gives each missing file its own button. A property nobody knows (**Last changed** of a doc with no history) is left out, not filled with a word. In the nav's Folders tab a folder that holds a single doc shows as that doc.
- **Domain map** (the Map on a backend): a `Page` at list width. Under the title, one left-aligned toolbar: the `Segmented` filter with counts, the area menu (a 28px button that opens a 248px menu of areas with their counts and a check on the current one, never a native select), a search field and, at the right, **Collapse all**. An area is a 28px header that folds it (a 12px chevron, the name in `--tl-weight-strong`, a muted count) over a grid of cards (248px minimum); folded areas sit 4px apart. An area with fewer cards than the grid has columns takes only the columns its cards fill, and the next short areas with the same kind of name that fit sit beside it, so a row is not left mostly empty; everything else keeps its order (grouped galleries in Notion and Linear leave such rows empty; with twenty areas of two or three domains that is most of the page). **Area names, one rule everywhere they show** (the Map, its area menu, the Docs nav's Wiki tab, generated wiki pages): the areas Threadline names itself (Accounts and access, Platform, Other …) follow the app's language; a name taken from a word in the code (a service, the word several domains start with) stays as written and is set as a quiet code label (`AreaName`: `--tl-mono`, a backticked name in generated Markdown), so the mix reads as intended. Every list of areas uses one order (`compareAreas` in `shared/areaLabel`): Threadline's own names by the app's language, then names people wrote, then names from the code, and Other last. A count beside a list is the number of rows that list holds: the element with the number carries `data-count-of` and its `CappedList` the same name in `countOf`, and the layout guard holds them together. A domain's rules card lists only rules about its folders; rules that apply everywhere are one muted line with a link to Rules. A card is a button with the domain's name, one meta line, a 48px meter (`--tl-soft` track, `--tl-sub` fill, never a status colour) with the docs line ("3 docs · covers 12%", or "1 out of date" with a 6px `--tl-you` dot), and an activity line that always starts with the 12px branch icon, muted when nothing changed in 30 days. **New** is an accent `Badge`. A domain's page stacks sections as cards: the endpoints table (30px rows: a 52px neutral method chip in `--tl-mono`, the path in `--tl-mono`, the handler right-aligned in `--tl-muted`, a 12px lock when guarded) under a search field and a `Segmented` of methods, 25 rows until **Show n more**; data as a `CappedList` beside the relations picture on `--tl-sunken` (only tables that take part in a relation; own tables solid, outside ones dashed, 1.25px `--tl-muted` lines); then docs and rules, recent work (short hash, title, pull request and age in fixed cells) and tests side by side, each a `CappedList`, each card as tall as its own content. An endpoint opens in a `SidePanel`: the method chip and the whole path, then the handler's source, which wraps instead of scrolling sideways, with the current line on `--tl-selected`. The tidy review is a large `Dialog`: proposals in groups of 8 with **Show n more**, each one row of what changes and one line of why; **Accept all n** is a secondary button.
- **Hero panels** in a feature (the spec document, the design board, build progress) are cards on `--tl-sunken` with `--tl-shadow`; **Wider** hides the chat for them. The spec is one card that reads like a document: the text and its rail split by a hairline, sections split by spacing and hairlines, never cards inside the card. The rail never repeats the document: done when is its count, a bar and only the items not met yet (four, then **Show n more**), screens are rows, decisions are the ones caught in this feature’s work (each a quoted line with **Review**), then history. A screen the spec names is marked **New** only when the spec says so or the map has screens and this isn’t one of them. Questions from the agent are one raised card above the spec, each question split from the next by a hairline: no tinted box, no cards inside it.
- **Design editor** (Edit on a design option) fills the stage and hides the chat and the Next step card: a 44px bar (back, the option's name, its versions, undo and redo, duplicate, group and delete, zoom, the save state, **Send edits to the agent** as the one primary), then three columns split by hairlines: layers (232px, 28px rows, indented 10px a level, hide and lock in a fixed cell that shows on hover), the canvas on `--tl-sunken` with the dot grid, and a 264px panel with a segmented control for Properties, Edits and History. The design sits in a sandboxed frame at 1280px; everything drawn on top of it (hover and selection outlines, eight 8px handles, the size label, the drop line, the marquee) is `--tl-accent`, and snap guides are `--tl-you`. Property rows are a 56px muted label and a 28px control; a value bound to a token reads as the token's name in `--tl-accent-deep`, and a value outside the system carries a 6px `--tl-you` dot and the word **Off-system**, never a coloured field.
- **Design system** (Designs → Design system): a 232px list of design sets on `--tl-sunken` (rows of two lines: the name with up to five 8px colour dots, then `Default · 17 tokens` or `From code · mobile` in `--tl-size-micro`; the current row on `--tl-selected`), the set in the middle (name at `--tl-size-display` with a hairline **Default** pill, where its tokens are kept, **App folder** and **Theme** as a row of quiet controls, then tokens by group: colors as swatches, the rest as rows; then **Component notes**, a text area that saves as you type), and the 300px rail of values outside the system: one row per value (swatch, the value in `--tl-mono` and `--tl-ink`, how many places use it, the first place), a 6px `--tl-you` dot beside the heading while there are any, and **Ask an agent to fix these** as a secondary button under the list. The page's blocks share one column, `--tl-page-narrow`. The header has **New set** as a ghost button, then ⋯ (rename, duplicate, set as default, export, delete) and **Edit tokens** as the one primary; a set with no tokens has **Choose a starting point** in its dashed box as the primary instead. The scan behind the rail leaves out documentation folders, generated pages and bundled or minified files.
- **A design under another set** (design editor): **Design sets** is a list under the layers, one 28px row per set and theme, the set the design was drawn with marked in `--tl-muted`; picking another shows a 1-line strip over the canvas ("Shown as Mobile", a `--tl-you` dot and "9 tokens have no match in Mobile", **Map tokens**, **Back to …**) and a **Set** tab on the right: each unmatched variable with its swatch, an arrow and the suggested token, and a secondary **Use**; no suggestion is "Nothing close" with a token menu. **Compare** is a toggled tool in the bar: the canvas becomes two or three frames side by side under a row of hairline chips, each captioned with the set's name and how many variables have no match; the focused frame has a 2px accent ring and its unmatched list is on the right.
- **A design assembling** (while the agent drafts, and in **Replay**): layers enter in document order, one at a time, with the dialog motion (fade, 4px rise in screen pixels, 200ms, `--tl-ease-out`) about 45ms apart; a backlog, such as a file that landed whole, is on the page within about two seconds. The layer that just landed has a 1.25px `--tl-accent` outline that fades when the next one lands; nothing else in the design is touched, and everything the assembly put on the page is gone when it ends. Under each option on the canvas a one-line caption reads **Assembling · 14 of 32 layers** and the current layer's name in `--tl-muted`, with the accent pulse; a finished file reads **32 layers** with a check in `--tl-ok`. Options not started yet are an empty page with a dashed hairline and **Up next**. Under the canvas each option has a card with its layers filling in, three rows tall, the newest row on `--tl-selected`. With reduced motion layers appear in place without moving.
- **Replay** in the design editor: the bar's **Replay** tool shows `--tl-selected` while on; the layers column becomes the layers placed so far, the properties column rests at half opacity, and a 44px transport sits under the canvas: back one layer, play or pause, forward one layer, a 4px scrubber filled with `--tl-accent` up to the position, the time as `0:07 / 0:12` in tabular numbers, what just landed ("14 of 32 layers" and the layer's name, or "Edit 2 of 5" and the edit in words), and a segmented control for 1×, 2× and 4×. A build nobody recorded says **In document order** in `--tl-size-micro`.
- **Device pane** (Device on a feature): the head says which device and who drives it, then a toolbar of text buttons on `--tl-panel`, then the screen inside a device body: `--tl-term-bg` (dark in both themes) with a hairline, corners rounded in proportion to the screen (rounder for phones than tablets), centred on `--tl-sunken`. An agent driving gives the body a 2px `--tl-accent` ring; you driving, `--tl-line-strong`. Missing tools and nothing booted are ask-and-fix cards above it, and the action log sits under it like the Browser pane's. Nothing booted is a neutral `StateCard` over one row per device that can be started (its name, system and kind, a secondary **Boot**); ids and commands stay in tooltips.
- **Feature panes** (Preview, Browser, Device, Terminal, Files, Runs, Workers, Ports, Cloud): each starts with the same head (title, one muted line, its tools at the right). An empty or stopped pane is a compact `StateCard` at the top that holds the pane's only primary; with content a pane has none. A control that can't be used yet says why, in its tooltip and in one line where a whole group waits. Files is full-bleed: a 260px tree you can drag wider (remembered), names cut with the whole name on hover, stacked above the viewer under 640px of pane.
- **Sessions** is a list page at `--tl-page`: the headline, one row of filters (search, where it started, agent), a hairline **System runs n** chip only when a tool's own runs exist, then the table in fixed columns (session, agent, feature, started in, last, messages; feature and started in fold away under 900px of list). Sessions from one agent that start with the same words are one row with a chevron and a hairline **n sessions** pill, where the newest of them was; it opens to one indented row per session, named by when it started and its branch. The list mounts 50 rows, then **Show 50 more**. A row is never named by a prompt Threadline built: a feature's chat carries the feature's title, and a run whose feature is gone sits behind **System runs**. A session opens in the 420px `SidePanel`, which floats over the list when the screen is narrower than 940px; clicking the open row closes it. In the transcript your messages are right, accent tint, cut at 600 characters with **Show all**; a tool's prompt and a long code block are a 24px folded line on `--tl-soft` that opens in place. A message Threadline built (draft the spec, build, check, design, docs) is that folded line saying what was asked, in the app's language; when your own words are inside it, they are your bubble and the rest is the folded line **Instructions Threadline sent with it** under it. The header, the crumb and the headline say **Sessions**, as the sidebar does. The panel's footer holds its one primary and, beside it, a secondary menu.
- **Lists** are centred at about 880px.
- **Settings** is two panes: a 232px list of pages on `--tl-sunken` (a search field that filters by the name of a setting, then groups with a 24px label: General, This Mac, Agents, Connections, Repository · name, Threadline; 28px rows with a 14px icon, the current page on `--tl-selected`) and one page on the right at `--tl-page-narrow`. A page is a `PageTitle` with one muted line, then groups of rows inside one card each; a group has a `--tl-size-body` strong label and at most one action at its right, a secondary button. Row actions are secondary or ghost; a page has a primary button only inside a form that is open. An action that takes something away (**Disconnect**, **Remove**, **Clear**) is a ghost button or a text link in its row and `danger` only inside its confirm; **Connect** is secondary. Connected and not connected are two buttons, never one button that changes kind in place. A connection row is the service's name with no letter tile and no stand-in glyph; the workspace's or the account's own picture or initial shows once it is connected. A row has one control at its right; a second, smaller action (**Send test**, **Remove folder**) is a text link under the row's text. A helper line sits directly under the card it explains. A control that can't be used yet says why: in its tooltip and, where a group waits on it, in one line beside it. A path that holds an id or a hash is a labelled copy button (**Copy the folder's path**) with the path as its tooltip, and an always-allowed rule reads in words with what it names as a code chip (**Commands that start with** `pnpm test`). Theme names come from `shared/themeText`, the same in Settings and ⌘K. Every page has a stable link (`go({ name: "settings", at: "notion" })`) and its own ⌘K command; the gear and ⌘, open the page used last. A file or folder is a `Path` on its own line, never inside a sentence; process ids and config file names are not shown.
- **Diagnostics** (Settings): reports that differ only in their numbers are one row with a count, the last time and, for freezes, the longest; eight rows, then **Show n more**; **Clear all** is the group's one action, behind a confirm. A freeze reads in the interface language. A crash or an error is titled by what happened (**The background service stopped**, **The window hit an error**), never by the program's own message: that is quoted under the title behind one folded **Technical detail** line (24px on `--tl-soft`) that opens in place in `--tl-mono`.
- **Shortcuts**: one block per place a shortcut works in (Anywhere, Feature, Composer, Design editor …), each with a 28px head on `--tl-sunken` (the name in `--tl-weight-strong`, a muted count) over 40px rows of the action and its keys; the place is said once, in the head, and the keys start at one x in every block. Search keeps only the blocks with a match. No block holds more than 30 rows.
- **Tools for agents**: a cell of the matrix is an 18px checkbox (accent fill and a check when the agent has the server, a hairline box with a plus on hover when it does not); the line that says a press changes the agent's settings sits above the table.
- **One left edge.** The scroller of a list page or a Settings page always keeps its scrollbar track (`overflow-y: scroll`; the track is transparent), so a page that scrolls and one that doesn't start at the same x. `scrollbar-gutter` is not enough: WebKit reserves nothing for it while scrollbars are styled.
- Works at 1280, 1440 and 1920px wide. Long names truncate with the full text on hover; tables scroll sideways rather than squeezing.

## Components

`packages/ui` has `Button`, `Badge`, `Kbd`, `Icon`, `StatusIcon`, `StateCard`, `Knot` and `MiniThread`. Screens build the rest from tokens in their own CSS modules. Inline `style={{…}}` is not allowed anywhere (`grep -rn "style={{" apps/desktop/src packages/ui/src` must print nothing); dynamic values go through CSS variables set from a ref. A new shared component goes in `packages/ui` only when two or more screens need it.

**Button** (`kind`):

| Kind | Looks like | Use |
|---|---|---|
| `primary` | Accent fill | The one next step on the screen |
| `secondary` (default) | Raised, 1px `--tl-line-strong` inset border | Other actions |
| `ghost` | Text only, hover fill | Toolbar and row actions |
| `danger` | Red tint | Destructive actions, behind a confirm or undo |

28px tall, 10px side padding, 6px radius, `--tl-weight-medium`. `size="large"` (34px) only for the main call to action on an empty or welcome screen. Icon first, 14–16px, same color as the label.

**Inputs**: 28–34px, `--tl-raised`, 1px `--tl-line` border, `--tl-radius-control`. Focus is a 2px accent ring inside the edge. A field inside a bordered box (the composer, search boxes) turns the box's border accent with `:focus-within` and hides its own ring.

**Rows** (lists, menus, palette): full-width, hover `--tl-hover`, current `--tl-selected`. Row actions (pin, remove) appear on hover and on focus, inside a fixed-width cell so nothing shifts.

**Issue rows** (the feature list, the Needs you list): one line, 40px, hairline between rows, in this order:

| Cell | Width | Content |
|---|---|---|
| Unread | 6px | Accent dot when unread |
| Status | 14px | `StatusIcon` |
| ID | 56px | `FEAT-12` in `--tl-mono`, `--tl-muted` |
| Title | flexible | `--tl-ink`, `--tl-weight-medium`, truncates |
| Stage | its text, up to 300px | What happens next, `--tl-muted`, right-aligned; it takes only the room its text needs, so the title never truncates beside empty space |
| Pin | 26px | Shown on hover and focus, and while pinned |
| Age | 64px | `now`, `3m`, `Dec 8` (`3분 전`, `12월 8일`), right-aligned, tabular |
| Action | 116px | The row's next step as a secondary button, also when something failed: the status icon says it failed |

A list is shown once: Features is one list behind one segmented control (**Needs you 3 · In progress 3 · Shipped 0 · All 3**) that opens on Needs you when something waits, never a Needs you section above a second list of the same rows. A read row's unread cell is the button that marks it unread. Status color lives in the icon only; titles and stage text never turn orange or red.

**One count, one source.** "Waits on you" is `waitsOnYou` in `entities/feature/rows.ts`: a feature that isn't shipped and has a next step only the person can take, a failed run included. The sidebar, the Dock badge, the Brief's headline, All work's headline and its **Needs me** tab, and Features all count rows through it, so they always agree; the Brief says how many of them are blocked in its sub-line instead of holding them in a second group. Finished work is counted by `collapseDone`: the same outcome twice for one feature is one row with ×2. Done lists runs and Review pages through features, so both name both numbers from `doneUnits` (**Review one by one · 2 features**; "3 finished in 2 features"). A repository whose folder is gone is one row under its name in All work (what happened, the path, **Locate folder…** and **Remove from sidebar**), never a card as tall as three features; the Brief names it in one line. What All work offers but nobody asked for (collecting work done outside Threadline) is one `Notice` line under the list with its action and a dismiss.

**One order.** Feature rows come in the same order on the Brief, All work, Features and the menu bar: `sortRows` in `entities/feature/rows.ts`, waiting on you first, then running, then the rest. Among what waits on you the order is what is asked of you (questions, then ready to ship, then approvals, then what failed), newest change first inside each. No screen sorts its own rows. A row reads the same way everywhere: status, id, title, what happens next (or what ended), repository or branch, age, action.

**StatusIcon** (`packages/ui`): a 14px ring that fills like a pie as the feature passes its stages (`statusOf` in `entities/feature`). Dashed ring: not started. Accent: an agent is on it. You (orange): waiting on you. Filled green check: done or shipped. Filled red cross: failed.

**Segmented controls** (tabs inside a screen, filters): a `--tl-soft` track with 2px padding; items are 24px, `--tl-sub`; the current item is `--tl-raised` with a hairline and `--tl-ink` text. Use `role="tablist"` and `aria-selected`.

**Badges and status pills**: `Badge` is a 20px pill with a hairline, `--tl-size-micro`, and a 6px dot in the tone's color (`accent`, `ok`, `bad`, `you`); `neutral` has no dot. The label stays `--tl-sub`; the dot carries the color (the Map's health pills, the sidebar's memory alert and the Next step kicker work the same way). Words always say the state; the color only repeats it.

**StateCard** (`packages/ui`): the one card for a screen or a group that can't show its content: a 32px tile on `--tl-sunken` with a hairline and an 18px icon (`--tl-sub`, or the state's color for `bad`, `you`, `ok`), a title at `--tl-size-section`, one or two lines in `--tl-muted`, then actions (at most one primary). `size="page"` stands for a whole screen (max 520px, near the top, never vertically centred in a vast canvas); `size="inline"` sits in a list in place of a group. `RepoUnavailable` (`shared/`) builds on it for a repository whose folder is gone: what happened, that its features and history are kept, the path, then **Locate folder…** (re-points it and carries its history over) and **Remove from sidebar**. Every repository screen uses it; All work shows the same words and actions as one row (`size="row"`). There is no other error for that case.

**Status line** (Notion in Docs): something about the whole screen that isn't an error is one 40px line across it, under the strip: a 14px muted icon, what it is in `--tl-weight-medium`, one muted sentence that truncates, the actions at the right with the secondary one last, then × when it can wait. It never takes room from the document as a card. The card form (`StateCard`) is for a screen that has nothing else to show.

**Notice** (`shared/Notice`): an inline message, quiet: `--tl-raised` with a hairline, a 14px icon carrying the color (alert in `--tl-bad` for errors, info in `--tl-muted`), `--tl-ink` text at `--tl-size-meta`, an optional action and a dismiss button. Never a pink box with red text.

**Kbd**: 18px, `--tl-radius-sm`, hairline, `--tl-sunken`, `--tl-size-micro`. Shortcut hints elsewhere use the same size and color without the box.

**Menus and popovers**: `--tl-raised`, `--tl-radius-card`, `--tl-shadow-pop`, 4–8px padding, 28px items. Esc closes; focus returns to the trigger.

**Dialogs**: native `<dialog>`, `--tl-raised`, `--tl-radius-lg`, `--tl-shadow-pop`, scrim behind. Title at `--tl-size-section`, actions bottom-right, primary last.

**Command palette** (⌘K): 640px, 14vh from the top, 52px input, 36px items and a footer with ↑↓ / Enter / Esc. Each group shows once (Features, Go to, Actions, then what a search finds), never interleaved. A row is its label, then one muted line that says what it is, and only a shortcut at the right; a command is named as the button it mirrors. Anything that opens a page is under **Go to**.

**Toasts** (undo bars): `--tl-raised`, `--tl-radius-card`, `--tl-shadow-pop`, bottom centre, an accent text button for the action.

**Stage marks** (`Knot`, the stage tabs): one state each.

| State | Mark | Color |
|---|---|---|
| Waiting | Number | Muted |
| Active | Number | Accent |
| Needs you | Number | You |
| Done | Check | OK |
| Failed | Cross | Bad |
| Skipped | Dash | Muted |

## Reading

How a long document looks: a repository's Markdown, a wiki page, a Notion or Confluence page, and the editor over them. The styles are the `page` variant in `DocMarkdown.module.css`; Markdown in a panel (a design note, an issue) uses the same rules one size smaller. Text an agent or a spec wrote goes through `shared/Markdown`: with `reading` (specs, release notes) it is 14px on 24px with 12px between paragraphs and at most 650px wide; without it, in chat, it stays compact at 13px. Both break Korean between words, scroll tables inside themselves and draw a web link as a link. The references were measured in a 1440px browser window in December 2026, Orca from its source (`markdown-preview.css`). Change a value here only with a newer measurement.

| What | Value | Where it comes from |
|---|---|---|
| Text column | at most 650px, 550–560px at a 1440px window with the nav and the rail open. A full line holds 53–65 Korean or 80–95 Latin characters | Linear docs 650px; Mintlify and Notion 720px at a larger size; Orca 60em |
| Body | 15px on a 26px line, 16px between paragraphs | Mintlify 15/26, Linear 15/24; 16px between paragraphs in GitHub and Mintlify |
| Doc title | 32px on 40px, 16px below | GitHub, Stripe, Mintlify and Linear all use 32px |
| Second level | 24px on 32px, 40px above, 12px below | GitHub, Mintlify, Linear and Notion use 24px; Mintlify leaves 48 above and 12 below, Docusaurus 40 and 20 |
| Third level | 18px on 28px, 28px above, 8px below | Mintlify 18/28, 32 above and 8 below |
| Fourth level and below | 15px, `--tl-weight-strong`, 24px above, 4px below | GitHub keeps it at body size |
| Heading rule | none; the space does the separating, always at least twice as much above as below | Mintlify, Linear, Notion (only GitHub underlines) |
| Lists | 24px a level, 6px between items | Orca 1.5em, Mintlify 24px |
| Korean | `word-break: keep-all` with `overflow-wrap: break-word`, so a line breaks between words and only a token longer than the line is cut. Japanese and Chinese text (`lang` on the doc) breaks anywhere | Toss Payments docs |
| Links | `--tl-accent` with a 40% underline, solid on hover | Orca |
| Inline code | 0.875em, 2px 4px, `--tl-soft`, `--tl-radius-sm`; it wraps with the text | GitHub 0.85em, Mintlify 13/15, Orca 0.88em |
| Code block | 13px on 20px, 16px side padding, `--tl-sunken` with a hairline and `--tl-radius-card`; a 30px head with the language and a copy button; a long line scrolls inside the block | Mintlify 13/20 with a head; GitHub 16px padding |
| Long code | from 33 lines on, the first 20 show with a fade and **Show all n lines** | Mintlify's expandable block; the numbers are our own judgement |
| Table | 14px on 21px, 8px 12px cells, full width, hairlines all round. Short values stay on one line; a text column is wide enough that its longest cell needs about four lines; a name in code stays whole with two or three columns and may break after `_`, `.`, `/` or between CamelCase words in a more crowded table (`columnFit`). A table that still doesn't fit first takes the free room up to the rail, then scrolls inside itself (`ScrollX`) with a visible bar and a 56px fade on the side with more | Linear and Toss 14/21; Notion lets a table pass the text column; Stripe, Linear and Mintlify scroll the table, not the page; the fade and the column rules are our own judgement |
| Callout | the document's own icon and tint, 14px 16px, no coloured stripe | Notion |
| Quote | a 3px `--tl-line-strong` rule, 16px in, `--tl-sub` | Orca |
| On this page | top of the 236px rail for a doc with three or more headings: two levels (a third when those are fewer than three), 12px, `--tl-muted`; the heading being read is `--tl-ink` with a 2px accent bar. It stays in view and scrolls by itself. When the rail drops under the doc (a pane under 820px) it is a folded line above the title | Stripe, Mintlify and Toss keep it at the right, in view; Stripe and Mintlify mark the current one; Mintlify is 256px wide |
| Properties | under the outline and always in view: they take up to 45% of the rail and scroll on their own, type, purpose, area and last change first; the outline takes the rest and scrolls on its own. An empty property has no row. Above the title there is only the path and the doc's actions | Notion and Mintlify keep the page top to a breadcrumb and one or two actions; the split is our own judgement |

Rules:

- Nothing makes the page itself scroll sideways: tables, code and diagrams scroll inside their own box.
- A generated reference or wiki page takes the whole pane (`data-doc-width="full"`), because its tables need it; everything written to be read keeps the text column.
- A jump (outline, link, search) leaves 52px above the heading so the sticky bar of a Notion page or the editor never covers it.
- The outline of a doc that mounts in pieces comes from its source (`longDocHeadings`), so it is complete before the doc is; it never makes a piece mount early.
- Following the reader costs nothing but the outline: its state lives in its own store (`createOutline`), so passing a heading never draws the screen, the nav or the doc again.

## Shared UI

The pieces every screen is built from live in `apps/desktop/src/shared` (`shared/ui` for components). Use them; don't rebuild one in a feature's CSS module. `node scripts/ratchets.mjs` counts the ways around them and fails when a count rises.

| Piece | Where | Use |
|---|---|---|
| `Toolbar`, `KeysHint` | `shared/ui` | The row of filters above a list (what narrows it on the left, what changes how it shows on the right), and the keyboard hint, which always sits at the right end of the `PageTitle`. |
| `Page`, `PageTitle` | `shared/ui` | The one content column: `width="list"` (`--tl-page`), `"narrow"` (`--tl-page-narrow`) or `"fill"`, with `--tl-page-pad` and sections `--tl-space-8` apart. `PageTitle` is the headline at `--tl-size-title`, left-aligned, with at most one muted line. No screen sets its own left edge or max width. |
| `ScreenHeader` | `shared/ScreenHeader` | The 44px header: `crumbs`, then `tools` (ghost buttons, chips, a segmented control), then `primary` (the screen's one primary button), then `more` (⋯), always last. |
| `StateCard` | `packages/ui` | The only empty, unavailable and error state: `size="page"` for a whole screen, `size="inline"` inside a list or a card. No dashed boxes, lone centred lines or tinted warning cards. Its action is `secondary` unless it is the screen's one next step. |
| `Segmented` | `shared/ui` | The only segmented control: a `--tl-soft` track, 24px items, 28px overall, arrow keys move. `mode="toggle"` when the items are pressed buttons beside a real tab list. Not next to a native select for the same kind of choice. |
| `Truncate` | `shared/ui` | One line that ends in an ellipsis with the whole text on hover; `middle` keeps both ends of a branch, slug or file name. In a CSS module, `composes: truncate from "…/shared/ui/ui.module.css"`. A flex child that holds text has `min-width: 0`, and the flexible column is the one that truncates. `overflow: hidden` with `white-space: nowrap` and no ellipsis is a bug. |
| `Path` | `shared/ui` | A folder or file path: home-relative (`~/code/app`), cut in the middle, whole on hover, copied on click. |
| `Quote` | `shared/ui` | Words an agent or a machine wrote that show outside the chat (evidence under a done-when item, what a run said when it ended in Runs, why a run stopped): a `--tl-muted` label in the app’s language, then the text behind a 2px neutral rule. One line that opens on a click, or a block. Such text is never drawn as Threadline’s own sentence. |
| `CappedList` | `shared/ui` | Any list that can grow without bound: the first `limit` rows, then **Show n more**. Rows past the cut are not mounted. |
| `ScrollX` | `shared/ui` | Anything wider than its place (a table, a code block): it scrolls inside itself, can be reached with Tab while it overflows, and fades the edge with more to see. |
| `Dialog`, `SidePanel` | `shared/ui` | Every modal and docked panel: a 44px head with the title and ×, a body that scrolls, actions bottom right with the primary last. `ConfirmDialog` stays for confirmations. |
| `Markdown`, `InlineMarkdown`, `plainText` | `shared/Markdown`, `shared/plainText` | Text an agent or a spec wrote goes through `Markdown` (blocks) or `InlineMarkdown` (one line in a row, a title or a chip). Where only plain text fits (a tooltip, a notification, a title attribute), `plainText` strips the marks. Raw backticks, asterisks, `[ ]` and fences never reach the screen. |
| `timeAgo`, `ago`, `relativeTime`, `absoluteDate`, `since` | `shared/time` | Every date and age. `timeAgo(ms, "compact")` (`relativeTime`) is for a fixed-width age cell: `3m`, `5h`, `6d`, then `Dec 8`. `timeAgo(ms, "sentence")` (`ago`) goes in a sentence: `3m ago`, then `Dec 8`. Korean reads `3분 전` and `6일 전` in both, because a bare `6일` reads as the 6th; a date never takes "ago" or "전". `since` is a length of time (`idle 5m`). Dates follow the app's language, not the browser's. |
| `classifyPrompt` | `shared/systemPrompt` | Messages Threadline sends for the person ("Draft the spec from my request.") are never drawn as their own bubble, a build's request or a session title: show the returned label as a system line. |
| `system_run`, `human_title` | `crates/tl-core/src/system_text.rs` | The same rule where saved sessions are read: a session whose first message is a tool's own prompt is a system run (`SessionSummary.system`), never a person's session under that prompt, and a title is a sentence, never a bare link or path. The UI reads the field; it does not classify again. |
| `sent_prompt`, `SessionTurn.sent`, `sentLabel` | `crates/tl-core/src/system_text.rs`, `shared/systemPrompt` | Every prompt Threadline builds opens with a constant kept in `system_text.rs`, and a test beside each builder checks it is recognised. A transcript turn says which kind it is (`sent`) and holds the person's own words when there are any (`own`); the UI draws `sentLabel(sent)` as a folded line and `own` as the bubble. A new prompt builder adds its opener there, never a pattern in a screen. |

Rules that go with them:

- **One primary per screen.** The header's `primary` slot, or the one action of an empty state. Row actions, card actions, callouts and settings rows are `secondary` or `ghost`, also when something failed: the status icon says it failed.
- **No machine values in copy.** A sentence never holds an absolute path, an id, a UUID, a pid, a config file name, a `{placeholder}` or a CLI name. A path is a `Path`; an id that matters is a `--tl-mono` value in its own cell.
- **Colour means state.** Inline code is neutral (`--tl-soft` with the text's own colour), never red; a percentage or a hex value is not coloured to decorate it; a coloured dot always has its word beside it.
- **One name for how a run ended.** The run-finished event records why (`finished`, `failed`, `stopped` by the person, `interrupted` by Threadline); an event without it reads as `unknown`. The words come from one place: `tl-core/src/run_end.rs` for the stage note and notifications, `entities/feature/runEnd.ts` (`runEndText`) for the chat line, the Build head, lists, the palette, Runs, Done and the Brief, and the same codes in the phone app. A stopped, interrupted or unknown end is never worded as failed, never red, and waits on you as a neutral next step (“Tell the agent how to go on”); a run you stopped is not listed in Done and never notifies you. A plan limit is not a failure either: it waits on you in `--tl-you`.
- **One number, one source.** A count shown on more than one screen (waiting on you, done, docs, rules) comes from one selector in `entities/` or `shared/`, never from each screen's own filter.
- **A count and its rows.** A number in a heading or a badge that counts the rows under it carries `data-count-of="name"`, and the `CappedList` under it takes `countOf="name"`; the layout guard fails when the number said differs from the rows the list holds (docs/testing.md → Layout guard). If the list holds fewer than the total (the last 30 of 56 commits), the heading says the number of rows and names the larger total in words.
- **Quoted material.** Text Threadline did not write (an agent's stored answer, an evidence line, a commit message, a rule file's own words, a panic, a prompt) is shown as a quote: a `blockquote` or an element with `data-quoted`, labelled, in a neutral block, folded when long. It is never a title, a headline or the person's bubble. A document's own text sits inside `data-doc`.
- **Every list has a cut.** More than 30 of the same row or card under one parent needs a `CappedList`, groups, or a window over the rows; the layout guard counts.

## States

No screen ships until each of these exists, in light and dark:

- **Empty**: first time, centred, a 44px icon tile (`--tl-raised` with a hairline, `--tl-sub` icon), a title at `--tl-size-title`, one line of help in `--tl-muted`, and one action to get started. No illustrations, no accent-filled tiles.
- **Loading**: a skeleton in the final layout (`--tl-soft` bars, 10px tall, `--tl-radius-sm`), never a blank page. After 2 seconds, add a line saying what it waits for.
- **Error**: what happened, what was kept, and the next action: the shared `Notice` inline, or a `StateCard` when the whole screen can't load. Never a raw stack trace, never a raw daemon message as the only text, and never the same error twice on one screen. A loading state always ends: in content, in an empty state, or in the error card.
- **Offline or no agent**: the guided fix as a card that offers to do it ("Install Codex", "Sign in again"), not only an error line.
- **Long content**: truncation with the full text on hover; sideways scrolling for tables.

## Keyboard

- Every action is in ⌘K, with its shortcut shown. Menus and tooltips show shortcuts too. Shortcuts can be changed in Settings → Keyboard shortcuts; ⌘/ lists them.
- Focus is always visible (2px `--tl-focus` ring, 2px offset; inside the edge for text fields) and never lost when a dialog closes. Esc closes the topmost layer.
- Lists, menus and the palette move with ↑↓ and open with Enter.
- Single letters without ⌘ work only where they are listed, never while typing: in the Map's run panel P follows or stays, F focuses on the device and O pops it out; in Review, J and K move between finished features, A approves, R sends back and X selects. The design editor's canvas keeps its own keys while it has focus (arrows, Esc, Enter, Tab, Backspace, ⌘D, ⌘G, ⌘Z, ⇧R for Replay, ⇧S for the next design set, ⇧C to compare sets); during a replay Space plays and pauses, ← and → step one layer, and Esc goes back to editing. They show in the shortcuts dialog.
- In **Issues**, while the list or board has the keyboard: J and K (or ↑↓) move, Enter opens, S, A, P and L change status, assignee, priority and labels, C creates an issue and / searches. They do nothing in a field, a menu or a dialog.
- **Korean, Japanese and Chinese input**: Enter while the IME is composing never sends. Tested in CI.
- Drag and drop works wherever a file makes sense: chat, design options and issue text.

A text editor keeps its own shortcuts while the caret is in it: in the Docs editor ⌘B, ⌘I, ⌘E and ⌘K (link) format the selection and ⌘K does not open the palette. The moment focus leaves the editor, ⌘K is the palette again.

## Copy

Interface text is short, plain and says what happened or what to do next. English and Korean ship together; the rules, the shared word list and how to add strings are in [i18n.md](i18n.md). Korean has one voice per kind of element: labels, buttons, tabs and column heads end in nouns ("새 기능", "출시됨"); anything that is a sentence (headlines, empty states, helper lines, errors) is in 해요체 ("기다리는 일이 없어요"), never a noun ending ("…없음") and never a chain of fragments joined by " · ". A helper line sits inside or directly under the card it explains. A Korean particle after a value is written both ways (`{file}이(가)`, `{a}와(과) {b}`, `{to}(으)로`) and the string layer picks the one that fits (`shared/josa.ts`, and `t!` in the service); neither form is ever shown as written. No explanatory sentences on controls and no made-up translated jargon. Sentence case everywhere, including buttons and headings.

## Light and dark

- Both themes use the same token names. `data-theme="light"` or `"dark"` on the root overrides the system; Settings → Appearance also offers Solarized light and dark, High contrast and imported themes.
- Dark is not an inverted light theme: surfaces step up in lightness as they come forward (chrome → panel → raised → soft), lines are a little lighter than the surface they sit on, and the accent is lighter with dark text on it.
- Shadows nearly vanish in dark; the hairline does the work.
- Check every screen in both. The e2e harness can switch with `t.theme("dark")`.

## Accessibility

- Text contrast is at least 4.5:1 in every built-in theme, including `--tl-muted` on `--tl-panel`, `--tl-chrome`, `--tl-raised` and `--tl-sunken`, and state colors on their soft tints. Imported themes are checked for text, secondary, muted, on-accent and sidebar contrast before they apply (`shared/themeImport.ts`).
- Focus rings are visible on every interactive element.
- Every icon-only button has a label. Live regions announce agent state changes.
- With reduced motion on, nothing moves.

## Speed and the machine

| Moment | Budget |
|---|---|
| App start to usable list | < 800 ms warm, < 1.5 s cold |
| ⌘K opens | < 50 ms |
| Switch between features | < 100 ms, from cache |
| Keystroke to screen | < 16 ms, with 100k lines of logs open |
| Idle CPU with no runs | ~0 % |

A limit on parallel agents (default 3) queues the rest and shows the queue. Old feature folders are cleaned up on a schedule and disk use is visible. No telemetry unless the user turns it on.

## Do and don't

| Do | Don't |
|---|---|
| Use `--tl-*` tokens for every color, size, radius, duration | Hard-code hex, px font sizes or px radii in a module |
| Separate surfaces with a hairline or a step in lightness | Put shadows on cards that don't float |
| One primary button per screen, last in the header | Two accent buttons side by side |
| `--tl-hover` / `--tl-selected` for row and nav states | White or accent-filled pills for the current nav item |
| Grey icons that take their text's color | Colored icons for decoration |
| Words that say the state, color that repeats it | A colored stripe or badge as the only signal |
| Status color in an icon, dot or small pill | Orange or red titles and sentences (they read as errors), or tinted boxes with colored text |
| Fixed-width meta columns in lists | Meta that shifts with the length of the row's other content |
| Compact empty states near the top | A lone line in the middle of a vast blank canvas |
| Segmented control for in-screen tabs | Ink-filled (black/white) active pills |
| Sentence case labels | UPPERCASE kickers with letter spacing |
| 120–200ms transitions with `--tl-ease` | Bounces, long fades, animating layout |
| Empty states with one action | Big accent tiles or illustrations |

## Checklist for UI pull requests

- [ ] Hover, focus, active, disabled and loading states
- [ ] Empty, error and long-text cases
- [ ] Light and dark
- [ ] 1280, 1440 and 1920px wide
- [ ] Keyboard only: reachable, visible focus, Esc
- [ ] IME composition in every text field
- [ ] Copy against [Copy](#copy): plain words, one primary action
- [ ] No `style={{` and no raw values in CSS modules
- [ ] Built from [Shared UI](#shared-ui); `node scripts/ratchets.mjs` did not rise
- [ ] Screenshots of each state in the pull request
