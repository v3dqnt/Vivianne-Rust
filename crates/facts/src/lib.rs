//! The memory itself, the same code on a computer and in the account service. See README.md.

// Its patterns are fixed, and a test compiles them all.
pub mod deeds;
#[allow(clippy::expect_used)]
pub mod defense;
pub mod desk;
pub mod facts;
mod file;
pub mod shape;
// Brought from the old app as they were; these are style lints they were not written against.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
pub mod temporal;
pub mod words;
