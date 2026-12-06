//! A repository's releases and what they carry.

use serde::Serialize;
use serde_json::Value;
use vivianne_tools::git::time;

use super::github::{Listing, flag, get, hit_cap, list, n, s, under};

/// Releases asked for in one page.
const PER_PAGE: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub megabytes: i64,
    pub downloads: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub id: i64,
    pub name: String,
    pub tag: String,
    pub url: String,
    pub published: String,
    pub prerelease: bool,
    pub draft: bool,
    /// Markdown.
    pub body: String,
    pub assets: Vec<Asset>,
}

fn release(v: &Value, now: i64) -> Release {
    let or = |first: &str, second: &str| {
        if s(v, first).is_empty() {
            s(v, second)
        } else {
            s(v, first)
        }
        .to_owned()
    };
    Release {
        id: n(v, "id"),
        name: or("name", "tag_name"),
        tag: s(v, "tag_name").to_owned(),
        url: s(v, "html_url").to_owned(),
        published: time::ago(&or("published_at", "created_at"), now),
        prerelease: flag(v, "prerelease"),
        draft: flag(v, "draft"),
        body: s(v, "body").to_owned(),
        assets: under(v, "assets")
            .iter()
            .map(|a| Asset {
                name: s(a, "name").to_owned(),
                url: s(a, "browser_download_url").to_owned(),
                megabytes: n(a, "size") / 1024 / 1024,
                downloads: n(a, "download_count"),
            })
            .collect(),
    }
}

pub async fn open_list(root: &str) -> Result<Listing<Release>, String> {
    let found = get(
        root,
        format!("/repos/{{repo}}/releases?per_page={PER_PAGE}"),
    )
    .await?;
    let now = time::now();
    Ok(Listing {
        rows: list(&found).iter().map(|r| release(r, now)).collect(),
        capped: hit_cap(list(&found).len(), PER_PAGE),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_release_without_a_name_goes_by_its_tag() {
        let found = release(
            &json!({ "tag_name": "v1", "assets": [{ "name": "a.zip", "size": 3_145_728, "download_count": 2 }] }),
            0,
        );
        assert_eq!(found.name, "v1");
        assert_eq!(
            (found.assets[0].megabytes, found.assets[0].downloads),
            (3, 2)
        );
    }
}
