//! The Memory page's port over the host's memory calls. The page lives in ui-settings and sees only plain data.

use std::path::Path;
use std::rc::Rc;

use vivianne_host::settings::memory::{self, hindsight};
use vivianne_ui_settings::{HindsightSettings, MemoryFacts, MemoryHit, MemoryPage, MemoryPort, Port, Work};

/// The memory of the project at `workspace`, the same store the chat's turns use (keyed by the folder's path).
pub fn port(workspace: &Path) -> Port {
    Some(Rc::new(ProjectMemory { root: workspace.display().to_string() }))
}

struct ProjectMemory {
    root: String,
}

impl ProjectMemory {
    fn work<T, F>(&self, work: impl FnOnce(String) -> F + Send + 'static) -> Work<T>
    where
        F: std::future::Future<Output = Result<T, String>> + Send + 'static,
    {
        let root = self.root.clone();
        Box::pin(async move { work(root).await })
    }
}

impl MemoryPort for ProjectMemory {
    fn facts(&self) -> Work<MemoryFacts> {
        self.work(|root| async move { Ok(memory::facts(&root).await) })
    }

    fn set_remember(&self, on: bool) -> Work<()> {
        self.work(move |root| async move { memory::set_remember(&root, on).await })
    }

    fn set_tidy(&self, on: bool) -> Work<()> {
        self.work(move |root| async move { memory::set_tidy(&root, on).await })
    }

    fn set_extract(&self, on: bool) -> Work<()> {
        self.work(move |root| async move { memory::set_extract(&root, on).await })
    }

    fn set_refuse_secrets(&self, on: bool) -> Work<()> {
        self.work(move |root| async move { memory::set_refuse_secrets(&root, on).await })
    }

    fn search(&self, query: String) -> Work<Vec<MemoryHit>> {
        self.work(move |root| async move { Ok(memory::search(&root, &query).await) })
    }

    fn hindsight(&self) -> Work<HindsightSettings> {
        Box::pin(hindsight::read())
    }

    fn save_hindsight(&self, settings: HindsightSettings, key: Option<String>) -> Work<HindsightSettings> {
        Box::pin(hindsight::save(settings, key))
    }

    fn test_hindsight(&self, settings: HindsightSettings) -> Work<String> {
        Box::pin(hindsight::test(settings))
    }

    fn save_pages(&self, pages: Vec<MemoryPage>) -> Work<Vec<MemoryPage>> {
        self.work(move |root| async move { memory::save_pages(&root, pages).await })
    }

    fn tidy_now(&self) -> Work<String> {
        self.work(|root| async move { memory::tidy_now(&root).await })
    }

    fn purge(&self) -> Work<()> {
        self.work(|root| async move { memory::purge(&root).await })
    }
}
