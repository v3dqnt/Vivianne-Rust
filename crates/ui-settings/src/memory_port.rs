//! What the Memory page needs from the memory crate, as plain data and boxed futures. ui-settings does not depend on
//! `vivianne-memory`; the app's chat layer implements [`MemoryPort`] over the crate's real functions.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use crate::values::{MemoryHit, MemoryPage};

/// Work that runs off the UI thread and answers with a result the page can show.
pub type Work<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send>>;

pub use vivianne_ui_base::settings::memory::MemoryFacts;
pub use vivianne_ui_base::settings::memory::hindsight::{HindsightSettings, key_change as hindsight_key_change};

/// The memory of one project, and the Hindsight connection the app keeps for all of them. Every method is a real
/// call into the store.
pub trait MemoryPort {
    fn facts(&self) -> Work<MemoryFacts>;
    fn set_remember(&self, on: bool) -> Work<()>;
    fn set_tidy(&self, on: bool) -> Work<()>;
    fn set_extract(&self, on: bool) -> Work<()>;
    fn set_refuse_secrets(&self, on: bool) -> Work<()>;
    fn search(&self, query: String) -> Work<Vec<MemoryHit>>;
    fn hindsight(&self) -> Work<HindsightSettings>;
    /// `key`: `None` keeps the stored key; `Some` replaces it.
    fn save_hindsight(&self, settings: HindsightSettings, key: Option<String>) -> Work<HindsightSettings>;
    fn test_hindsight(&self, settings: HindsightSettings) -> Work<String>;
    /// Replaces the project's pages; answers with them as the store cleaned them.
    fn save_pages(&self, pages: Vec<MemoryPage>) -> Work<Vec<MemoryPage>>;
    /// A tidy-up pass now; answers with what it did, in words.
    fn tidy_now(&self) -> Work<String>;
    /// Erases everything the project remembers.
    fn purge(&self) -> Work<()>;
}

/// The port a Memory page is given; `None` when no project is open, so the page can say so.
pub type Port = Option<Rc<dyn MemoryPort>>;
