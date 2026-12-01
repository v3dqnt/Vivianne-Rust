//! The Files page: the folder's tree with git's change marks on the left, the picked file on the right as numbered
//! text, rendered markdown or an image.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::base::input::EditorState;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::{Diff, DiffState};
use gpui_kit::component::input::Editor;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, Entity, FontWeight, SharedString, Window, div, img, px,
};

use super::changes::{self, Shown};
use super::files::{self, Content};
use super::git::{ChangeKind, Snapshot};
use super::{file_icons, muted};
use crate::theme::{self, color};
use vivianne_tools::git::file::FileState;

const INDENT: f32 = 14.0;
const ROW: f32 = 26.0;
const TREE_WIDTH: f32 = 272.0;
/// The height of the line over the tree and over the file, so the two meet.
const HEAD: f32 = 36.0;

struct Preview {
    path: PathBuf,
    content: Content,
    /// A text file is shown in a read-only editor: syntax colours, line numbers, wrapping, selection.
    editor: Option<Entity<EditorState>>,
    /// Language, lines and size, said once at the right of the path.
    facts: String,
    /// Where the file stands in git, once git has answered.
    state: Option<FileState>,
    shown: Shown,
    /// The diff being shown, when `shown` is not the file.
    diff: Option<Entity<DiffState>>,
}

pub struct FilesView {
    root: PathBuf,
    expanded: HashSet<PathBuf>,
    preview: Option<Preview>,
    git: Snapshot,
    /// The editors on this machine, looked up once.
    open_apps: Vec<vivianne_tools::open_apps::OpenApp>,
}

/// `512` as `512 B`, `2150` as `2.1 KB`.
fn size_said(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let kib = bytes as f64 / 1024.0;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{kib:.1} KB"),
        _ => format!("{:.1} MB", kib / 1024.0),
    }
}

fn facts(path: &Path, content: &Content) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let mut said = Vec::new();
    if let Some((_, called)) = name.as_deref().and_then(file_icons::language) {
        said.push(called.to_owned());
    }
    if let Content::Text(text) | Content::Markdown(text) = content {
        let lines = text.lines().count();
        said.push(format!(
            "{lines} {}",
            if lines == 1 { "line" } else { "lines" }
        ));
    }
    if let Ok(meta) = std::fs::metadata(path) {
        said.push(size_said(meta.len()));
    }
    said.join(" \u{b7} ")
}

