# Design foundations

What Threadline's own interface is made of. Everything here lives as tokens in `packages/ui/src/tokens.css`. Components use the tokens and never hard-coded values, so themes can swap them.

## Principles

- **One thing to do, at the top.** Every screen opens with what needs you: the count on Features, the Next step line on a feature.
- **Say it once.** The same item never appears in two places on one screen.
- **State in words and color, not badges.** Text color shows state. There are no colored stripes or badges on the left edge of rows.
- **Calm type.** 13px body text, at most weight 650, with tabular numbers.

## Color

| Token | Use |
|---|---|
| `--tl-chrome`, `--tl-sunken` | Canvas behind cards |
| `--tl-panel`, `--tl-raised` | Cards, inputs, the main panel |
| `--tl-soft`, `--tl-line`, `--tl-line-strong` | Fills for quiet controls, dividers |
| `--tl-ink`, `--tl-sub`, `--tl-muted` | Text: primary, secondary, metadata |
| `--tl-accent`, `--tl-accent-soft`, `--tl-accent-deep` | The one brand color (violet): primary actions, focus, agent activity |
| `--tl-you`, `--tl-you-soft` | Waiting on you |
| `--tl-ok`, `--tl-ok-soft` | Done, passed |
| `--tl-bad`, `--tl-bad-soft` | Failed, destructive |
| `--tl-term-*` | Terminal and log output, the same in both themes |

Light and dark use the same names. `data-theme="light"` or `"dark"` on the root overrides the system setting.

## Type

`--tl-font` is Pretendard, falling back to the system font. `--tl-mono` is JetBrains Mono for code, paths and commands.

| Token | Size | Use |
|---|---|---|
| `--tl-size-meta` | 12px | Metadata, hints |
| `--tl-size-body` | 13px | Body text, controls |
| `--tl-size-doc` | 14px | Long text such as specs |
| `--tl-size-section` | 15px | Panel titles |
| `--tl-size-title` | 20px | Screen headlines |

Weights are 400 for body text, 500 for labels and rows, 600 for emphasis and 650 for headlines.

## Shape

- `--tl-radius-control`: 12px for buttons and inputs.
- `--tl-radius-card`: 16px for cards and panels.
- `--tl-shadow` separates cards from the canvas. It replaces borders.

## Stage states

Each of the five stages (Spec, Design, Build, Checks, Ship) is in one state:

| State | Mark | Color |
|---|---|---|
| Waiting | Number | Muted |
| Active | Number | Accent |
| Needs you | Number | You |
| Done | Check | OK |
| Failed | Cross | Bad |
| Skipped | Dash | Muted |

## Components

`packages/ui` has `Button` (primary, secondary, ghost, danger), `Icon`, `Kbd`, `Badge` and `Thread`. Screens build everything else from tokens in their own CSS modules. Inline styles aren't allowed. Dynamic values go through CSS variables set from a ref.
