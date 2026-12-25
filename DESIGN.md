---
version: alpha
name: Vivianne
description: "The look of the Vivianne desktop app: a dense, dark, developer tool. The website's chrome: a near-black window with cool silver greys, every colour derived from a few inputs, a sidebar that is a panel set into the window, flat surfaces one step apart, hairlines instead of shadows, one accent, the site's silver, for selection, focus and links, a primary button in the text colour, corners of 6px on rows and their highlights, 8px on controls and panels, 12px on cards and 20px on the composer and menus, SemiBold headings in Allo and small sentence-case section labels."

colors:
  canvas: "#09090b"
  sidebar: "#141517"
  surface-1: "#171719"
  surface-2: "#1f1f21"
  surface-3: "#262628"
  recess: "#111113"
  hairline: "#1f1f21"
  hairline-strong: "#2e2e30"
  ink: "#e4e6e8"
  ink-muted: "#b1b2b4"
  ink-subtle: "#9d9ea0"
  ink-disabled: "#656567"
  accent: "#d9dbde"
  accent-text: "#d9dbde"
  on-accent: "#000000"
  primary: "#e4e6e8"
  primary-hover: "#d2d4d6"
  primary-pressed: "#c1c3c5"
  on-primary: "#09090b"
  success: "#6fbf8e"
  warning: "#f2c94c"
  danger: "#e5687a"
  diff-added: "#202d27"
  diff-removed: "#372126"
  scrim: "#000000"

typography:
  title:
    fontFamily: Allo
    fontSize: 28px
    fontWeight: 600
    lineHeight: 1.15
  heading:
    fontFamily: Allo
    fontSize: 17px
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: Allo
    fontSize: 15px
    fontWeight: 400
    lineHeight: 1.5
  body-sm:
    fontFamily: Allo
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.45
  caption:
    fontFamily: Allo
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.4
  button:
    fontFamily: Allo
    fontSize: 13px
    fontWeight: 500
    lineHeight: 1.2
  label:
    fontFamily: Allo
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.4
  code:
    fontFamily: Consolas
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.5

rounded:
  xs: 4px
  sm: 6px
  md: 8px
  lg: 12px
  xl: 20px
  full: 9999px

spacing:
  xxs: 4px
  xs: 8px
  sm: 12px
  md: 16px
  lg: 24px
  xl: 32px

components:
  window:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
  sidebar:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 10px
  rail:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    padding: "{spacing.sm}"
  section-label:
    textColor: "{colors.ink-subtle}"
    typography: "{typography.label}"
  list-row-selected:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: 4px 8px
  user-bubble:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: 8px 12px
  card:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: "{spacing.sm}"
  code-block:
    backgroundColor: "{colors.recess}"
    textColor: "{colors.ink}"
    typography: "{typography.code}"
    rounded: "{rounded.md}"
    padding: "{spacing.xs}"
  composer:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.xl}"
    padding: "{spacing.sm}"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: 6px 14px
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
  button-primary-pressed:
    backgroundColor: "{colors.primary-pressed}"
    textColor: "{colors.on-primary}"
  button-secondary:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: 6px 14px
  button-secondary-hover:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.ink}"
  button-danger:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.danger}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: 6px 14px
  text-input:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px 12px
  segmented-control:
    textColor: "{colors.ink-subtle}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: 0px 10px
  segmented-control-selected:
    textColor: "{colors.ink}"
  badge:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.caption}"
    rounded: "{rounded.full}"
    padding: 2px 8px
  menu:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: "{spacing.xxs}"
  text-input-focused:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
  link:
    textColor: "{colors.accent-text}"
  switch-on:
    backgroundColor: "{colors.accent}"
    rounded: "{rounded.full}"
  meter-fill:
    backgroundColor: "{colors.accent}"
    rounded: "{rounded.xs}"
  status-success:
    textColor: "{colors.success}"
  status-warning:
    textColor: "{colors.warning}"
  diff-line-added:
    backgroundColor: "{colors.diff-added}"
    textColor: "{colors.ink}"
  diff-line-removed:
    backgroundColor: "{colors.diff-removed}"
    textColor: "{colors.ink}"
  accent-fill-content:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
  dialog:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.xl}"
    padding: "{spacing.lg}"
