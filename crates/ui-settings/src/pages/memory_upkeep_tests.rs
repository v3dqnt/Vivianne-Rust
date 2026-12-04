//! The memory pages' editor and the upkeep buttons drawn in a test window, over a port that records what it is asked.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::{erase, pages_editor, upkeep_row};
use crate::memory_port::{HindsightSettings, MemoryFacts, MemoryPort, Work};
use crate::values::{MemoryHit, MemoryPage, Shared, Values};

#[derive(Default)]
struct Fake {
    saved: RefCell<Vec<Vec<MemoryPage>>>,
    tidied: RefCell<u32>,
    purged: RefCell<u32>,
}

fn never<T: Send + 'static>() -> Work<T> {
    Box::pin(async { Err("not in this test".to_owned()) })
}

impl MemoryPort for Fake {
    fn facts(&self) -> Work<MemoryFacts> {
        never()
    }
    fn set_remember(&self, _: bool) -> Work<()> {
        never()
    }
    fn set_tidy(&self, _: bool) -> Work<()> {
        never()
    }
    fn set_extract(&self, _: bool) -> Work<()> {
        never()
    }
    fn set_refuse_secrets(&self, _: bool) -> Work<()> {
        never()
    }
    fn search(&self, _: String) -> Work<Vec<MemoryHit>> {
        never()
    }
    fn hindsight(&self) -> Work<HindsightSettings> {
        never()
    }
    fn save_hindsight(&self, _: HindsightSettings, _: Option<String>) -> Work<HindsightSettings> {
        never()
    }
    fn test_hindsight(&self, _: HindsightSettings) -> Work<String> {
        never()
    }
    fn save_pages(&self, pages: Vec<MemoryPage>) -> Work<Vec<MemoryPage>> {
        self.saved.borrow_mut().push(pages);
        never()
    }
    fn tidy_now(&self) -> Work<String> {
        *self.tidied.borrow_mut() += 1;
        never()
    }
    fn purge(&self) -> Work<()> {
        *self.purged.borrow_mut() += 1;
        never()
    }
}

struct Rows {
    values: Shared,
    port: Rc<dyn MemoryPort>,
}

impl Render for Rows {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(760.0))
            .child(pages_editor(&self.values, &self.port, window, cx))
            .child(upkeep_row(&self.values, &self.port))
    }
}

fn page(name: &str, question: &str) -> MemoryPage {
    MemoryPage {
        name: name.to_owned(),
        question: question.to_owned(),
    }
}

fn open<'a>(cx: &'a mut TestAppContext, pages: Vec<MemoryPage>) -> (Shared, Rc<Fake>, &'a mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values.borrow_mut().memory_pages = pages;
    let fake = Rc::new(Fake::default());
    let (held, port) = (values.clone(), fake.clone() as Rc<dyn MemoryPort>);
    let (_view, cx) = cx.add_window_view(|_, _| Rows { values: held, port });
    cx.run_until_parked();
    (values, fake, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn removing_a_page_and_saving_sends_what_is_left(cx: &mut TestAppContext) {
    let (_values, fake, cx) = open(cx, vec![page("Stack", "Which tools?"), page("Release", "How?")]);
    click(cx, "mem-page-remove-0");
    click(cx, "mem-pages-save");
    assert_eq!(*fake.saved.borrow(), vec![vec![page("Release", "How?")]]);
}

#[gpui::test]
fn a_page_added_and_left_blank_is_not_sent(cx: &mut TestAppContext) {
    let (values, fake, cx) = open(cx, vec![page("Stack", "Which tools?")]);
    click(cx, "mem-page-add");
    assert_eq!(values.borrow().memory_pages.len(), 2);
    click(cx, "mem-pages-save");
    assert_eq!(*fake.saved.borrow(), vec![vec![page("Stack", "Which tools?")]]);
}

#[gpui::test]
fn there_is_nothing_to_save_until_something_changes(cx: &mut TestAppContext) {
    let (_values, _fake, cx) = open(cx, vec![page("Stack", "Which tools?")]);
    assert!(cx.debug_bounds("mem-pages-save").is_none());
}

#[gpui::test]
fn tidy_up_now_asks_the_store_and_says_it_is_working(cx: &mut TestAppContext) {
    let (values, fake, cx) = open(cx, Vec::new());
    click(cx, "mem-tidy");
    assert_eq!(*fake.tidied.borrow(), 1);
    assert_eq!(values.borrow().tidy_note.as_deref(), Some("Tidying…"));
}

#[gpui::test]
fn erasing_waits_for_the_answer(cx: &mut TestAppContext) {
    let (_values, fake, cx) = open(cx, Vec::new());
    assert!(cx.debug_bounds("mem-purge").is_some());
    assert_eq!(*fake.purged.borrow(), 0);
    let port = fake.clone() as Rc<dyn MemoryPort>;
    cx.update(|_, app| erase(&Shared::default(), &port, app));
    assert_eq!(*fake.purged.borrow(), 1);
}
