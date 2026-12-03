//! Issue trackers other than the code host: Linear, by a personal API key. The key is for this computer, not for one
//! project.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::setting::{SettingGroup, SettingItem};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window, div, px};
use vivianne_tools::connections::linear;

use crate::widgets::{error_text, muted, strong};

#[derive(Default)]
struct Account {
    read: bool,
    name: Option<String>,
    busy: bool,
    problem: Option<String>,
}

fn account(window: &mut Window, cx: &mut App) -> Entity<Account> {
    window.use_keyed_state("sc-linear", cx, |_, cx| {
        let me = cx.entity().downgrade();
        crate::backend::run(cx, linear::account(), move |name, cx| {
            let _ = me.update(cx, |account: &mut Account, cx| {
                account.read = true;
                account.name = name;
                cx.notify();
            });
        });
        Account::default()
    })
}

fn connect(account: &Entity<Account>, key: String, cx: &mut App) {
    account.update(cx, |a, cx: &mut Context<Account>| {
        a.busy = true;
        a.problem = None;
        let me = cx.entity().downgrade();
        crate::backend::run(cx, linear::connect(key), move |made, cx| {
            let _ = me.update(cx, |a, cx| {
                a.busy = false;
                match made {
                    Ok(name) => a.name = Some(name),
                    Err(why) => a.problem = Some(why),
                }
                cx.notify();
            });
        });
        cx.notify();
    });
}

fn disconnect(account: &Entity<Account>, cx: &mut App) {
    account.update(cx, |_, cx: &mut Context<Account>| {
        let me = cx.entity().downgrade();
        crate::backend::run(cx, linear::disconnect(), move |(), cx| {
            let _ = me.update(cx, |a, cx| {
                a.name = None;
                cx.notify();
            });
        });
    });
}

pub(super) fn group() -> SettingGroup {
    SettingGroup::new().title("Issue trackers").description("For this computer, not per project.").item(SettingItem::render(|_, window, cx| {
        let account = account(window, cx);
        let key = window.use_keyed_state("sc-linear-key", cx, |window, cx| InputState::new(window, cx).placeholder("Linear personal API key").masked(true));
        let now = account.read(cx);
        let (read, name, busy, problem) = (now.read, now.name.clone(), now.busy, now.problem.clone());
        let column = div().w_full().flex().flex_col().gap(px(6.0)).child(strong("Linear"));
        if !read {
            return column.child(muted("Looking\u{2026}"));
        }
        let column = match name {
            Some(name) => {
                let me = account.clone();
                column
                    .child(muted(format!("Connected as {name}. The Issues page can list the issues assigned to you.")))
                    .child(div().flex().child(Button::new("sc-linear-off").outline().small().label("Disconnect").on_click(move |_, _, cx| disconnect(&me, cx))))
            }
            None => {
                let me = account.clone();
                let typed = key.clone();
                column.child(muted("Not connected. Add a personal API key to list your issues.")).child(
                    div().flex().items_center().gap(px(8.0)).child(div().flex_1().min_w_0().child(Input::new(&key).mask_toggle())).child(
                        Button::new("sc-linear-on").primary().small().label(if busy { "Checking\u{2026}" } else { "Connect" }).on_click(move |_, window, cx| {
                            let value = typed.read(cx).value().to_string();
                            if value.trim().is_empty() {
                                return;
                            }
                            typed.update(cx, |input, cx| input.set_value("", window, cx));
                            connect(&me, value, cx);
                        }),
                    ),
                )
            }
        };
        column.when_some(problem, |column, why| column.child(error_text(why)))
    }))
}
