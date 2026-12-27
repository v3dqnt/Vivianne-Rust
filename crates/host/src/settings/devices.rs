//! Settings, Phone & devices: this computer, the phones that may give it work, and the person's other computers.

use serde::Serialize;

use crate::{account, sync, work};

#[derive(Debug, Serialize)]
pub struct DevicesPage {
    pub account: Option<String>,
    pub computer: Computer,
    pub sync: Synced,
    pub phones: Vec<Phone>,
    pub others: Vec<Other>,
}

#[derive(Debug, Serialize)]
pub struct Computer {
    pub name: String,
    pub works: bool,
    pub state: &'static str,
    pub doing: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Synced {
    pub on: bool,
    pub last: Option<u64>,
    pub problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Phone {
    pub id: String,
    pub name: String,
    pub since: u64,
    pub allowed: bool,
    pub wants: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Other {
    pub id: String,
    pub name: String,
    pub cloud: bool,
    pub live: bool,
    pub seen: u64,
}

pub async fn page() -> DevicesPage {
    let seen = account::seen().await;
    let (state, doing) = work::status::standing();
    let (last, problem) = sync::last();
    let me = work::id().unwrap_or_default();
    let mut phones: Vec<Phone> = work::phones_here(&seen.devices)
        .into_iter()
        .map(|(device, allowed, wants)| Phone {
            id: device.id.clone(),
            name: device.name.clone(),
            since: device.since,
            allowed,
            wants,
        })
        .collect();
    phones.sort_by_key(|phone| std::cmp::Reverse(phone.since));
    let mut others: Vec<Other> = seen
        .workers
        .into_iter()
        .filter(|w| w.id != me)
        .map(|w| Other {
            id: w.id,
            name: w.name,
            cloud: w.cloud,
            live: w.live,
            seen: w.seen_at,
        })
        .collect();
    others.sort_by_key(|o| (!o.live, std::cmp::Reverse(o.seen)));
    DevicesPage {
        account: seen.name.filter(|_| !seen.signed_out),
        computer: Computer {
            name: work::computer_name(),
            works: work::is_on(),
            state,
            doing,
        },
        sync: Synced {
            on: sync::is_on(),
            last,
            problem,
        },
        phones,
        others,
    }
}

/// # Errors
/// The switch cannot be written.
pub fn set_sync(on: bool) -> Result<(), String> {
    if on {
        sync::turn_on()
    } else {
        sync::turn_off()
    }
}

/// Compares conversations now.
///
/// # Errors
/// Sync is off, nobody is signed in, or the service did not take them.
pub async fn sync_now() -> Result<String, String> {
    let app = crate::app::current().ok_or("Vivianne is still starting.")?;
    let workspace = app.workspace().display().to_string();
    let report = sync::sync_now(workspace, Some(app), false, false).await?;
    Ok(match report.skipped.len() {
        0 => "Your conversations are up to date.".to_owned(),
        n => format!("Done, but {n} could not be compared yet."),
    })
}

/// The person's yes to a phone on the page.
///
/// # Errors
/// The phone is not on the account, or the yes cannot be written.
pub async fn allow(id: &str) -> Result<(), String> {
    work::allow_listed(&account::seen().await.devices, id)
}

/// Removes a phone from the account, and this computer's yes to it.
///
/// # Errors
/// The service did not do it.
pub async fn remove_phone(id: &str) -> Result<(), String> {
    let client = sync::client().await?;
    client.forget_device(id).await.map_err(|e| e.to_string())?;
    work::drop_phone(id)?;
    account::read_again().await;
    Ok(())
}