/// A file's mark: its language's letters on a tint of its colour, or its picture where it has no language.
fn file_mark(name: &str) -> AnyElement {
    let look = file_icons::file(name);
    let Some((letters, _)) = file_icons::language(name) else {
        return div()
            .w(px(18.0))
            .flex_none()
            .flex()
            .justify_center()
            .child(
                Icon::empty()
                    .path(look.icon)
                    .size_4()
                    .text_color(color(look.color)),
            )
            .into_any_element();
    };
    let tint = gpui_kit::Rgba {
        a: 0.18,
        ..color(look.color)
    };
    div()
        .w(px(18.0))
        .h(px(15.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .bg(tint)
        .text_color(color(look.color))
        .font_family(theme::MONO)
        .font_weight(FontWeight::BOLD)
        .text_size(px(if letters.len() > 2 { 7.5 } else { 9.0 }))
        .child(letters)
        .into_any_element()
}

/// One step of depth: a hairline down the middle of its width, so a folder's contents are seen to be in it.
fn guide() -> Div {
    div().w(px(INDENT)).h_full().flex_none().child(
        div()
            .ml(px(INDENT / 2.0))
            .w(px(1.0))
            .h_full()
            .bg(color(theme::palette().hairline)),
    )
}

impl FilesView {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        // Git is asked when the page is first shown, not on the thread that makes it (R2.1).
        Self {
            root,
            expanded: HashSet::new(),
            preview: None,
            git: Snapshot::default(),
            open_apps: vivianne_tools::open_apps::list(),
        }
    }

    /// Reads git's marks again, and the open file's changes.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        changes::read_marks(self.root.clone(), cx, |view: &mut Self, git, cx| {
            view.git = git;
            cx.notify();
        });
        self.read_state(false, cx);
        cx.notify();
    }

    /// Asks git where the open file stands, off the UI thread (R2.1). A file just `opened` that has uncommitted
    /// changes opens on them.
    fn read_state(&self, opened: bool, cx: &mut Context<Self>) {
        let Some(path) = self.preview.as_ref().map(|p| p.path.clone()) else {
            return;
        };
        let asked = path.display().to_string();
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move { vivianne_tools::git::file::read(&asked).await },
            move |state, cx| {
                view.update(cx, |view, cx| {
                    // Another file may have been picked meanwhile.
                    if view.preview.as_ref().is_none_or(|p| p.path != path) {
                        return;
                    }
                    let shown = if opened && !state.uncommitted.is_empty() {
                        Shown::Changes
                    } else {
                        view.preview.as_ref().map_or(Shown::File, |p| p.shown)
                    };
                    if let Some(preview) = view.preview.as_mut() {
                        preview.state = Some(state);
                    }
                    view.show(shown, cx);
                })
                .ok();
            },
        );
    }

    /// Shows the file or one of its diffs; a diff with nothing in it falls back to the file.
    fn show(&mut self, shown: Shown, cx: &mut Context<Self>) {
        let Some(preview) = self.preview.as_mut() else {
            return;
        };
        preview.diff = preview
            .state
            .as_ref()
            .and_then(|state| changes::diff_of(state, shown, cx));
        preview.shown = if preview.diff.is_some() {
            shown
        } else {
            Shown::File
        };
        cx.notify();
    }

    fn open_row(
        &mut self,
        path: PathBuf,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_dir {
            if !self.expanded.remove(&path) {
                self.expanded.insert(path);
            }
            return;
        }
        self.open_file(path, window, cx);
    }

    fn open_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let content = files::classify(&path);
        let editor = match &content {
            Content::Text(text) => {
                // Syntect knows a language by its extension or, for `Dockerfile` and the like, its name.
                let language = path
                    .extension()
                    .or_else(|| path.file_name())
                    .map(|name| name.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let text = text.clone();
                let state = cx.new(|cx| {
                    EditorState::new(window, cx)
                        .language(language)
                        .line_number(true)
                        .soft_wrap(true)
                        .default_value(text)
                });
                state.update(cx, |state, cx| state.set_readonly(true, cx));
                Some(state)
            }
            _ => None,
        };
        let facts = facts(&path, &content);
        self.preview = Some(Preview {
            path,
            content,
            editor,
            facts,
            state: None,
            shown: Shown::File,
            diff: None,
        });
        self.read_state(true, cx);
        cx.notify();
    }

    fn tree_head(cx: &mut Context<Self>) -> Div {
        div()
            .h(px(HEAD))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .pl(px(14.0))
            .pr(px(8.0))
            .child(theme::label("Explorer"))
            .child(
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(
                        Button::new("files-collapse")
                            .ghost()
                            .xsmall()
                            .icon(Icon::empty().path("icons/list-collapse.svg"))
                            .tooltip("Close every folder")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.expanded.clear();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("files-refresh")
                            .ghost()
                            .xsmall()
                            .icon(Icon::empty().path("icons/refresh-cw.svg"))
                            .tooltip("Read the folder and git again")
                            .on_click(cx.listener(|view, _, _, cx| view.refresh(cx))),
                    ),
            )
    }

    fn tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        let marks = self.git.by_path();
        let picked = self.preview.as_ref().map(|preview| preview.path.clone());
        let rows = files::visible_rows(&self.root, &self.expanded);
        div()
            .id("files-tree")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col()
            .children(rows.into_iter().enumerate().map(|(index, row)| {
                let selected = picked.as_ref() == Some(&row.path);
                let mark = marks.get(&row.path).map(|kind| change_mark(*kind));
                let path = row.path.clone();
                let chevron = row.is_dir.then(|| {
                    Icon::new(if row.expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(px(12.0))
                    .text_color(color(p.ink_subtle))
                });
                let glyph = if row.is_dir {
                    let look = file_icons::folder(&row.name, row.expanded);
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(
                            Icon::empty()
                                .path(look.icon)
                                .size_4()
                                .text_color(color(p.ink_subtle)),
                        )
                        .into_any_element()
                } else {
                    file_mark(&row.name)
                };
                div()
                    .id(("file-row", index))
                    .h(px(ROW))
                    .flex_none()
                    .flex()
                    .items_center()
                    .pl(px(4.0))
                    .pr(px(6.0))
                    .rounded(px(theme::RADIUS_CONTROL))
                    .cursor_pointer()
                    .text_color(color(if selected { p.ink } else { p.ink_muted }))
                    .when(selected, |row| row.bg(color(p.surface_2)))
                    .hover(|style| style.bg(color(theme::palette().surface_2)))
                    .on_click(cx.listener(move |view, _event, window, cx| {
                        view.open_row(path.clone(), row.is_dir, window, cx);
                        cx.notify();
                    }))
                    .children((0..row.depth).map(|_| guide()))
                    .child(div().w(px(14.0)).flex_none().children(chevron))
                    .child(glyph)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pl(px(6.0))
                            .truncate()
                            .child(row.name),
                    )
                    .children(mark)
            }))
    }

    /// Where the file is, a folder at a time, with what it is and what can be done with it.
    fn file_head(&self, preview: &Preview, cx: &mut Context<Self>) -> Div {
        let p = theme::palette();
        let within = preview
            .path
            .strip_prefix(&self.root)
            .unwrap_or(&preview.path);
        let mut parts: Vec<String> = within
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect();
        let name = parts.pop().unwrap_or_default();
        let copy_path = preview.path.display().to_string();
        let open_path = copy_path.clone();
        let apps = self.open_apps.clone();
        let open_in = Button::new("open-in")
            .label("Open in")
            .ghost()
            .xsmall()
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(gpui_kit::Anchor::BottomRight, move |menu, _window, _cx| {
                apps.iter().fold(menu, |menu, app| {
                    let (id, path) = (app.id.clone(), open_path.clone());
                    menu.item(PopupMenuItem::new(app.label.clone()).on_click(
                        move |_event, _window, _app| {
                            // A launcher that fails to start has nowhere to say so here; the file simply does not open.
                            let _ = vivianne_tools::open_apps::open_in(&path, &id, None);
                        },
                    ))
                })
            });
        let copy = Button::new("copy-path")
            .icon(IconName::Copy)
            .ghost()
            .xsmall()
            .tooltip("Copy path")
            .on_click(cx.listener(move |_view, _event, _window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy_path.clone()));
            }));
        div()
            .h(px(HEAD))
            .flex_none()
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .border_b_1()
            .border_color(color(p.hairline))
            .child(file_mark(&name))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .children(parts.into_iter().flat_map(|part| {
                        [
                            div().text_color(color(p.ink_subtle)).child(part),
                            div().text_color(color(p.ink_subtle)).child("\u{203a}"),
                        ]
                    }))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name.clone())),
            )
            .children(preview.state.as_ref().map(changes::chip))
            .children(
                preview
                    .state
                    .as_ref()
                    .and_then(|state| changes::switch(state, preview.shown, Self::show, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(color(p.ink_subtle))
                    .child(preview.facts.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.0))
                    .child(open_in)
                    .child(copy),
            )
    }

    fn preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(preview) = &self.preview else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(
                    Icon::empty()
                        .path("icons/file-code.svg")
                        .size(px(32.0))
                        .text_color(color(theme::palette().ink_subtle)),
                )
                .child(muted("Pick a file to read it here."))
                .into_any_element();
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.file_head(preview, cx))
            .child(div().flex_1().min_h_0().child(preview_body(preview)))
            .into_any_element()
    }
}

