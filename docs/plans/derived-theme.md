# Derived Theme Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every UI colour in the desktop app is derived from three inputs (background, accent, contrast), and the app looks as `DESIGN.md` describes.

**Architecture:** A pure module `theme::derive` turns a `Seed` into a `Palette`. `theme::palette()` returns the current one, and every view reads it at render time instead of reading colour constants. `theme::apply` pushes the same palette into the Kit's theme.

**Tech Stack:** Rust, GPUI (`gpui-pre` 0.3.12) through `gpui-kit`, the vendored `gpui-component`. No new dependencies.

**Spec:** `DESIGN.md` (repo root).

## Global Constraints

- Defaults: background `#010102`, accent `#5e6ad2`, contrast `0.5`.
- Contrast floors on every surface: muted, subtle, accent-text and status 4.5 : 1; ink at least 6.5 : 1.
- Colours stay `u32` `0xRRGGBB`, drawn with `theme::color`. Only `crates/shell` changes (and, in Task 4, one vendored file).
- Radii: tab 6, control 8, surface 12, composer and dialogs 16. Transcript row gap 16. No letter-spacing, no shadows, no gradients, no translucency.
- Exempt from derivation: syntax highlighting, terminal ANSI colours, file-type icons, company logos.
- Every folder has a `README.md`.
- Checks before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `bash scripts/check-boundaries.sh`.
- **Before Task 1:** `crates/shell` had uncommitted changes in 13 files on 2026-11-30, several of which this plan edits. Ask the user to commit or set them aside first. Never commit their changes as part of this work.

## Review Focus

- A light background (`#ffffff`, reachable only with Task 5): text, code blocks, the terminal's default text and Kit components (inputs, markdown) all stay readable.
- A mid-grey background (`#777777`): the guard pushes it until text is readable.
- An accent close to the background (black on black): links, focus ring and meters remain visible as text-strength colour; switches may be faint.
- A damaged or out-of-range saved value (Task 5): the default for that input is used and the app still opens.
- Changing the theme while a thread with diffs is open: everything repaints, with no colours left from before.

---

### Task 1: Colour derivation

**Files:**
- Move: `crates/shell/src/theme.rs` to `crates/shell/src/theme/mod.rs` (`git mv`)
- Create: `crates/shell/src/theme/derive.rs`, `crates/shell/src/theme/derive_tests.rs`, `crates/shell/src/theme/README.md`
- Modify: `crates/shell/src/README.md` (the `theme.rs` line becomes `theme/`)

**Interfaces:**
- Produces:
  - `pub struct Seed { pub background: u32, pub accent: u32, pub contrast: f32 }`, `Clone, Copy, PartialEq, Debug, Default`-implemented with the defaults.
  - `pub struct Palette` (`Clone, Copy, PartialEq, Debug`): `dark: bool`, then `u32` fields `canvas, recess, surface_1, surface_2, surface_3, hairline, hairline_strong, ink, ink_muted, ink_subtle, ink_disabled, accent, accent_text, on_accent, primary, primary_hover, primary_pressed, on_primary, success, warning, danger, diff_added, diff_removed`.
  - `pub fn derive(seed: Seed) -> Palette`
  - `pub fn contrast_ratio(a: u32, b: u32) -> f64` (WCAG)
  - Re-exported from `theme`.

- [ ] **Step 1: Write the failing tests** in `derive_tests.rs`

