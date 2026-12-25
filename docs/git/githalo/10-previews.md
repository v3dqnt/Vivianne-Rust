# Slice 10: previews, code style and theme

Source root: `C:/Users/v3dqn/Work/0901/githalo` (paths below are relative to it).
Manifest: 14 files under `client/src`. Every file was read in full (see section 9).

## 1. What this slice does

This slice turns repository files into read-only views. It covers:

- **Theme**: the light/dark choice, read without locks by every painter.
- **Code style**: font size, line height, font family, tab width and editor display flags, kept in global atomics.
- **Syntax**: `syntect` highlighting for source files, Markdown code blocks and diff streams.
- **Markdown**: a CommonMark/GFM parser to a block tree, link and anchor resolution, and a virtualised GPUI preview with selection, TOC and context menu.
- **Images**: before/after decoding of raster images from Git versions or the working tree, and a zoomable, wipeable comparison view.
- **Spreadsheets**: `.xlsx`/`.xls` read in a separate child process, and a virtual grid view with a formula bar.

Nothing in this slice writes to disk or opens the network. The only child processes are the spreadsheet worker and the macOS `defaults` call (section 5).

```mermaid
flowchart LR
  subgraph engine[Engine crate: client/src]
    theme[theme.rs]
    cs[code_style.rs]
    syn[syntax.rs]
    md[markdown.rs]
    img[image_diff.rs]
    ss[spreadsheet.rs]
  end
  subgraph ui[GPUI views: client/src/ui]
    mdui[markdown_preview.rs] --> mdint[interaction.rs]
    mdui --> mdsel[selection.rs]
    mdui --> mdtab[table.rs]
    mdui --> mdtxt[text.rs]
    imgui[image_diff.rs]
    ssui[spreadsheet.rs] --> ssgrid[grid.rs]
  end
  theme --> cs
  theme --> syn
  cs --> syn
  syn --> md
  md --> mdui
  img --> imgui
  ss --> ssui
  cs --> mdui
  syn --> mdui
  cs --> imgui
  theme --> imgui
  md -. file_viewer resolves links .-> fv[ui/file_viewer.rs, other slice]
  ss -. child process .-> worker[githalo binary re-entered]
```

Threading model (from the code): parsing, highlighting, image decode and spreadsheet reads all run on background executors or a dedicated thread. Render code only reads prepared data.

---

## 2. Files

### 2.1 `client/src/theme.rs` (197 lines)

Purpose: the active light/dark mode, the user preference and the OS appearance cache.

- `ThemeMode` enum (Dark, Light) :26-31
- `ThemePreference` enum (System default, Dark, Light) :34-40; `as_key` :43, `from_key` :51 (unknown values become System), `resolve` :59
- `set_cached_system_theme` :17 - stores OS appearance in an atomic
- `current_theme` :72, `is_light` :81 - lock-free reads from `ACTIVE_THEME` :68
- `set_theme` :87, `apply_preference` :92
- `detect_system_theme` :104 - env `GITHALO_THEME` first (:105), then cache (:111), then a one-time OS probe in a `OnceLock` (:117-123). Non-macOS returns Dark when nothing is cached (:121).
- `parse_theme_hint` :131 (`dark`/`light`, case-insensitive)
- `parse_macos_interface_style` :142; `detect_macos_interface_style` :151 runs `defaults read -g AppleInterfaceStyle` (:152-154).

Callers (grep): `ui.rs:632, 636, 641, 795, 2367, 2394`; `main.rs:35, 50`; `ui/app_menu.rs` via `set_theme`; `syntax.rs:402, 455, 523` (`is_light`); `markdown_preview.rs:205` (`is_light`); `ui/image_diff.rs` via theme colours.

### 2.2 `client/src/code_style.rs` (474 lines; comments are Chinese, translated here)

Purpose: global code font, line height, tab width and editor display flags. Every reader is an atomic, so render code never locks.

- Limits and presets: `MIN_CODE_FONT_SIZE` 10 :12, `MAX_CODE_FONT_SIZE` 22 :14, default 13 :16, presets 12/14/16/18 :18; tab default 4, presets 2/4/8 :21-23
- `normalize_code_font_size` :27; `normalize_tab_size` :33 (<=2 -> 2, <=6 -> 4, else 8)
- `CodeLineHeight` enum Compact/Default/Relaxed :46; `as_key` :54; `from_key` :62 (accepts "tight" and "loose"); `ratio` :72 (1.45 / 1.60 / 1.75); `label` :80 (translated); `from_u8` :89
- `CodeStyleSnapshot` :100 - the full settings struct; `Default` :112
- Atomics :128-137 and font-name `RwLock` :137-142
- `apply_code_style` :148 - writes all values; bumps `ACTIVE_STYLE_REV` only when size, line height, tab width or font changed (:176-178), so toggling whitespace or gutter flags does not re-measure
- Readers: `font_size` :183, `font_size_px` :189, `line_height` :195, `row_height_px` :201 (size times ratio, rounded, at least size + 4), `font_family` :227, `custom_font_family` :219, `tab_size` :238, `show_whitespace` :244, `style_revision` :250, `editor_soft_wrap` :256, `editor_show_line_numbers` :262, `editor_show_git_markers` :268, `editor_show_inline_blame` :274
- `default_mono_font` :208 - Menlo (macOS), Consolas (Windows), DejaVu Sans Mono (other)
- Width helpers: `mono_char_width_px` :280 (0.64 em), `diff_gutter_num_width_px` :286, `diff_gutter_font_size_px` :292, `unified_gutter_num_width_px` :298, `editor_gutter_width_px` :304
- `filter_monospace_fonts` :309 - keyword match on installed font names, dedup, default font first, sorted
- `test_lock` :368 - test helper

Callers (grep): `main.rs:39`; `ui.rs:644, 900, 903, 1093, 1096, 1365, 1391, 1409, 1448`; `i18n.rs:14-18, 682-737, 990-993` (preference parsing); `ui/history.rs:8558, 10409-10423`; `ui/markdown_preview.rs` (row height, font size, see 2.3); `ui/code_editor.rs` (via readers).

### 2.3 `client/src/syntax.rs` (721 lines)

Purpose: TextMate highlighting through `syntect`, with safety caps for slow or huge input.

- `SyntaxSpan` :38 - byte range, RGB colour, bold, italic
- Caps: `MAX_HIGHLIGHT_LINES` 8000 :18; `MAX_DIFF_HIGHLIGHT_LINES` 5000 :20; `MAX_LINE_BYTES` 4096 :22; `MAX_SCOPE_DEPTH` 24 :26; `SLOW_LINE_RESET_THRESHOLD` 40 ms :31; `DOCUMENT_HIGHLIGHT_BUDGET` 600 ms :33; `DIFF_HIGHLIGHT_BUDGET` 300 ms :35
- `Engine` :46 and `engine()` :54 - `OnceLock`; loads default syntaxes and themes. Dark theme `base16-ocean.dark` (fallbacks :58-64); light theme `InspiredGitHub` (fallbacks :65-72)
- `find_syntax` :81 - special names (`Cargo.toml`, `Makefile`, `Dockerfile`, dotfiles, `.env*`, shell rc files :88-115), extension lookup, then a fallback table (`ts`->js, `toml`->ini, `vue`->html, `scss`->css, etc. :117-139), then plain text
- `find_syntax_by_language_hint` :144 - maps fenced-code tags (`rs`, `ts`, `sh`, `py`, `diff`...) to a pseudo file name, then token lookup
- `language_label` :200 - display name for the status bar
- `adjust_dark_fg` :254 / `adjust_light_fg` :272 - lift dark colours on dark background, deepen bright colours on light background
- `truncate_to_char_boundary` :287
- `SafeLineHighlighter` :298 with `new` :307, `reset` :319, `highlight_line` :325 - truncates long lines, resets parser state when scope depth exceeds 24 or two slow lines run in a row (:384-391)
- `highlight_document` :401 / `highlight_document_for_theme` :406 - whole file, one line per entry; lines beyond 8000 or after budget get empty spans
- `highlight_code_lines` :454 / `_for_theme` :510 - diff lines
- `highlight_code_snippet_for_theme` :461 - fenced block with a caller-given budget
- `highlight_code_segments` :522 / `_for_theme` :527 - diff lines with a reset flag per hunk (:550-552)

