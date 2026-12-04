//! The parts of the Memory page that change the store itself: its pages (named questions), tidying it now, and
//! erasing it.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Window, div, px};

use crate::backend;
use crate::memory_port::MemoryPort;
use crate::pages::memory::{load, record};
use crate::values::{MemoryPage, Shared, Values};
use crate::widgets::{confirm, keyed_input_with, muted};

/// The most pages a project keeps (the store refuses more).
const MAX_PAGES: usize = 12;
/// Counts removals, so the boxes below a removed page are made again instead of keeping its text.
const REVISION: &str = "memory-pages-revision";

/// The project's pages as boxes that can be changed, added and removed; Save appears once something changed.
pub fn pages_editor(values: &Shared, port: &Rc<dyn MemoryPort>, window: &mut Window, cx: &mut App) -> AnyElement {
    let (pages, dirty, revision) = {
        let v = values.borrow();
        let revision = v.key_drafts.get(REVISION).cloned().unwrap_or_default();
        (v.memory_pages.clone(), v.pages_dirty, revision)
    };
    let full = pages.len() >= MAX_PAGES;
    let rows: Vec<AnyElement> = pages
        .into_iter()
        .enumerate()
        .map(|(index, page)| page_row(values, index, page, &revision, window, cx))
        .collect();
    let (add, save, memory) = (values.clone(), values.clone(), port.clone());
    v_flex()
        .w_full()
        .gap_2()
        .children(rows)
        .child(
            h_flex()
                .gap_2()
                .when(!full, |row| {
                    row.child(marked("mem-page-add", Button::new("mem-page-add").outline().small().label("Add a page").on_click(
                        move |_, window, cx| {
                            {
                                let mut v = add.borrow_mut();
                                v.memory_pages.push(MemoryPage::default());
                                v.pages_dirty = true;
                            }
                            window.refresh();
                            cx.refresh_windows();
                        },
                    )))
                })
                .when(dirty, |row| {
                    row.child(marked("mem-pages-save", Button::new("mem-pages-save").primary().small().label("Save pages").on_click(
                        move |_, _, cx| save_pages(&save, &memory, cx),
                    )))
                }),
        )
        .into_any_element()
}

fn page_row(
    values: &Shared,
    index: usize,
    page: MemoryPage,
    revision: &str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let name = keyed_input_with(
        format!("mem-page-name-{revision}-{index}"),
        values,
        page.name,
        move |v, text| {
            if let Some(page) = v.memory_pages.get_mut(index) {
                page.name = text;
                v.pages_dirty = true;
            }
        },
        "Name",
        window,
        cx,
    );
    let question = keyed_input_with(
        format!("mem-page-question-{revision}-{index}"),
        values,
        page.question,
        move |v, text| {
            if let Some(page) = v.memory_pages.get_mut(index) {
                page.question = text;
                v.pages_dirty = true;
            }
        },
        "The question this page answers",
        window,
        cx,
    );
    let values = values.clone();
    let selector = format!("mem-page-remove-{index}");
    let remove = Button::new(selector.clone())
        .ghost()
        .small()
        .icon(IconName::Close)
        .tooltip("Remove page")
        .on_click(move |_, window, cx| {
            {
                let mut v = values.borrow_mut();
                if index < v.memory_pages.len() {
                    v.memory_pages.remove(index);
                    v.pages_dirty = true;
                    remake_boxes(&mut v);
                }
            }
            window.refresh();
            cx.refresh_windows();
        });
    h_flex()
        .w_full()
        .gap_2()
        .child(div().w(px(160.0)).flex_none().child(name))
        .child(div().flex_1().min_w_0().child(question))
        .child(div().debug_selector(move || selector.clone()).flex_none().child(remove))
        .into_any_element()
}

/// A wrapper the tests can find and click.
fn marked(selector: &'static str, child: impl IntoElement) -> impl IntoElement {
    div().debug_selector(move || selector.to_owned()).flex_none().child(child)
}