```rust
use super::*;

fn seed(background: u32, accent: u32, contrast: f32) -> Seed {
    Seed { background, accent, contrast }
}

#[test]
fn default_seed_gives_the_design_values() {
    let p = derive(Seed::default());
    assert!(p.dark);
    assert_eq!(
        [p.canvas, p.recess, p.surface_1, p.surface_2, p.surface_3, p.hairline, p.hairline_strong],
        [0x010102, 0x0b0b0c, 0x0f0f10, 0x171718, 0x212122, 0x252525, 0x353536]
    );
    assert_eq!([p.ink, p.ink_muted, p.ink_subtle, p.ink_disabled], [0xf7f7f7, 0xd9d9d9, 0x8f8f90, 0x676767]);
    assert_eq!([p.accent, p.accent_text, p.on_accent], [0x5e6ad2, 0x7882d9, 0xffffff]);
    assert_eq!([p.primary, p.primary_hover, p.primary_pressed, p.on_primary], [0xf7f7f7, 0xe3e3e3, 0xd0d0d0, 0x010102]);
    assert_eq!([p.success, p.warning, p.danger], [0x30d158, 0xff9f0a, 0xff453a]);
    assert_eq!([p.diff_added, p.diff_removed], [0x112b18, 0x371514]);
}

#[test]
fn light_and_tinted_backgrounds() {
    let light = derive(seed(0xffffff, 0x5e6ad2, 0.5));
    assert!(!light.dark);
    assert_eq!([light.surface_1, light.ink, light.ink_subtle, light.accent_text], [0xf1f1f1, 0x080808, 0x636363, 0x4f59b0]);
    let navy = derive(seed(0x1e1e2e, 0x5e6ad2, 0.5));
    assert_eq!([navy.surface_1, navy.ink, navy.ink_subtle, navy.accent_text], [0x2a2a39, 0xf8f8f9, 0xa4a4aa, 0x98a0e2]);
}

#[test]
fn mid_grey_background_is_pushed_until_readable() {
    assert_eq!(derive(seed(0x777777, 0x5e6ad2, 0.5)).canvas, 0xc6c6c6);
}

#[test]
fn contrast_outside_the_range_is_clamped() {
    let at = |c| derive(seed(0x010102, 0x5e6ad2, c));
    assert_eq!(at(-3.0), at(0.0));
    assert_eq!(at(9.0), at(1.0));
    assert_eq!(at(f32::NAN), at(0.5));
}

#[test]
fn floors_hold_for_any_inputs() {
    let levels = [0u32, 51, 102, 119, 128, 153, 204, 255];
    let accents = [0x5e6ad2, 0xf36458, 0x0a84ff, 0x000000, 0xffffff, 0xffff00, 0x777777];
    for r in levels {
        for g in levels {
            for b in levels {
                for accent in accents {
                    for contrast in [0.0, 0.5, 1.0] {
                        let s = seed(r << 16 | g << 8 | b, accent, contrast);
                        let p = derive(s);
                        for under in [p.canvas, p.recess, p.surface_1, p.surface_2, p.surface_3] {
                            assert!(contrast_ratio(p.ink, under) >= 6.5, "ink {s:?}");
                            for text in [p.ink_muted, p.ink_subtle, p.accent_text, p.success, p.warning, p.danger] {
                                assert!(contrast_ratio(text, under) >= 4.5, "{text:06x} on {under:06x} {s:?}");
                            }
                        }
                        assert!(contrast_ratio(p.primary_pressed, p.on_primary) >= 4.5, "button {s:?}");
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test -p vivianne-shell derive`. Expected: compile failure, `derive` not found.

- [ ] **Step 3: Implement `derive.rs`.** The arithmetic fixes the exact test values, so use it as written (`f64`, round to nearest per channel):

```rust
const WHITE: u32 = 0xff_ff_ff;
const BLACK: u32 = 0;

fn mix(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |out, shift| {
        let from = f64::from(a >> shift & 0xff);
        let to = f64::from(b >> shift & 0xff);
        out | ((from + (to - from) * t).round() as u32) << shift
    })
}

pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    let lum = |c: u32| {
        let ch = |shift: u32| {
            let v = f64::from(c >> shift & 0xff) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `from`, moved toward `pole` in fiftieths until it has `min` contrast on every surface.
fn ensure(from: u32, pole: u32, on: &[u32], min: f64) -> u32 {
    (0..=50)
        .map(|i| mix(from, pole, f64::from(i) / 50.0))
        .find(|&c| on.iter().all(|&s| contrast_ratio(c, s) >= min))
        .unwrap_or(pole)
}

pub fn derive(seed: Seed) -> Palette {
    let c = if seed.contrast.is_nan() { 0.5 } else { f64::from(seed.contrast).clamp(0.0, 1.0) };
    let k = 0.5 + c;
    let dark = contrast_ratio(seed.background, WHITE) >= contrast_ratio(seed.background, BLACK);
    let (pole, anti) = if dark { (WHITE, BLACK) } else { (BLACK, WHITE) };
    let canvas = ensure(seed.background, anti, &[pole], 12.0);
    let step = |t: f64| mix(canvas, pole, t * k);
    let (recess, surface_1, surface_2, surface_3) = (step(0.04), step(0.055), step(0.087), step(0.125));
    let on = [canvas, recess, surface_1, surface_2, surface_3];
    let text = |t: f64, min: f64| ensure(mix(canvas, pole, t), pole, &on, min);
    let ink = text(0.97, 7.0);
    let status = |base: u32| ensure(base, pole, &on, 4.5);
    let (success, warning, danger) = (status(0x30_d1_58), status(0xff_9f_0a), status(0xff_45_3a));
    let on_accent = if contrast_ratio(seed.accent, WHITE) >= contrast_ratio(seed.accent, BLACK) { WHITE } else { BLACK };
    Palette {
        dark,
        canvas,
        recess,
        surface_1,
        surface_2,
        surface_3,
        hairline: step(0.14),
        hairline_strong: step(0.205),
        ink,
        ink_muted: text(0.77 + 0.16 * c, 4.5),
        ink_subtle: text(0.46 + 0.20 * c, 4.5),
        ink_disabled: mix(canvas, pole, 0.40),
        accent: seed.accent,
        accent_text: ensure(seed.accent, pole, &on, 4.5),
        on_accent,
        primary: ink,
        primary_hover: mix(ink, canvas, 0.08),
        primary_pressed: mix(ink, canvas, 0.16),
        on_primary: canvas,
        success,
        warning,
        danger,
        diff_added: mix(recess, success, 0.16),
        diff_removed: mix(recess, danger, 0.18),
    }
}
```