Callers (grep): `syntax.rs` internal use; `markdown.rs:630` (snippets); `ui/code_editor.rs:867` (background full-document pass); `ui/admin.rs:1628`; `ui/history.rs:5987, 6010` (diff streams); `ui/file_viewer.rs:1340` (`language_label`).

### 2.4 `client/src/markdown.rs` (1700 lines)

Purpose: CommonMark/GFM parser. It builds a flat list of blocks, a table of contents, an anchor map and resolved inline styles, and it checks every link and image path against the repository root.

- `is_markdown_path` :34 - md, markdown, mdown, mkd, mkdn, mdx
- Limits: `MAX_MARKDOWN_BYTES` 512 KiB :17; `MAX_BLOCKS` 3000 :19; `MAX_TABLE_COLS` 24 :21; `MAX_TABLE_ROWS` 500 :23; `MAX_LIST_DEPTH` 6 :25; `CODE_HIGHLIGHT_TOTAL_BUDGET` 400 ms :27; `MAX_CODE_BLOCK_HIGHLIGHT_LINES` 600 :29; `MAX_LOCAL_IMAGE_BYTES` 16 MiB :31
- Inline model: `InlineStyle` :45, `InlineSpan` :60, `MarkdownLink` :67, `RichText` :73 (`is_empty` :81, `plain_text` :85)
- `RichTextBuilder` :91 - `current_style` :102, `push_styled` :112 (merges neighbours), `push_text` :132, `push_inline_code` :137 (adds NBSP padding), `push_link` :145, `pop_link` :151, `finish` :155 (bare URL pass), `link_plain_urls` :174
- `CalloutKind` :253 (Note, Tip, Important, Warning, Caution); `TableAlign` :262
- `TocEntry` :279; `HighlightedCodeLine` :287
- `MarkdownBlock` enum :293 - Heading, Paragraph, CodeBlock, BlockQuote, ListItem, Table, Image, ThematicBreak, TruncatedNotice
- `MarkdownDocument` :337 with `find_anchor` :345 (raw, percent-decoded, lower-case and slug lookups)
- `slugify_heading` :360 - GitHub-like slug keeping Unicode letters
- `ParseState` :468 - the streaming builder; `allocate_anchor` :525 (duplicates get `-1`, `-2`...); `flush_active_list_item` :541; `active_inline_builder` :591; `build_code_lines` :615 (per-block budget and line cap); `handle_event` :656; `handle_start` :704; `handle_end` :865; `handle_text` :1123; `handle_inline_code` :1166
- `parse_markdown` :1199 - cuts source at 512 KiB, enables tables, footnotes, strikethrough, tasks, GFM and heading attributes (:1204-1210), stops at 3000 blocks and appends `TruncatedNotice` (:1220-1225)
- `percent_decode` :1230; `hex_val` :1249
- `ResolvedLink` enum :1259 - ExternalUrl, HeadingAnchor, RepoFile, RepoDir, Unsupported
- `has_uri_scheme` :1270; `normalize_repo_relative` :1282 (rejects `..` above root and `.git` at top level)
- `resolve_link_target` :1329 - http, https, mailto are external; other schemes are refused (:1344-1346); relative paths are canonicalised and must stay inside the root and outside `.git` (:1363-1393)
- `resolve_local_image_path` :1411 - extension whitelist (png jpg jpeg gif webp svg bmp ico avif :1427-1431), root check, `.git` check, regular file, size at most 16 MiB (:1447)

Callers (grep): `ui/markdown_preview.rs:235` (`parse_markdown` on a background thread); `ui/markdown_preview/selection.rs:94` (`resolve_local_image_path`); `ui/file_viewer.rs:701-1073` (`is_markdown_path`); `ui/file_viewer.rs:874` (`resolve_link_target` on a background thread); `ui.rs:1623`.

### 2.5 `client/src/image_diff.rs` (359 lines)

Purpose: turn a Git version or working-tree file into decoded RGBA pixels with hard limits. A textual patch is never treated as image data.

- Limits: `MAX_BYTES` 16 MiB :12; `MAX_EDGE` 8192 :13; `MAX_PIXELS` 16M :14; `MAX_TEXTURE` 4096 :15
- `Version` enum :18 - Commit(oid), Parent(oid, n), Index, Worktree
- `Side` :26 (version + path); `Request` :32 (target, before, after, generation)
- `Problem` enum :42 - TooLarge, Unsupported, Invalid, Missing, Lfs
- `Decoded` :50 - pixels, size, bit depth, byte count, format name
- `supported` :59 - png, jpg, jpeg, gif, webp, bmp, ico (SVG is not included)
- `supports_change` :69 - either old or new path is supported
- `Request::between` :74 - picks sides from status letters (A, D, M, R); renames use the old path for the before side
- `Request::working` :103 - staged compares HEAD with index, unstaged compares index with worktree; conflicts are refused (:115)
- `Request::stash` :126 - stash parts: staged, unstaged, untracked (parents 2 and 3)
- `Side::load` :138 - worktree: resolve inside root, refuse links that resolve elsewhere (:145), regular file only (:149), size pre-check (:152), read at most cap+1 bytes (:155-159). Git versions: build a `rev:path` spec (:171), read a bounded blob (:173)
- `decode` :181 - size cap; LFS pointer detection (:185-187); format guess (:188-197); `Limits` with 8192 edge and 96 MiB allocation (:198-203); pixel and total-byte checks (:214-217); first frame only (:218); thumbnail to 4096 when larger (:220-224); swaps R and B for BGRA upload (:226-228)
- Tests :239-358

Callers (grep): `ui/image_diff.rs` (decode and request types); `ui/history.rs:3115, 3368`; `ui/change_menu.rs:1431, 2206`; `ui/file_viewer.rs:1052`; `workspace/details.rs:816, 1267, 1718`; `workspace/repo_ops.rs:1870, 1953`; `workspace/stashes.rs:220`.

### 2.6 `client/src/spreadsheet.rs` (651 lines)

Purpose: read-only workbook preview. Parsing happens in a child process that reads one inherited file handle, not a path. The parent streams the first 400 cells early, then the complete sheet.

