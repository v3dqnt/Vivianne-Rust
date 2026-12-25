//! A branch to work an issue on. The name is made from the issue's number and title, which a stranger wrote, so it is
//! rebuilt from letters and digits only and checked again before git sees it.

use vivianne_tools::git::git;

/// The longest a branch name is.
const MOST: usize = 60;

/// `issue-12-fix-the-login-timeout`: the number, then the title's words, lower case, ascii, joined by dashes.
#[must_use]
pub fn name_for(number: i64, title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let mut name = format!("issue-{}", number.max(0));
    let room = MOST.saturating_sub(name.len() + 1);
    let slug: String = slug.chars().take(room).collect();
    let slug = slug.trim_end_matches('-');
    if !slug.is_empty() {
        name.push('-');
        name.push_str(slug);
    }
    name
}

/// Whether `name` is one this module would have made: nothing git could read as an option, a path climb or a ref
/// trick.
#[must_use]
pub fn valid(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("issue-") else {
        return false;
    };
    name.len() <= MOST
        && !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !rest.ends_with('-')
        && !rest.starts_with('-')
        && !rest.contains("--")
}

/// Makes `name` from where the folder is now and switches to it.
///
/// # Errors
/// The name is not one of ours, or git refused (the branch exists, or changes would be lost).
pub async fn start(root: &str, name: &str) -> Result<String, String> {
    if !valid(name) {
        return Err("That is not a branch name this can make.".to_owned());
    }
    git(root, &["switch", "-c", name]).await?;
    Ok(format!(
        "Made {name} from where you were, and switched to it."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_becomes_a_plain_lower_case_name() {
        assert_eq!(
            name_for(12, "Fix the login timeout!"),
            "issue-12-fix-the-login-timeout"
        );
        assert_eq!(
            name_for(3, "  Ünïcode — dashes -- and   spaces "),
            "issue-3-n-code-dashes-and-spaces"
        );
        assert_eq!(name_for(7, "!!!"), "issue-7");
        assert_eq!(name_for(-1, "x"), "issue-0-x");
    }

    #[test]
    fn a_hostile_title_cannot_make_an_option_a_ref_trick_or_a_climb() {
        for title in [
            "--upstream=evil",
            "../../etc/passwd",
            "x@{u}",
            "a.lock",
            "$(rm -rf /)",
            "name\nwith\nlines",
            "~^: ?*[ \\",
            &"long ".repeat(100),
        ] {
            let name = name_for(1, title);
            assert!(valid(&name), "{name}");
            assert!(name.len() <= MOST && name.starts_with("issue-1"), "{name}");
            assert!(
                !name.contains("..")
                    && !name.contains("@{")
                    && !name.contains(".lock")
                    && !name.contains(' '),
                "{name}"
            );
        }
    }

    #[test]
    fn only_a_name_of_ours_is_given_to_git() {
        for bad in [
            "-x",
            "main",
            "issue-",
            "issue--1",
            "issue-1-",
            "issue-1/../x",
            "issue-1 x",
            "issue-A",
            "",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        let said = futures::executor::block_on(start(".", "--delete"));
        assert!(said.is_err());
    }
}
