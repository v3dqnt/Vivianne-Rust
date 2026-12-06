//! A project's repository as the Git, Reviews and Issues pages need it: the branch, and what GitHub says about it.
//! What changed locally is the Changes page (`panels::history`). GitHub's text is written by strangers: an
//! interface draws names and titles as plain text.

pub mod actions;
pub mod github;
pub mod issues;
pub mod linear;
pub mod logs;
pub mod merge;
pub mod overview;
pub mod pulls;
pub mod releases;
pub mod review;
pub mod status;
