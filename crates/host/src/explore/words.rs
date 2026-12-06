//! What Explore says, and which controls are worth showing. The service decides who may do what.

use vivianne_projects::membership::{self, Membership};
use vivianne_projects::model::{JoinPolicy, Project};
use vivianne_projects::permission::{Permission, Role, can};
use vivianne_projects::wire::Standing;

/// What joining takes, said plainly.
#[must_use]
pub fn joining(policy: JoinPolicy) -> &'static str {
    match policy {
        JoinPolicy::Open => "Anyone signed in may join.",
        JoinPolicy::Approval => "A maintainer approves each request.",
        JoinPolicy::InviteOnly => "By invitation only.",
        JoinPolicy::Closed => "Not taking new members.",
    }
}

/// Whether your standing in a project allows `permission`. Only a member is given the record.
#[must_use]
pub fn allowed(
    record: Option<&Project>,
    standing: Option<&Standing>,
    permission: Permission,
) -> bool {
    let (Some(record), Some(standing)) = (record, standing) else {
        return false;
    };
    match (standing.role, standing.status) {
        (Some(role), Some(status)) => can(record, role, status, permission),
        _ => false,
    }
}

/// The roles you could give `target`, by the same rules the service applies.
#[must_use]
pub fn role_choices(me: &Membership, target: &Membership) -> Vec<Role> {
    Role::ALL
        .into_iter()
        .filter(|&to| to != target.role && membership::check_role_change(me, target, to).is_ok())
        .collect()
}

/// A person by name where one is known. Names are not unique, so the end of the id is always beside it.
#[must_use]
pub fn person(user: &str, name: Option<&str>) -> String {
    let tail: String = {
        let mut end: Vec<char> = user.chars().rev().take(6).collect();
        end.reverse();
        end.into_iter().collect()
    };
    match name {
        Some(name) => format!("{name} · …{tail}"),
        None if user.chars().count() > 16 => format!("member …{tail}"),
        None => user.to_owned(),
    }
}

/// The host a sign-in page is on, to be shown before it is opened.
#[must_use]
pub fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// A link name from what the project is called: lower-case words joined by hyphens, 3 to 48 long.
#[must_use]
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
#[must_use]
pub fn tags_of(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split([',', ' ']).map(|t| t.trim().to_lowercase()) {
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use vivianne_projects::model::{ProjectId, UserId};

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

    #[test]
    fn the_roles_offered_are_the_ones_the_rules_allow() {
        let member =
            |user: &str, role| Membership::active(ProjectId("p".into()), UserId(user.into()), role);
        let owner = member("o", Role::Owner);
        let admin = member("a", Role::Admin);
        let other = member("c", Role::Contributor);
        assert_eq!(
            role_choices(&owner, &other),
            [Role::Viewer, Role::Maintainer, Role::Admin],
            "never owner, never the one held"
        );
        assert_eq!(
            role_choices(&admin, &other),
            [Role::Viewer, Role::Maintainer]
        );
        assert!(role_choices(&admin, &owner).is_empty() && role_choices(&owner, &owner).is_empty());
    }

    #[test]
    fn the_sign_in_host_and_a_persons_name_are_shown_plainly() {
        assert_eq!(host_of("https://id.test/oauth/authorize"), "id.test");
        assert_eq!(
            person("user_2abcdefghijklmnop", Some("Ann")),
            "Ann · …klmnop"
        );
        assert_eq!(person("owner", None), "owner");
    }
}