---

## Overview

How the desktop app (`app/`) looks. The colour values above are what the three default inputs produce (see "Theme inputs"); the other tokens are the source of truth. The theme code in `app/` should match. It does not yet: see "Moving from the current theme".

This replaces the Apple-style look now in `theme.rs`, and the look recorded in ADR 0003 (Fluent on Windows, liquid glass on macOS) and the 6/10px library radii of ADR 0008.

### Principles

- The content is the interface: transcripts, diffs, files and logs. Chrome stays quiet.
- Structure comes from layout, type, surface steps and shadows. Cards, bubbles, menus and the composer are never edged with a line.
- Colour carries meaning. Lavender says "selected, focused or a link". Green, orange and red say status. Everything else is grey.
- One primary action per card, composer or dialog, and it takes the text colour.
- Dense but readable. This is a tool people keep open all day.
- Dark by default.

## Theme inputs

| Input | Default | Range |
|---|---|---|
| `background` | `#09090b` dark, `#cfd1d5` light (the website's page and silver) | any colour |
| `accent` | `#d9dbde` (the website's silver) | any colour |
| `contrast` | 0.5 | 0 (soft) to 1 (strong) |
| `light`, `dark` | `#eef0f2`, `#0e0f11` (the website's inks) | any pair |

Every other colour is derived from these. No screen picks its own. The defaults are the website's (`vivianne-site`, `src/app/globals.css`), so the app and the site are one look.

- **Direction.** Text goes to the light ink or the dark ink, whichever reads better on the background; every grey is a mix toward that ink, so the inks' cool cast runs through every step. A light background derives a light palette (see "Not covered yet").
- **Readability guard.** A mid-tone background that cannot reach 12 : 1 with that text is pushed darker or lighter until it can.
- **Surfaces and lines** are the background mixed toward the text pole. With `k = 0.5 + contrast`: recess 4% × k, surface-1 5.5%, surface-2 8.7%, surface-3 12.5%, hairline 17%, hairline-strong 32% (about 2.8 : 1 on the page at the default setting, 3 : 1 at the strongest).
- **Text** is mixed the same way: ink 97%, muted 80% + 15% × contrast, subtle 54% + 20% × contrast, disabled 40%.
- **Sidebar** is the background mixed 5% toward the text ink, or 3.5% in a light palette: one clear step off the canvas.
- **Light cards.** On a page darker than the light ink (the silver), surface-1 is lifted halfway to that ink, as the website's cards are.
- **Floors.** Ink and muted (7 : 1), subtle (5.5 : 1), accent-text and the status colours (4.5 : 1) are moved further toward the pole until they meet the floor on every surface. At the extreme end ink and muted can land slightly under 7, never under 6.5.
- **Buttons.** Primary is ink with the background as its text; hover and pressed mix 8% and 16% back toward the background.
- **Status** starts from `#30d158`, `#ff9f0a`, `#ff453a`. Diff fills are recess mixed 16% toward success and 18% toward danger.

## Colors

### Surfaces, back to front

| Token | Use |
|---|---|
| `sidebar` | The strip behind the left sidebar's panel, full height |
| `canvas` | The window, transcript and the strip with the window controls |
| `surface-1` | Rail, side list, cards, composer (dark; light mode uses the page's white), inputs, dialogs |
| `surface-2` | Your messages, selected rows and tabs, menus, secondary buttons, badges, row hover |
| `surface-3` | Hover on anything already on `surface-2`, meter track |
| `recess` | Code, diffs, terminal, tool output |

No part of the app is edged or divided with a line: areas, cards, controls and inputs stand apart by surface, shadow and space. The exceptions: the separator inside a menu, the grid of a table in a reply, and the ring round the composer while it is typed into. `scrim` (always black) sits behind dialogs at 55% opacity. Surfaces are solid; no frosted glass.

A card inside a container of its own colour is separated by its shadow; an input by the `recess` fill and the `sunk` shadow.

### Text

| Token | Use | On `canvas` |
|---|---|---|
| `ink` | Body, headings | 17.3 : 1 |
| `ink-muted` | Secondary text | 14.2 : 1 |
| `ink-subtle` | Labels, hints, placeholders, hashes | 7.9 : 1 |
| `ink-disabled` | Disabled controls only, never information | under 4.5 : 1 |

The first three clear 4.5 : 1 on every surface.

### Accent

- `accent` fills: switches, progress and context meters, check marks.
- `accent-text` draws: links, inline code, file-change letters, the focus ring. The raw `accent` is not guaranteed to be readable as text.
- Focus ring: 2px solid `accent-text`.
- Text and icons on an `accent` fill use `on-accent` (white or black, whichever reads better).
- Never a card or section background. Never the primary button.

### Status

`success`, `warning` and `danger` mark state, always with a word or symbol beside them.

- Diff lines are filled with `diff-added` and `diff-removed`. Keep the `+` and `-` marks.
- Destructive buttons are secondary buttons with `danger` text. There is no red-filled button.

### Exceptions

Syntax highlighting, the terminal's ANSI colours, file-type icons (`panels/file_icons.rs`) and company logos keep their own colours. The "grey" and "one accent" rules do not apply to them.

## Typography

Allo, bundled, in weights 400, 500 and 600. Consolas on Windows and Menlo on macOS for `label` and `code`.

| Token | Size / weight | Use |
|---|---|---|
| `title` | 28 / 600 | The greeting on a new thread |
| `heading` | 17 / 600 | Page and dialog headings |
| `body` | 15 / 400 | Transcript and composer |
| `body-sm` | 13 / 400 | Rail, lists, settings, cards |
| `caption` | 12 / 400 | Meta and badges |
| `button` | 13 / 500 | Buttons, tabs, segments |
| `label` | 12 / 500, sentence case | Section labels in the rail, settings and cards |
| `code` | 12 / 400 mono | Code, paths, commands, ids |

- Capitals for `label` are made in code (`to_uppercase`). Labels are one to three words, never a sentence.
- No letter-spacing anywhere: the GPUI in use (`gpui-pre` 0.3.12) has no setting for it.
- Use tabular figures (`tnum`) for counts and timings that update in place.
- Hierarchy comes from weight and colour first, size second.

## Layout

- Spacing steps: 4, 8, 12, 16, 24, 32.
- Card padding 12. Gap between transcript rows 16. Transcript side padding 32.
- Chat column at most 720 wide, about 75 characters.
- The terminal panel sits against the bottom edge, on its own surface. It is not a floating card.
- Sections inside a panel are separated by space, not by lines or nested cards.
- A heading belongs to what is under it: it sits inside the card or above it with space only, never ruled off.

## Elevation & Depth

Depth comes from surface steps and shadows (`app/src/ui/raised.ts`): `soft` for bubbles and chips, `raised` for cards, `lifted` for the composer, `floating` for menus, dialogs and tips, `sunk` for wells. While the composer is typed into, a one-pixel `ring` joins its shadow.

## Shapes

| Token | Use |
|---|---|
| `xs` 4 | Small marks, meter ends |
| `sm` 6 | Rows and every highlight on them (picked, hover, the finished flash), the banner picture, small chips |
| `md` 8 | Buttons, inputs, code blocks, tab hover, and the sidebar's panel |
| `lg` 12 | Cards, bubbles, menus |
| `xl` 16 | Dialogs; the composer is 4 more |
| `full` | Badges, switches, avatars. Never buttons |

## Components

**Tool calls.** A row is a 24px tile, its words 10px on, and nothing else: the tile holds the icon of the call's kind (`screens/chat/kinds.ts`) on a sixth-strength wash of the kind's hue: looking is muted, changing is the accent, running is amber, reaching out (web, memory, agents) is green. Then the verb in 600, the target (a path is its folder in subtle, shrinking first, and its file in full), the state in a word of colour, and a chevron. Anything under the row (the *why*, the output) starts at the same 40px, so the eye keeps one edge. What a call returned sits in a `Well` (`ui/well.tsx`): the recess, a 30px header (what it is, what it is about, a copy button), 14px insets, and the host's notes under it. A well never scrolls inside the page: past 12 rows it shows the first and a button, "Show all N". The one kind table and the one frame are the system: a new view picks a label and fills the well, and a new tool is placed by name in `kinds.ts`.

**No header bar.** The sidebar runs the full height of the window, with its collapse button at its foot. Nothing is ruled off along the top of the page. The frame meter, the terminal's button and the window's buttons lie over the page's top right corner, 10 down, and stay put from page to page. A page that does not name itself has its name on that line at the left. A list beside what is picked from it starts at the top of the window, level with the sidebar, and only its second column leaves that line free. The window is dragged by the rest of the line, or by the top of the sidebar. Folded, the sidebar is the same panel, 44 wide, with the project's letter on a `surface-3` tile.

**Sidebar.** A panel set into the window, the window's own corner (`md` 8) and `surface-1`, with no edge: 10 in from the window on every side, 10 of padding inside, 272 wide. The strip behind it is `sidebar`. It must keep both side margins: a panel given a full width as well as a margin runs into the content beside it. From the top: the project's name with its menu and a search button (a 40 high line); New thread, a full-width `surface-2` button, 36 high; Inbox, Issues, Reviews, Changes, Apps, Multiplayer as 28 high rows; the project's threads; Explore, Usage and Settings, and the collapse button at the far end. A picture chosen for the project (menu: "Choose banner picture…", "Remove banner picture") becomes the banner: a 64 high band at the top, its corners `sm`, the picture under a dark fade with light text. With no picture there is no band: the line is plain, with no gradient and no colour of its own. A thread's own moves (export, trace, close) are on its row's right click, or Shift+F10; the strip has no button for them.

**Rows and their highlights.** Every list row, in the sidebar and elsewhere, is 28 high with `sm` corners. The picked row is `surface-3`, the highlight slides to the row picked, and hover is half as strong. A row's end holds at most one mark.

**Thread marks.** A running thread's row ends in the shards at 16px, in the pose of what the run is doing (thinking, running a tool, writing, waiting). Waiting is a half-closed bud that holds still and breathes, never scattered. A run stopped on your approval adds a 6px `warning` dot beside the shards. The open thread, when its branch has a pull request, ends in a 16px pull-request icon: green while the checks pass, red when they fail, amber while they run, grey for a draft, merged or closed. The thread's hover card carries the same pull request in words (`#23 · 2 failing`). With no pull request, no repository, no sign-in or no network nothing is drawn. The marks are not decoration: each is a state, so each has a word for a screen reader.

**Transcript.** Your message is a `user-bubble` on the right. The reply is plain markdown on `canvas`, with no bubble.

**Tool call.** A `card`: a header with icon, verb, target in mono and a result `badge`; a foldable body in a `code-block`.

**Approval prompt.** A `card` with a `warning` dot, the exact command in mono, `button-primary` "Allow" and `button-secondary` "Deny", in that order, as the app does today.

**Typefaces.** General Sans for text and titles; Quicksand for hints, labels, figures and controls.

**Composer.** `composer` with the text on top and one row below: attach, mode, then thinking, model and send. Send is `button-primary`.

**No side panel.** Background work and the last run sit above the message box as one collapsible card; the terminal is a panel under the page; Files and Trace are pages of their own.

**Settings.** Side list with `list-row-selected`. The page is one centred column (at most 720) in a narrow window: its name and what it is for, centred, then cards, each headed from inside. From a window 1180 wide the cards become a bento: tiles at least 440 wide that wrap and grow to fill rows (at most 1240 across), so a wide window has no empty sides. Actions sit bottom right: destructive, cancel, then primary.

**Changes, Reviews and Issues.** No card: the list and what is picked from it lie on `canvas`, as the chat does, with one hairline between them (`app/src/ui/panes.tsx`), each headed from inside. The sidebar is the window's only panel, so nothing beside it can be a second height. In the list, boxes (rows, the search field) start 8 in and words start 16 in. List rows have `sm` corners, picked `surface-3`. What sits on the page (checks, a hunk's bar) is `surface-1`. Comments and new issues are written in a box shaped like the composer. One `button-primary` ("Commit").

**Code and diffs.** Long lines wrap under themselves; nothing scrolls sideways. The library's code and diff blocks cannot wrap, so lines are drawn by the app (`app/src/ui/code.tsx`, `patch.tsx`, `diffTokens.ts`). A diff has, for each file, a `surface-2` header (its folder in subtle, its name in 600, `+N` in `success`, `−N` in `danger`, and a copy button); for each hunk a `surface-1` bar saying the lines it covers and the function above them; two gutters (the old line's number and the new one's) and the sign; the source coloured by its language (the syntax palette in `typeset.ts`), one line at a time, as a row of words that wraps between them; and, in a line replaced by another, the changed words on a stronger wash. Lines taken out and added are washed in `danger` and `success`. The terminal keeps its own grid.

## Do's and Don'ts

Do:
- Use a token. If none fits, add one here first.
- Check any new text colour against every surface it can sit on (4.5 : 1).

Don't:
- Add a second accent or use a status colour for decoration.
- Put two primary buttons in one card, composer or dialog. (An approval card's Allow and the composer's Send may both show.)
- Add gradients, or shadows other than those in `raised.ts`.
- Pill-round buttons.

## Moving from the current theme

| `theme.rs` today | Becomes |
|---|---|
| `BG` | `canvas` |
| `PANEL` | `surface-1` |
| `SURFACE` | `surface-1` for the composer and cards (the canvas in light mode), `surface-2` for bubbles and menus |
| `RAISED` | `surface-2` or `surface-3`, by the table above |
| `SEGMENT` | none: a 2px accent line under the picked tab |
| `CODE_BG` | `recess` |
| `BORDER`, `FOCUS_EDGE` | `hairline-strong` on controls, whose focus is the accent ring; the composer has neither |
| `HAIRLINE` | `hairline` |
| `TEXT`, `MUTED`, `FAINT` | `ink`, `ink-muted`, `ink-subtle` |
| `ACCENT`, `ACCENT_TEXT` | `accent`, `accent-text` |
| `ACCENT_HOVER`, `ACCENT_ACTIVE` | `primary-hover`, `primary-pressed` on buttons |
| `ON_ACCENT` | `on-accent` on accent fills, `on-primary` on buttons |
| `ACCENT_SOFT`, `ACCENT_LINE` | Removed: `surface-2` and `hairline-strong` |
| `OK`, `WARN`, `DANGER` | `success`, `warning`, `danger` (same values) |
| `RADIUS_CONTROL` 10, `_SURFACE` 16, `_PANEL` 20, `_COMPOSER` 24 | `md` 8, `lg` 12, none, `xl` 16 |
| `GAP` 18 | 16 |
| `glass()`, `glass_lift()` | Removed |
| `TEXT_XS`, `_SM`, `_BASE`, `_LG`, `_TITLE` | `caption`, `body-sm`, `body`, `heading`, `title` (same sizes) |
| `SIDE_PAD`, `COLUMN_MAX`, `MONO`, `UI_FONT` | Unchanged |

## Not covered yet

A verified light theme (the derivation produces one, but only the default inputs are checked in the app, and terminal ANSI colours are not adjusted), motion, the character art, and the overlays used by computer control.
