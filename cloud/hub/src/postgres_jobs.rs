//! Runs the statements of `jobs` on Postgres: the tables `cloud/supabase/migrations/0015_jobs.sql` makes. A child of
//! `postgres`, so it uses that module's one connection.

use tokio_postgres::types::{ToSql, Type};
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::jobs::{Cell, Cells};

fn values(cells: &[Cell]) -> Vec<&(dyn ToSql + Sync)> {
    cells
        .iter()
        .map(|c| match c {
            Cell::Text(v) => v as &(dyn ToSql + Sync),
            Cell::Int(v) => v,
            Cell::Bytes(v) => v,
        })
        .collect()
}

impl Cells for Postgres {
    fn change(&self, sql: &str, cells: &[Cell]) -> Stored<u64> {
        self.with(async |c| c.execute(sql, &values(cells)).await.map_err(unavailable))
    }

    fn read(&self, sql: &str, cells: &[Cell]) -> Stored<Vec<Vec<Cell>>> {
        self.with(async |c| {
            let rows = c.query(sql, &values(cells)).await.map_err(unavailable)?;
            rows.iter()
                .map(|row| {
                    row.columns()
                        .iter()
                        .enumerate()
                        .map(|(at, column)| {
                            match *column.type_() {
                                Type::TEXT => row.try_get(at).map(Cell::Text),
                                Type::BYTEA => row.try_get(at).map(Cell::Bytes),
                                _ => row.try_get(at).map(Cell::Int),
                            }
                            .map_err(unavailable)
                        })
                        .collect()
                })
                .collect()
        })
    }
}
