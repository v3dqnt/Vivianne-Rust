# 08 Files, editor, file search and text fields (GitHalo survey)

Source root: `C:/Users/v3dqn/Work/0901/githalo/` (paths below are relative to it).
Manifest: `client/src/ui/code_editor.rs`, `file_icons.rs`, `file_search.rs`, `file_viewer.rs`, `text_field.rs`.
Format: `path:line` cites are from reading the files in full. Items marked "Unclear" or "unverified" are not confirmed.

## 1. What this slice does

<!--S1-->

## 2. Files

### 2.1 `client/src/ui/text_field.rs` (1246 lines)

Purpose: the shared text input used everywhere in GitHalo. Single-line, multiline and search modes. It implements the gpui `EntityInputHandler` (IME), its own undo/redo, word and line navigation, and a per-frame text layout (wrap, pan, scroll).

Main types and functions:
- `actions!` list (text_field.rs:16-45): Backspace, DeleteForward, Left, Right, Select*, WordLeft/Right, Up/Down, Home/End, Newline, SelectAll, Cut, Copy, Paste, Undo, Redo.
- `bind_keys` (47-131): binds keys in context `TextField` and `TextField && multiline`. Mac uses cmd/alt; others use ctrl and home/end. Non-mac also binds ctrl-y to Redo (127-129).
- `Changed` (133-134) and `LimitReached` (136): events emitted to subscribers.
- `fits_replacement` (138-144): true if the text after an edit is within the char limit and the inserted text is at most 4x the limit in bytes.
- `TextSnapshot` (146-151), `EditKind` (153-158): undo entry and edit kind for coalescing.
- Constants `MAX_UNDO_ENTRIES=100`, `MAX_UNDO_BYTES=4 MiB`, `UNDO_COALESCE_WINDOW=450 ms` (160-162).
- `struct TextField` (164-186): focus handle, placeholder, text, multiline, max_chars, search, custom_height, anchor/caret (byte offsets), marked (IME range), layout cache, dragging, scroll_y, follow_caret, undo/redo stacks, undo_bytes, last edit time and kind.
- `struct FieldLayout` (188-194) and `FieldLine` (196-200): cached shaped lines with their start offset and top.
- Constructors: `new` (203-231), `multiline` (233-238), `search` (255-260), `with_char_limit` (240-243).
- `accepts_edit` (245-253): char-limit check, emits LimitReached on refusal.
- `set_height` (262-268), `text` (270), `is_composing` (274), `clear` (278-281), `reset` (283-285), `set_text` (287-290), `restore_text` (293-308), `replace_merge_result` (310-324).
- Undo: `record_undo` (326-353), `undo` (355-379), `redo` (381-403).
- Caret helpers: `changed` (405-409), `selection` (411-413), `previous` (415-420), `next` (422-427), `word_left` (429-451), `word_right` (453-473), `word_range_at` (475-503), `line_range_at` (505-512), `move_caret` (514-522), `step` (524-533), `step_word` (535-542), `move_vertical` (544-554), `move_line_edge` (556-567).
- Edits and mouse: `delete` (569-581), `copy` (583-588), `byte_at` (590-598), `mouse_down` (600-618), `mouse_move` (620-624), `scroll_wheel` (626-649).
- UTF-16 bridge: `as_utf16` (651-654), `byte_range` (656-668). `is_word_char` (671-673), `char_class` (675-683).
- `FieldLayout::position` (686-695) and `byte_at` (697-714).
- `impl EntityInputHandler` (726-895): text_for_range, selected_text_range, set_selected_text_range, text_length_utf16, marked_text_range, unmark_text, replace_text_in_range (776-818), replace_and_mark_text_in_range (820-858), bounds_for_range (860-883), character_index_for_point (885-894).
- `layout` (902-1007): wraps and shapes every line of the text each call, computes pan for caret visibility.
- `impl Render` (1010-1231): builds the canvas (measure and paint), the box with all key actions and mouse handlers (1088-1197), and the search wrapper with its clear button (1201-1230).
- Unit test `limited_multiline_edit_preserves_unicode_and_rejects_oversized_pastes` (1234-1246).

