//! Memory: what Vivianne remembers, how it is kept, and how it is searched. The controls show what the project's store
//! holds when the dialog opens, and a change is written to the store (see `memory_port`).

use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::IconName;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{App, Styled, div};

use crate::backend;
use crate::memory_embedder::{describe_test, embedder_value, write_engine};
use crate::memory_port::{HindsightSettings, MemoryFacts, MemoryPort, Port, hindsight_key_change};
use crate::pages::memory_upkeep::{pages_editor, upkeep_row};
use crate::values::{Shared, Values};
use crate::widgets::{
    btn, error_text, field_dropdown, field_input, keyed_input, keyed_secret, muted, note, stat,
    strong,
};

const EMBEDDERS: [(&str, &str); 2] = [("local", "On this computer"), ("cloud", "A cloud provider")];

pub fn page(values: &Shared, port: &Port) -> SettingPage {
    let page = SettingPage::new("Memory")
        .icon(IconName::BookOpen)
        .description("What Vivianne keeps between conversations.")
        .group(error_group(values));
    match port {
        Some(memory) => page
            .group(behavior_group(values, memory))
            .group(stats_group(values))
            .group(pages_group(values, memory))
            .group(search_group(values, memory))
            .group(embedder_group(values))
            .group(hindsight_group(values, memory))
            .group(upkeep_group(values, memory)),
        None => page.group(SettingGroup::new().item(note(
            "Open a project to see and change what it remembers. Hindsight is set per project too.",
        ))),
    }
}

/// The last change or load that failed, in words; empty when the last one worked.
fn error_group(values: &Shared) -> SettingGroup {
    let values = values.clone();
    SettingGroup::new().item(SettingItem::render(move |_options, _window, _cx| {
        let shown = values.borrow().mem_error.clone();
        match shown {
            Some(why) => error_text(why).into_any_element(),
            None => div().into_any_element(),
        }
    }))
}

/// Records the answer of a store call: a failure is shown on the page, a success clears it.
pub fn record<T>(values: &Shared, result: &Result<T, String>) {
    values.borrow_mut().mem_error = result.as_ref().err().cloned();
}

/// A switch bound to a bool in `Values`. A change is also passed to `on_change`, which writes it to the store.
fn switch(
    values: &Shared,
    get: fn(&Values) -> bool,
    set: fn(&mut Values, bool),
    on_change: impl Fn(bool, &Shared, &mut App) + 'static,
) -> SettingField<bool> {
    let (read, write) = (values.clone(), values.clone());
    SettingField::switch(
        move |_| get(&read.borrow()),
        move |on, cx| {
            set(&mut write.borrow_mut(), on);
            cx.refresh_windows();
            on_change(on, &write, cx);
        },
    )
}

/// A switch whose change is written with a call into the memory store.
fn stored_switch(
    values: &Shared,
    memory: &Rc<dyn MemoryPort>,
    get: fn(&Values) -> bool,
    set: fn(&mut Values, bool),
    save: fn(&dyn MemoryPort, bool) -> crate::memory_port::Work<()>,
) -> SettingField<bool> {
    let memory = memory.clone();
    switch(values, get, set, move |on, values, cx| {
        let done = values.clone();
        backend::run(cx, save(memory.as_ref(), on), move |result, cx| {
            record(&done, &result);
            cx.refresh_windows();
        });
    })
}

fn behavior_group(values: &Shared, memory: &Rc<dyn MemoryPort>) -> SettingGroup {
    SettingGroup::new().items([
        SettingItem::new(
            "Remember across sessions",
            stored_switch(
                values,
                memory,
                |v| v.remember_across_sessions,
                |v, on| v.remember_across_sessions = on,
                |m, on| m.set_remember(on),
            ),
        )
        .description("Carry what it learned into the next conversation."),
        SettingItem::new(
            "Tidy up automatically",
            stored_switch(
                values,
                memory,
                |v| v.auto_consolidate,
                |v, on| v.auto_consolidate = on,
                |m, on| m.set_tidy(on),
            ),
        )
        .description("Merge duplicates and drop what no longer matters while you are away."),
        SettingItem::new(
            "Pick up facts as we go",
            stored_switch(
                values,
                memory,
                |v| v.auto_extract,
                |v, on| v.auto_extract = on,
                |m, on| m.set_extract(on),
            ),
        )
        .description("Save lasting facts from a conversation without being asked."),
        SettingItem::new(
            "Never keep secrets",
            stored_switch(
                values,
                memory,
                |v| v.refuse_secrets,
                |v, on| v.refuse_secrets = on,
                |m, on| m.set_refuse_secrets(on),
            ),
        )
        .description("Refuse to store keys, passwords and card numbers."),
    ])
}

