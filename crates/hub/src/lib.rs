//! The hosted service: `projects`' rules over a database and HTTP.

pub mod api;
mod schema;
pub mod server;
pub mod sessions;
pub mod signin;
pub mod sqlite;