Who calls it (grep of `client/src`):
- Construction and subscription sites: `ui.rs:389-390, 446-447, 665-676, 819-823`; `ui/admin.rs:76-130, 500-540, 702-739, 1374-1418, 3429-3430, 4049-4063`; `ui/branches.rs:97-119, 193, 2921`; `ui/change_menu.rs:266, 3326`; `ui/cross_search.rs:61-112, 323`; `ui/daily.rs:641, 916, 984-1002, 1616, 3595`; `ui/file_viewer.rs:88-153, 309, 3335`; `ui/repository_note.rs:25-30` (limit and height); `ui/sync_review.rs:144` (limit 120); `ui/worktrees.rs:745, 979`; `ui/repo_ops.rs:2539` (`replace_merge_result`), `2704`; `ui/operations.rs:823`.
- Edit menu routing: `ui/app_menu.rs:579-625` dispatches Undo, Redo, Cut, Copy, Paste, SelectAll to these actions.
- Key bindings for picker and search contexts (Enter, Up, Down) are in `ui.rs:294-302`, outside this slice.

### 2.2 `client/src/ui/file_icons.rs` (408 lines)

Purpose: picks a monochrome SVG glyph and a tint for each file and folder name, for every file list in the app.

Main types and functions:
- `struct IconColors` (file_icons.rs:8-42): one colour slot per file kind (rust, ts, js, ..., folder, folder_open, folder_special).
- `DARK_ICONS` (45-78) and `LIGHT_ICONS` (81-114): two palettes.
- `icon_colors` (116-123): picks light or dark palette from `githalo::theme::is_light()`.
- SVG constants (126-154): 16x16 stroke icons, e.g. `SVG_RUST`, `SVG_TS`, `SVG_FOLDER_CLOSED`, `SVG_FILE_DEFAULT`.
- `struct FileIconSpec` (156-160): svg bytes and colour, `pub(super)`.
- `file_icon_spec` (162-349): name rules first (171-216), then `docker-compose*`/`compose.*` (218-223) and `.env.*` (224-229), then extension match (231-348).
- `file_type_icon` (351-358): returns a `gpui::Svg`, 1 rem, not shrinkable.
- `folder_type_icon` (360-383): folder glyph, open or closed, with a special colour for a fixed list of folder names.
- Test `maps_common_file_types_to_distinct_specs` (385-408).

Who calls it (grep of `client/src`):
- `file_type_icon`: `ui/admin.rs:2480`; `ui/change_menu.rs:2304-2305`; `ui/daily.rs:2966`; `ui/file_search.rs:465`; `ui/file_viewer.rs:1401, 2250`; `ui/history.rs:2312`; `ui/history/file_tabs.rs:104`; `ui/history/snapshot.rs:678`; `ui/sidebar.rs:4060`.
- `folder_type_icon`: `ui/daily.rs:2779`; `ui/history.rs:2215`; `ui/history/snapshot.rs:674`; `ui/sidebar.rs:4058, 4229`.

### 2.3 `client/src/ui/file_search.rs` (612 lines)

Purpose: the flat file-search results panel for the Project Files tab. Typing in the tree filter (`file_viewer_ui.tree_filter`) turns the tree into a flat, ranked list. The matching engine is in `client/src/project_files/search.rs` (other slice, see section 5).

Main types and functions:
- Module doc (file_search.rs:1-2): search is a temporary flat list; browsing, clearing or opening never expands the tree. Only the explicit reveal does.
- `struct SearchUi` (20-30): query, debounce `timer`, `reset_scroll`, `scrollbar`, `scroll` handle, `reveal` path, and on Windows `pending_path` ticket (28-29). `active()` (33-35).
- `sync_file_search` (39-86): the main entry, called when the filter changes. Resets state off-panel (40-45), handles a pending reveal (46-57), ignores an unchanged query (58-62), clears on empty query (63-67), then starts a debounce timer (68-85).
- `apply_file_query` (88-94): runs the search with the current include-ignored flag.
- `file_search_published` (98-107): keeps or resets scroll when new results arrive.
- `file_results_current` (109-115), `accepts_file_row` (117-124): stale-result guards.
- `step_file_search` (126-148): Up and Down move the cursor, clamped.
- `open_search_hit` (150-161): opens the selected hit in a file tab.
- `reveal_search_hit` (163-173), `with_search_path` (177-221): resolve path, then run the action. On Windows the path spelling is resolved on the background executor (190-218). Other platforms call the action directly (219-220).
- `reveal_project_path` (223-233): clears the filter, selects the path, expands its parent, focuses the tree.
- `file_search_panel` (235-410): header, warning line, list or empty or loading overlay.
- `file_result_row` (412-594): one row: icon, name, path, status badge, ignored mark, actions.
- `highlight` (597-612): builds `StyledText` with match ranges.