fn stats_group(values: &Shared) -> SettingGroup {
    let values = values.clone();
    SettingGroup::new().item(SettingItem::render(move |_options, _window, _cx| {
        let v = values.borrow();
        h_flex()
            .gap_8()
            .child(stat(v.memory_entries.to_string(), "Entries"))
            .child(stat(v.memory_tokens.to_string(), "Tokens"))
            .child(stat(format!("{:.2} MB", v.memory_mb), "Text size"))
            .into_any_element()
    }))
}

fn pages_group(values: &Shared, memory: &Rc<dyn MemoryPort>) -> SettingGroup {
    let (values, memory) = (values.clone(), memory.clone());
    SettingGroup::new()
        .title("Memory pages")
        .item(note(
            "Each page answers one question from what has been remembered, and is kept up to date while the app is idle.",
        ))
        .item(SettingItem::render(move |_options, window, cx| {
            pages_editor(&values, &memory, window, cx)
        }))
}

fn upkeep_group(values: &Shared, memory: &Rc<dyn MemoryPort>) -> SettingGroup {
    let (values, memory) = (values.clone(), memory.clone());
    SettingGroup::new()
        .title("Upkeep")
        .item(SettingItem::render(move |_options, _window, _cx| upkeep_row(&values, &memory)))
}

fn search_group(values: &Shared, memory: &Rc<dyn MemoryPort>) -> SettingGroup {
    let values = values.clone();
    let memory = memory.clone();
    SettingGroup::new()
        .title("Search memory")
        .item(SettingItem::render(move |_options, window, cx| {
            let input = keyed_input(
                "mem-query",
                &values,
                |v| v.mem_query.clone(),
                |v, x| v.mem_query = x,
                "Search what it remembers",
                window,
                cx,
            );
            let (searched, hits) = {
                let v = values.borrow();
                (v.mem_searched, v.mem_results.clone())
            };
            let rows: Vec<gpui_kit::AnyElement> = if searched && hits.is_empty() {
                vec![muted("No matches").into_any_element()]
            } else {
                hits.into_iter()
                    .map(|h| {
                        div()
                            .flex()
                            .flex_col()
                            .child(strong(h.text))
                            .child(muted(h.date))
                            .into_any_element()
                    })
                    .collect()
            };
            let search_values = values.clone();
            let search_memory = memory.clone();
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(input)
                .child(btn("mem-search", "Search", move |_, _, cx| {
                    let query = search_values.borrow().mem_query.trim().to_owned();
                    if query.is_empty() {
                        return;
                    }
                    let done = search_values.clone();
                    backend::run(cx, search_memory.search(query), move |result, cx| {
                        {
                            let mut v = done.borrow_mut();
                            match &result {
                                Ok(hits) => {
                                    v.mem_results = hits.clone();
                                    v.mem_searched = true;
                                }
                                Err(_) => {}
                            }
                        }
                        record(&done, &result.map(|_| ()));
                        cx.refresh_windows();
                    });
                }))
                .children(rows)
                .into_any_element()
        }))
}

