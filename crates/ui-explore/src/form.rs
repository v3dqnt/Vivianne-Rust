//! Making a project and editing its details. Only a name is needed; the link name is made from it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window, div, px};
use vivianne_projects::About;
use vivianne_projects::about::CATEGORIES;
use vivianne_projects::model::{JoinPolicy, ProjectId, Visibility};
use vivianne_projects::wire::{Create, EditListing, Listing};

use super::ExploreView;
use super::detail::joining;
use super::ui::{card, field, muted, title};

/// A link name from what the project is called: lower-case words joined by hyphens, 3 to 48 long.
pub fn slug_of(name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let mut slug: String = words.join("-").chars().take(48).collect();
    slug = slug.trim_matches('-').to_owned();
    if slug.len() < 3 {
        format!("project-{slug}")
            .trim_matches('-')
            .clone_into(&mut slug);
    }
    slug
}

/// Tags as typed: separated by commas or spaces, lower-cased, without repeats.
pub fn tags_of(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split([',', ' ']).map(|t| t.trim().to_lowercase()) {
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

pub struct Form {
    /// The project being edited and the revision it was read at; `None` makes a new one.
    editing: Option<(ProjectId, u64)>,
    name: Entity<InputState>,
    summary: Entity<InputState>,
    description: Entity<TextareaState>,
    guidance: Entity<TextareaState>,
    tags: Entity<InputState>,
    category: String,
    join_policy: JoinPolicy,
    /// One key per form, so pressing Create twice makes one project.
    key: String,
}

fn line(
    text: &str,
    hint: &'static str,
    window: &mut Window,
    cx: &mut Context<ExploreView>,
) -> Entity<InputState> {
    let text = text.to_owned();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint)
            .default_value(text)
    })
}

fn area(text: &str, window: &mut Window, cx: &mut Context<ExploreView>) -> Entity<TextareaState> {
    let text = text.to_owned();
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(2, 8)
            .default_value(text)
    })
}

impl Form {
    fn new(
        from: Option<(&Listing, u64)>,
        window: &mut Window,
        cx: &mut Context<ExploreView>,
    ) -> Self {
        let empty = About::default();
        let (name, summary, about) =
            from.map_or(("", "", &empty), |(l, _)| (&l.name, &l.summary, &l.about));
        Self {
            editing: from.map(|(l, revision)| (l.id.clone(), revision)),
            name: line(name, "Name", window, cx),
            summary: line(summary, "One line on what it is", window, cx),
            description: area(&about.description, window, cx),
            guidance: area(&about.guidance, window, cx),
            tags: line(&about.tags.join(", "), "Tags, like: rust, cli", window, cx),
            category: about.category.clone(),
            join_policy: from.map_or(JoinPolicy::Approval, |(l, _)| l.join_policy),
            key: uuid::Uuid::new_v4().to_string(),
        }
    }

    #[cfg(test)]
    pub fn type_name(&self, name: &str, window: &mut Window, cx: &mut gpui_kit::App) {
        let name = name.to_owned();
        self.name
            .update(cx, |input, cx| input.set_value(name, window, cx));
    }

    fn about(&self, cx: &gpui_kit::App) -> About {
        About {
            description: self.description.read(cx).value().to_string(),
            category: self.category.clone(),
            tags: tags_of(&self.tags.read(cx).value()),
            guidance: self.guidance.read(cx).value().to_string(),
        }
    }
}