Who calls it (grep, `client/src`):
- `sync_file_search`, `file_search_published`, `step_file_search`, `open_search_hit`, `reveal_search_hit`, `with_search_path`, `file_search_panel`: called from `ui/file_viewer.rs` and `ui.rs` (not re-grepped in detail; see Unclear).
- `ProjectEntryMenuTarget::SearchFile` (file_search.rs:565-567) is defined in `ui/file_viewer.rs` (imported at file_search.rs:6).
- `MenuKind::ProjectEntry` (file_search.rs:565) from `ui/overlay.rs`.

<!--S2-->

## 3. Features

### 3.1 Text field (`text_field.rs`)

- [ ] 08-001 Type text; IME composition shows marked text with an underline (text_field.rs:820-858, 948-954)
- [ ] 08-002 Backspace and Delete remove one character or the selection (text_field.rs:101-102, 569-581)
- [ ] 08-003 Left and Right move one character; with a selection they collapse to the nearest edge (text_field.rs:103-106, 524-533)
- [ ] 08-004 Shift+Left and Shift+Right extend the selection (text_field.rs:105-106, 524-533)
- [ ] 08-005 Ctrl+Left/Right word jump (Alt on macOS), with Shift to extend (text_field.rs:107-110, 429-473, 535-542)
- [ ] 08-006 Home and End go to line start and end (Cmd+Left/Right on macOS); Shift extends (text_field.rs:116-119, 556-567)
- [ ] 08-007 Up and Down move by visual line, multiline only; Shift extends (text_field.rs:111-114, 544-554)
- [ ] 08-008 Enter inserts a newline, multiline only (text_field.rs:115, 1171-1175)
- [ ] 08-009 Select all with Ctrl+A or Cmd+A (text_field.rs:120, 1176-1179)
- [ ] 08-010 Copy the selection to the clipboard (text_field.rs:122, 583-588)
- [ ] 08-011 Cut copies the selection and removes it; does nothing with no selection (text_field.rs:121, 1181-1186)
- [ ] 08-012 Paste; single-line turns CR and LF into spaces; multiline keeps newlines and maps CRLF and CR to LF (text_field.rs:123, 795-799, 1187-1191)
- [ ] 08-013 Undo with Ctrl+Z and Redo with Ctrl+Shift+Z; Ctrl+Y also redoes on non-macOS (text_field.rs:124-129, 355-403, 1192-1193)
- [ ] 08-014 Consecutive typing, or consecutive deletes, within 450 ms merge into one undo step (text_field.rs:162, 326-353)
- [ ] 08-015 Undo history is capped at 100 steps and 4 MiB of text (text_field.rs:160-161, 347-352)
- [ ] 08-016 Click places the caret (text_field.rs:600-618, 590-598)
- [ ] 08-017 Shift+click extends the selection (text_field.rs:616)
- [ ] 08-018 Left-drag selects; releasing the button or leaving the field ends the drag (text_field.rs:615, 620-624, 1122-1128)
- [ ] 08-019 Double-click selects a word (text_field.rs:609-613, 475-503)
- [ ] 08-020 Triple-click selects the whole logical line (text_field.rs:604-608, 505-512)
- [ ] 08-021 Mouse wheel scrolls multiline text, clamped to content; single-line ignores the wheel (text_field.rs:626-649, 1120, 632-634)
- [ ] 08-022 Caret is kept in view after keyboard moves and edits; wheel scrolling turns this off until the next move (text_field.rs:224, 519, 646, 816, 985-994)
- [ ] 08-023 Single-line field pans horizontally to keep the caret visible (text_field.rs:995-1005)
- [ ] 08-024 Placeholder text is shown when the field is empty, in the subtle colour (text_field.rs:904-908, 940-945)
- [ ] 08-025 Selection highlight and caret show only while focused, and the caret hides during a selection (text_field.rs:946-947, 1021-1023, 1058-1063)
- [ ] 08-026 Focused field border uses the link colour (text_field.rs:1101-1105)
- [ ] 08-027 Character limit: an edit that would exceed it is refused and LimitReached is emitted (text_field.rs:138-144, 245-253, 240-243)
- [ ] 08-028 Paste larger than 4x the character limit in bytes is rejected before it is normalised (text_field.rs:788-794)
- [ ] 08-029 Search variant: magnifier icon on the left, and a clear button on the right when text is present; clicking clear empties the field and refocuses it (text_field.rs:1194-1197, 1201-1230)
- [ ] 08-030 Default heights: single-line 1.625 rem (min 24 px); multiline 4 lines plus 12 px; a custom height can be set (text_field.rs:1074-1085, 262-268)
- [ ] 08-031 A mouse-down asks for the virtual keyboard (text_field.rs:602)
- [ ] 08-032 Accessibility: role TextInput, label is the placeholder, value is the full text (text_field.rs:1113-1115)
- [ ] 08-033 Focusable by Tab (tab index 0) (text_field.rs:1116-1117)
- [ ] 08-034 set_text replaces the text and emits Changed; restore_text replaces it silently and clears undo history (text_field.rs:287-308)
- [ ] 08-035 Merge-conflict helper: replace_merge_result stores the merged text and puts the caret at the first conflict marker (text_field.rs:310-324; used at ui/repo_ops.rs:2539)
- [ ] 08-036 IME and UTF-16 bridge: reports text, selection, marked range and character bounds in UTF-16 units (text_field.rs:651-668, 726-895)
- [ ] 08-037 Clear and reset helpers empty the field (text_field.rs:278-285)
- [ ] 08-038 Every edit notifies subscribers with Changed (text_field.rs:405-409)

