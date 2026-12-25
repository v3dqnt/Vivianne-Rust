//! The project store on Postgres, for a host that keeps no disk. The tables are `cloud/supabase/migrations/0002_hub.sql`.
//! A commit is one transaction that first takes one lock for the whole service, so a guard that held still holds
//! when its writes land.
//!
//! Connect with a session connection (Supabase: the session pooler, port 5432): the schema to look in is set once
//! per connection. Through a transaction pooler that setting is lost and every call fails, closed.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::runtime::Runtime;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Config, GenericClient, Transaction};
use tokio_postgres_rustls::MakeRustlsConnect;
use vivianne_projects::about::{Filter, searchable};
use vivianne_projects::audit;
use vivianne_projects::join::{JoinRequest, State};
use vivianne_projects::membership::{Membership, Status, Transfer};
use vivianne_projects::model::{Lifecycle, Project, ProjectId, UserId, Visibility};
use vivianne_projects::store::{Guard, MAX_PAGE, Store, StoreError, Stored, Write};

use crate::backend::{Backend, unavailable};
use crate::postgres_tls::tls;
use crate::sessions::{new_token, plain_name, token_hash};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// Held to the end of each writing transaction. Any number, as long as every writer uses the same one.
// ponytail: one lock for all writes, as SQLite does; one per project if writes ever queue.
const WRITING: i64 = 0x7669_7668_7562;

type Params<'a> = &'a [&'a (dyn ToSql + Sync)];

pub struct Postgres {
    config: Config,
    tls: MakeRustlsConnect,
    /// The schema the tables are in.
    schema: String,
    /// Its own, so the synchronous [`Store`] can be called from anywhere, inside another runtime too.
    runtime: Runtime,
    /// Opened when first needed, and again if it has dropped.
    client: Mutex<Option<Client>>,
    /// Who may decide held projects (`HUB_REVIEWERS`).
    reviewers: Vec<UserId>,
}

impl std::fmt::Debug for Postgres {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The configuration holds the password.
        f.debug_struct("Postgres").finish_non_exhaustive()
    }
}

/// What went wrong with the database, for the log: its code and message, or the chain of causes. Never the
/// detail, which can repeat a row's values.
fn lost(error: &tokio_postgres::Error) -> StoreError {
    if let Some(db) = error.as_db_error() {
        return unavailable(format_args!(
            "database {}: {}",
            db.code().code(),
            db.message()
        ));
    }
    let mut said = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(next) = cause {
        said = format!("{said}: {next}");
        cause = next.source();
    }
    unavailable(said)
}

fn number(value: u64) -> Stored<i64> {
    i64::try_from(value).map_err(unavailable)
}

