//! Invitations: one person makes a link, the other pastes it, and the two are paired without swapping codes.
//!
//! A link is `vivianne://join?v=1&kind=pair&code=<inviter's code>&token=<secret>&name=<inviter>&project=<label>`
//! with an optional `&remote=<shared git remote>`. The token is 256 random bits, good once, for 24 hours, for one
//! project; only its SHA-256 is kept (`~/.viv/client/invites.json`). The joiner dials the inviter and sends the token in
//! its hello; the inviter lets an unknown machine in only to read that hello, and pairs it only on a match.
//!
//! Everything in a link is untrusted: the remote reaches git, so it is held to plain `https://`, `ssh://` and
//! `user@host:path` forms; the name and project are display text, clipped. The parsers are tested with hostile input.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const LINK_PREFIX: &str = "vivianne://join?";
/// The web form of a link: the website checks the person is signed in, then opens the app (or offers it). The part
/// after `#` never reaches a server, so the secret stays out of its logs.
pub const WEB_PREFIX: &str = "https://invite.ninesi.xyz/#";
/// The same page on the main site, accepted too.
const WEB_PREFIXES: [&str; 3] = [
    WEB_PREFIX,
    "https://invite.ninesi.xyz#",
    "https://www.ninesi.xyz/vivianne/invite#",
];
/// How long an invitation is good for.
pub const LIFETIME_SECS: i64 = 24 * 60 * 60;
const MOST_PENDING: usize = 8;
const LONGEST_LINK: usize = 2048;
const LONGEST_REMOTE: usize = 300;
const LONGEST_LABEL: usize = 60;

/// What a pasted link offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub code: String,
    #[serde(skip)]
    pub token: String,
    pub name: String,
    pub project: String,
    pub remote: Option<String>,
}

/// One invitation this machine gave out, as kept on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// SHA-256 of the token, hex.
    pub hash: String,
    pub folder: PathBuf,
    pub project: String,
    /// Unix seconds.
    pub expires: i64,
    pub used: bool,
}

/// An invitation as the page shows it: never the token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub id: String,
    pub project: String,
    pub expires: i64,
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// Equal in time that does not depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// Text from a link that is only shown: no control characters, clipped.
fn label(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(LONGEST_LABEL)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// A shared git remote a link may carry: `https://host/path`, `ssh://…`, or `user@host:path`, nothing that git would
/// read as an option or another transport.
#[must_use]
pub fn valid_remote(remote: &str) -> bool {
    let r = remote;
    if r.is_empty()
        || r.len() > LONGEST_REMOTE
        || r.starts_with('-')
        || r.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let lower = r.to_ascii_lowercase();
    if lower.contains("::")
        || lower.starts_with("file:")
        || lower.starts_with("ext:")
        || lower.starts_with("fd:")
    {
        return false;
    }
    let safe = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._~/%@:+".contains(c))
    };
    if let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("ssh://"))
    {
        return safe(rest) && !rest.starts_with('/') && !rest.starts_with('-');
    }
    // scp-like: user@host:path
    match r
        .split_once('@')
        .and_then(|(user, rest)| rest.split_once(':').map(|(host, path)| (user, host, path)))
    {
        Some((user, host, path)) => {
            safe(user) && safe(host) && safe(path) && !host.contains('/') && !user.contains(':')
        }
        None => false,
    }
}