### 3.2 File icons (`file_icons.rs`)

- [ ] 08-039 Each file shows a glyph and tint chosen by its extension (file_icons.rs:231-348)
- [ ] 08-040 Special file names win over the extension: Cargo.toml, lock files, git files, Dockerfile, LICENSE/NOTICE/COPYING, Makefile/CMakeLists/justfile, env and editor config files (file_icons.rs:171-216)
- [ ] 08-041 docker-compose* and compose.* names, and .env.* names, get their own glyphs (file_icons.rs:218-229)
- [ ] 08-042 Unknown types get a generic document glyph in the muted colour (file_icons.rs:344-347)
- [ ] 08-043 Folders show an open or closed glyph depending on expansion (file_icons.rs:360-383)
- [ ] 08-044 Folders named .github, .git, src, docs, tests, test, client or server use a distinct colour (file_icons.rs:363-373)
- [ ] 08-045 Icon colours switch between a light and a dark palette with the app theme (file_icons.rs:45-123)
- [ ] 08-046 Icons are 1 rem square and do not shrink in flex rows (file_icons.rs:353-357, 374-382)

<!--S3-->


## 4. UI

### 4.1 Text field (`text_field.rs`)

- Single-line box: full width, height 1.625 rem (minimum 24 px), vertically centred text, 7 px horizontal padding, 4 px corner radius, 1 px border, panel background (text_field.rs:1074-1106). Text is painted in a canvas one line high (1084).
- Multiline box: default height 4 lines + 12 px, text starts 6 px from top (1076, 1093). Canvas height is box minus 12 px and at least 2 lines (1081-1085).
- Search variant (text_field.rs:1201-1230): the box gets a left magnifier icon (1195) and 1.75 rem right padding when text is present (1096-1098). A clear button (`Icon::Close`, label `UI_TEXT_FIELD_CLEAR_SEARCH`, 1215-1220) sits 4 px from the right, size 1.15 rem.
- Opening and closing: no popup. The field is a plain element in its host view. It opens when the host creates it and closes when the host drops it.
- Text shaping: lines are shaped with the window text style, wrapped to box width minus 2 px in multiline (text_field.rs:910-912, 959-970). Selection, IME mark and the underline are applied as text runs (923-958).
- Caret: 1 px wide, one line high, link colour (text_field.rs:1059-1062).
- Focus ring: link colour when focused, border colour otherwise (1101-1105).
- Placeholder: subtle colour, shown only when text is empty (940-945).
- Scrollbars: none. Multiline scroll is by wheel only; no scrollbar is painted.