/// The file itself, using the whole space under the bar: code with colours and line numbers, rendered markdown,
/// or the image.
fn preview_body(preview: &Preview) -> AnyElement {
    if let Some(diff) = &preview.diff {
        return div()
            .size_full()
            .child(Diff::new(diff).header_visible(false).size_full())
            .into_any_element();
    }
    let page = |id: &'static str| {
        div()
            .id(id)
            .size_full()
            .overflow_y_scroll()
            .px(px(20.0))
            .py(px(16.0))
    };
    match (&preview.content, &preview.editor) {
        (Content::Text(_), Some(editor)) =>
        // This is the component-layer editor: it is what installs the syntax highlighter.
        {
            div()
                .size_full()
                .child(
                    Editor::new(editor)
                        .appearance(false)
                        .readonly(true)
                        .h(gpui_kit::relative(1.0)),
                )
                .into_any_element()
        }
        (Content::Markdown(text), _) => page("preview-markdown")
            .child(
                TextView::markdown(
                    SharedString::from(format!("preview-{}", preview.path.display())),
                    text.clone(),
                )
                .selectable(true),
            )
            .into_any_element(),
        (Content::Image, _) => page("preview-image")
            .child(img(preview.path.clone()).max_w_full())
            .into_any_element(),
        (Content::Unavailable(why), _) => page("preview-note")
            .child(muted(why.clone()))
            .into_any_element(),
        (Content::Text(_), None) => page("preview-note")
            .child(muted("Nothing to show."))
            .into_any_element(),
    }
}

impl Render for FilesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .border_t_1()
            .border_color(color(theme::palette().hairline))
            .font_features(theme::tabular_figures())
            .text_size(px(theme::TEXT_SM))
            .child(
                div()
                    .w(px(TREE_WIDTH))
                    .flex_none()
                    .h_full()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(color(theme::palette().hairline))
                    .child(Self::tree_head(cx))
                    .child(self.tree(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .child(self.preview(cx)),
            )
    }
}

fn change_mark(kind: ChangeKind) -> impl IntoElement {
    let hex = match kind {
        ChangeKind::Added | ChangeKind::Untracked => theme::palette().success,
        ChangeKind::Deleted => theme::palette().danger,
        ChangeKind::Modified | ChangeKind::Renamed => theme::palette().accent_text,
    };
    div()
        .w(px(14.0))
        .flex_none()
        .text_size(px(11.0))
        .text_color(color(hex))
        .child(kind.letter())
}

#[cfg(test)]
mod tests {
    use super::size_said;

    #[test]
    fn a_size_reads_in_the_unit_that_suits_it() {
        assert_eq!(size_said(512), "512 B");
        assert_eq!(size_said(2150), "2.1 KB");
        assert_eq!(size_said(3 * 1_048_576), "3.0 MB");
    }
}