- `WORKER` flag `--githalo-sheet-reader` :15; limits :15-22 (see section 5)
- `supported` :24 - xlsx and xls only (not xlsm)
- `Problem` enum :31 - Limit, Invalid, Unavailable, NoSheets, Timeout (serialised over the pipe)
- `Cell` :40 (row, col, text offsets, numeric flag); `CellView` :50 (value, formula, numeric)
- `Sheet` :59 - names, index, size, flags `complete` and `limited`, widths, cell vector and one shared string pool
- `Sheet::memory` :74; `cell` :84 (binary search on row and column); `begin` :97 (visible worksheets only; more than 128 sheets or names over 256 bytes refused); `add` :116 (caps and date formatting :130-147); `column_start` :173; `order` :179 (sort, estimate widths from the first 400 cells :181-200)
- `check_archive` :204 - ZIP entry count 4096; per-entry and total declared sizes (:216-223); encrypted entries refused
- `parse` :228 - legacy XLS path (4 MiB, cell cap through calamine, values and formulas merged) at :238-273; XLSX path at :274-299 with streaming batch callback at 400 cells (:293-297)
- `wire` :305 - bincode with a 16 MiB limit; `send` :309 (length-prefixed frame on stdout); `receive` :317 (checks frame size and then the sheet's invariants :329-336)
- `memory_guard` :342 (Linux RLIMIT_AS 384 MiB), :355 (macOS RSS poll every 20 ms, exit 72 above 256 MiB), :375 (Windows job object 256 MiB), :400 (no-op elsewhere)
- `run_worker` :404 - entry point checked before app start; reads stdin up to 16 MiB + 1, parses, sends the result
- `load` :430 - parent side: check liveness, resolve the path, check size, open the file, spawn self with the worker flag, read frames on a helper thread, enforce a 3 s timeout, map exit 72 to Limit (:497)
- Test `workbook()` :525 builds an in-memory XLSX with a hidden sheet, a Chinese sheet name and leading zeros

Callers (grep): `main.rs:30` (`run_worker`, called first); `ui/spreadsheet.rs:145` (`load`); `ui/file_viewer.rs:1052`; `workspace/details.rs:1267, 1270` (`supported` and the spreadsheet content flag).

### 2.7 `client/src/ui/image_diff.rs` (951 lines)

Purpose: the image comparison view for history, working changes, stashes and file preview. It holds a small cache, schedules decodes and renders the pair with zoom, pan and a wipe divider.

- Cache: `CACHE_BYTES` 64 MiB :19; `CACHE_PAIRS` 6 :20
- `Picture` :22 - GPU texture plus metadata; `new` :32 (builds `RenderImage` on the background thread); `description` :43 (localised width, height, format, bit depth, size)
- `Pair` :57 - before and after `Loaded` results; `pictures` :63; `bounds` :69
- `View` enum :77 (Diff, File); `Entry` :82 - request key, `used` and `slow` flags, pair slot, task slot, shared controls
- `DecodePermit` :94 - keeps the decode gate held until the real decoder returns
- `Images` :102 - gate (capacity 1, :113), weak handles to previous comparison, LRU list of entries, and the working-tree generation counter
- `Images::begin_frame` :125 - frees textures of unused entries over the caps (:144-155); keeps visible and pinned entries
- `Images::working` :162 - generation bumps when the diff `Arc` changes
- `Images::get` :172 - cache hit moves entry to front; miss creates an entry, starts a 160 ms "slow" timer (:193-205), waits 12 ms to coalesce keyboard moves (:212), then decodes both sides on the background executor one at a time (:216-226)
- `Drag` enum :239 (Pan, Divider); `Controls` :244 - wipe, grid, ratio, zoom, current scale, pan, drag; `reset` :269; `scale` :274; `scale_at` :279 (keeps the pixel under the pointer, clamps 0.01-32)
- `message` :293 - localised text for each `Problem`
- `version_label` :303 - 8-char commit, "Index", "Working tree", parent with `^n`
- `image_zoom_controls` :313 - zoom out and in, 1:1 and fit buttons, grid toggle
- `file_image_preview` :402 - single-file preview for the Files panel; keeps the old picture during reloads
- `image_preview` :464 - diff and history preview; before and after panes, or wipe mode; read-only snapshot during same-worktree history navigation
- `divider_bounds` :676; `picture_cursor` :685; `picture_area` :694 (wheel, pinch, mouse down, drag, up, up-out handlers :740-815)
- `paint_pair` :818 - fit scale, zoom and DPI, pan clamp, content masks, grid, wipe divider and handle (:880-907)
- Tests :914-951

Callers (grep): `image_preview` at `ui/admin.rs:2775`, `ui/change_menu.rs:2657, 3266`, `ui/daily.rs:3918, 4239`, `ui/history.rs:3113`, `ui/stash.rs:609, 950`; `file_image_preview` at `ui/change_menu.rs:2838` and `ui/file_viewer.rs:1515`. `components.rs` supplies `icon_button`, `text_button`, `elide`, `tooltip`, `empty`.

### 2.8 `client/src/ui/markdown_preview.rs` (1213 lines)

Purpose: the Markdown preview entity. It re-parses in the background after edits, lays out blocks in a virtual list and renders each block type.

- `MarkdownPreviewEvent` :37 - OpenLink, HoverLink, MissingAnchor, ToggleToc
- `MarkdownPreview` struct :44 - path, root, editor weak ref, document, text index, interaction, focus, flash, row plan, table scroll slots, generation counter, list state, TOC state, copy state
- `new` :74 - list with a 360 px estimate; parse scheduled at once (:116)
- `focus_preview` :120; `toc_count` :124; `set_toc_visible` :128; `set_pending_anchor` :135; `scroll_to_anchor` :148; `scroll_to_block` :160 (1300 ms flash, :170)
- `sync_version` :186 - editor text version changed: reparse after 80 ms debounce (:189)
- `rehighlight` :193; `remeasure` :197
- `schedule_parse` :202 - reads editor text on the UI thread (:219), cuts to 512 KiB (:220-222), parses, builds `PreviewRows` and `TextIndex` on the background (:233-245), then swaps in on the UI thread and keeps scroll and selection where possible (:246-280)
- `sync_active_toc_from_scroll` :284 - active TOC row from visible block
- `set_hover_hint` :301 - emits hover hint only on change
- `copy_code_block` :308 - clipboard, "Copied" state for 1800 ms (:313)
- `render_rich_text` :325 / `slice_spans` :336 / `render_rich_slice` :351 - inline styles become `StyledText` highlights; code spans use the monospace font and inline background
- `callout_palette` :406 - title, accent, background and border per callout kind
- `BlockRenderContext` :442; `render_block` :452 - per block type: heading sizes and rules (:459-487), paragraph (:489), code (:498), quote and callout (:502-558), list item with checkbox, number or bullet (:560-651), table (:653), image (:660), rule (:667), truncation notice (:674)
- `render_code_block` :709 - language badge, copy button, horizontal scroll, per-line highlights
- `render_image_block` :845 - local image (max height 460, fallback text on error, click opens link) or remote link card (:936-996)
- `render_toc_panel` :999 - 210 px outline; heading count; indented levels; active row marked; click scrolls
- `render_list_scrollbar` :1101 - thumb painted on a canvas; uses the height hint for unmeasured rows (:1110-1117)
- `Render for MarkdownPreview` :1139 - loading text (:1147), empty text (:1149), virtual list (:1171-1178), interaction wrapper (:1180), TOC (:1204-1211)

Callers (grep): `ui/file_viewer.rs:793` creates the entity; events are handled there (open link, hover hint, missing anchor, toggle TOC).

### 2.9 `client/src/ui/markdown_preview/interaction.rs` (382 lines)

Purpose: mouse, keyboard and context menu for the preview.

- `Interaction` :11 - selection, press state, hover link, open menu
- `Press` :19 and `moved` :27 (3 px dead zone)
- `Menu` :35 - position, link, heading
- `Command` enum :42 - Copy, All, Open, Address, Anchor
- `command` :51 - runs one command; Open is ignored while parsing (:67)
- `select_at` :85 - left down: focus, single click starts drag, double click selects a word, triple click selects a paragraph (`unit`), shift extends, link press remembered
- `drag_to` :135 - extends selection; notifies near edges
- `hover_link` :157 - pointer cursor and hover hint
- `scroll_selection` :167 - autoscroll while dragging near the top or bottom edge (20 px band, step clamped to 20 px :201), one frame at a time
- `interactive_body` :208 - attaches handlers: actions MenuCopy, MenuSelectAll, Dismiss (:226-234), left down/move/up/up-out, right down opens menu (:277-299), and the menu overlay (:300-302)
- `context_menu` :306 - items: Open link, Copy link, Copy anchor, Copy (when text is selected), Select all; anchored at the pointer, snapped to window
- Test :370 - a drag that returns to the link origin is not a click

Callers (grep): used by `markdown_preview.rs` `Render` only.

### 2.10 `client/src/ui/markdown_preview/selection.rs` (276 lines)

Purpose: builds the off-thread text index used for selection, copy, link hit testing and image paths.

- `TextIndex` :7 - concatenated text, block start offsets, link ranges with URLs, NBSP padding positions, block-to-image path map
- `TextIndex::new` :16 - walks every block: headings, paragraphs, list items with extra paragraphs, quotes, tables (tab and newline separators, one row per line, empty cells kept), code lines, and images (alt text; local path resolved :93-97)
- `rich` :110 - appends one rich text, records links (merges adjacent spans of the same link) and padding
- `start` :141; `has_links` :145; `intersects_link` :149; `link_at` :154 (binary search); `url` :159
- `copy` :163 - removes NBSP padding, keeps everything else
- `unit` :178 - word or paragraph range around an offset (UTF-8 safe)
- `Selection` :193 (anchor, head) and `range` :199
- Tests :204-275 (copy of wrapped links, word and paragraph boundaries, select all includes off-screen rows)

Callers (grep): `markdown_preview.rs` (index build on background, render frame), `interaction.rs` (copy, unit, link lookup).

### 2.11 `client/src/ui/markdown_preview/table.rs` (421 lines)

Purpose: plans virtual list items for the document and renders tables with horizontal scroll.

- `CELL_BYTES` 4096 :8; `MAX_ROWS_PER_ITEM` 8 :9
- `PreviewRows` :12 - item list, block start indices, per-table column widths, height hint
- `Item` :19 - block, row range, byte offset (for long-cell continuation)
- `Columns` :25 - widths and total
- `Scrolls` type :32 - horizontal scroll handles per table, kept across reparses
- `PreviewRows::new` :35 - width estimate from the first 32 chars (CJK counts double), batches rows (up to 8 per item, :50), splits long cells into 4 KiB continuations (:82-88), and sets the height hint (:102-107)
- `first` :111; `block` :115; `restore` :121 (keeps scroll position across reparse when the row is the same)
- `retain_scrolls` :146
- `cell_range` :153 - UTF-8 safe window of a cell
- `cell_frame` :157 - fixed-width cell with wrap, alignment and padding
- `render` :185 - header row and body rows, stripe, borders, continuation flags, horizontal scroll, truncated-row note
- Tests :306-421

Callers (grep): `markdown_preview.rs` (plan build on background; render per table block); `selection.rs` tests.

### 2.12 `client/src/ui/markdown_preview/text.rs` (261 lines)

Purpose: wraps each text run in a custom element that records where each visible wrapped row landed, so mouse hits map back to byte offsets and selection paints correctly.

- `Frame` :10 - shared row list, selection range, weak pointer to the current index
- `Row` :16 - bounds, origin, shaped line, base offset, byte range, block
- `Hit` :26 - inside flag, caret, glyph, block
- `Frame::new` :34; `current` :42 (identity check against the active index); `link_at` :47; `hit` :61 (exact hit, or nearest row within 12 px horizontally when `nearest` is set); `wrap` :95
- `Selectable` :106 - an element that delegates layout and prepaint to `StyledText`, and paints the selection background per wrapped row (:219-237)
- `Element::paint` :153 - skips rows outside the clip, rebuilds the row list each frame

Callers (grep): `markdown_preview.rs` (`Frame::new` at :1154); `table.rs`, `interaction.rs` through `rctx.frame`.

### 2.13 `client/src/ui/spreadsheet.rs` (540 lines)

Purpose: the spreadsheet view entity. It owns the current sheet, a small cache of recent sheets, the loader and the status bar.

- `CACHE_LIMIT` 16 MiB :20
- `Workbook` struct :22 - path, revision, scale, root, focus, ticket, error, sheet names and index, current and recent sheets, positions per sheet, grid layout, drag state, follow flag, feedback, tab scroll
- `new` :45 - loads sheet 0
- `refresh` :77 - bumps revision, clears cache, reloads the current sheet
- `switch` :83 - saves the old sheet's position, restores the new one from cache or loads it
- `trim` :115 - caps memory (16 MiB) and keeps at most 3 recent sheets
- `load` :124 - 55 ms debounce; spawns a named thread `githalo-sheet` (:143); receives results over a bounded channel; stops when the view is dropped or the ticket is replaced
- `finish` :175 - applies an error or a result; ignores a partial result when a complete one is shown; clears stale cursor positions when the sheet is smaller
- `copy` :208 - single cell copies synchronously; a range copies on the background executor and only if the selection is still the same (:227-236)
- `copied` :242 - feedback and clipboard write
- `select_all` :250
- `render` :262 - error text with Retry (:265-290), grid canvas (:291-324), formula bar (:328-343, :373-405), sheet tabs with previous/next arrows (:407-504), sheet size text (:495-502), status bar (:505-538)

Callers (grep): `ui/file_viewer.rs:2109` creates the entity; `refresh` is called on file change.

### 2.14 `client/src/ui/spreadsheet/grid.rs` (600 lines)

Purpose: the spreadsheet canvas. It lays out only visible columns and rows, so a sparse sheet of a million rows costs nothing extra.

- `column` :13 - column letters (A..XFD)
- `Address` :11 (row, column) and `label` :25
- `Position` :31 - active and anchor cell, scroll x and y, manual column widths (BTreeMap); `corners` :40; `label` :52; `copy` :59 (TSV with quoting; refuses more than 10,000 cells or 1 MiB); `select` :89
- `Drag` enum :98 - Select, Column, Thumb
- `Layout` :105 - visible columns, scroll limits, thumb rectangles; constants ROW 29 :115, GUTTER 54 :116
- `thumb` :122 - scrollbar thumb length and ratio
- `wide` :132 (wider than 640 px hides nothing, only controls the help line); `width` :136; `height` :139; `col_start` :142 (prefix sum plus manual width deltas)
- `visible` :152 - clamp, follow the active cell, binary search for first visible column, collect visible columns (at most the window width)
- `here` :191; `edge` :198 (column edge within 4 px); `hit` :208
- `Painter` :219 - `label` :227 (shape, truncate with a middle ellipsis and six-char tail, align), `cell` :286 (border and fill)
- `paint_grid` :299 - draws visible cells, row numbers, column letters, selection, focus outline, scrollbars
- `mouse_down` :425 - thumb drag, column-edge drag or double click to reset width, cell select with shift, start drag
- `mouse_move` :462 - selection drag, thumb drag, column resize (60-550 px, at most 64 manual widths :505-506)
- `wheel` :518 - vertical; shift for horizontal; the clamp happens on next paint
- `key` :535 - arrow keys, PageUp and PageDown (page size from height), Home, End, with shift to extend; turns on follow
- Tests :566-600

Callers (grep): `ui/spreadsheet.rs` only (`paint_grid`, `mouse_down`, `mouse_move`, `wheel`, `key`, `copy` via `Position`).

---

## 3. Features

Each item is one behaviour. File and line refer to the code that does it. Prefix `10-` is this slice.

### Theme and code style

- [ ] 10-001 Choose System, Dark or Light appearance; System follows the OS (theme.rs:59-65)
- [ ] 10-002 Environment variable `GITHALO_THEME=dark|light` overrides the theme (theme.rs:105-109)
- [ ] 10-003 On macOS the OS appearance is read once and cached (theme.rs:117-123, 151-162)
- [ ] 10-004 Code font size from 10 to 22 px, default 13, with presets 12/14/16/18 (code_style.rs:12-18, 27-29)
- [ ] 10-005 Line height Compact, Default or Relaxed (code_style.rs:43-78)
- [ ] 10-006 Tab width 2, 4 or 8 (code_style.rs:20-41)
- [ ] 10-007 Custom code font, or the platform default monospace font (code_style.rs:206-234)
- [ ] 10-008 Font picker lists only monospace-looking installed fonts, default first (code_style.rs:308-365; ui.rs:1383-1396, background scan)
- [ ] 10-009 Show whitespace markers (code_style.rs:105, 170, 244)
- [ ] 10-010 Editor defaults: soft wrap, line numbers, Git gutter markers, inline blame (code_style.rs:106-109, 171-174, 256-274)
- [ ] 10-011 Changing font size, line height, font or tab width bumps the layout revision; toggling whitespace or gutters does not (code_style.rs:176-178)
- [ ] 10-012 Theme switch re-highlights open file viewers, custom tabs and patches (ui.rs:2400-2410, `apply_effective_theme`)

### Syntax highlighting

- [ ] 10-013 Highlight source by file extension, with fallbacks for TypeScript, TOML, Vue, SCSS and similar (syntax.rs:117-139)
- [ ] 10-014 Special file names: Cargo.toml, Makefile, Dockerfile, .gitignore, .gitattributes, .env, .env.*, shell rc files (syntax.rs:88-115)
- [ ] 10-015 Language hints for fenced code blocks such as rust, ts, py, sh, diff, sql (syntax.rs:144-197)
- [ ] 10-016 Show a display language name, e.g. "TypeScript", "Git Ignore", "TOML (Lock)" (syntax.rs:200-250)
- [ ] 10-017 Colours are lifted on dark and deepened on light for legibility (syntax.rs:252-285)
- [ ] 10-018 Whole files are highlighted up to 8000 lines and 600 ms; the rest stays plain (syntax.rs:18, 33, 401-451)
- [ ] 10-019 Diff streams are highlighted up to 5000 lines and 300 ms, with state reset at each hunk (syntax.rs:20, 35, 522-569)
- [ ] 10-020 Lines over 4 KiB are cut for highlighting, so minified bundles stay fast (syntax.rs:22, 298-345)
- [ ] 10-021 Parser state resets when nesting passes 24 or two lines are slow (syntax.rs:26-31, 384-391)
- [ ] 10-022 Highlighting runs on a background thread for the code editor (ui/code_editor.rs:867)

### Images

- [ ] 10-023 Preview png, jpg, jpeg, gif, webp, bmp and ico; SVG is not included (image_diff.rs:59-67)
- [ ] 10-024 Image diff works for both sides of an added, deleted, modified or renamed file (image_diff.rs:74-101, 103-124)
- [ ] 10-025 Stash images: staged, unstaged and untracked parts (image_diff.rs:126-134)
- [ ] 10-026 Working-tree images refuse symlinks that point elsewhere (image_diff.rs:140-151)
- [ ] 10-027 Git LFS pointer files show "LFS" instead of a broken picture (image_diff.rs:185-187; ui/image_diff.rs:299)
- [ ] 10-028 Decode limits: 16 MiB file, 8192 px edge, 16 M pixels, 96 MiB allocation, first frame only (image_diff.rs:12-14, 198-218)
- [ ] 10-029 Large images are scaled to a 4096 px texture (image_diff.rs:15, 220-224)
- [ ] 10-030 Switch between Diff view (before and after side by side) and File view (single file) (ui/image_diff.rs:76-80, 402-462, 464-672)
- [ ] 10-031 Each pane shows a header: side name, version label, path, dimensions, format, bit depth, size (ui/image_diff.rs:43-52, 586-626)
- [ ] 10-032 Wipe mode: a draggable divider reveals before and after (ui/image_diff.rs:508-528, 694-816, 818-912)
- [ ] 10-033 Zoom out and in buttons, factors 0.8 and 1.25 (ui/image_diff.rs:316-329)
- [ ] 10-034 "1:1" and "Fit" buttons; the active one is highlighted (ui/image_diff.rs:330-357)
- [ ] 10-035 Mouse wheel zoom keeps the point under the pointer (ui/image_diff.rs:740-751, 279-290)
- [ ] 10-036 Trackpad pinch zoom (ui/image_diff.rs:752-759)
- [ ] 10-037 Double-click toggles fit and 1:1 (ui/image_diff.rs:762-767)
- [ ] 10-038 Drag to pan; pan is clamped to the image bounds (ui/image_diff.rs:770-792, 835-839)
- [ ] 10-039 Grid background toggle for transparent images (ui/image_diff.rs:358-395, 853-869)
- [ ] 10-040 Zoom scale is clamped between 1% and 3200% (ui/image_diff.rs:284)
- [ ] 10-041 Previous image stays on screen while the next one loads (ui/image_diff.rs:417-426, 474-483, 529-540)
- [ ] 10-042 "Loading" label appears after 160 ms of waiting (ui/image_diff.rs:195-203, 456-458, 555-561)
- [ ] 10-043 Keyboard moves are coalesced for 12 ms before decoding (ui/image_diff.rs:211-214)
- [ ] 10-044 One decode runs at a time (ui/image_diff.rs:113, 208-216)
- [ ] 10-045 Cache holds at most 6 pairs and 64 MiB; GPU textures are dropped when they leave the cache (ui/image_diff.rs:19-20, 125-160)
- [ ] 10-046 Error messages: too large, missing, invalid, unsupported, LFS (ui/image_diff.rs:293-301, 439, 646)
- [ ] 10-047 Empty pane placeholder when a side has no picture (ui/image_diff.rs:647)

### Spreadsheets

- [ ] 10-048 Open .xlsx and .xls; .xlsm is not supported (spreadsheet.rs:24-28)
- [ ] 10-049 Only visible worksheets appear as tabs; hidden sheets are skipped (spreadsheet.rs:101-105)
- [ ] 10-050 The first 400 cells show before the full read finishes (spreadsheet.rs:293-297; ui/spreadsheet.rs:183-185)
- [ ] 10-051 Cached formula results are shown; formula text is kept for the formula bar (spreadsheet.rs:116-171, 286-289)
- [ ] 10-052 Dates and times are formatted as text, e.g. 2024-03-01 09:05:00 (spreadsheet.rs:130-147)
- [ ] 10-053 Booleans show TRUE or FALSE (spreadsheet.rs:148-149)
- [ ] 10-054 Leading zeros in text cells are kept (spreadsheet.rs test :596)
- [ ] 10-055 Column widths are estimated from the first 400 cells, between 70 and 234 px (spreadsheet.rs:179-200)
- [ ] 10-056 Numbers are right-aligned; text is left-aligned (ui/spreadsheet/grid.rs:345-349)
- [ ] 10-057 A formula whose cached value is missing shows an em dash (grid.rs:343-344)
- [ ] 10-058 Click selects a cell; shift-click extends; drag selects a range (grid.rs:453-455, 482-488)
- [ ] 10-059 Arrow keys, PageUp and PageDown, Home and End move the active cell; shift extends (grid.rs:535-563)
- [ ] 10-060 Mouse wheel scrolls; shift-wheel scrolls sideways (grid.rs:518-533)
- [ ] 10-061 Drag the scrollbar thumbs (grid.rs:425-460, 490-503)
- [ ] 10-062 Drag a column edge to resize, 60 to 550 px; double-click the edge to reset (grid.rs:447-452, 504-513)
- [ ] 10-063 At most 64 manual column widths per sheet (grid.rs:505-506)
- [ ] 10-064 Address label in the formula bar, e.g. A2 or A2:D6 (grid.rs:52-58; ui/spreadsheet.rs:389)
- [ ] 10-065 Formula bar preview: "=formula → value", cut at 2048 and 1024 characters (ui/spreadsheet.rs:328-343, 384-399)
- [ ] 10-066 Copy one cell, or a range as tab-separated text with quoting (grid.rs:59-88; ui/spreadsheet.rs:208-240)
- [ ] 10-067 Copy refused above 10,000 cells or 1 MiB, with a status message (grid.rs:61, 74; ui/spreadsheet.rs:348)
- [ ] 10-068 Copy values button in the formula bar (ui/spreadsheet.rs:400-403)
- [ ] 10-069 Select all with the app shortcut (ui/spreadsheet.rs:250-258, 369-372)
- [ ] 10-070 Previous and next sheet arrows, shown when there are more than four sheets or tabs overflow (ui/spreadsheet.rs:407-435, 448)
- [ ] 10-071 Each sheet remembers its own selection and scroll position (ui/spreadsheet.rs:83-103)
- [ ] 10-072 Row and column headers; selected row and column highlighted; focus outline (grid.rs:331-412)
- [ ] 10-073 Footer shows rows and columns (ui/spreadsheet.rs:495-502)
- [ ] 10-074 Status line: Reading, Limited, Saved, Copied, or copy-limit warning (ui/spreadsheet.rs:344-356, 505-538)
- [ ] 10-075 Help line on wide layouts (ui/spreadsheet.rs:534-536; grid.rs:132-134)
- [ ] 10-076 Error states: too large, timed out, invalid, unavailable, no visible sheets, empty sheet (ui/spreadsheet.rs:265-294)
- [ ] 10-077 Retry button after an error (ui/spreadsheet.rs:283-288)
- [ ] 10-078 Loading placeholder (ui/spreadsheet.rs:326)
- [ ] 10-079 Quick tab switch skips parsing if the user moves on within 55 ms (ui/spreadsheet.rs:133-135)
- [ ] 10-080 Reload when the file changes, with a revision number (ui/spreadsheet.rs:77-81)
- [ ] 10-081 Keyboard focus reaches the grid and the tabs (ui/spreadsheet.rs:359-368, 470-474)

### Markdown: parsing and navigation

- [ ] 10-082 Open md, markdown, mdown, mkd, mkdn and mdx as previews (markdown.rs:34-42)
- [ ] 10-083 Tables, footnotes, strikethrough, task lists, GFM and heading attributes (markdown.rs:1204-1210)
- [ ] 10-084 Source larger than 512 KiB is cut, with a notice showing its size (markdown.rs:17, 1201-1202, 1220-1225; ui/markdown_preview.rs:672-689)
- [ ] 10-085 Documents over 3000 blocks are cut, with a notice (markdown.rs:19, 1214-1225)
- [ ] 10-086 Table of contents from headings, shown in a 210 px panel, with a count (markdown.rs:279-284, 360-374; ui/markdown_preview.rs:999-1099)
- [ ] 10-087 Show or hide the outline; the close button emits a toggle event (ui/markdown_preview.rs:1204-1211, 1049-1051)
- [ ] 10-088 Click an outline entry to scroll to its heading (ui/markdown_preview.rs:1094-1096)
- [ ] 10-089 The current section is highlighted while scrolling (ui/markdown_preview.rs:284-299)
- [ ] 10-090 Anchors: GitHub-style slugs, duplicates get -1, -2 and so on (markdown.rs:360-374, 525-539)
- [ ] 10-091 Explicit heading IDs win over the slug (markdown.rs:706-712, 871-874)
- [ ] 10-092 Anchor links jump to the heading; a missing anchor raises an event (markdown.rs:345-356; ui/markdown_preview.rs:135-158, 269-272)
- [ ] 10-093 Pending anchor applies after the first parse (ui/markdown_preview.rs:135-146, 269-272)
- [ ] 10-094 Jumping to a heading flashes it for 1.3 s (ui/markdown_preview.rs:160-182, 480-484)
- [ ] 10-095 Bare http and https URLs become links; trailing punctuation is left out (markdown.rs:156-249)
- [ ] 10-096 Callouts: Note, Tip, Important, Warning and Caution (markdown.rs:253-260, 387-395; ui/markdown_preview.rs:406-440, 506-535)
- [ ] 10-097 Block quotes (ui/markdown_preview.rs:536-557)
- [ ] 10-098 Task list checkboxes; checked items are muted (ui/markdown_preview.rs:568-589, 616)
- [ ] 10-099 Ordered numbers as written; bullets change by depth; depth capped at 6 (markdown.rs:744-767; ui/markdown_preview.rs:590-614)
- [ ] 10-100 Headings H1 to H6 with rules on H1 and H2 (ui/markdown_preview.rs:459-487)
- [ ] 10-101 Horizontal rule (ui/markdown_preview.rs:667-672)
- [ ] 10-102 Inline bold, italic, strikethrough, inline code (monospace with background), links underlined (markdown.rs:44-150; ui/markdown_preview.rs:336-404)
- [ ] 10-103 Raw HTML is not rendered; only `<br>` becomes a line break (markdown.rs:693-700, 397-400)
- [ ] 10-104 Footnote definitions render as paragraphs with their label (markdown.rs:819-828, 1017-1025)
- [ ] 10-105 Inline image markup in a sentence becomes bracketed alt text (markdown.rs:1087-1111)

### Markdown: code blocks, tables, images

- [ ] 10-106 Code block shows language badge (TEXT when none) (ui/markdown_preview.rs:709-721)
- [ ] 10-107 Copy button copies the raw code and shows "Copied" for 1.8 s (ui/markdown_preview.rs:308-322, 747-789)
- [ ] 10-108 Code is highlighted per line; at most 600 lines and 400 ms per document, then plain (markdown.rs:27-29, 615-654)
- [ ] 10-109 Long code lines scroll horizontally (ui/markdown_preview.rs:793-800)
- [ ] 10-110 Table header row, striped body rows, borders, alignment from the Markdown (ui/markdown_preview/table.rs:185-304)
- [ ] 10-111 Tables scroll horizontally; the scroll offset survives reparses (table.rs:30-32, 146-150, 282-285)
- [ ] 10-112 Tables are virtualised in row batches of at most 8 (table.rs:9, 50, 35-109)
- [ ] 10-113 Cells longer than 4 KiB continue into later list items with no text lost (table.rs:6-8, 74-88, 153-155)
- [ ] 10-114 Tables cap at 24 columns and 500 rows; the omitted-row count is shown (markdown.rs:20-23, 937-955, 948-952; table.rs:287-302)
- [ ] 10-115 Local images inside the repository show at up to 460 px high; click opens the link target (ui/markdown_preview.rs:857-934; markdown.rs:1410-1451)
- [ ] 10-116 Local image captions use alt text, or the title (ui/markdown_preview.rs:858-863, 924-932)
- [ ] 10-117 Remote images are never fetched; they show as a card with an IMG tag, the alt text and the URL (ui/markdown_preview.rs:936-996)
- [ ] 10-118 Clicking or hovering a remote card opens or shows the link (ui/markdown_preview.rs:984-995)
- [ ] 10-119 Local image fallback text when the file cannot load (ui/markdown_preview.rs:889-903)
- [ ] 10-120 Hover over a link shows its target in the status line (interaction.rs:157-163; ui/markdown_preview.rs:1190-1194)
- [ ] 10-121 Truncated document notice shows the original size in KiB (ui/markdown_preview.rs:674-689)

### Markdown: link resolution (security boundary)

- [ ] 10-122 http, https and mailto links open externally (markdown.rs:1339-1343)
- [ ] 10-123 Other URI schemes are refused with a message (markdown.rs:1344-1346)
- [ ] 10-124 In-page anchors (`#...`) scroll inside the preview (markdown.rs:1348-1350)
- [ ] 10-125 Relative file links resolve inside the repository and may point to a folder (markdown.rs:1352-1408)
- [ ] 10-126 Links that climb above the root are refused (markdown.rs:1282-1319, 1308-1310)
- [ ] 10-127 Links into `.git` are refused (markdown.rs:1313-1315, 1389-1393)
- [ ] 10-128 Percent-encoded paths are decoded before checks (markdown.rs:1230-1247, 1286)
- [ ] 10-129 Query strings are stripped from link paths (markdown.rs:1356, 1421)

### Markdown: selection, copy and menus

- [ ] 10-130 Click places the caret; click on a link opens it (interaction.rs:85-133, 256-272)
- [ ] 10-131 Double-click selects a word; triple-click selects a paragraph (interaction.rs:104-109; selection.rs:178-189)
- [ ] 10-132 Shift-click extends the selection (interaction.rs:103, 111-115)
- [ ] 10-133 Drag selects text; near the top or bottom edge the list scrolls (interaction.rs:135-206)
- [ ] 10-134 Selection colour (text.rs:235)
- [ ] 10-135 Copy gives the visible text without soft-wrap breaks or padding; table cells are tab-separated (selection.rs:163-176)
- [ ] 10-136 Cmd or Ctrl+A selects the whole document, including off-screen rows (interaction.rs:226-227, 60-65; selection.rs:265-275)
- [ ] 10-137 Cmd or Ctrl+C copies the selection (interaction.rs:226, 54-59)
- [ ] 10-138 Escape closes the menu, then clears the selection (interaction.rs:228-234)
- [ ] 10-139 Right-click menu: Open link, Copy link, Copy anchor, Copy, Select all (interaction.rs:277-364)
- [ ] 10-140 Copy anchor gives `#anchor` for a heading (interaction.rs:76-80, 315-317)
- [ ] 10-141 Menu closes on outside click (interaction.rs:334-337)
- [ ] 10-142 Link open is ignored while the document is still parsing (interaction.rs:67-71, 310)

### Markdown: state, live update and empty states

- [ ] 10-143 Edits re-parse after an 80 ms pause, from the editor's current text (ui/markdown_preview.rs:186-191, 202-222)
- [ ] 10-144 A stale parse is dropped when a newer one started (ui/markdown_preview.rs:215, 247-249)
- [ ] 10-145 Scroll position is kept across a re-parse when the block is unchanged (ui/markdown_preview.rs:250, 273-275; table.rs:121-144)
- [ ] 10-146 Selection is cleared on every re-parse (ui/markdown_preview.rs:255; see 7-004)
- [ ] 10-147 Loading text "Rendering" on first parse (ui/markdown_preview.rs:1147-1148)
- [ ] 10-148 Empty document message (ui/markdown_preview.rs:1149-1150)
- [ ] 10-149 Virtual list renders only the visible blocks (ui/markdown_preview.rs:1171-1178)
- [ ] 10-150 Scroll bar drawn over the list; its size is estimated until rows are measured (ui/markdown_preview.rs:1101-1137)
- [ ] 10-151 Copy-code feedback resets after 1.8 s, only if the same block is still marked (ui/markdown_preview.rs:312-320)

---

## 4. UI

Views and states, from the code.

- **Markdown preview** (`ui/markdown_preview.rs`): fills its panel. Top to bottom: a vertical list of blocks with a scroll bar on the right. A 210 px outline panel can appear on the right when the setting is on and the document has headings (:1204). It opens for a Markdown file in the file viewer. Closes when the file viewer switches away. States: "Rendering" text while the first parse runs; "Empty markdown document" when there are no blocks; document otherwise. The outline's close button emits a toggle event to the file viewer.
- **Markdown context menu** (`interaction.rs:306-364`): a 12 rem popup at the pointer, snapped inside the window with an 8 px margin, shadow, rounded 8 px, items 4 px tall rows. Closes on outside click, Escape, or after a choice.
- **Code block**: 30 px header (language badge, copy button 21 px high) and a body that scrolls horizontally, with a 14 px and 10 px padding. Border 8 px rounded.
- **Table**: bordered, rounded top and bottom on the first and last slices, horizontal scroll inside, header row bold 0.84 rem, cells 12 px side padding.
- **Callout**: 6 px rounded box, left accent bar 3.5 px, title line in accent colour.
- **Remote image card**: full width, 7 px rounded, "IMG" pill, label and URL in two lines, click opens target, hover tints.
- **Image comparison** (`ui/image_diff.rs`): toolbar 32 px high at the top with wipe toggle (when two pictures are available), file or version metadata, a "Loading" label when slow, and zoom controls (−, +, 1:1, Fit, grid). Below: two panes in a row (or column in compact mode), each with a 26 px header (title, version label, path and dimensions) and the picture. Wipe mode shows one canvas with a 2 px divider and a 8 x 32 px handle. Holds an occluding overlay while a previous snapshot is still displayed.
- **File-view image** (`file_image_preview`): the metadata and zoom controls go into the host toolbar; the picture fills the rest.
- **Spreadsheet** (`ui/spreadsheet.rs`): top to bottom: a 32 px formula bar (address, "ƒx", preview text, copy values button) when rows exist; the grid canvas (ROW 29 px, gutter 54 px, column headers at the top, scroll bars at right and bottom); a tabs bar 37 px high with previous and next arrows, the tabs and the size text; a 24 px status bar. Error view: centred text and a Retry button. Empty: "empty" text. Loading: "loading" text.

---

## 5. Child processes and network

### 5.1 Spreadsheet worker (the only child process in this slice)

- Spawned at `spreadsheet.rs:455-477`, via `platform::background_command` (flags not read in this slice, see section 8). Program: this executable, `std::env::current_exe()` (:456).
- Arguments, exact: `--githalo-sheet-reader`, then the sheet index as decimal, then `xls` or `xlsx` (:470-472).
- Environment: cleared (`env_clear`, :458); then only `SystemRoot`, `WINDIR` and `LD_LIBRARY_PATH` are copied if present (:460-464).
- Stdin: the opened workbook file handle, `Stdio::from(file)` (:473). No path is passed on the command line.
- Stdout: piped. Stderr: null (:474-475).
- Timeout: 3 s from spawn (`TIMEOUT`, :22; checked at :490). On timeout the child is killed and waited for (:491-493), and the UI shows "timed out".
- Output cap: each frame is limited to 16 MiB (`MAX_FRAME`, :20; checked on send through bincode limit :306 and on receive :321-323). A frame's length prefix is 4 bytes, little-endian.
- Cancellation: the loop stops when the view's liveness handle is dropped (:490, :439, :466), and a new request waits for the single-child mutex (`ACTIVE`, :437, :465). Cancel also kills the child (:491-492).
- Exit codes: 0 is success; 72 is the macOS memory guard and maps to Limit (:368, :497); any other code is Invalid (:498).
- Input guards in the child: input read at most 16 MiB + 1 (`MAX_INPUT`, :17 and :415); legacy XLS at most 4 MiB (:239); ZIP entry count at most 4096, per-entry declared size 32 MiB (8 MiB for sharedStrings), total declared 64 MiB, encrypted entries refused (:204-226). The check uses declared sizes from the ZIP directory, not measured output (see section 7).
- Memory guards in the child: Linux `RLIMIT_AS` 384 MiB (:343-353, return value ignored); macOS RSS poll at 20 ms, exit 72 above 256 MiB (:356-373); Windows job object with a 256 MiB process limit (:376-398).
- Path guard in the parent: `project_files::resolve_existing` (:442) keeps the path inside the checkout; must be a regular file (:445); 16 MiB size check on the path metadata (:448).
- Worker entry: `run_worker` is called first in `main.rs:30`, before preferences, GPUI or Git.

### 5.2 macOS appearance probe

- `theme.rs:152-154`: `defaults read -g AppleInterfaceStyle`, run once per process through a `OnceLock` (:117). No timeout; stdout is parsed with `trim` and `eq_ignore_ascii_case("dark")` (:142-148). The result is cached in an atomic.

### 5.3 Git calls used by image decode

Not spawned in this slice, but called from it: `history::read_blob_bounded(root, &spec, MAX_BYTES + 1)` (`image_diff.rs:173`) and `history::git_path_spec_arg` (`image_diff.rs:171`). Those functions are in another slice; their arguments and caps are not read here. The OID check is `crate::git::is_oid` (`image_diff.rs:164`).

### 5.4 Network

None in this slice. Remote Markdown images are not fetched (`ui/markdown_preview.rs:936-937`). Remote links only open through the host via `OpenLink` events (`markdown.rs:1339-1343`). Local images are loaded by GPUI's `img(path)` from a path already checked by `resolve_local_image_path` (`ui/markdown_preview.rs:884`).

### 5.5 Untrusted input handling

- Markdown: raw HTML is dropped (`markdown.rs:700`); link targets are checked before use (section 3.6); only http, https and mailto are external (`markdown.rs:1340`).
- Spreadsheets: formulas are kept as text and never evaluated (`spreadsheet.rs:116-171`). Text values are capped at 128 KiB per cell, 32 KiB per formula and 8 MiB in total per sheet (`spreadsheet.rs:120, 153-154`).
- Images: decoded only after a size check and with `image` crate limits (`image_diff.rs:181-217`); LFS pointers are detected first (`image_diff.rs:185`).

---

## 6. State, threads, caches and files on disk

No file in this slice writes to disk. Nothing is persisted, except the settings that the host stores (outside this slice).

| State | Where | Cap | Owner |
|---|---|---|---|
| Theme mode | atomic `ACTIVE_THEME` (`theme.rs:68`) | 1 value | process-wide |
| OS appearance cache | atomic (`theme.rs:13`) | 1 value | process-wide |
| Code style values | atomics and a font `RwLock` (`code_style.rs:128-142`) | fixed size | process-wide |
| Syntax engine | `OnceLock<Engine>` (`syntax.rs:52`) | one syntax set, two themes | process-wide, built once |
| Markdown document, index and rows | `Arc`s in `MarkdownPreview` (`markdown_preview.rs:49-55`) | 512 KiB source, 3000 blocks | one preview entity |
| Markdown parse task | `Task` in `MarkdownPreview` (`markdown_preview.rs:60`) | one at a time, newer replaces | one preview |
| Table scroll handles | `Rc<RefCell<HashMap>>` (`table.rs:32`) | one per table | one preview |
| Image cache | `Images` (`ui/image_diff.rs:102-106`) | 6 pairs, 64 MiB, 1 unused previous slot per view | one `DesktopView` |
| Decode gate | bounded async channel of 1 (`ui/image_diff.rs:113`) | 1 decode | one `DesktopView` |
| Spreadsheet current and recent sheets | `Workbook` (`ui/spreadsheet.rs:22-42`) | 16 MiB total, 3 recent | one view |
| Spreadsheet child lock | `static ACTIVE: Mutex<()>` (`spreadsheet.rs:437`) | 1 child process | process-wide |
| Spreadsheet positions per sheet | `BTreeMap` (`ui/spreadsheet.rs:34`) | one per sheet name | one view |
| Manual column widths | `BTreeMap` (`grid.rs:36`) | 64 | one sheet position |
| Clipboard | `write_to_clipboard` calls (`markdown_preview.rs:309`, `interaction.rs:57, 74, 78`, `ui/spreadsheet.rs:245`) | one value | user action only |

Threads: syntax, Markdown parse and index, table plan, image decode and spreadsheet copy run on GPUI background executors (`markdown_preview.rs:233-245`, `ui/image_diff.rs:216-226`, `ui/spreadsheet.rs:223-228`). The spreadsheet loader uses its own thread, named `githalo-sheet` (`ui/spreadsheet.rs:142-145`), and the child process runs beside it.

---

## 7. Suspicions (unverified)

All items below are from reading only. None were built, run or profiled.

1. **Full editor copy on the UI thread** (`ui/markdown_preview.rs:218-222`). `editor.read(cx).text()` builds a string of the whole editor text on the UI thread, before the 512 KiB cut. For a very large file this costs a full copy on every debounced reparse. Unverified: depends on what `text()` returns (not read in this slice).
2. **Full reparse on every edit** (`ui/markdown_preview.rs:202-282`). Each change parses up to 512 KiB, then rebuilds `PreviewRows` and `TextIndex`. Nothing is incremental. Possible cost on large documents; no measurement.
3. **Per-frame allocations in Markdown render** (`ui/markdown_preview.rs:351-404`, `826`). Each visible block re-creates `StyledText` with `to_owned` strings and highlight vectors, and each code line clones its text (`:826`). No cache of shaped text.
4. **Selection cleared on reparse** (`ui/markdown_preview.rs:255`). `this.interaction = Interaction::default()` drops the selection and the menu on every reparse, including when the user just typed elsewhere in the source. This is probably a UX issue more than a bug.
5. **Syntax budget checked every 16 lines** (`syntax.rs:431-438`, `553-560`). Budgets are only checked every 16 processed lines, so the last batch can overrun by 15 lines, each up to 4 KiB of regex work. Slow-line reset needs two slow lines in a row (:384-388).
6. **Engine built on first use** (`syntax.rs:54-79`). `SyntaxSet::load_defaults_newlines` and `ThemeSet::load_defaults` run once, lazily. If the first caller is on the UI thread, the first highlight stalls. Unverified which thread calls first (`ui/code_editor.rs:867` is background; `ui/admin.rs:1628` is not checked).
7. **Spreadsheet 3 s timeout** (`spreadsheet.rs:22, 490`). A legal 16 MiB workbook can exceed 3 s and show "timed out". This is a limit set by design, but it may reject valid files. Unverified on real data.
8. **One child at a time for the whole app** (`spreadsheet.rs:437, 465`). A second spreadsheet load waits for the first child to finish, up to its 3 s timeout. This serialises all workbook views.
9. **Declared ZIP sizes only** (`spreadsheet.rs:204-226`). `check_archive` trusts sizes from the ZIP directory. Actual inflate size is not measured here. The child's memory guard and the timeout are the real backstop. Unverified: whether calamine applies its own bound.
10. **Memory guard timing** (`spreadsheet.rs:343-353, 384-395`). On Linux the address-space limit return value is ignored. On Windows the process is assigned to the job object after start, so an early allocation can happen before the limit applies. Unverified.
11. **Label shaping every frame** (`ui/spreadsheet/grid.rs:227-284, 331-357`). Each visible cell is shaped on every paint with no cache in this code. About 100 to 150 shapes per frame at default size. GPUI may cache internally; unverified.
12. **Copy slicing with NBSP** (`selection.rs:163-176`). `start = pad + 2` assumes the padding character is two bytes. A range ending inside that character would panic at the slice. Unlikely through caret selection (glyph boundaries), but not guarded.
13. **Image decode memory** (`image_diff.rs:198-224`). The full RGBA image is decoded, then possibly thumbnailed. Peak memory can reach about 64 MiB of pixels plus a copy, with two sides decoded one after another. Bounded, but large.
14. **Local SVG path** (`markdown.rs:1429` allows `svg`; `ui/markdown_preview.rs:884` loads with `img()`). SVG parsing and any external references are GPUI's responsibility; not checked here.
15. **Path check then open** (`markdown.rs:1363-1408`, `resolve_local_image_path` :1433-1450). Canonical checks happen before the file is read later. A symlink swap between check and read is a theoretical window. The reads are not in this slice.
16. **Macro-free `defaults` call with no timeout** (`theme.rs:152-154`). If `defaults` hangs, the first `detect_system_theme` call hangs with it. Runs once.
17. **Inline image text in paragraphs** (`markdown.rs:1087-1111`). When an image is mixed with text it becomes bracketed alt text. This is intended, but the link URL for the badge is kept only through `push_link` on the stashed image. Not tested for a linked image followed by text.
18. **Dead code**: `markdown.rs:1019` (`let _ = (&f.label, f.wrote_prefix);`) does nothing. `markdown.rs:700` (`Event::Html` ignored) is intended, but the HTML-only `<img>` case is lost.
19. **Renders per frame that could be cached**: `ui/image_diff.rs:146` calls `as_bytes(0)` for every entry on every frame to compute cache weight; `image_zoom_controls` (`:313-398`) builds a canvas every frame.
20. **Theme re-highlight on toggle** (`ui.rs:2400-2410`). Every open viewer and patch is re-highlighted on each theme change, synchronously scheduled. Cost grows with open tabs.

---

## 8. Unclear

- `platform::background_command` (used at `spreadsheet.rs:455`): which flags are set (for example no console window on Windows). Not in this slice.
- `project_files::resolve_existing` (used at `spreadsheet.rs:442`, `image_diff.rs:141`): exact rules and what it does with links. Not in this slice.
- `history::read_blob_bounded` and `history::git_path_spec_arg` (`image_diff.rs:171-173`): argument safety and the output cap. Not in this slice.
- `crate::git::is_oid` (`image_diff.rs:164`): exact accepted forms. Not in this slice.
- `tr!` and `tr_format!` keys (`markdown_preview.rs`, `ui/image_diff.rs`, `ui/spreadsheet.rs`): translated strings live in the locale files, outside this slice.
- `editor.read(cx).text()` (`ui/markdown_preview.rs:219`): whether it allocates a full copy.
- Which thread first triggers `syntax::engine()` in practice (`ui/admin.rs:1628` is UI-side, not checked).
- Whether GPUI's `img(path)` reads the file again with no size cap (`ui/markdown_preview.rs:884`).
- The meaning of `wide()` at `grid.rs:132` beyond the help-line toggle. Only one caller found.
- `ui/file_viewer.rs` call sites of the Markdown entity events (open link, hover hint, missing anchor): not read in this slice; the handling is assumed, not verified.
- `ui.rs:1383-1396` font-list scan result cache (`monospace_fonts_cache`): how it is invalidated when fonts change.
- Chinese comments in `code_style.rs` and `markdown.rs` were translated by reading. Where a comment and the code disagree, the code was followed.

---

## 9. Coverage

Every manifest file, with line count and the last line read. Each was read in full, in chunks where needed.

| File | Lines | Last line read | Status |
|---|---|---|---|
| client/src/code_style.rs | 474 | 474 | full |
| client/src/image_diff.rs | 359 | 359 | full |
| client/src/markdown.rs | 1700 | 1700 | full (chunks 1-600, 601-1200, 1201-1700) |
| client/src/spreadsheet.rs | 651 | 651 | full |
| client/src/syntax.rs | 721 | 721 | full |
| client/src/theme.rs | 197 | 197 | full |
| client/src/ui/image_diff.rs | 951 | 951 | full (chunks 1-480, 481-951) |
| client/src/ui/markdown_preview.rs | 1213 | 1213 | full (chunks 1-560, 561-1213) |
| client/src/ui/markdown_preview/interaction.rs | 382 | 382 | full |
| client/src/ui/markdown_preview/selection.rs | 276 | 276 | full |
| client/src/ui/markdown_preview/table.rs | 421 | 421 | full |
| client/src/ui/markdown_preview/text.rs | 261 | 261 | full |
| client/src/ui/spreadsheet.rs | 540 | 540 | full |
| client/src/ui/spreadsheet/grid.rs | 600 | 600 | full |

Total: 8746 lines, all read. Feature count in section 3: 151 items (10-001 to 10-151). Section 7 lists 20 suspicions.

Note on IDs: section 3 item 10-146 refers to the suspicion in section 7, item 4.
