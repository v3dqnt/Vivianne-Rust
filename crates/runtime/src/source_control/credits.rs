//! Agent credit lines, and the message of a squash merge without them. Only addresses and footers known to be an
//! agent's are removed: a person is never matched by name or by mail domain.

/// Co-author addresses coding agents sign with, compared whole.
const AGENTS: [&str; 5] = [
    "noreply@anthropic.com",
    "noreply@openai.com",
    "cursoragent@cursor.com",
    "198982749+copilot@users.noreply.github.com",
    "copilot@github.com",
];

/// Footer lines agents add, compared whole.
const FOOTERS: [&str; 2] = [
    "🤖 Generated with [Claude Code](https://claude.com/claude-code)",
    "🤖 Generated with [Claude Code](https://claude.ai/code)",
];

const KEY: &str = "co-authored-by:";

/// A co-author trailer: who, and their address.
fn co_author(line: &str) -> Option<(&str, String)> {
    let line = line.trim();
    if !line.get(..KEY.len())?.eq_ignore_ascii_case(KEY) {
        return None;
    }
    let who = line[KEY.len()..].trim();
    let mail = who.rsplit_once('<')?.1.strip_suffix('>')?;
    Some((who, mail.trim().to_ascii_lowercase()))
}

fn is_agent(mail: &str) -> bool {
    AGENTS.contains(&mail.to_ascii_lowercase().as_str())
}

/// A message split into its text, the people it credits, and how many agent lines were taken out.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stripped {
    pub text: String,
    /// `Name <mail>` of every co-author trailer that stays.
    pub people: Vec<String>,
    pub removed: usize,
}

/// Takes the co-author trailers out of `message`: agents' are dropped and counted, people's are handed back to be put
/// at the end. Footer lines of agents are dropped wherever they stand. Everything else stays as it was.
#[must_use]
#[allow(clippy::assigning_clones)]
pub fn strip(message: &str) -> Stripped {
    let mut found = Stripped::default();
    let mut text = String::new();
    // Taking a line out can leave two blank ones together: one is enough.
    let mut blank = true;
    for line in message.lines() {
        if FOOTERS.contains(&line.trim()) {
            found.removed += 1;
        } else if let Some((who, mail)) = co_author(line) {
            if is_agent(&mail) {
                found.removed += 1;
            } else {
                found.people.push(who.to_owned());
            }
        } else {
            let empty = line.trim().is_empty();
            if !(empty && blank) {
                text.push_str(line);
                text.push('\n');
            }
            blank = empty;
        }
    }
    found.text = text.trim_end().to_owned();
    found
}

/// A commit of a pull request, as the draft needs it.
#[derive(Debug, Clone, Default)]
pub struct Commit {
    pub message: String,
    pub name: String,
    pub mail: String,
    /// The author's GitHub login, when GitHub knows it.
    pub login: String,
}

/// The pull request and the repository's squash settings.
#[derive(Debug, Clone, Default)]
pub struct Squash {
    pub number: u64,
    pub title: String,
    pub body: String,
    /// `squash_merge_commit_title`: `PR_TITLE` or `COMMIT_OR_PR_TITLE`.
    pub title_from: String,
    /// `squash_merge_commit_message`: `PR_BODY`, `COMMIT_MESSAGES` or `BLANK`.
    pub body_from: String,
    /// Who is merging.
    pub merger: String,
    pub commits: Vec<Commit>,
}

/// The message to merge with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub headline: String,
    pub body: String,
    pub removed: usize,
}

fn mail_of(who: &str) -> String {
    who.rsplit_once('<')
        .map_or(who, |(_, m)| m.trim_end_matches('>'))
        .trim()
        .to_ascii_lowercase()
}