fn remake_boxes(v: &mut Values) {
    let next = v.key_drafts.get(REVISION).and_then(|r| r.parse::<u32>().ok()).unwrap_or(0) + 1;
    v.key_drafts.insert(REVISION.to_owned(), next.to_string());
}

/// Sends the pages to the store. A row with nothing in it is dropped; a half-filled one is sent, and the store says
/// what is missing.
fn save_pages(values: &Shared, port: &Rc<dyn MemoryPort>, cx: &mut App) {
    let pages: Vec<MemoryPage> = values
        .borrow()
        .memory_pages
        .iter()
        .filter(|p| !p.name.trim().is_empty() || !p.question.trim().is_empty())
        .cloned()
        .collect();
    let done = values.clone();
    backend::run(cx, port.save_pages(pages), move |result, cx| {
        if let Ok(saved) = &result {
            let mut v = done.borrow_mut();
            v.memory_pages = saved.clone();
            v.pages_dirty = false;
            remake_boxes(&mut v);
        }
        record(&done, &result.map(|_| ()));
        cx.refresh_windows();
    });
}

/// Tidy up now, and erase everything.
pub fn upkeep_row(values: &Shared, port: &Rc<dyn MemoryPort>) -> AnyElement {
    let note = values.borrow().tidy_note.clone().unwrap_or_else(|| {
        "Tidying runs by itself when the app has been idle for a while: it merges duplicates and sets aside what has \
         not been used for months."
            .to_owned()
    });
    let (tidy, tidy_port) = (values.clone(), port.clone());
    let (purge, purge_port) = (values.clone(), port.clone());
    v_flex()
        .w_full()
        .gap_2()
        .child(div().w_full().min_w_0().child(muted(note)))
        .child(
            h_flex()
                .gap_2()
                .child(marked("mem-tidy", Button::new("mem-tidy").outline().small().label("Tidy up now").on_click(
                    move |_, window, cx| {
                        tidy_up(&tidy, &tidy_port, cx);
                        window.refresh();
                    },
                )))
                .child(marked("mem-purge", Button::new("mem-purge").danger().small().label("Erase memory").on_click(
                    move |_, window, cx| {
                        let (values, port) = (purge.clone(), purge_port.clone());
                        confirm(
                            window,
                            cx,
                            "Erase this project's memory?",
                            "Everything it remembers about this project is deleted. This cannot be undone.",
                            "Erase memory",
                            true,
                            move |_, cx| erase(&values, &port, cx),
                        );
                    },
                ))),
        )
        .into_any_element()
}

fn tidy_up(values: &Shared, port: &Rc<dyn MemoryPort>, cx: &mut App) {
    values.borrow_mut().tidy_note = Some("Tidying…".to_owned());
    cx.refresh_windows();
    let (done, memory) = (values.clone(), port.clone());
    backend::run(cx, port.tidy_now(), move |result, cx| {
        done.borrow_mut().tidy_note = Some(match result {
            Ok(what) => what,
            Err(why) => format!("Could not tidy up: {why}"),
        });
        load(&done, &Some(memory), cx);
        cx.refresh_windows();
    });
}

/// Erases the project's memory; the person has already said yes.
pub fn erase(values: &Shared, port: &Rc<dyn MemoryPort>, cx: &mut App) {
    let (done, memory) = (values.clone(), port.clone());
    backend::run(cx, port.purge(), move |result, cx| {
        if result.is_ok() {
            let mut v = done.borrow_mut();
            v.mem_results.clear();
            v.mem_searched = false;
            v.pages_dirty = false;
            v.tidy_note = Some("Erased.".to_owned());
            remake_boxes(&mut v);
        }
        record(&done, &result);
        load(&done, &Some(memory), cx);
        cx.refresh_windows();
    });
}

#[cfg(test)]
#[path = "memory_upkeep_tests.rs"]
mod tests;