/// An expiry past what a column holds means it does not expire in practice.
fn until(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn encode(value: &impl Serialize) -> Stored<String> {
    serde_json::to_string(value).map_err(unavailable)
}

fn page(limit: usize) -> Stored<i64> {
    i64::try_from(limit.min(MAX_PAGE)).map_err(unavailable)
}

/// `text` as a `LIKE` pattern that finds it anywhere, with nothing in it read as a wildcard.
fn containing(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

async fn texts(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<Vec<String>> {
    let rows = c.query(sql, args).await.map_err(|e| lost(&e))?;
    rows.iter()
        .map(|row| row.try_get(0).map_err(|e| lost(&e)))
        .collect()
}

async fn scalar(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<Option<i64>> {
    let row = c.query_opt(sql, args).await.map_err(|e| lost(&e))?;
    row.map(|row| row.try_get(0).map_err(|e| lost(&e)))
        .transpose()
}

async fn run(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<u64> {
    c.execute(sql, args).await.map_err(|e| lost(&e))
}

async fn found(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<bool> {
    Ok(c.query_opt(sql, args)
        .await
        .map_err(|e| lost(&e))?
        .is_some())
}

async fn member_count(c: &impl GenericClient, project: &ProjectId) -> Stored<usize> {
    let n = scalar(
        c,
        "SELECT COUNT(*) FROM hub_members WHERE project = $1 AND NOT removed",
        &[&project.0],
    )
    .await?;
    usize::try_from(n.unwrap_or(0)).map_err(unavailable)
}

async fn holds(tx: &Transaction<'_>, guard: &Guard) -> Stored<bool> {
    Ok(match guard {
        Guard::Project(id, revision) => {
            let sql = "SELECT revision FROM hub_projects WHERE id = $1";
            scalar(tx, sql, &[&id.0]).await? == Some(number(*revision)?)
        }
        Guard::Member(project, user, revision) => {
            let sql = "SELECT revision FROM hub_members WHERE project = $1 AND member = $2";
            scalar(tx, sql, &[&project.0, &user.0]).await? == Some(number(*revision)?)
        }
        Guard::Members(project, count) => member_count(tx, project).await? == *count,
    })
}

/// A new record has revision 1; a change follows the stored one by exactly one.
fn follows(stored: Option<i64>, written: u64) -> Stored<()> {
    if stored.map_or(1, |r| r + 1) == number(written)? {
        Ok(())
    } else {
        Err(StoreError::Conflict)
    }
}

async fn apply_project(tx: &Transaction<'_>, p: &Project) -> Stored<()> {
    let sql = "SELECT revision FROM hub_projects WHERE id = $1";
    follows(scalar(tx, sql, &[&p.id.0]).await?, p.revision)?;
    let sql = "SELECT 1 FROM hub_projects WHERE slug = $1 AND id <> $2";
    if found(tx, sql, &[&p.slug, &p.id.0]).await? {
        return Err(StoreError::SlugTaken);
    }
    let listed = p.visibility == Visibility::Public && p.lifecycle == Lifecycle::Active;
    run(
        tx,
        "INSERT INTO hub_projects (id, slug, listed, revision, category, search, data) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (id) DO UPDATE SET slug = $2, listed = $3, revision = $4, category = $5, search = $6, \
         data = $7",
        &[
            &p.id.0,
            &p.slug,
            &listed,
            &number(p.revision)?,
            &p.about.category,
            &searchable(p),
            &encode(p)?,
        ],
    )
    .await
    .map(|_| ())
}

async fn apply_member(tx: &Transaction<'_>, m: &Membership) -> Stored<()> {
    let sql = "SELECT revision FROM hub_members WHERE project = $1 AND member = $2";
    follows(
        scalar(tx, sql, &[&m.project.0, &m.user.0]).await?,
        m.revision,
    )?;
    let removed = m.status == Status::Removed;
    run(
        tx,
        "INSERT INTO hub_members (project, member, removed, revision, data) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (project, member) DO UPDATE SET removed = $3, revision = $4, data = $5",
        &[
            &m.project.0,
            &m.user.0,
            &removed,
            &number(m.revision)?,
            &encode(m)?,
        ],
    )
    .await
    .map(|_| ())
}

async fn apply_join(tx: &Transaction<'_>, j: &JoinRequest) -> Stored<()> {
    let sql = "SELECT revision FROM hub_joins WHERE id = $1";
    follows(scalar(tx, sql, &[&j.id]).await?, j.revision)?;
    let pending = j.state == State::Pending;
    // One live request per person and project; the lock is held while this looks.
    if pending {
        let sql = "SELECT 1 FROM hub_joins WHERE project = $1 AND member = $2 AND pending AND id <> $3 \
                   AND expires_at > $4";
        let at = number(j.created_at)?;
        if found(tx, sql, &[&j.project.0, &j.user.0, &j.id, &at]).await? {
            return Err(StoreError::Conflict);
        }
    }
    run(
        tx,
        "INSERT INTO hub_joins (id, project, member, pending, created_at, expires_at, revision, data) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (id) DO UPDATE SET project = $2, member = $3, pending = $4, created_at = $5, \
         expires_at = $6, revision = $7, data = $8",
        &[
            &j.id,
            &j.project.0,
            &j.user.0,
            &pending,
            &number(j.created_at)?,
            &until(j.expires_at),
            &number(j.revision)?,
            &encode(j)?,
        ],
    )
    .await
    .map(|_| ())
}

async fn apply(tx: &Transaction<'_>, write: &Write) -> Stored<()> {
    match write {
        Write::Project(p) => apply_project(tx, p).await,
        Write::Member(m) => apply_member(tx, m).await,
        Write::Join(j) => apply_join(tx, j).await,
        Write::Transfer(project, Some(transfer)) => run(
            tx,
            "INSERT INTO hub_transfers (project, data) VALUES ($1, $2) \
             ON CONFLICT (project) DO UPDATE SET data = $2",
            &[&project.0, &encode(transfer)?],
        )
        .await
        .map(|_| ()),
        Write::Transfer(project, None) => run(
            tx,
            "DELETE FROM hub_transfers WHERE project = $1",
            &[&project.0],
        )
        .await
        .map(|_| ()),
        Write::Block(project, user) => run(
            tx,
            "INSERT INTO hub_blocks (project, member) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            &[&project.0, &user.0],
        )
        .await
        .map(|_| ()),
        Write::Key {
            user,
            key,
            resource,
        } => {
            let used = run(
                tx,
                "INSERT INTO hub_keys (member, key, resource) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
                &[&user.0, key, resource],
            )
            .await?;
            if used == 0 {
                return Err(StoreError::Conflict);
            }
            Ok(())
        }
    }
}

impl Postgres {
    /// `address` is a connection string. `extra_root` is a certificate (PEM) the server's chain ends in, for a
    /// provider with its own authority. The connection is always encrypted and the certificate checked. Nothing is
    /// contacted yet.
    pub fn new(address: &str, schema: &str, extra_root: Option<&str>) -> Result<Self, String> {
        // The parse error could repeat the string, which holds the password.
        let mut config: Config = address
            .parse()
            .map_err(|_| "the database connection string is not one".to_owned())?;
        config.ssl_mode(tokio_postgres::config::SslMode::Require);
        config.connect_timeout(CONNECT_TIMEOUT);
        let plain = !schema.is_empty()
            && schema
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !plain {
            return Err("a schema name is lower case letters, digits and _".to_owned());
        }
        // Before the runtime exists: dropping one inside another runtime panics.
        let tls = tls(extra_root)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            config,
            tls,
            schema: schema.to_owned(),
            runtime,
            client: Mutex::new(None),
            reviewers: crate::reviews::reviewers_from_env(),
        })
    }

    async fn connect(&self) -> Stored<Client> {
        let (client, connection) = self
            .config
            .connect(self.tls.clone())
            .await
            .map_err(|e| lost(&e))?;
        self.runtime.spawn(async move {
            if let Err(error) = connection.await {
                lost(&error);
            }
        });
        client
            .batch_execute(&format!("SET search_path TO \"{}\"", self.schema))
            .await
            .map_err(|e| lost(&e))?;
        Ok(client)
    }

    /// Runs `work` on the connection.
    fn with<T: Send>(&self, work: impl AsyncFnOnce(&mut Client) -> Stored<T> + Send) -> Stored<T> {
        let mut held = self.client.lock().unwrap_or_else(PoisonError::into_inner);
        let held = &mut *held;
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    self.runtime.block_on(async {
                        let mut client = match held.take().filter(|c| !c.is_closed()) {
                            Some(client) => client,
                            None => self.connect().await?,
                        };
                        // Given up on after QUERY_TIMEOUT, connection dropped: the next call connects afresh.
                        match tokio::time::timeout(QUERY_TIMEOUT, work(&mut client)).await {
                            Ok(done) => {
                                *held = Some(client);
                                done
                            }
                            Err(_) => {
                                Err(unavailable(format!("a query ran past {QUERY_TIMEOUT:?}")))
                            }
                        }
                    })
                })
                .join()
                .unwrap_or(Err(StoreError::Unavailable))
        })
    }

    fn records<T: DeserializeOwned>(&self, sql: &str, args: Params<'_>) -> Stored<Vec<T>> {
        let found = self.with(async |c| texts(c, sql, args).await)?;
        found
            .iter()
            .map(|data| serde_json::from_str(data).map_err(unavailable))
            .collect()
    }

    fn record<T: DeserializeOwned>(&self, sql: &str, args: Params<'_>) -> Stored<Option<T>> {
        Ok(self.records(sql, args)?.into_iter().next())
    }

    fn text(&self, sql: &str, args: Params<'_>) -> Stored<Option<String>> {
        Ok(self
            .with(async |c| texts(c, sql, args).await)?
            .into_iter()
            .next())
    }
}

