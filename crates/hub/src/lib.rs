//! The hosted service: `projects`' rules over a database and HTTP.

pub mod answer;
pub mod api;
pub mod backend;
pub mod limits;
pub mod people;
pub mod pictures;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "postgres")]
mod postgres_tls;
pub mod realtime;
#[cfg(feature = "sqlite")]
mod schema;
#[cfg(feature = "server")]
pub mod server;
pub mod session_jwt;
pub mod sessions;
pub mod signin;
#[cfg(feature = "sqlite")]
pub mod sqlite;