Until Task 2 uses it, put `#![allow(dead_code)]` at the top of the file; Task 2 removes it. Allow the cast lints on `mix` only if clippy asks.

- [ ] **Step 4: Run** `cargo test -p vivianne-shell derive`. Expected: 5 passed.
- [ ] **Step 5: Run the checks, commit** `feat(shell): derive the palette from background, accent and contrast`

---

### Task 2: The app reads the derived palette

**Files:**
- Modify: `crates/shell/src/theme/mod.rs`, the 45 files under `crates/shell/src` that use colour constants, `git/hub.rs`, `rail/terminal/mod.rs`

**Interfaces:**
- Consumes: Task 1.
- Produces: `pub fn palette() -> Palette` (current palette, held in a `static` `RwLock` initialised from `Seed::default()`); `pub const SCRIM: u32 = 0x000000`. All colour constants are gone.

- [ ] **Step 1: Add `palette()`** and replace constants with its fields:

| Old | New |
|---|---|
| `BG` | `canvas` |
| `PANEL` | `surface_1` |
| `CODE_BG` | `recess` |
| `SEGMENT` | `surface_3` |
| `BORDER`, `FOCUS_EDGE` | `hairline_strong` |
| `HAIRLINE` | `hairline` |
| `TEXT`, `MUTED`, `FAINT` | `ink`, `ink_muted`, `ink_subtle` |
| `OK`, `WARN`, `DANGER` | `success`, `warning`, `danger` |
| `ACCENT` as text or icon colour | `accent_text` |
| `ACCENT` as fill or indicator line | `accent` |
| `ACCENT` as focus or drag-over border | `accent_text` |
| `ACCENT_TEXT` | `accent_text` |
| `ACCENT_SOFT` | `surface_2` |
| `ON_ACCENT` | `on_accent` (including `account_profile.rs:75` and `:139`) |

`SURFACE`: cards, composer, inputs → `surface_1`; message bubble, menus, secondary buttons, row hover → `surface_2`.
`RAISED`: selected rows and tabs, tiles, hover on canvas or `surface_1` → `surface_2`; hover on something already `surface_2` → `surface_3`.

Single cases:
- `chat/transcript.rs:122` user bubble → `surface_2`.
- `chat/composer/view.rs:50-60`: composer `surface_1`; focused border `accent_text`, 2px in both states so nothing shifts.
- `git/mod.rs:589-591`: red count badge is `danger` with `canvas` text; otherwise `surface_2` with `ink_muted`.
- `git/changes.rs:305` hunk row → `surface_1`.
- `git/hub.rs:566,568`: `0x163d2a` / `0x411f22` → `diff_added` / `diff_removed`. Use the same two for any other diff line fill.
- `settings/pages/account_profile.rs:92,134`: both gradients become solid fills, `surface_1` and `accent`.
- `settings/logos.rs:88`: the letter sits on its own `tone(name)` colour, not the theme: use literal white `0xffffff`.
- `settings/crop.rs:254` → `ink`.
- `rail/terminal/mod.rs`: when a span's colour equals `screen::DEFAULT_FG` draw `ink`; when a background equals `screen::DEFAULT_BG` draw `recess`. `screen.rs` and its tests are unchanged.

