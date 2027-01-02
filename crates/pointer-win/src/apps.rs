//! The programs `open` may start. Each name maps to one fixed thing to launch; the model never supplies a command.

use vivianne_pointer::step::Apps;

/// The apps and folders a model may open on Windows.
#[derive(Debug, Default)]
pub struct WindowsApps;

/// Listed name, and the one thing the shell is given for it.
const LAUNCH: &[(&str, &str)] = &[
    ("calendar", "outlookcal:"),
    ("mail", "mailto:"),
    ("calculator", "calc.exe"),
    ("notes", "notepad.exe"),
    ("notepad", "notepad.exe"),
    ("textedit", "notepad.exe"),
    ("files", "explorer.exe"),
    ("browser", "https://www.google.com"),
    ("settings", "ms-settings:"),
    ("music", "spotify:"),
    ("spotify", "spotify:"),
    ("camera", "microsoft.windows.camera:"),
    ("chrome", "chrome.exe"),
    ("edge", "msedge.exe"),
    ("word", "winword.exe"),
    ("excel", "excel.exe"),
    ("teams", "msteams:"),
    ("vscode", "code.exe"),
    ("slack", "slack:"),
    ("desktop", "shell:Desktop"),
    ("downloads", "shell:Downloads"),
    ("documents", "shell:Personal"),
    ("pictures", "shell:My Pictures"),
    ("videos", "shell:My Video"),
];

/// Names models often use for the same programs.
const ALIASES: &[(&str, &str)] = &[
    ("safari", "browser"),
    ("web browser", "browser"),
    ("default browser", "browser"),
    ("google chrome", "chrome"),
    ("microsoft edge", "edge"),
    ("microsoft word", "word"),
    ("microsoft excel", "excel"),
    ("microsoft teams", "teams"),
    ("visual studio code", "vscode"),
    ("vs code", "vscode"),
    ("finder", "files"),
    ("file explorer", "files"),
    ("system settings", "settings"),
    ("system preferences", "settings"),
    ("photo booth", "camera"),
    ("apple music", "music"),
];

impl WindowsApps {
    /// What to hand to the shell for a listed name.
    #[must_use]
    pub fn launch(name: &str) -> Option<&'static str> {
        LAUNCH
            .iter()
            .find(|(listed, _)| *listed == name)
            .map(|(_, target)| *target)
    }
}

impl Apps for WindowsApps {
    fn resolve(&self, name: &str) -> Option<String> {
        let lowered = name.to_lowercase();
        let spaced = lowered.split_whitespace().collect::<Vec<_>>().join(" ");
        let bare = spaced.strip_suffix(".app").unwrap_or(&spaced);
        let listed = ALIASES
            .iter()
            .find(|(alias, _)| *alias == bare)
            .map_or(bare, |(_, to)| *to);
        Self::launch(listed).map(|_| listed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_names_and_their_spellings_resolve() {
        let apps = WindowsApps;
        assert_eq!(apps.resolve("Notepad").as_deref(), Some("notepad"));
        assert_eq!(
            apps.resolve("  Google Chrome.app ").as_deref(),
            Some("chrome")
        );
        assert_eq!(apps.resolve("file explorer").as_deref(), Some("files"));
        assert_eq!(apps.resolve("Downloads").as_deref(), Some("downloads"));
        assert_eq!(apps.resolve("system settings").as_deref(), Some("settings"));
    }

    #[test]
    fn anything_else_is_refused() {
        let apps = WindowsApps;
        for name in [
            "regedit",
            "cmd.exe",
            "notepad.exe && calc",
            "C:\\Windows\\System32\\cmd.exe",
            "",
        ] {
            assert_eq!(apps.resolve(name), None, "{name}");
        }
    }

    #[test]
    fn each_listed_name_has_a_fixed_launch_target() {
        assert_eq!(WindowsApps::launch("notepad"), Some("notepad.exe"));
        assert_eq!(WindowsApps::launch("settings"), Some("ms-settings:"));
        assert_eq!(WindowsApps::launch("downloads"), Some("shell:Downloads"));
        assert_eq!(WindowsApps::launch("regedit"), None);
    }
}
