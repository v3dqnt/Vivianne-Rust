//! A project's repository as the Git, Reviews and Issues pages need it: the branch, and what GitHub says about it.
//! What changed locally is the Changes page (`panels::history`). GitHub's text is written by strangers: an
//! interface draws names and titles as plain text.

pub mod actions;
pub mod branch;
pub mod github;
pub mod handover;
pub mod issues;
mod issues_graph;
pub mod issues_write;
pub mod kept;
pub mod linear;
pub mod logs;
pub mod merge;
pub mod overview;
pub mod pulls;
mod pulls_graph;
pub mod releases;
pub mod review;
pub mod status;
pub mod submit;
pub mod working;