impl ExploreView {
    pub(super) fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_messages();
        self.open = None;
        self.form = Some(Form::new(None, window, cx));
        cx.notify();
    }

    pub(super) fn edit_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((listing, revision)) = self
            .open
            .as_ref()
            .and_then(|o| Some((o.listing.clone(), o.record.as_ref()?.revision)))
        else {
            return;
        };
        self.clear_messages();
        self.form = Some(Form::new(Some((&listing, revision)), window, cx));
        cx.notify();
    }

    /// Creates or saves. What the service refuses is said, and the form keeps what was typed.
    pub(super) fn submit(&mut self, cx: &mut Context<Self>) {
        let (Some(service), Some(form)) = (self.service.clone(), self.form.as_ref()) else {
            return;
        };
        let name = form.name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            self.problem = Some("Give the project a name.".to_owned());
            cx.notify();
            return;
        }
        let summary = form.summary.read(cx).value().trim().to_owned();
        let about = form.about(cx);
        let editing = form.editing.clone();
        let new = Create {
            slug: slug_of(&name),
            name: name.clone(),
            summary: summary.clone(),
            // A new project is yours alone until you publish it.
            visibility: Visibility::Private,
            join_policy: form.join_policy,
            about: about.clone(),
        };
        let key = form.key.clone();
        self.clear_messages();
        self.run(
            async move {
                match editing {
                    Some((id, revision)) => {
                        let edit = EditListing {
                            revision,
                            name,
                            summary,
                            about,
                        };
                        service
                            .edit_listing(&id, &edit)
                            .await
                            .map(|p| (p, "Saved."))
                    }
                    None => service
                        .create(&new, &key)
                        .await
                        .map(|p| (p, "Created. Publish it when you're ready.")),
                }
            },
            |view, result, cx| match result {
                Ok((project, said)) => {
                    view.show(Listing::from(&project), cx);
                    view.notice = Some(said.to_owned());
                    view.load_mine(cx);
                }
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    pub(super) fn form_page(form: &Form, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editing = form.editing.is_some();
        let categories =
            std::iter::once("")
                .chain(CATEGORIES)
                .enumerate()
                .map(|(index, category)| {
                    Button::new(("form-category", index))
                        .ghost()
                        .xsmall()
                        .label(if category.is_empty() {
                            "none"
                        } else {
                            category
                        })
                        .selected(form.category == category)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if let Some(form) = view.form.as_mut() {
                                category.clone_into(&mut form.category);
                            }
                            cx.notify();
                        }))
                });
        let policies = [
            JoinPolicy::Approval,
            JoinPolicy::Open,
            JoinPolicy::InviteOnly,
            JoinPolicy::Closed,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, policy)| {
            Button::new(("form-policy", index))
                .ghost()
                .xsmall()
                .label(match policy {
                    JoinPolicy::Approval => "ask first",
                    JoinPolicy::Open => "anyone",
                    JoinPolicy::InviteOnly => "invite only",
                    JoinPolicy::Closed => "closed",
                })
                .selected(form.join_policy == policy)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(form) = view.form.as_mut() {
                        form.join_policy = policy;
                    }
                    cx.notify();
                }))
        });
        card()
            .child(title(if editing {
                "Edit details"
            } else {
                "New project"
            }))
            .child(field("Name", Input::new(&form.name)))
            .child(field("Summary", Input::new(&form.summary)))
            .child(field("About", Textarea::new(&form.description)))
            .child(field("How to contribute", Textarea::new(&form.guidance)))
            .child(field(
                "Category",
                div().flex().flex_wrap().gap(px(4.0)).children(categories),
            ))
            .child(field("Tags", Input::new(&form.tags)))
            // How people join is fixed once made: the service has no call to change it yet.
            .when(!editing, |card| {
                card.child(field(
                    "Who can join",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().flex().flex_wrap().gap(px(4.0)).children(policies))
                        .child(muted(joining(form.join_policy))),
                ))
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("form-submit")
                            .primary()
                            .small()
                            .label(if editing { "Save" } else { "Create" })
                            .on_click(cx.listener(|view, _, _, cx| view.submit(cx))),
                    )
                    .child(
                        Button::new("form-cancel")
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.form = None;
                                view.clear_messages();
                                cx.notify();
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_name_is_made_from_any_name_and_is_always_accepted() {
        for name in [
            "Chart Maker!",
            "  ",
            "a",
            "Ünïcode ☃ thing",
            "x".repeat(90).as_str(),
            "--a--b--",
        ] {
            let slug = slug_of(name);
            assert_eq!(
                vivianne_projects::model::check_listing(&slug, "Name", ""),
                Ok(()),
                "{name:?} -> {slug}"
            );
        }
        assert_eq!(slug_of("Chart Maker!"), "chart-maker");
        assert_eq!(tags_of("Rust, cli  rust,"), ["rust", "cli"]);
    }
}
