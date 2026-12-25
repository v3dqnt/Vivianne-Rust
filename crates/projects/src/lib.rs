//! Shared projects (Phase 0 and the rules of Phase 1 in `docs/plans/projects.md`). Everything here is pure: the
//! clock and ids are passed in, and storage is behind [`store::Store`].

pub mod about;
pub mod agent;
pub mod audit;
pub mod jobs;
pub mod join;
pub mod membership;
pub mod memory;
pub mod model;
pub mod page;
pub mod permission;
pub mod repository;
pub mod review;
#[cfg(any(test, feature = "scenarios"))]
pub mod scenarios;
pub mod service;
mod service_members;
mod service_reads;
pub use service_reads::Mine;
pub mod store;
pub mod sync;
pub mod wire;

pub use about::{About, Filter};
pub use model::{Lifecycle, Project, ProjectId, UserId, Visibility};
pub use permission::{Denied, Permission, Role};

#[cfg(test)]
mod tests {
    #[test]
    fn the_in_memory_store_passes_the_scenarios() {
        crate::scenarios::all(crate::memory::MemoryStore::default);
    }
}