fn embedder_group(values: &Shared) -> SettingGroup {
    let test = values.clone();
    SettingGroup::new()
        .title("Search engine")
        .description("Turns memories into numbers so they can be found by meaning.")
        .item(SettingItem::new(
            "Prefer",
            field_dropdown(
                values,
                &EMBEDDERS,
                |v| v.cloud_prefer.clone(),
                |v, x| v.cloud_prefer = x,
            ),
        ))
        .item(SettingItem::new(
            "Cloud provider",
            field_input(
                values,
                |v| v.cloud_provider.clone(),
                |v, x| v.cloud_provider = x,
            ),
        ))
        .item(SettingItem::new(
            "Cloud model",
            field_input(values, |v| v.cloud_model.clone(), |v, x| v.cloud_model = x),
        ))
        .item(SettingItem::render(move |_options, _window, _cx| {
            let result = test.borrow().cloud_test.clone();
            let values = test.clone();
            let save = test.clone();
            h_flex()
                .gap_3()
                .items_center()
                .child(btn("embedder-save", "Save engine", move |_, _, cx| {
                    save_engine(&save, cx);
                }))
                .child(btn("embedder-test", "Test it", move |_, _, cx| {
                    let Some(events) = backend::get().map(|b| b.events.clone()) else {
                        values.borrow_mut().cloud_test =
                            Some("The services are not running yet.".to_owned());
                        return;
                    };
                    let done = values.clone();
                    backend::run(
                        cx,
                        async move { vivianne_ai::ai::embedding::test_embedder(events).await },
                        move |result, cx| {
                            done.borrow_mut().cloud_test = Some(match result {
                                Ok(report) => describe_test(&report),
                                Err(why) => why,
                            });
                            cx.refresh_windows();
                        },
                    );
                }))
                .children(result.map(muted))
                .into_any_element()
        }))
}

/// Writes the cloud engine the page holds and tells the memory store to use it. What is wrong with it, or that it was
/// saved, is said beside the button.
fn save_engine(values: &Shared, cx: &mut App) {
    let value = {
        let v = values.borrow();
        embedder_value(&v.cloud_prefer, &v.cloud_provider, &v.cloud_model)
    };
    let value = match value {
        Ok(value) => value,
        Err(why) => {
            values.borrow_mut().cloud_test = Some(why);
            cx.refresh_windows();
            return;
        }
    };
    let done = values.clone();
    let events = backend::get().map(|b| b.events.clone());
    backend::run(
        cx,
        async move {
            vivianne_ai::host::update_settings(move |s| write_engine(s, value)).await?;
            let model = vivianne_ai::ai::embedding::embedder_refresh().await?;
            if let Some(events) = events {
                vivianne_ai::host::reembed_everywhere(&events);
            }
            Ok::<_, String>(model)
        },
        move |result, cx| {
            done.borrow_mut().cloud_test = Some(match result {
                Ok(model) => format!("Saved. Memory is searched with {model}."),
                Err(why) => format!("The engine was not saved: {why}"),
            });
            cx.refresh_windows();
        },
    );
}

