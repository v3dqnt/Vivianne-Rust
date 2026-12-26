//! Making something new that belongs to none of the person's projects: it is offered as a choice beside them, and
//! picking it makes a folder next to the others and adds it as a project. A folder that is there is never used.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vivianne_projects::jobs::Order;

use super::offer;

/// What the id of a project still to be made starts with. A project's own id is hexadecimal and never does.
const NEW: &str = "new-";
const LONGEST_NAME: usize = 40;
/// Names Windows keeps for devices: no folder can have one.
const DEVICES: [&str; 8] = ["con", "prn", "aux", "nul", "com1", "com2", "lpt1", "lpt2"];

/// A folder name made of the words in `text`: small letters, digits and dashes, so it cannot lead anywhere else.
fn slug(text: &str) -> Option<String> {
    let dashed: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect();
    let mut name = String::new();
    for word in dashed.split_whitespace() {
        let dash = usize::from(!name.is_empty());
        if name.len() + dash + word.len() > LONGEST_NAME {
            break;
        }
        if dash == 1 {
            name.push('-');
        }
        name.push_str(word);
    }
    if DEVICES.contains(&name.as_str()) {
        name.push_str("-project");
    }
    (!name.is_empty()).then_some(name)
}

/// Where the person's projects are kept: the folder that holds the most of them, the latest of those that tie.
fn beside<'a>(projects: impl Iterator<Item = &'a Path>) -> Option<PathBuf> {
    let mut held: HashMap<&Path, (usize, usize)> = HashMap::new();
    for (n, parent) in projects.filter_map(Path::parent).enumerate() {
        let entry = held.entry(parent).or_default();
        *entry = (entry.0 + 1, n);
    }
    held.into_iter()
        .max_by_key(|(_, rank)| *rank)
        .map(|(parent, _)| parent.to_path_buf())
}

/// `name`, or the first of `name-2`, `name-3`... that no folder or file beside the others has.
fn free(parent: &Path, name: &str) -> impl Iterator<Item = String> {
    std::iter::once(name.to_owned())
        .chain((2..20).map(move |n| format!("{name}-{n}")))
        .filter(move |n| parent.join(n).symlink_metadata().is_err())
}

/// The choice to make a new project, named after `name`; `None` when there is nowhere or nothing to name it by.
pub(super) fn offered<'a>(projects: impl Iterator<Item = &'a Path>, name: &str) -> Option<Value> {
    let parent = beside(projects)?;
    let name = free(&parent, &slug(name)?).next()?;
    Some(json!({
        "project": format!("{NEW}{name}"), "name": format!("New project: {name}"),
        "thread": null, "title": null,
    }))
}

/// Makes the project an order picked, and points the order at it. Its name, or `None` when the order picked no new one.
pub(super) fn make(
    order: &mut Order,
    worker: &str,
    computer: &str,
) -> Result<Option<String>, String> {
    let picked = order.project.as_deref().and_then(|p| p.strip_prefix(NEW));
    let Some(asked) = picked.map(str::to_owned) else {
        return Ok(None);
    };
    if order.thread.is_some() || slug(&asked).as_deref() != Some(asked.as_str()) {
        return Err("That is not a name a new project can have.".to_owned());
    }
    let all = offer::projects(worker);
    let parent = beside(all.iter().map(|(_, path)| path.as_path()))
        .ok_or_else(|| "There is no project here to put a new one beside.".to_owned())?;
    // What would refuse the job anyway is asked first, so that a refused one leaves no empty project behind. The new
    // folder is not the Superbot's, so how commands are held makes no difference to it.
    let keyed = order.seat != "sarvam" || vivianne_providers::env::key_for("sarvam").is_some();
    offer::can_keep(order, &parent, false, computer)
        .and_then(|()| offer::no_key(order, &parent, computer, keyed))?;
    for name in free(&parent, &asked) {
        let folder = parent.join(&name);
        match std::fs::create_dir(&folder) {
            Ok(()) => {
                vivianne_runtime::projects::add_folder(&folder)?;
                order.project = offer::projects(worker)
                    .into_iter()
                    .find(|(_, path)| *path == folder)
                    .map(|(project, _)| project.id);
                return match order.project {
                    Some(_) => Ok(Some(name)),
                    None => Err("There are too many projects to add one more.".to_owned()),
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("The folder for {name} could not be made: {e}")),
        }
    }
    Err(format!("There are already folders called {asked}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::tests::in_own_home;

    #[test]
    fn a_name_is_only_words_dashes_and_digits() {
        assert_eq!(slug("Snake game!").as_deref(), Some("snake-game"));
        assert_eq!(slug("..\\..\\etc").as_deref(), Some("etc"));
        assert_eq!(slug("CON").as_deref(), Some("con-project"));
        assert_eq!(slug("!!"), None);
        assert!(slug(&"word ".repeat(30)).unwrap().len() <= LONGEST_NAME);
    }

    #[test]
    fn a_new_project_is_made_beside_the_others_and_never_over_one() {
        if !in_own_home() {
            return;
        }
        let under = vivianne_ai::paths::viv_home().unwrap().join("code");
        for name in ["shop", "garden"] {
            std::fs::create_dir_all(under.join(name)).unwrap();
            vivianne_runtime::projects::add_folder(&under.join(name)).unwrap();
        }
        std::fs::create_dir_all(under.join("snake-game")).unwrap();
        std::fs::write(under.join("snake-game/kept.txt"), "x").unwrap();
        let paths = offer::projects("w");
        let choice = offered(paths.iter().map(|(_, p)| p.as_path()), "Snake game").unwrap();
        assert_eq!(choice["project"], "new-snake-game-2");

        let mut order: Order = serde_json::from_value(json!({
            "id": "j", "chat": "c", "text": "x", "seat": "openai", "model": "m", "files": [], "at": 1,
            "project": "new-snake-game",
        }))
        .unwrap();
        assert_eq!(
            make(&mut order, "w", "PC").unwrap().as_deref(),
            Some("snake-game-2")
        );
        assert!(under.join("snake-game-2").is_dir());
        assert_eq!(
            std::fs::read_dir(under.join("snake-game")).unwrap().count(),
            1
        );
        let made = offer::folder_of(&order, "w").unwrap();
        assert_eq!(made, Some(under.join("snake-game-2")));

        // A job that would be refused makes nothing.
        order.project = Some("new-calculator".to_owned());
        order.seat = vivianne_providers::acp::PROVIDER.to_owned();
        order.mode = Some(vivianne_core::Mode::Plan);
        assert!(make(&mut order, "w", "PC").is_err() && !under.join("calculator").exists());

        order.project = Some("new-../x".to_owned());
        assert!(make(&mut order, "w", "PC").is_err());
    }
}
