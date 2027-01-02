//! What an app gave, made short enough for a model and still whole JSON: noise goes first, then the ends of long texts
//! and lists, then what is said about things deep inside. A plain cut would lose whatever comes last.

use serde_json::{Map, Value};

/// How much stays, from the lightest hand to the heaviest.
struct Hand {
    text: usize,
    items: usize,
    depth: usize,
}

const HANDS: [Hand; 7] = [
    Hand {
        text: 8_000,
        items: 100,
        depth: 9,
    },
    Hand {
        text: 4_000,
        items: 60,
        depth: 6,
    },
    Hand {
        text: 2_000,
        items: 40,
        depth: 5,
    },
    Hand {
        text: 1_000,
        items: 30,
        depth: 5,
    },
    Hand {
        text: 500,
        items: 25,
        depth: 4,
    },
    Hand {
        text: 240,
        items: 20,
        depth: 4,
    },
    Hand {
        text: 120,
        items: 12,
        depth: 3,
    },
];

/// Says nothing to a person or a model.
const NOISE: [&str; 6] = [
    "_links",
    "etag",
    "gravatar_id",
    "node_id",
    "reactions",
    "performed_via_github_app",
];
/// What names a thing that is too deep inside to be told in full.
const NAMES: [&str; 18] = [
    "address",
    "date",
    "dateTime",
    "displayName",
    "email",
    "full_name",
    "html_url",
    "id",
    "key",
    "label",
    "login",
    "message",
    "name",
    "number",
    "ref",
    "sha",
    "state",
    "title",
];

fn noise(key: &str, value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(all) if all.is_empty() => true,
        Value::Object(all) if all.is_empty() => true,
        // The address of a thing for programs. The one for people stays.
        Value::String(text) if key.ends_with("url") => text.starts_with("https://api."),
        _ => NOISE.contains(&key),
    }
}

fn shorter(value: &Value, hand: &Hand, depth: usize) -> Value {
    match value {
        Value::String(text) => match text.char_indices().nth(hand.text) {
            Some((at, _)) => Value::String(format!("{}…", &text[..at])),
            None => value.clone(),
        },
        Value::Array(all) => {
            let mut kept: Vec<Value> = all
                .iter()
                .take(hand.items)
                .map(|v| shorter(v, hand, depth + 1))
                .collect();
            if all.len() > hand.items {
                kept.push(Value::String(format!(
                    "… and {} more",
                    all.len() - hand.items
                )));
            }
            Value::Array(kept)
        }
        Value::Object(all) => {
            let deep = depth >= hand.depth;
            let kept = all.iter().filter(|(key, v)| {
                !noise(key, v)
                    && (!deep || (NAMES.contains(&key.as_str()) && !v.is_object() && !v.is_array()))
            });
            Value::Object(
                kept.map(|(key, v)| (key.clone(), shorter(v, hand, depth + 1)))
                    .collect::<Map<_, _>>(),
            )
        }
        _ => value.clone(),
    }
}

/// `value` as text of about `most` characters at most, or `None` when nothing helps.
pub fn slim(value: &Value, most: usize) -> Option<String> {
    let whole = value.to_string();
    if whole.chars().count() <= most {
        return Some(whole);
    }
    HANDS
        .iter()
        .map(|hand| shorter(value, hand, 0).to_string())
        .find(|text| text.chars().count() <= most)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo() -> Value {
        let mut all = Map::new();
        for n in 0..60 {
            all.insert(
                format!("k{n}_url"),
                json!(format!("https://api.github.com/repos/a/b/{n}")),
            );
            all.insert(format!("has_{n}"), json!(true));
        }
        all.insert("full_name".into(), json!("a/b"));
        all.insert(
            "owner".into(),
            json!({ "login": "a", "id": 1, "type": "User" }),
        );
        Value::Object(all)
    }

    #[test]
    fn a_short_result_is_left_as_it_is() {
        let value = json!({ "url": "https://api.x.test/1", "none": null });
        assert_eq!(slim(&value, 1_000).unwrap(), value.to_string());
    }

    #[test]
    fn a_pull_request_keeps_what_names_it() {
        let pull = |n: u32| {
            json!({ "number": n, "title": "Fix the login", "body": "x".repeat(9_000), "state": "open",
                "html_url": "https://github.com/a/b/pull/1", "url": "https://api.github.com/x",
                "user": { "login": "asha", "avatar_url": "https://avatars.test/1" },
                "base": { "ref": "main", "repo": repo() }, "head": { "ref": "fix", "sha": "abc", "repo": repo() } })
        };
        let value = json!({ "pull_requests": (1..=10).map(pull).collect::<Vec<_>>() });
        let text = slim(&value, 12_000).expect("fits");
        assert!(text.chars().count() <= 12_000);
        let back: Value = serde_json::from_str(&text).expect("whole JSON");
        let last = &back["pull_requests"][9];
        assert_eq!(last["number"], 10);
        assert_eq!(last["title"], "Fix the login");
        assert_eq!(last["head"]["sha"], "abc");
        assert_eq!(last["user"]["login"], "asha");
        assert!(last.get("url").is_none() && last.get("html_url").is_some());
    }

    #[test]
    fn a_long_mail_keeps_most_of_its_words_and_no_letter_is_split() {
        let value = json!({ "messageText": "नमस्ते ".repeat(4_000), "subject": "Lease" });
        let text = slim(&value, 12_000).expect("fits");
        assert!(text.chars().count() > 7_000);
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap()["subject"],
            "Lease"
        );
    }

    #[test]
    fn a_long_list_says_how_much_is_missing() {
        let value = json!({ "rows": (0..5_000).collect::<Vec<_>>() });
        let back: Value = serde_json::from_str(&slim(&value, 500).unwrap()).unwrap();
        assert!(
            back["rows"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .as_str()
                .unwrap()
                .contains("more")
        );
    }
}
