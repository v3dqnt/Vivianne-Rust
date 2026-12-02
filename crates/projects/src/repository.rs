//! The name of a project's repository on github.com. It goes into a GitHub API path that is called with a member's
//! token, so only `owner/name` in the characters GitHub allows is ever kept (R4.4).

const MAX_OWNER: usize = 39;
const MAX_NAME: usize = 100;

/// `owner/name` from what a person typed or pasted: that itself, or a github.com address. Anything else, and anything
/// with more to it than the repository, is refused. Credentials in an address are dropped.
#[must_use]
pub fn parse(input: &str) -> Option<String> {
    let input = input.trim();
    let web = input
        .strip_prefix("https://")
        .or_else(|| input.strip_prefix("http://"));
    let path = if let Some(rest) = web {
        let (authority, path) = rest.split_once('/')?;
        // A browser ends the host at any of these, whatever follows.
        if authority.contains(['?', '#', '\\']) {
            return None;
        }
        // What is before the last `@` is who is asking, not where.
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        host.eq_ignore_ascii_case("github.com").then_some(path)?
    } else {
        input
            .strip_prefix("ssh://git@github.com/")
            .or_else(|| input.strip_prefix("git@github.com:"))
            .unwrap_or(input)
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let of = |part: &str, max: usize, also: &[char]| {
        (1..=max).contains(&part.len())
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || also.contains(&c))
    };
    let fine = of(owner, MAX_OWNER, &['-'])
        && of(name, MAX_NAME, &['.', '_', '-'])
        && name != "."
        && name != ".."
        // So that a name this gives is read the same way again.
        && name.strip_suffix(".git").is_none();
    fine.then(|| format!("{owner}/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_naming_a_repository_becomes_owner_and_name() {
        for typed in [
            "acme/charts",
            "  acme/charts  ",
            "https://github.com/acme/charts",
            "http://github.com/acme/charts/",
            "https://github.com/acme/charts.git",
            "https://someone:ghp_secret@github.com/acme/charts.git",
            "git@github.com:acme/charts.git",
            "ssh://git@github.com/acme/charts",
        ] {
            assert_eq!(parse(typed).as_deref(), Some("acme/charts"), "{typed}");
        }
        assert_eq!(parse("Acme-1/a.b_c-d").as_deref(), Some("Acme-1/a.b_c-d"));
    }

    #[test]
    fn anything_that_could_point_elsewhere_is_refused() {
        let long_owner = format!("{}/x", "a".repeat(40));
        let long_name = format!("x/{}", "a".repeat(101));
        for typed in [
            "",
            "acme",
            "acme/",
            "/charts",
            "acme/..",
            "../charts",
            "acme/.",
            "acme/..git",
            "acme/charts/pulls",
            "https://github.com/acme/charts/tree/main",
            "acme/charts?per_page=1",
            "acme/charts#x",
            "acme/%2e%2e",
            "acme/ch arts",
            "ac_me/charts",
            "acme\\charts",
            "acm\u{e9}/charts",
            "https://gitlab.com/acme/charts",
            "https://github.com.evil.test/acme/charts",
            "https://evil.test/github.com/acme/charts",
            "https://github.com@evil.test/acme/charts",
            // A browser reads these as addresses of evil.test.
            "https://evil.test?@github.com/acme/charts",
            "https://evil.test#@github.com/acme/charts",
            "https://evil.test\\@github.com/acme/charts",
            // Read once more, these would name another repository.
            "acme/charts.git.git",
            "https://github.com/acme/charts.git.git",
            long_owner.as_str(),
            long_name.as_str(),
        ] {
            assert_eq!(parse(typed), None, "{typed}");
        }
    }
}