fn hindsight_group(values: &Shared, memory: &Rc<dyn MemoryPort>) -> SettingGroup {
    let on_values = values.clone();
    let on_memory = memory.clone();
    let send_values = values.clone();
    let send_memory = memory.clone();
    let key_values = values.clone();
    let save_values = values.clone();
    let save_memory = memory.clone();
    let test_values = values.clone();
    let test_memory = memory.clone();
    SettingGroup::new()
        .title("Hindsight")
        .description("An outside memory service to use alongside this one.")
        .items([
            SettingItem::new(
                "Use Hindsight",
                switch(
                    values,
                    |v| v.hindsight_on,
                    |v, on| v.hindsight_on = on,
                    move |_on, _values, cx| {
                        let settings = hindsight_settings(&on_values.borrow());
                        save_hindsight_now(&on_values, &on_memory, settings, None, cx);
                    },
                ),
            ),
            SettingItem::new(
                "Address",
                field_input(values, |v| v.hs_address.clone(), |v, x| v.hs_address = x),
            ),
            SettingItem::new(
                "Bank",
                field_input(values, |v| v.hs_bank.clone(), |v, x| v.hs_bank = x),
            ),
            SettingItem::render(move |_options, window, cx| {
                let saved = key_values.borrow().hs_has_key;
                let input = keyed_secret(
                    "hs-key",
                    &key_values,
                    |v| v.hs_key.clone(),
                    |v, x| v.hs_key = x,
                    "Paste a key to replace the saved one",
                    window,
                    cx,
                );
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(div().flex_1().child(input))
                    .children(saved.then(|| muted("A key is saved")))
                    .into_any_element()
            }),
            SettingItem::new(
                "Send new memories",
                switch(
                    values,
                    |v| v.hs_send,
                    |v, on| v.hs_send = on,
                    move |_on, _values, cx| {
                        let settings = hindsight_settings(&send_values.borrow());
                        save_hindsight_now(&send_values, &send_memory, settings, None, cx);
                    },
                ),
            ),
            SettingItem::render(move |_options, _window, _cx| {
                let shown = test_values.borrow().hs_test.clone();
                let save = save_values.clone();
                let save_memory = save_memory.clone();
                let test_values = test_values.clone();
                let test_memory = test_memory.clone();
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(btn("hindsight-save", "Save connection", move |_, _, cx| {
                        let (settings, key) = {
                            let v = save.borrow();
                            (hindsight_settings(&v), hindsight_key_change(&v.hs_key))
                        };
                        let done = save.clone();
                        backend::run(
                            cx,
                            save_memory.save_hindsight(settings, key),
                            move |result, cx| {
                                if let Ok(saved) = &result {
                                    let mut v = done.borrow_mut();
                                    v.hs_has_key = saved.has_key;
                                    v.hs_key = String::new();
                                }
                                record(&done, &result.map(|_| ()));
                                cx.refresh_windows();
                            },
                        );
                    }))
                    .child(btn("hindsight-test", "Test it", move |_, _, cx| {
                        let settings = hindsight_settings(&test_values.borrow());
                        let done = test_values.clone();
                        backend::run(cx, test_memory.test_hindsight(settings), move |result, cx| {
                            done.borrow_mut().hs_test = Some(match result {
                                Ok(answer) => answer,
                                Err(why) => why,
                            });
                            cx.refresh_windows();
                        });
                    }))
                    .children(shown.map(muted))
                    .into_any_element()
            }),
        ])
}

/// Saves the Hindsight connection the page holds now, with `key` as the key change (see `hindsight_key_change`).
fn save_hindsight_now(
    values: &Shared,
    memory: &Rc<dyn MemoryPort>,
    settings: HindsightSettings,
    key: Option<String>,
    cx: &mut App,
) {
    let done = values.clone();
    backend::run(cx, memory.save_hindsight(settings, key), move |result, cx| {
        if let Ok(saved) = &result {
            done.borrow_mut().hs_has_key = saved.has_key;
        }
        record(&done, &result.map(|_| ()));
        cx.refresh_windows();
    });
}

/// The Hindsight connection as the page holds it now.
pub fn hindsight_settings(v: &Values) -> HindsightSettings {
    HindsightSettings {
        enabled: v.hindsight_on,
        url: v.hs_address.clone(),
        bank: v.hs_bank.clone(),
        retain: v.hs_send,
        has_key: v.hs_has_key,
    }
}

/// Reads what the store holds into the page. Called once, when the dialog opens; the page shows defaults until the
/// answers arrive.
pub fn load(values: &Shared, port: &Port, cx: &mut App) {
    let Some(memory) = port.clone() else { return };
    let done = values.clone();
    backend::run(cx, memory.facts(), move |result, cx| {
        if let Ok(facts) = &result {
            apply_facts(&mut done.borrow_mut(), facts);
        }
        record(&done, &result.map(|_| ()));
        cx.refresh_windows();
    });
    let done = values.clone();
    backend::run(cx, memory.hindsight(), move |result, cx| {
        if let Ok(saved) = &result {
            let mut v = done.borrow_mut();
            v.hindsight_on = saved.enabled;
            v.hs_address = saved.url.clone();
            v.hs_bank = saved.bank.clone();
            v.hs_send = saved.retain;
            v.hs_has_key = saved.has_key;
        }
        record(&done, &result.map(|_| ()));
        cx.refresh_windows();
    });
}

fn apply_facts(v: &mut Values, facts: &MemoryFacts) {
    v.remember_across_sessions = facts.remember;
    v.auto_consolidate = facts.tidy;
    v.auto_extract = facts.extract;
    v.refuse_secrets = facts.refuse_secrets;
    v.memory_entries = facts.entries;
    v.memory_tokens = facts.tokens;
    v.memory_mb = facts.megabytes;
    v.memory_pages = facts.pages.clone();
}
