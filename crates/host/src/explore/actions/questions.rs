//! Part of `actions.rs`.

use super::{Action, Lifecycle, Open, Question, State, person};

pub(super) fn ask(
    title: impl Into<String>,
    detail: &'static str,
    yes: &'static str,
) -> Option<Question> {
    Some(Question {
        title: title.into(),
        detail,
        yes,
    })
}

pub(super) fn shown(open: Option<&Open>, user: &str) -> String {
    let name = open
        .and_then(|o| o.members.as_ref())
        .and_then(|m| m.names.get(user));
    person(user, name.map(String::as_str))
}

pub(super) fn question(state: &State, action: &Action) -> Option<Question> {
    let open = state.open.as_ref();
    let about = |title: &str, user: &str| format!("{title} ({})", shown(open, user));
    match action {
        Action::Suspend { user } => ask(
            about("Suspend them?", user),
            "They lose access until reinstated.",
            "Suspend",
        ),
        Action::Remove { user } => ask(
            about("Remove them?", user),
            "They lose access. They may ask to join again.",
            "Remove",
        ),
        Action::Block { user } => ask(
            about("Remove and block them?", user),
            "They lose access and can't ask again.",
            "Block",
        ),
        Action::OfferOwnership { user } => ask(
            about("Hand over ownership?", user),
            "If they accept, they become the owner and you become an admin.",
            "Offer ownership",
        ),
        Action::Leave => ask(
            "Leave this project?",
            "You lose access. To come back you'd have to join again.",
            "Leave",
        ),
        Action::Publish => ask(
            "Publish this project?",
            "Anyone using this service will see its name, summary, description, guidance, category and tags, and can ask to join.",
            "Publish",
        ),
        Action::SetVisibility { public: true } => ask(
            "Make it public?",
            "Anyone using this service will be able to find it and read its description.",
            "Make public",
        ),
        Action::SetVisibility { public: false } => ask(
            "Make it private?",
            "It leaves the directory; only members will see it.",
            "Make private",
        ),
        Action::SetLifecycle {
            lifecycle: Lifecycle::Archived,
        } if open.is_some_and(|o| o.listing.lifecycle == Lifecycle::Active) => ask(
            "Archive this project?",
            "It becomes read-only and takes no new members. You can restore it.",
            "Archive",
        ),
        Action::SetLifecycle {
            lifecycle: Lifecycle::DeletionPending,
        } => ask(
            "Delete this project?",
            "It is taken out of use and marked for deletion.",
            "Delete",
        ),
        _ => None,
    }
}
