//! The hosted service: `projects`' rules over a database and HTTP.

pub mod answer;
pub mod api;
pub mod apps;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod apps_tests;
pub mod backend;
pub mod cloud;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod cloud_tests;
pub mod devices;
pub mod friends;
mod friends_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod friends_tests;
pub mod github;
pub mod jobs;
mod jobs_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod jobs_tests;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod jobs_versions_tests;
pub mod keys;
pub mod limits;
mod machine_calls;
mod machines;
pub mod memory;
mod memory_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod memory_tests;
mod outside;
mod page_answer;
pub mod page_api;
pub mod pages;
pub mod people;
pub mod pictures;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "postgres")]
mod postgres_tls;
pub mod realtime;
mod review_answer;
pub mod review_api;
pub mod reviews;
pub mod sandbox;
#[cfg(feature = "sqlite")]
mod schema;
pub mod search;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod search_tests;
#[cfg(feature = "server")]
pub mod server;
pub mod session_jwt;
pub mod sessions;
pub mod showcase;
mod showcase_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod showcase_tests;
pub mod signin;
mod slim;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(feature = "sqlite")]
mod sqlite_showcase;
pub mod threads;
mod threads_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod threads_tests;
pub mod usage;
mod usage_api;
#[cfg(test)]
#[cfg(feature = "sqlite")]
mod usage_tests;
mod uses;
mod waiting;
#[cfg(test)]
mod waiting_tests;