- [ ] **Step 2: Map the Kit theme in `apply`.** `ThemeMode::Dark` if `palette().dark`, else `Light`. Then:

| Kit field | Value |
|---|---|
| `background`, `title_bar` | `canvas` |
| `foreground` | `ink` |
| `muted_foreground`, `sidebar_foreground` | `ink_muted` |
| `muted` | `recess` |
| `border`, `title_bar_border`, `sidebar_border` | `hairline` |
| `input` | `hairline_strong` |
| `popover`, `secondary` | `surface_2` |
| `secondary_hover`, `accent`, `sidebar_accent` | `surface_3` |
| `accent_foreground`, `sidebar_accent_foreground` | `ink` |
| `sidebar` | `surface_1` |
| `list_active` | `surface_2` |
| `list_active_border`, `ring`, `caret`, `link`, `link_hover`, `link_active` | `accent_text` |
| `primary` (switches, checks, sliders) | `accent` |
| `primary_hover`, `primary_active`, `slider_bar` | `accent` |
| `primary_foreground` | `on_accent` |
| `button_primary`, `_hover`, `_active`, `_foreground` | `primary`, `primary_hover`, `primary_pressed`, `on_primary` |
| `button_danger`, `_hover`, `_active`, `_foreground` | `surface_2`, `surface_3`, `surface_3`, `danger` |
| `danger`, `success` | `danger`, `success` |
| `overlay` | `SCRIM` at 0.55 |
| `selection` | `accent` at 0.35 |

The Kit's `Theme::update` carries colour changes into its tokens, so no token editing is needed. Remove the `allow(dead_code)`; if `ink_disabled` is still unused, keep a targeted `#[allow(dead_code)]` on that field.

- [ ] **Step 3: Update `rail/performance.rs:288`** to `assert_eq!(bar_color(15.0), theme::palette().accent);`
- [ ] **Step 4: Verify no constant is left.** Search `crates/shell/src` for `theme::(BG|PANEL|SURFACE|RAISED|CODE_BG|BORDER|FOCUS_EDGE|HAIRLINE|TEXT\b|MUTED|FAINT|ACCENT|ON_ACCENT|OK|DANGER|WARN|SEGMENT)`. Expected: no matches.
- [ ] **Step 5: Run the checks.** Then run `VIV_DEMO=1 cargo run -p vivianne-shell` and look at Chat, Git, Settings and Home: white primary buttons, lavender switches and focus, no blue left. Check the Allow button and a switch in particular.
- [ ] **Step 6: Commit** `feat(shell): draw the app from the derived palette`

---

### Task 3: Corners, spacing and solid surfaces

**Files:**
- Modify: `theme/mod.rs`, `main.rs`, `app/mod.rs`, `app/titlebar.rs`, `rail/mod.rs`, `rail/trace.rs`, `chat/menu.rs`, `chat/composer/view.rs`, `chat/transcript.rs`, `settings/mod.rs`, `settings/pages/tasks/mod.rs`

**Interfaces:**
- Produces: `RADIUS_TAB = 6.0`, `RADIUS_CONTROL = 8.0`, `RADIUS_SURFACE = 12.0`, `RADIUS_COMPOSER = 16.0`, `GAP = 16.0`. Gone: `RADIUS_PANEL`, `glass`, `glass_lift`.

- [ ] **Step 1: Change the values and module doc comment** in `theme/mod.rs` (it still describes Apple's interface; point it at `DESIGN.md`).
- [ ] **Step 2: Remove translucency.** `main.rs`: `WindowBackgroundAppearance::Opaque`, drop the frosted-glass comment. Title bar: `canvas` with a 1px `hairline` bottom border. Rail: `surface_1` with a 1px `hairline` left border, flat. `app/mod.rs:505-520`: delete the rounded-corner wrapper. `glass_lift(0x14)` → `surface_2` for hover, `surface_1` with a `hairline_strong` edge for the rail's tab track; `glass_lift(0x2e)` → `surface_2` (the rail's selected tab → `surface_3`); `glass_lift(0x60)` → `surface_3`.
- [ ] **Step 3: Shapes.** User bubble radius `RADIUS_SURFACE`; title tabs `RADIUS_TAB`; settings dialog `RADIUS_COMPOSER`; remove `.shadow_md()` from the composer. Set `theme.shadow = false` in `apply` if the Kit theme has that field.
- [ ] **Step 4: Cards and buttons.** Cards drawn in `chat/`, `git/`, `rail/` and `settings/` (those with `RADIUS_SURFACE` and a border) use 12px padding. In `chat/transcript.rs` the approval card's "Deny" drops `.ghost()` so it is a secondary button.
- [ ] **Step 5: Run the checks,** then run the app and check that the window is opaque and still drags by the title bar, and that the rail meets the page with a straight hairline.
- [ ] **Step 6: Commit** `feat(shell): tighter corners and solid surfaces`

