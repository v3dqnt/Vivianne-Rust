//! The two tables: what each model used, and what each day did.

use gpui_kit::component::table::Table;
use vivianne_ui_base::usage::report::Report;
use vivianne_ui_base::usage::tables;

use crate::parts::table;

pub fn by_model(report: &Report) -> Table {
    table("Usage by model", &tables::headers("Model"), tables::by_model(report))
}

pub fn by_day(report: &Report) -> Table {
    table("Usage by day", &tables::headers("Day"), tables::by_day(report))
}