### 4.2 File icons (`file_icons.rs`)

- No view of its own. It is an inline 1 rem glyph placed before a name in lists, tabs and trees (see callers in section 2.2).
- Folder glyph: a closed folder or an open folder, depending on `expanded` (file_icons.rs:374-382).

<!--S4-->

## 5. Child processes and network

### 5.1 Text field (`text_field.rs`)

- No child processes. No network.
- Clipboard only, through gpui: write at text_field.rs:586 (`write_to_clipboard`), read at text_field.rs:1188 (`read_from_clipboard`, text only). Paste has no size cap unless the field has a character limit (see 7).

<!--S5-->

## 6. State, threads, caches and files on disk

### 6.1 Text field (`text_field.rs`)

- Text: an owned `String` per field (text_field.rs:167). No cap except `max_chars` when set (169).
- Undo stack: `Vec<TextSnapshot>` of full text copies (181). Bounded by count 100 and by `undo_bytes` at 4 MiB (160-161, 347-352).
- Redo stack: `Vec<TextSnapshot>` (182). Bounded by count 100 only (368-370). Its bytes are not counted in `undo_bytes`.
- Layout cache: `Option<FieldLayout>` (175), holding every shaped line. Set to None on edits and resets (265, 299, 321, 374, 398, 815, 854). It is rebuilt every frame by the canvas measure step (1017; see 7).
- Owner: each `TextField` entity, owned by its host view. Dropped with the host.
- No files on disk. No timers. The only time source is `Instant` for undo coalescing (184, 327).

### 6.2 File icons (`file_icons.rs`)

- Only `const` data: SVG bytes and two palettes (file_icons.rs:45-154). No heap state, no disk, no cache.
- Each call lowercases the file name and extension (file_icons.rs:164-168, 231-235). Allocation per call, no cache.

<!--S6-->

## 7. Suspicions (unverified)

### 7.1 Text field (`text_field.rs`)

- S-T1 Per-frame reshape of the whole text (text_field.rs:1016-1018, 902-972). The canvas measure step calls `layout()` on every prepaint. `layout()` shapes every line again and never reuses the cached `self.layout`, which is only read for `pan` (980). Cost grows with text length on every frame, including idle frames. Unverified.
- S-T2 Full-text clone on every render (text_field.rs:1115, `aria_value(self.text.clone())`). O(n) allocation per frame. Unverified.
- S-T3 Redo can exceed the undo caps. `redo()` pushes onto `undo_stack` (text_field.rs:394) without the trim loop that `record_undo` runs (347-352). Undo entries can go past 100 and past 4 MiB through undo/redo cycles. Unverified in practice.
- S-T4 Redo stack has no byte cap (368-370). Up to 100 full-text copies can be held, unlike the undo stack. Unverified memory impact for large commit messages.
- S-T5 Unlimited fields accept any paste size. The size guard only runs when `max_chars` is set (text_field.rs:788-790, 1187-1191). A large clipboard paste into an unlimited field (for example the commit message at `ui/daily.rs:984`) goes straight into the text and is reshaped every frame (S-T1). Unverified.
- S-T6 O(n) work per edit. `fits_replacement` counts characters of the whole text (text_field.rs:140-142). `byte_range` scans from the start of the text on each call (656-668) and is used by every IME and selection call. Unverified cost.
- S-T7 `replace_merge_result` looks for the substring `<<<<<<<` anywhere in the text (text_field.rs:318), not at line start. A conflict marker quoted in the file content would move the caret. Minor; unverified.

### 7.2 File icons (`file_icons.rs`)

- S-I1 Not a bug, but a gap: `.cs` uses the hash glyph (file_icons.rs:274-277) and `.svg` uses the image glyph (326-327). No language glyph for them. Low priority.
- S-I2 Two theme sources. The palette picks `githalo::theme::is_light()` (file_icons.rs:118), but the fallback colour comes from `components::theme()` (346, 361 area). Could mismatch if the two diverge. Unverified.

<!--S7-->

## 8. Unclear

<!--S8-->

## 9. Coverage

<!--S9-->