impl Backend for Postgres {
    fn issue_token(&self, user: &UserId, now: u64, lifetime_ms: u64) -> Stored<String> {
        let token = new_token(user)?;
        let (hash, ends) = (token_hash(&token), until(now.saturating_add(lifetime_ms)));
        self.with(async |c| {
            // Expired tokens are of no use to anyone: cleared as a new one is made, so the table does not grow.
            let gone = until(now);
            run(
                c,
                "DELETE FROM hub_sessions WHERE expires_at <= $1",
                &[&gone],
            )
            .await?;
            let sql = "INSERT INTO hub_sessions (hash, member, expires_at) VALUES ($1, $2, $3)";
            run(c, sql, &[&hash, &user.0, &ends]).await
        })?;
        Ok(token)
    }

    fn user_of(&self, token: &str, now: u64) -> Stored<Option<UserId>> {
        let sql = "SELECT member FROM hub_sessions WHERE hash = $1 AND expires_at > $2";
        Ok(self
            .text(sql, &[&token_hash(token), &until(now)])?
            .map(UserId))
    }

    fn revoke_token(&self, token: &str) -> Stored<()> {
        let hash = token_hash(token);
        self.with(async |c| run(c, "DELETE FROM hub_sessions WHERE hash = $1", &[&hash]).await)
            .map(|_| ())
    }

