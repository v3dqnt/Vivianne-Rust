//! Keeping your name and bio the same here and in your account. Once per connection, as the account is first read:
//! a page you saved in the account wins, and a page never saved there is filled from what you chose here. After that
//! it is the app that sends each change (`push_profile`), so a newer edit here is never overwritten by an older read.
//! The photo and banner go too (`pictures`): each is sent once, to the file storage at an address the service gives,
//! and only its name is kept in the account. A picture is never taken back from the account, only sent.

use vivianne_hub_client::{Error, avatar, picture};
use vivianne_projects::wire::{Me, SetProfile};

use super::{Explore, Service};
use crate::saved::profile::{self, Kind, Pending};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Plan {
    Nothing,
    /// The account was edited: it wins.
    Pull {
        name: Option<String>,
        bio: String,
    },
    /// The account was never edited: send what was chosen here.
    Push(SetProfile),
}

/// What to do about `me` (the account's page), given the name chosen here (if any) and the bio kept here.
pub(super) fn plan(me: &Me, chosen_name: Option<String>, bio: &str) -> Plan {
    if me.edited {
        return Plan::Pull {
            // An interface is never given an address (R4.8).
            name: me.name.clone().filter(|name| !name.contains('@')),
            bio: me.bio.clone(),
        };
    }
    let bio = (!bio.is_empty()).then(|| bio.to_owned());
    if chosen_name.is_none() && bio.is_none() {
        return Plan::Nothing;
    }
    Plan::Push(SetProfile {
        name: chosen_name,
        bio,
        ..SetProfile::default()
    })
}

/// What sending the pictures found: the paths to name to the account, and what to remember once it has them.
#[derive(Default)]
struct Sent {
    avatar: Option<String>,
    banner: Option<String>,
    remember: Vec<(Kind, Option<std::path::PathBuf>)>,
}

/// Puts a changed photo or banner into the file storage (or notes that it was taken away). A service that keeps no
/// pictures is not a failure: the picture stays here and is tried again next time.
async fn send_picture(service: &Service, kind: Kind, sent: &mut Sent) -> Result<(), Error> {
    let label = if kind == Kind::Avatar {
        "avatar"
    } else {
        "banner"
    };
    let (slot, path) = match profile::pending(kind) {
        Pending::Nothing => return Ok(()),
        Pending::Clear => (Some(String::new()), None),
        Pending::Send(path) => {
            let bytes = {
                let path = path.clone();
                tokio::task::spawn_blocking(move || std::fs::read(path))
                    .await
                    .map_err(|e| Error::Refused(e.to_string()))?
                    .map_err(|e| Error::Refused(e.to_string()))?
            };
            let ext = avatar::sniff(&bytes).ok_or_else(|| {
                Error::Refused("that is not a picture the service takes".to_owned())
            })?;
            let ticket = match service.picture_ticket(label, ext).await {
                Ok(ticket) => ticket,
                Err(Error::NotFound) => return Ok(()),
                Err(other) => return Err(other),
            };
            picture::upload(&ticket.url, bytes)
                .await
                .map_err(Error::Refused)?;
            (Some(ticket.path), Some(path))
        }
    };
    if kind == Kind::Avatar {
        sent.avatar = slot;
    } else {
        sent.banner = slot;
    }
    sent.remember.push((kind, path));
    Ok(())
}

async fn send_pictures(service: &Service) -> Result<Sent, Error> {
    let mut sent = Sent::default();
    send_picture(service, Kind::Avatar, &mut sent).await?;
    send_picture(service, Kind::Banner, &mut sent).await?;
    Ok(sent)
}

/// Remembers what the account now has, once it has said so.
async fn remember(sent: Sent) {
    let _ = tokio::task::spawn_blocking(move || {
        for (kind, path) in sent.remember {
            let _ = profile::mark_synced(kind, path.as_deref());
        }
    })
    .await;
}

impl Explore {
    /// Reconciles once, right after the account is read. Best-effort: a failure here is not the personâ€™s to fix, and
    /// the next connection tries again.
    pub(super) async fn sync_profile_down(&self, service: &Service, me: Me) {
        let local = profile::current();
        match plan(&me, profile::chosen_name(), &local.bio) {
            Plan::Nothing => {}
            Plan::Pull { name, bio } => {
                let _ = tokio::task::spawn_blocking(move || {
                    profile::apply_remote(name.as_deref(), &bio)
                })
                .await;
            }
            Plan::Push(change) => {
                let _ = service.set_profile(&change).await;
            }
        }
        // The photo and banner are only ever sent from here, whichever way the words went.
        if let Ok(sent) = send_pictures(service).await
            && (sent.avatar.is_some() || sent.banner.is_some())
        {
            let change = SetProfile {
                avatar: sent.avatar.clone(),
                banner: sent.banner.clone(),
                ..SetProfile::default()
            };
            if service.set_profile(&change).await.is_ok() {
                remember(sent).await;
            }
        }
    }

    /// Sends the name (when one was chosen), the bio and any changed photo or banner kept here to the account. Called
    /// after each change here, and does nothing when signed out.
    pub async fn push_profile(&self) {
        let Some((service, _)) = self.service().filter(|(s, _)| s.signed_in()) else {
            return;
        };
        let sent = match send_pictures(&service).await {
            Ok(sent) => sent,
            Err(error) => {
                self.state().failed(&error);
                return;
            }
        };
        let change = SetProfile {
            name: profile::chosen_name(),
            bio: Some(profile::current().bio),
            avatar: sent.avatar.clone(),
            banner: sent.banner.clone(),
        };
        match service.set_profile(&change).await {
            Ok(_) => remember(sent).await,
            Err(error) => self.state().failed(&error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(edited: bool, name: Option<&str>, bio: &str) -> Me {
        Me {
            user: "ann".into(),
            name: name.map(str::to_owned),
            bio: bio.into(),
            avatar: None,
            banner: None,
            edited,
        }
    }

    #[test]
    fn a_page_saved_in_the_account_wins_and_one_never_saved_there_is_filled_from_here() {
        let pulled = plan(&me(true, Some("Ann"), "hi"), Some("Mine".into()), "old");
        assert_eq!(
            pulled,
            Plan::Pull {
                name: Some("Ann".into()),
                bio: "hi".into()
            }
        );
        let pushed = plan(
            &me(false, Some("Ann Github"), ""),
            Some("Mine".into()),
            "old",
        );
        assert_eq!(
            pushed,
            Plan::Push(SetProfile {
                name: Some("Mine".into()),
                bio: Some("old".into()),
                ..SetProfile::default()
            })
        );
        assert_eq!(plan(&me(false, Some("Ann"), ""), None, ""), Plan::Nothing);
    }

    #[test]
    fn an_address_is_never_taken_as_a_name() {
        let pulled = plan(&me(true, Some("ann@example.com"), ""), None, "");
        assert_eq!(
            pulled,
            Plan::Pull {
                name: None,
                bio: String::new()
            }
        );
    }
}