/// A remote with any `user:password@` taken out of an `https://` or `ssh://` address, so a link never carries a token.
#[must_use]
pub fn without_password(remote: &str) -> String {
    for scheme in ["https://", "ssh://"] {
        if let Some(rest) = remote.strip_prefix(scheme) {
            let host_end = rest.find('/').unwrap_or(rest.len());
            if let Some(at) = rest[..host_end].rfind('@') {
                let user = &rest[..at];
                // ssh keeps a bare user (git@); anything with a password, and every https user, goes.
                if scheme == "ssh://" && !user.contains(':') {
                    return remote.to_owned();
                }
                return format!("{scheme}{}", &rest[at + 1..]);
            }
        }
    }
    remote.to_owned()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// The link for an invitation.
#[must_use]
pub fn link(code: &str, token: &str, name: &str, project: &str, remote: Option<&str>) -> String {
    let mut s = format!(
        "{LINK_PREFIX}v=1&kind=pair&code={}&token={}&name={}&project={}",
        encode(code),
        encode(token),
        encode(&label(name)),
        encode(&label(project))
    );
    if let Some(r) = remote.filter(|r| valid_remote(r)) {
        let _ = write!(s, "&remote={}", encode(r));
    }
    s
}

/// The web link for the same invitation: what is shared.
#[must_use]
pub fn web_link(app_link: &str) -> String {
    app_link
        .strip_prefix(LINK_PREFIX)
        .map_or_else(|| app_link.to_owned(), |q| format!("{WEB_PREFIX}{q}"))
}

/// Reads a pasted link.
///
/// # Errors
/// Not a Vivianne invitation, a version or kind this app does not know, a missing or malformed part, or a remote that
/// is not a plain git address.
pub fn parse(text: &str) -> Result<Offer, String> {
    let text = text.trim();
    if text.len() > LONGEST_LINK {
        return Err("That invitation is too long to be one.".to_owned());
    }
    let query = std::iter::once(LINK_PREFIX)
        .chain(WEB_PREFIXES)
        .find_map(|p| text.strip_prefix(p))
        .ok_or("That is not a Vivianne invitation link.")?;
    let mut get = std::collections::HashMap::new();
    for pair in query.split('&') {
        let (k, v) = pair
            .split_once('=')
            .ok_or("The invitation link is damaged.")?;
        if get
            .insert(k, decode(v).ok_or("The invitation link is damaged.")?)
            .is_some()
        {
            return Err("The invitation link is damaged.".to_owned());
        }
    }
    if get.get("v").map(String::as_str) != Some("1") {
        return Err("This invitation is from a newer Vivianne; update to use it.".to_owned());
    }
    if get.get("kind").map(String::as_str) != Some("pair") {
        return Err("This kind of invitation is not supported yet.".to_owned());
    }
    let code = get
        .remove("code")
        .filter(|c| !c.is_empty() && c.len() <= 128 && c.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or("The invitation's code is damaged.")?;
    let token = get
        .remove("token")
        .filter(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or("The invitation's secret is damaged.")?;
    let remote = match get.remove("remote") {
        Some(r) if valid_remote(&r) => Some(r),
        Some(_) => return Err(
            "The invitation names a git remote that is not a plain address, so it was not used."
                .to_owned(),
        ),
        None => None,
    };
    let name = label(get.get("name").map_or("", String::as_str));
    let project = label(get.get("project").map_or("", String::as_str));
    Ok(Offer {
        code,
        token,
        name: if name.is_empty() {
            "Someone".to_owned()
        } else {
            name
        },
        project: if project.is_empty() {
            "a project".to_owned()
        } else {
            project
        },
        remote,
    })
}

/// The invitations kept at `file`.
#[derive(Debug, Clone)]
pub struct Book {
    file: PathBuf,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            file: vivianne_ai::paths::viv_home_path(&["client", "invites.json"]),
        }
    }
}

impl Book {
    #[must_use]
    pub fn at(file: &Path) -> Self {
        Self {
            file: file.to_path_buf(),
        }
    }

    fn read(&self) -> Vec<Kept> {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn write(&self, all: &[Kept]) -> Result<(), String> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let part = self.file.with_extension("json.part");
        std::fs::write(
            &part,
            serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(&part, &self.file).map_err(|e| e.to_string())
    }

    /// The invitations still good at `now`, dropping the rest from disk.
    fn live(&self, now: i64) -> Vec<Kept> {
        let all = self.read();
        let live: Vec<Kept> = all
            .iter()
            .filter(|k| !k.used && k.expires > now)
            .cloned()
            .collect();
        if live.len() != all.len() {
            let _ = self.write(&live);
        }
        live
    }

    /// Makes an invitation for the project in `folder`; returns the token, to be put in the link and never kept.
    ///
    /// # Errors
    /// Too many invitations waiting, or the file could not be written.
    pub fn create(&self, folder: &Path, project: &str, now: i64) -> Result<String, String> {
        let mut live = self.live(now);
        if live.len() >= MOST_PENDING {
            return Err("Too many invitations are waiting; revoke one first.".to_owned());
        }
        let token = token();
        live.push(Kept {
            hash: hash(&token),
            folder: folder.to_path_buf(),
            project: label(project),
            expires: now + LIFETIME_SECS,
            used: false,
        });
        self.write(&live)?;
        Ok(token)
    }

    #[must_use]
    pub fn pending(&self, now: i64) -> Vec<Pending> {
        self.live(now)
            .into_iter()
            .map(|k| Pending {
                id: k.hash[..12].to_owned(),
                project: k.project,
                expires: k.expires,
            })
            .collect()
    }

    #[must_use]
    pub fn any(&self, now: i64) -> bool {
        !self.live(now).is_empty()
    }

    /// # Errors
    /// The file could not be written.
    pub fn revoke(&self, id: &str, now: i64) -> Result<(), String> {
        let live: Vec<Kept> = self
            .live(now)
            .into_iter()
            .filter(|k| !k.hash.starts_with(id) || id.len() < 12)
            .collect();
        self.write(&live)
    }

    /// Uses up the invitation `token` names, if it is good at `now`: the folder it was for.
    #[must_use]
    pub fn redeem(&self, token: &str, now: i64) -> Option<PathBuf> {
        let wanted = hash(token);
        let mut live = self.live(now);
        let at = live.iter().position(|k| same(&k.hash, &wanted))?;
        let kept = live.remove(at);
        self.write(&live).ok()?;
        Some(kept.folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "abc123def456";

    #[test]
    fn a_link_round_trips_and_keeps_its_secret_out_of_what_is_shown() {
        let t = token();
        let l = link(
            CODE,
            &t,
            "Ana & Co",
            "my app",
            Some("https://github.com/a/b.git"),
        );
        let o = parse(&l).unwrap();
        assert_eq!(
            (
                o.code.as_str(),
                o.token.as_str(),
                o.name.as_str(),
                o.project.as_str()
            ),
            (CODE, t.as_str(), "Ana & Co", "my app")
        );
        assert_eq!(o.remote.as_deref(), Some("https://github.com/a/b.git"));
        assert!(!serde_json::to_string(&o).unwrap().contains(&t));
        let web = web_link(&l);
        assert!(web.starts_with("https://invite.ninesi.xyz/#v=1&"));
        assert_eq!(parse(&web).unwrap(), o);
        assert_eq!(
            parse(&web.replace(
                "https://invite.ninesi.xyz/#",
                "https://www.ninesi.xyz/vivianne/invite#"
            ))
            .unwrap(),
            o
        );
        assert!(parse(&web.replace("invite.ninesi.xyz", "invite.evil.example")).is_err());
    }

    #[test]
    fn hostile_links_are_refused() {
        let t = token();
        let good = link(CODE, &t, "n", "p", None);
        for bad in [
            String::new(),
            "https://evil.example/join?v=1".to_owned(),
            good.replace("v=1", "v=2"),
            good.replace("kind=pair", "kind=team"),
            good.replace(&format!("token={t}"), "token=short"),
            good.replace(&format!("code={CODE}"), "code=a%2Fb"),
            format!("{good}&remote=--upload-pack%3Devil"),
            format!("{good}&remote=ext%3A%3Ash%20-c%20evil"),
            format!("{good}&code=again"),
            format!("{good}&x=%ZZ"),
            "x".repeat(5000),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
        let controls = parse(&link(CODE, &t, "a\u{1b}[31mb", &"p".repeat(500), None)).unwrap();
        assert_eq!(controls.name, "a[31mb");
        assert_eq!(controls.project.len(), LONGEST_LABEL);
    }

    #[test]
    fn a_password_never_rides_in_a_remote() {
        assert_eq!(
            without_password("https://me:ghp_secret@github.com/a/b.git"),
            "https://github.com/a/b.git"
        );
        assert_eq!(
            without_password("https://token@github.com/a/b.git"),
            "https://github.com/a/b.git"
        );
        assert_eq!(
            without_password("ssh://git@host/x.git"),
            "ssh://git@host/x.git"
        );
        assert_eq!(without_password("ssh://u:p@host/x.git"), "ssh://host/x.git");
        assert_eq!(
            without_password("git@github.com:a/b.git"),
            "git@github.com:a/b.git"
        );
    }

    #[test]
    fn only_plain_git_addresses_are_remotes() {
        for ok in [
            "https://github.com/a/b.git",
            "ssh://git@host/x.git",
            "git@github.com:a/b.git",
        ] {
            assert!(valid_remote(ok), "{ok}");
        }
        for bad in [
            "-oProxyCommand=x",
            "ext::sh -c x",
            "file:///etc",
            "fd::3",
            "https://a b",
            "git@host:",
            "http://plain.example/x",
            "/local/path",
            "a\nb",
        ] {
            assert!(!valid_remote(bad), "{bad}");
        }
    }

    #[test]
    fn an_invitation_is_good_once_until_it_ends_and_can_be_revoked() {
        let dir = std::env::temp_dir().join(format!("viv-invites-{}", uuid::Uuid::new_v4()));
        let book = Book::at(&dir.join("invites.json"));
        let folder = Path::new("/projects/app");
        let t = book.create(folder, "app", 1000).unwrap();
        assert!(
            !std::fs::read_to_string(dir.join("invites.json"))
                .unwrap()
                .contains(&t)
        );
        assert!(book.redeem("0".repeat(64).as_str(), 1001).is_none());
        assert_eq!(book.redeem(&t, 1001).as_deref(), Some(folder));
        assert!(book.redeem(&t, 1002).is_none(), "used");
        let late = book.create(folder, "app", 1000).unwrap();
        assert!(
            book.redeem(&late, 1000 + LIFETIME_SECS).is_none(),
            "expired"
        );
        let gone = book.create(folder, "app", 2000).unwrap();
        let id = book.pending(2000)[0].id.clone();
        book.revoke(&id, 2000).unwrap();
        assert!(book.redeem(&gone, 2001).is_none(), "revoked");
        assert!(!book.any(2001));
        let _ = std::fs::remove_dir_all(dir);
    }
}