    fn set_name(&self, user: &UserId, name: &str) -> Stored<()> {
        let Some(name) = plain_name(name) else {
            return Ok(());
        };
        self.with(async |c| {
            let sql = "INSERT INTO hub_people (member, name) VALUES ($1, $2) \
                       ON CONFLICT (member) DO NOTHING";
            run(c, sql, &[&user.0, &name]).await
        })
        .map(|_| ())
    }

    fn name_of(&self, user: &UserId) -> Stored<Option<String>> {
        self.text("SELECT name FROM hub_people WHERE member = $1", &[&user.0])
    }
}

impl Store for Postgres {
    fn project(&self, id: &ProjectId) -> Stored<Option<Project>> {
        self.record("SELECT data FROM hub_projects WHERE id = $1", &[&id.0])
    }

    fn public_projects(
        &self,
        filter: &Filter,
        after: Option<&str>,
        limit: usize,
    ) -> Stored<Vec<Project>> {
        self.records(
            "SELECT data FROM hub_projects WHERE listed AND slug > $1 AND ($2 = '' OR category = $2) \
             AND search LIKE $3 ESCAPE '\\' ORDER BY slug LIMIT $4",
            &[
                &after.unwrap_or(""),
                &filter.category(),
                &containing(filter.text()),
                &page(limit)?,
            ],
        )
    }

    fn memberships_of(&self, user: &UserId, limit: usize) -> Stored<Vec<Membership>> {
        self.records(
            "SELECT data FROM hub_members WHERE member = $1 AND NOT removed ORDER BY project LIMIT $2",
            &[&user.0, &page(limit)?],
        )
    }

    fn pending_joins_by(&self, user: &UserId, now: u64, limit: usize) -> Stored<Vec<JoinRequest>> {
        self.records(
            "SELECT data FROM hub_joins WHERE member = $1 AND pending AND expires_at > $2 \
             ORDER BY created_at, id LIMIT $3",
            &[&user.0, &number(now)?, &page(limit)?],
        )
    }

    fn member(&self, project: &ProjectId, user: &UserId) -> Stored<Option<Membership>> {
        self.record(
            "SELECT data FROM hub_members WHERE project = $1 AND member = $2",
            &[&project.0, &user.0],
        )
    }

    fn member_count(&self, project: &ProjectId) -> Stored<usize> {
        self.with(async |c| member_count(c, project).await)
    }

