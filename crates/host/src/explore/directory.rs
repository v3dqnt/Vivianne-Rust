//! People on the service: searching by handle or name, and one person's page (name, bio, pictures and public projects).
//! What strangers wrote is plain text; a picture is only passed on when its address is a public `https` one.

use serde::Serialize;
use serde_json::Value;
use vivianne_hub_client::{Error, avatar};

use super::Explore;

/// One match in the search.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub handle: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
}

/// A public project on someone's page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TheirProject {
    pub id: String,
    pub name: String,
    pub description: String,
    pub language: Option<String>,
}

/// Someone's page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonPage {
    pub handle: String,
    pub name: Option<String>,
    pub bio: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub projects: Vec<TheirProject>,
    /// Between you and them: `me`, `friend`, `they-asked`, `you-asked` or `none`.
    pub relation: String,
}

/// The People search as the page shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Directory {
    pub query: String,
    pub found: Vec<Found>,
    pub open: Option<PersonPage>,
    pub problem: Option<String>,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// A picture address the service sent, when it is a public `https` one. The ready address (`<key>Url`) wins.
fn picture(v: &Value, key: &str) -> Option<String> {
    let ready = text(v, &format!("{key}Url")).or_else(|| text(v, key))?;
    avatar::check(&ready).ok().map(|_| ready)
}

fn found(v: &Value) -> Vec<Found> {
    v.get("people")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    Some(Found {
                        handle: text(p, "handle")?,
                        name: text(p, "name"),
                        avatar: picture(p, "avatar"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn page(v: &Value) -> Option<PersonPage> {
    Some(PersonPage {
        handle: text(v, "handle")?,
        name: text(v, "name"),
        bio: text(v, "bio").unwrap_or_default(),
        avatar: picture(v, "avatar"),
        banner: picture(v, "banner"),
        projects: v
            .get("projects")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|p| {
                        Some(TheirProject {
                            id: text(p, "id")?,
                            name: text(p, "name")?,
                            description: text(p, "description").unwrap_or_default(),
                            language: text(p, "language"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        relation: String::new(),
    })
}

impl Explore {
    /// The People search as last read, with the relation to the open person worked out from your friends.
    #[must_use]
    pub fn directory(&self) -> Directory {
        let state = self.state();
        let mut out = state.people.clone();
        if let Some(open) = out.open.as_mut() {
            let same = |f: &vivianne_projects::wire::Friend| f.handle == open.handle;
            open.relation = if state.friends.handle.as_deref() == Some(open.handle.as_str()) {
                "me"
            } else if state.friends.friends.iter().any(same) {
                "friend"
            } else if state.friends.asked_me.iter().any(same) {
                "they-asked"
            } else if state.friends.i_asked.iter().any(same) {
                "you-asked"
            } else {
                "none"
            }
            .to_owned();
        }
        out
    }

    /// Searches people by handle or name.
    pub async fn find_people(&self, query: &str) {
        let query = query.trim().to_owned();
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            self.state().people.problem = Some("Sign in to look people up.".to_owned());
            return;
        };
        if query.is_empty() {
            let mut state = self.state();
            state.people.query.clear();
            state.people.found.clear();
            state.people.problem = None;
            return;
        }
        let answer = service.find_people(&query).await;
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        state.people.query = query;
        match answer {
            Ok(v) => {
                state.people.found = found(&v);
                state.people.problem = None;
            }
            Err(Error::NotFound) => {
                state.people.found.clear();
                state.people.problem = Some("This service has no people search yet.".to_owned());
            }
            Err(error) => state.people.problem = Some(error.to_string()),
        }
    }

    /// Opens one person's page.
    pub async fn show_person(&self, handle: &str) {
        let handle = handle.trim().trim_start_matches('@').to_owned();
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            self.state().people.problem = Some("Sign in to see people.".to_owned());
            return;
        };
        let answer = service.person(&handle).await;
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        match answer {
            Ok(v) => match page(&v) {
                Some(p) => {
                    state.people.open = Some(p);
                    state.people.problem = None;
                }
                None => state.people.problem = Some("That page could not be read.".to_owned()),
            },
            Err(Error::NotFound) => {
                state.people.problem = Some("No one has that handle.".to_owned())
            }
            Err(error) => state.people.problem = Some(error.to_string()),
        }
    }

    /// Goes back from a person's page to the search.
    pub fn close_person(&self) {
        self.state().people.open = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{found, page, picture};
    use serde_json::json;

    #[test]
    fn a_ready_address_wins_and_only_public_https_pictures_pass() {
        let v = json!({ "avatar": "u/avatar-1.png", "avatarUrl": "https://x.supabase.co/storage/v1/object/public/profiles/u/avatar-1.png" });
        assert_eq!(
            picture(&v, "avatar").as_deref(),
            Some("https://x.supabase.co/storage/v1/object/public/profiles/u/avatar-1.png")
        );
        // A bare storage path is not a web address, so nothing is shown.
        assert_eq!(
            picture(&json!({ "avatar": "u/avatar-1.png" }), "avatar"),
            None
        );
        assert_eq!(
            picture(
                &json!({ "avatarUrl": "http://insecure.example/a.png" }),
                "avatar"
            ),
            None
        );
    }

    #[test]
    fn search_and_page_keep_only_what_is_well_formed() {
        let list = found(
            &json!({ "people": [ { "handle": "ann", "name": " Ann " }, { "name": "no handle" } ] }),
        );
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name.as_deref(), Some("Ann"));
        let p = page(&json!({ "handle": "ann", "bio": "hi", "projects": [ { "id": "p1", "name": "T" }, { "name": "no id" } ] })).unwrap();
        assert_eq!((p.projects.len(), p.bio.as_str()), (1, "hi"));
        assert!(page(&json!({ "bio": "no handle" })).is_none());
    }
}