---

### Task 4: Section labels

**Files:**
- Modify: `theme/mod.rs`, `rail/mod.rs`, `rail/debugger.rs`, `git/ui.rs`, `pair/view.rs`, `settings/widgets.rs`, `vendor/gpui-component/src/setting/group.rs`, `vendor/gpui-component/README.md`

**Interfaces:**
- Produces: `pub fn label(text: &str) -> gpui_kit::Div` in `theme`: upper-cased, `MONO`, 11px, `ink_subtle`, normal weight.

- [ ] **Step 1: Write `label`** and use it for: `rail/mod.rs` section and collapsible titles, `rail/debugger.rs` `heading`, the upper-cased headings at `git/ui.rs:312` and `pair/view.rs:275`, and `settings/widgets.rs` `heading`.
- [ ] **Step 2: Settings group titles.** In the vendored `setting/group.rs`, style the title the same way (upper-cased, theme `mono_font_family`, 11px, `muted_foreground`). Note the change in `vendor/gpui-component/README.md`.
- [ ] **Step 3: Tabular figures.** Counts and timings that update in place (context meter in `rail/mod.rs`, `rail/performance.rs`, `rail/trace.rs`, run durations in `git/hub.rs`) get the `tnum` font feature.
- [ ] **Step 4: Run the checks** (the vendored `setting/tests.rs` included), look at the rail and two Settings pages.
- [ ] **Step 5: Commit** `feat(shell): mono section labels`

---

### Task 5 (optional, only if the user asks): the three controls in Settings

**Files:**
- Create: `crates/shell/src/theme/saved.rs` (with its tests), listed in `theme/README.md`
- Modify: `theme/mod.rs`, `main.rs`, `settings/values.rs`, `settings/defaults.rs`, `settings/pages/appearance.rs`, `docs/cli-shape.md`

**Interfaces:**
- Consumes: `Seed`, `palette`, `apply`; `vivianne_ai::host::{read_settings_json, update_settings}`.
- Produces: `pub fn parse(settings: &serde_json::Value) -> Seed`, `pub fn to_json(seed: Seed) -> serde_json::Value`, `pub fn set_seed(cx: &mut App, seed: Seed)` (stores, re-applies the Kit theme, refreshes windows).

Saved form, in `~/.viv/agent/settings.json`:
`"appearance": { "background": "#010102", "accent": "#5e6ad2", "contrast": 0.5 }`

- [ ] **Step 1: Failing tests:** `parse(&json!({}))` is `Seed::default()`; `parse(&to_json(s)) == s` for `Seed { background: 0xffffff, accent: 0xf36458, contrast: 1.0 }`; `{"appearance":{"background":"nope","accent":"#f36458","contrast":"x"}}` gives the default background and contrast with accent `0xf36458`.
- [ ] **Step 2: Implement** until `cargo test -p vivianne-shell saved` passes. Only `#rrggbb` is accepted.
- [ ] **Step 3: Load at start** in `main.rs`, before the window opens.
- [ ] **Step 4: Settings page.** In `appearance.rs`, replace the "Mode" dropdown with Background and Accent (Kit `ColorPicker`), Contrast (Kit `Slider`, 0 to 1) and "Reset to default". Each change calls `set_seed` and saves with `update_settings`. Remove `Values::mode`.
- [ ] **Step 5: Document** the `appearance` key in `docs/cli-shape.md` (R5.1).
Known gaps to report, not fix here: the terminal's ANSI table (`screen.rs`) is made for dark backgrounds, and an accent close to the background makes a switch's on state faint.

- [ ] **Step 6: Run the checks.** In the app, try `#ffffff` and `#777777` with a diff and the terminal open, restart, and confirm the choice is kept.
- [ ] **Step 7: Commit** `feat(shell): choose the theme's background, accent and contrast`