    fn members(
        &self,
        project: &ProjectId,
        after: Option<&UserId>,
        limit: usize,
    ) -> Stored<Vec<Membership>> {
        self.records(
            "SELECT data FROM hub_members WHERE project = $1 AND member > $2 ORDER BY member LIMIT $3",
            &[
                &project.0,
                &after.map_or("", |u| u.0.as_str()),
                &page(limit)?,
            ],
        )
    }

    fn join(&self, id: &str) -> Stored<Option<JoinRequest>> {
        self.record("SELECT data FROM hub_joins WHERE id = $1", &[&id])
    }

    fn joins_of(&self, project: &ProjectId, user: &UserId) -> Stored<Vec<JoinRequest>> {
        self.records(
            "SELECT data FROM hub_joins WHERE project = $1 AND member = $2",
            &[&project.0, &user.0],
        )
    }

    fn pending_joins(
        &self,
        project: &ProjectId,
        now: u64,
        limit: usize,
    ) -> Stored<Vec<JoinRequest>> {
        self.records(
            "SELECT data FROM hub_joins WHERE project = $1 AND pending AND expires_at > $2 \
             ORDER BY created_at, id LIMIT $3",
            &[
                &project.0,
                &number(now)?,
                &i64::try_from(limit).unwrap_or(i64::MAX),
            ],
        )
    }

    fn transfer(&self, project: &ProjectId) -> Stored<Option<Transfer>> {
        self.record(
            "SELECT data FROM hub_transfers WHERE project = $1",
            &[&project.0],
        )
    }

    fn is_blocked(&self, project: &ProjectId, user: &UserId) -> Stored<bool> {
        self.with(async |c| {
            let sql = "SELECT 1 FROM hub_blocks WHERE project = $1 AND member = $2";
            found(c, sql, &[&project.0, &user.0]).await
        })
    }

    fn audit(&self, project: &ProjectId, limit: usize) -> Stored<Vec<audit::Event>> {
        let mut events: Vec<audit::Event> = self.records(
            "SELECT data FROM hub_audit WHERE project = $1 ORDER BY seq DESC LIMIT $2",
            &[&project.0, &page(limit)?],
        )?;
        events.reverse();
        Ok(events)
    }

    fn key(&self, user: &UserId, key: &str) -> Stored<Option<String>> {
        self.text(
            "SELECT resource FROM hub_keys WHERE member = $1 AND key = $2",
            &[&user.0, &key],
        )
    }

    fn commit(
        &self,
        guards: Vec<Guard>,
        writes: Vec<Write>,
        events: Vec<audit::Event>,
    ) -> Stored<()> {
        self.with(async |client| {
            // Dropping the transaction on any early return rolls it back.
            let tx = client.transaction().await.map_err(|e| lost(&e))?;
            run(&tx, "SELECT pg_advisory_xact_lock($1)", &[&WRITING]).await?;
            for guard in &guards {
                if !holds(&tx, guard).await? {
                    return Err(StoreError::Conflict);
                }
            }
            for write in &writes {
                apply(&tx, write).await?;
            }
            for event in &events {
                let sql = "INSERT INTO hub_audit (project, data) VALUES ($1, $2)";
                run(&tx, sql, &[&event.project.0, &encode(event)?]).await?;
            }
            tx.commit().await.map_err(|e| lost(&e))
        })
    }
}

#[path = "postgres_friends.rs"]
mod friends_on_postgres;
#[path = "postgres_jobs.rs"]
mod jobs_on_postgres;
#[path = "postgres_memory.rs"]
mod memory_on_postgres;
#[path = "postgres_pages.rs"]
mod pages_on_postgres;
#[path = "postgres_people.rs"]
mod people_on_postgres;
#[path = "postgres_reviews.rs"]
mod reviews_on_postgres;
#[path = "postgres_showcase.rs"]
mod showcase;
#[cfg(test)]
#[path = "postgres_tests.rs"]
mod tests;
#[path = "postgres_threads.rs"]
mod threads_on_postgres;
#[path = "postgres_usage.rs"]
mod usage_on_postgres;
