//! Which actions of the person's other apps (Gmail, Calendar, Slack and the rest, through Composio) wait for a yes, by
//! the tool's name and what it is given. The same rules as the phone's `core/apps.ts`.

use serde_json::Value;

const READS: [&str; 13] = [
    "CHECK", "COUNT", "DESCRIBE", "FETCH", "FIND", "GET", "LIST", "LOOKUP", "QUERY", "READ",
    "RETRIEVE", "SEARCH", "VIEW",
];
/// Taking something away, or money.
const GRAVE: [&str; 22] = [
    "ARCHIVE", "BUY", "CANCEL", "CHARGE", "CHECKOUT", "CLEAR", "DELETE", "DESTROY", "DROP",
    "EMPTY", "ERASE", "MERGE", "ORDER", "PAY", "PAYMENT", "PAYOUT", "PURCHASE", "PURGE", "REFUND",
    "REMOVE", "TRANSFER", "TRASH",
];
/// More that takes away, kept apart only to hold the list above short.
const GRAVE_TOO: [&str; 6] = [
    "RESET",
    "REVOKE",
    "SUBSCRIBE",
    "UNSUBSCRIBE",
    "WIPE",
    "WITHDRAW",
];
/// Changes something, so a name with one of these does not only read.
const ACTS: [&str; 33] = [
    "ACCEPT", "ADD", "APPEND", "APPROVE", "ASSIGN", "BATCH", "CLOSE", "COMMENT", "COPY", "CREATE",
    "DEPLOY", "EDIT", "EXECUTE", "FORWARD", "INSERT", "INVITE", "MARK", "MODIFY", "MOVE", "PATCH",
    "POST", "PUBLISH", "PUSH", "PUT", "RENAME", "REPLACE", "REPLY", "RUN", "SEND", "SET", "SHARE",
    "START", "STOP",
];
const ACTS_TOO: [&str; 5] = ["SUBMIT", "TRIGGER", "UPDATE", "UPLOAD", "UPSERT"];
/// Reaches other people, or runs something.
const OUTWARD: [&str; 14] = [
    "COMMENT", "DEPLOY", "EXECUTE", "FORWARD", "INVITE", "MESSAGE", "POST", "PUBLISH", "PUSH",
    "REPLY", "RUN", "SEND", "SHARE", "TWEET",
];
const OUTWARD_TOO: [&str; 2] = ["SUBMIT", "TRIGGER"];

fn has(slug: &str, lists: &[&[&str]]) -> bool {
    slug.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| lists.iter().any(|list| list.contains(&word)))
}

/// `GMAIL_SEND_EMAIL`: capitals and digits in two parts or more.
#[must_use]
pub fn is_tool(slug: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    };
    slug.len() <= 128 && slug.contains('_') && slug.split('_').all(part)
}

/// By its name. The service holds such a call to Composio's own read-only mark as well.
#[must_use]
pub fn reads(slug: &str) -> bool {
    has(slug, &[&READS]) && !has(slug, &[&GRAVE, &GRAVE_TOO, &ACTS, &ACTS_TOO, &["WRITE"]])
}

#[must_use]
pub fn grave(slug: &str) -> bool {
    has(slug, &[&GRAVE, &GRAVE_TOO])
}

/// Sends something by its number alone, so nobody could see what it is.
#[must_use]
pub fn blind(slug: &str) -> bool {
    let sends = slug.contains("_SEND_") || slug.contains("_PUBLISH_");
    sends && slug.ends_with("_DRAFT")
}

/// An address on the web or of a person in what a tool is given. Even a tool that only reads would carry words there.
#[must_use]
pub fn leads(args: &Value) -> bool {
    let text = args.to_string().to_lowercase();
    if ["http:", "https:", "www."].iter().any(|s| text.contains(s)) {
        return true;
    }
    // `name@host.tld`, or `host.tld/…`.
    text.split(|c: char| c.is_whitespace() || "\"'<>()[]{},;".contains(c))
        .any(|word| {
            let mail = word.split_once('@').is_some_and(|(name, host)| {
                !name.is_empty() && host.trim_matches('.').contains('.')
            });
            let site = word.split_once(['/', '?']).is_some_and(|(host, _)| {
                host.rsplit_once('.').is_some_and(|(name, end)| {
                    !name.is_empty()
                        && end.len() >= 2
                        && end.chars().all(|c| c.is_ascii_alphabetic())
                })
            });
            mail || site
        })
}

/// Speaks to people, or runs something: by what it does, or by an address in what it is given. It waits for a yes
/// whatever the mode is.
#[must_use]
pub fn outward(slug: &str, args: &Value) -> bool {
    let looks = reads(slug) || slug.ends_with("_DRAFT");
    !looks && (has(slug, &[&OUTWARD, &OUTWARD_TOO]) || leads(args))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_reads_is_told_from_what_acts_speaks_or_takes_away() {
        let none = json!({});
        assert!(reads("GMAIL_FETCH_EMAILS") && !outward("GMAIL_FETCH_EMAILS", &none));
        for slug in [
            "GMAIL_SEND_EMAIL",
            "SLACK_POST_MESSAGE",
            "GITHUB_CREATE_AN_ISSUE_COMMENT",
        ] {
            assert!(!reads(slug) && outward(slug, &none), "{slug}");
        }
        for slug in [
            "GMAIL_DELETE_MESSAGE",
            "STRIPE_CREATE_REFUND",
            "GITHUB_MERGE_A_PULL_REQUEST",
        ] {
            assert!(grave(slug) && !reads(slug), "{slug}");
        }
        let event = "GOOGLECALENDAR_CREATE_EVENT";
        assert!(!outward(event, &json!({ "title": "Lunch" })));
        assert!(
            outward(event, &json!({ "attendees": ["a@b.co"] })),
            "it invites"
        );
        assert!(!outward(
            "GMAIL_CREATE_EMAIL_DRAFT",
            &json!({ "to": "a@b.co" })
        ));
        assert!(blind("GMAIL_SEND_DRAFT") && !blind("GMAIL_CREATE_EMAIL_DRAFT"));
        assert!(leads(&json!({ "q": "see x.io/p" })) && !leads(&json!({ "q": "v1.2 and/or" })));
        assert!(is_tool("GMAIL_SEND_EMAIL") && !is_tool("gmail_send") && !is_tool("GMAIL"));
    }
}
