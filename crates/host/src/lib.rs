//! The app's logic, with no drawing code. The old screens and the TypeScript interface both stand on it.
// Style lints this crate has not been tidied for yet; tidy them as the code is reworked.
#![allow(
    clippy::assigning_clones,
    clippy::borrow_as_ptr,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::collapsible_if,
    clippy::doc_markdown,
    clippy::duration_suboptimal_units,
    clippy::enum_variant_names,
    clippy::float_cmp,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::implicit_clone,
    clippy::implicit_hasher,
    clippy::items_after_statements,
    clippy::items_after_test_module,
    clippy::manual_checked_ops,
    clippy::manual_let_else,
    clippy::manual_midpoint,
    clippy::manual_option_zip,
    clippy::many_single_char_names,
    clippy::map_unwrap_or,
    clippy::match_wildcard_for_single_variants,
    clippy::must_use_candidate,
    clippy::needless_lifetimes,
    clippy::needless_pass_by_value,
    clippy::nonminimal_bool,
    clippy::question_mark,
    clippy::redundant_closure_for_method_calls,
    clippy::semicolon_if_nothing_returned,
    clippy::similar_names,
    clippy::single_match_else,
    clippy::struct_excessive_bools,
    clippy::too_many_lines,
    clippy::type_complexity,
    clippy::unnecessary_wraps,
    clippy::unreadable_literal
)]

mod account;
pub mod app;
pub mod characters;
pub mod chat;
pub mod dates;
pub mod explore;
/// The Git client's engine, for the interfaces.
pub use vivianne_git as git;
pub mod machines;
pub mod notify;
pub mod pairing;
pub mod panels;
pub mod saved;
pub mod services;
pub mod settings;
pub mod source;
pub mod suggest;
pub mod superbot;
pub mod sync;
pub mod text;
pub mod theme;
pub mod tuning;
pub mod usage;
pub mod voice;
pub mod work;
pub mod worst;
