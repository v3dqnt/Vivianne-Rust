//! The hosted service: `projects`' rules over a database and HTTP.

pub mod answer;
pub mod api;
pub mod backend;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "sqlite")]
mod schema;
#[cfg(feature = "server")]
pub mod server;
pub mod sessions;
pub mod signin;
#[cfg(feature = "sqlite")]
pub mod sqlite;