/// The squash message as the repository's settings have it, without agent credits, and with every person who wrote a
/// commit or was credited in one named as a co-author, as GitHub's own message would.
#[must_use]
pub fn draft(squash: &Squash) -> Draft {
    let mut removed = 0;
    let mut people: Vec<String> = Vec::new();
    let mut take = |message: &str| {
        let found = strip(message);
        removed += found.removed;
        people.extend(found.people.iter().cloned());
        found.text
    };
    let about = take(&squash.body);
    let said: Vec<String> = squash.commits.iter().map(|c| take(&c.message)).collect();
    for commit in &squash.commits {
        if commit.mail.is_empty()
            || (!commit.login.is_empty() && commit.login.eq_ignore_ascii_case(&squash.merger))
        {
            continue;
        }
        if is_agent(&commit.mail) {
            removed += 1;
        } else {
            people.push(format!("{} <{}>", commit.name, commit.mail));
        }
    }
    let only = (said.len() == 1).then(|| said[0].lines().next().unwrap_or_default().to_owned());
    let title = match (squash.title_from.as_str(), only) {
        ("COMMIT_OR_PR_TITLE", Some(subject)) if !subject.is_empty() => subject,
        _ => squash.title.clone(),
    };
    let mut body = match squash.body_from.as_str() {
        "PR_BODY" => about,
        "COMMIT_MESSAGES" if said.len() == 1 => said[0]
            .split_once('\n')
            .map_or(String::new(), |(_, rest)| rest.trim().to_owned()),
        "COMMIT_MESSAGES" => said
            .iter()
            .map(|m| format!("* {}", m.trim()))
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    };
    let mut seen = Vec::new();
    people.retain(|who| {
        let mail = mail_of(who);
        let new = !seen.contains(&mail);
        seen.push(mail);
        new
    });
    if !people.is_empty() {
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(
            &people
                .iter()
                .map(|who| format!("Co-authored-by: {who}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    Draft {
        headline: format!("{title} (#{})", squash.number),
        body,
        removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_agent_addresses_and_footers_go() {
        let message = "Fix it\n\nBody.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n\nSigned-off-by: A <a@x.org>\nco-authored-by: Claude Opus <noreply@anthropic.com>\nCo-Authored-By: Claude Monet <claude@paint.fr>\nCo-authored-by: Ann <123+ann@users.noreply.github.com>\nCo-authored-by: Copilot <198982749+Copilot@users.noreply.github.com>\nCo-authored-by: Bot <someone@openai.com>";
        let found = strip(message);
        assert_eq!(found.removed, 3);
        assert_eq!(
            found.people,
            [
                "Claude Monet <claude@paint.fr>",
                "Ann <123+ann@users.noreply.github.com>",
                "Bot <someone@openai.com>"
            ]
        );
        assert_eq!(found.text, "Fix it\n\nBody.\n\nSigned-off-by: A <a@x.org>");
        let again = strip(&found.text);
        assert_eq!(
            (again.text.as_str(), again.removed),
            (found.text.as_str(), 0)
        );
    }

    #[test]
    fn a_squash_message_follows_the_repository_and_keeps_the_people() {
        let squash = Squash {
            number: 7,
            title: "Add search".into(),
            body: "What it does.\n\nCo-authored-by: Codex <noreply@openai.com>".into(),
            title_from: "COMMIT_OR_PR_TITLE".into(),
            body_from: "COMMIT_MESSAGES".into(),
            merger: "me".into(),
            commits: vec![
                Commit {
                    message: "one\n\nCo-authored-by: Pat <pat@x.org>".into(),
                    name: "Me".into(),
                    mail: "me@x.org".into(),
                    login: "me".into(),
                },
                Commit {
                    message: "two".into(),
                    name: "Sam".into(),
                    mail: "sam@x.org".into(),
                    login: "sam".into(),
                },
                Commit {
                    message: "three".into(),
                    name: "Cursor Agent".into(),
                    mail: "cursoragent@cursor.com".into(),
                    login: String::new(),
                },
            ],
        };
        let made = draft(&squash);
        assert_eq!(made.headline, "Add search (#7)");
        assert_eq!(made.removed, 2);
        assert_eq!(
            made.body,
            "* one\n\n* two\n\n* three\n\nCo-authored-by: Pat <pat@x.org>\nCo-authored-by: Sam <sam@x.org>"
        );
        let one = draft(&Squash {
            commits: vec![squash.commits[1].clone()],
            body_from: "BLANK".into(),
            ..squash
        });
        assert_eq!(one.headline, "two (#7)");
        assert_eq!(one.body, "Co-authored-by: Sam <sam@x.org>");
    }
}
