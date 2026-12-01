//! The history on disk: an append-only log and the contents beside it, named by their hash. Several processes may
//! write one history; a lock file lets one append at a time, and is held only while it does.

use std::collections::HashMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead as _, BufReader, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The format of the log; a higher number is a newer build's, and is neither read nor written (R3.5).
const FORMAT: u32 = 1;
/// The most entries kept. Past it the older half goes.
const MOST_ENTRIES: usize = 20_000;
/// The longest the lock is waited for: it is only ever held for one append or one rewrite.
const LOCK_WAIT: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 10 });
/// Bytes looked at for a NUL before content is taken to be text, as git does.
const BINARY_PROBE: usize = 8000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A file larger than this is listed without its content.
    pub file_bytes: usize,
    /// Contents past this are dropped, oldest first; their entries stay.
    pub total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            file_bytes: 2 * 1024 * 1024,
            total_bytes: 500 * 1024 * 1024,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the edit history was saved by a newer version (format {0}) and is left as it is")]
    Newer(u32),
    #[error("the edit history could not be read or written: {0}")]
    Io(#[from] std::io::Error),
    #[error("the edit history is damaged: {0}")]
    Damaged(String),
    #[error("no edit history is kept here: {0}")]
    Refused(&'static str),
}

/// A file's content at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    /// There was no file.
    Absent,
    Stored {
        hash: String,
        size: u64,
    },
    /// Binary or too large: known by its hash, not kept.
    Omitted {
        hash: String,
        size: u64,
    },
}

impl Content {
    fn hash(&self) -> Option<&str> {
        match self {
            Self::Absent => None,
            Self::Stored { hash, .. } | Self::Omitted { hash, .. } => Some(hash),
        }
    }

    /// Whether both sides hold the same bytes.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.hash() == other.hash()
    }
}

/// How sure it is who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A file tool of the thread's agent, seen on both sides of the call.
    Tool,
    /// Found changed while only that thread was running in the folder.
    Run,
    /// Found changed while more than one run was in the folder.
    Unclear,
    /// Changed with no run: another program, or the person.
    Outside,
}

/// What caused a change, as far as it is known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<u64>,
    /// The first line of the message that started the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Counts up from 1, in the order entries were written.
    pub seq: u64,
    pub at_ms: u64,
    /// Within the project, with `/` between folders.
    pub path: String,
    pub before: Content,
    pub after: Content,
    pub source: Source,
    #[serde(flatten)]
    pub origin: Origin,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Line {
    Entry(Entry),
    /// What a file held, noted without an entry: a commit, or the state before the first change.
    Seen {
        path: String,
        content: Content,
    },
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
    /// Counts the rewrites, so a reader knows its place in the file means nothing any more.
    #[serde(default)]
    generation: u64,
}

/// What has been read of the log so far.
#[derive(Default)]
struct Read {
    generation: u64,
    offset: u64,
    lines: usize,
    entries: Vec<Entry>,
    last: HashMap<String, Content>,
}

pub struct Store {
    dir: PathBuf,
    limits: Limits,
    read: Mutex<Read>,
    /// This call made the history.
    new: bool,
    most_entries: usize,
    /// Roughly how many bytes of contents are kept; `u64::MAX` until they are counted.
    held: AtomicU64,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

/// The right to append. Dropping it lets go.
struct Locked(File);

impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// `value` as one line of the log.
fn line_of(value: &impl Serialize) -> Result<Vec<u8>, Error> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| Error::Damaged(e.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn private(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

impl Store {
    /// Opens the history kept in `dir`, making it when there is none.
    ///
    /// # Errors
    /// The folder cannot be used, or its log is a newer build's.
    pub fn open(dir: PathBuf, limits: Limits) -> Result<Self, Error> {
        private(&dir)?;
        private(&dir.join("blobs"))?;
        let store = Self {
            dir,
            limits,
            read: Mutex::new(Read::default()),
            new: false,
            most_entries: MOST_ENTRIES,
            held: AtomicU64::new(u64::MAX),
        };
        let mut new = false;
        let held = store.lock()?;
        let log = store.log();
        // Only a log that is not there may be made. One that cannot be read now is left as it is.
        let text = match std::fs::read(&log) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        match text.iter().position(|b| *b == b'\n') {
            // Nothing, or a first line that never finished.
            None => {
                std::fs::write(
                    &log,
                    line_of(&Header {
                        format: FORMAT,
                        generation: 0,
                    })?,
                )?;
                new = true;
            }
            Some(end) => {
                let header: Header = serde_json::from_slice(&text[..end])
                    .map_err(|e| Error::Damaged(e.to_string()))?;
                if header.format > FORMAT {
                    return Err(Error::Newer(header.format));
                }
            }
        }
        drop(held);
        Ok(Self { new, ..store })
    }

    /// Whether opening it made it.
    #[must_use]
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Runs `work` while no other writer of this history is.
    pub(super) fn locked<T>(&self, work: impl FnOnce() -> T) -> Result<T, Error> {
        let _held = self.lock()?;
        Ok(work())
    }

    #[must_use]
    pub fn is_new(&self) -> bool {
        self.new
    }

    fn log(&self) -> PathBuf {
        self.dir.join("log.jsonl")
    }

    fn lock(&self) -> Result<Locked, Error> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.dir.join("edits.lock"))?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Locked(file)),
                Err(TryLockError::WouldBlock) if started.elapsed() < LOCK_WAIT => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
                }
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        }
    }

    /// Takes in what has been appended since the last look. `held` says no one else is writing, so a last line without
    /// its end was torn and is cut off.
    fn refresh(&self, read: &mut Read, held: bool) -> Result<(), Error> {
        let mut file = OpenOptions::new().read(true).write(held).open(self.log())?;
        // Looked at every time: another process may have rewritten it, perhaps in a newer format.
        let mut first = Vec::new();
        BufReader::new(&file).read_until(b'\n', &mut first)?;
        let header: Header =
            serde_json::from_slice(&first).map_err(|e| Error::Damaged(e.to_string()))?;
        if header.format > FORMAT {
            return Err(Error::Newer(header.format));
        }
        if header.generation != read.generation {
            *read = Read {
                generation: header.generation,
                ..Read::default()
            };
        }
        file.seek(SeekFrom::Start(read.offset))?;
        let mut new = Vec::new();
        file.read_to_end(&mut new)?;
        let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1);
        for line in new[..whole].split(|b| *b == b'\n') {
            read.lines += 1;
            match serde_json::from_slice::<Line>(line) {
                Ok(Line::Entry(entry)) => {
                    read.last.insert(entry.path.clone(), entry.after.clone());
                    read.entries.push(entry);
                }
                Ok(Line::Seen { path, content }) => {
                    read.last.insert(path, content);
                }
                // The header, the empty end, or a line damaged long ago.
                Err(_) => {}
            }
        }
        read.offset += whole as u64;
        if held && whole < new.len() {
            file.set_len(read.offset)?;
        }
        Ok(())
    }

    fn append(&self, read: &mut Read, line: &Line) -> Result<(), Error> {
        let bytes = line_of(line)?;
        let mut log = OpenOptions::new().append(true).open(self.log())?;
        log.write_all(&bytes)?;
        log.flush()?;
        drop(log);
        self.refresh(read, true)?;
        // Notes of what files hold count too, or they alone could grow it without end.
        if read.entries.len() > self.most_entries || read.lines > self.most_entries * 4 {
            self.compact(read)?;
        }
        Ok(())
    }

    /// Rewrites the log with the newer half of the entries and what every file was last known to hold. The caller
    /// holds the lock. Whole or not at all (R3.4).
    fn compact(&self, read: &mut Read) -> Result<(), Error> {
        let drop_first = read.entries.len().saturating_sub(self.most_entries / 2);
        let mut bytes = line_of(&Header {
            format: FORMAT,
            generation: read.generation + 1,
        })?;
        for entry in &read.entries[drop_first..] {
            bytes.extend(line_of(&Line::Entry(entry.clone()))?);
        }
        // After the entries, so a file's last known content is not an older entry's.
        for (path, content) in &read.last {
            bytes.extend(line_of(&Line::Seen {
                path: path.clone(),
                content: content.clone(),
            })?);
        }
        let part = self
            .log()
            .with_extension(format!("{}.part", std::process::id()));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, self.log())?;
        self.refresh(read, true)
    }

    /// Every entry, oldest first.
    ///
    /// # Errors
    /// The log cannot be read.
    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        self.with_entries(<[Entry]>::to_vec)
    }

    /// What `look` makes of every entry, oldest first, without copying them.
    ///
    /// # Errors
    /// The log cannot be read.
    pub(super) fn with_entries<T>(&self, look: impl FnOnce(&[Entry]) -> T) -> Result<T, Error> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, false)?;
        Ok(look(&read.entries))
    }

    /// The newest entry's number, 0 with none. Copies nothing.
    ///
    /// # Errors
    /// The log cannot be read.
    pub(super) fn newest(&self) -> Result<u64, Error> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, false)?;
        Ok(read.entries.last().map_or(0, |entry| entry.seq))
    }

    /// What `path` held when it was last recorded or noted.
    ///
    /// # Errors
    /// The log cannot be read.
    pub fn last(&self, path: &str) -> Result<Option<Content>, Error> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, false)?;
        Ok(read.last.get(path).cloned())
    }

    /// Every path anything is known of.
    ///
    /// # Errors
    /// The log cannot be read.
    pub fn known(&self) -> Result<Vec<String>, Error> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, false)?;
        Ok(read.last.keys().cloned().collect())
    }

    /// Keeps `bytes` and says what they are. Binary and oversized content is named and not kept.
    ///
    /// # Errors
    /// The content cannot be written.
    pub fn put(&self, bytes: &[u8]) -> Result<Content, Error> {
        let (hash, size) = (hex(bytes), bytes.len() as u64);
        if bytes.len() > self.limits.file_bytes
            || bytes[..bytes.len().min(BINARY_PROBE)].contains(&0)
        {
            return Ok(Content::Omitted { hash, size });
        }
        let blob = self.dir.join("blobs").join(&hash);
        if std::fs::metadata(&blob).is_ok_and(|kept| kept.len() == size) {
            // Used again, so not the oldest any more.
            if let Ok(file) = OpenOptions::new().write(true).open(&blob) {
                let _ = file.set_modified(std::time::SystemTime::now());
            }
        } else {
            // Whole or not at all (R3.4). Its own name, since two threads may keep the same content at once.
            static PARTS: AtomicUsize = AtomicUsize::new(0);
            let part = blob.with_extension(format!(
                "{}-{}.part",
                std::process::id(),
                PARTS.fetch_add(1, Ordering::Relaxed)
            ));
            let mut file = File::create(&part)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&part, &blob)?;
            let _ = self
                .held
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |held| {
                    (held != u64::MAX).then(|| held.saturating_add(size))
                });
        }
        Ok(Content::Stored { hash, size })
    }

    /// The bytes of a content, while they are still kept.
    #[must_use]
    pub fn read(&self, content: &Content) -> Option<Vec<u8>> {
        let Content::Stored { hash, .. } = content else {
            return None;
        };
        // The hash came from a file; it names a file here only when it is one.
        (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| std::fs::read(self.dir.join("blobs").join(hash)).ok())
            .flatten()
    }

    /// Notes what `path` holds without calling it a change.
    ///
    /// # Errors
    /// The log cannot be read or written.
    pub fn seen(&self, path: &str, content: Content) -> Result<(), Error> {
        let _held = self.lock()?;
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, true)?;
        if read
            .last
            .get(path)
            .is_some_and(|last| last.same_as(&content))
        {
            return Ok(());
        }
        let line = Line::Seen {
            path: path.to_owned(),
            content,
        };
        self.append(&mut read, &line)
    }

    /// Records that `path` now holds `after`, unless it already did. `if_unknown` is what it held before when nothing
    /// is known of it yet.
    ///
    /// # Errors
    /// The log cannot be read or written.
    pub fn record(
        &self,
        path: &str,
        after: Content,
        if_unknown: &Content,
        source: Source,
        origin: Origin,
        at_ms: u64,
    ) -> Result<Option<Entry>, Error> {
        let _held = self.lock()?;
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh(&mut read, true)?;
        let before = read.last.get(path).unwrap_or(if_unknown).clone();
        if before.same_as(&after) {
            return Ok(None);
        }
        let entry = Entry {
            seq: read.entries.last().map_or(1, |last| last.seq + 1),
            at_ms,
            path: path.to_owned(),
            before,
            after,
            source,
            origin,
        };
        self.append(&mut read, &Line::Entry(entry.clone()))?;
        self.trim();
        Ok(Some(entry))
    }

    /// Drops the oldest contents while they are over the cap. The newest is always kept.
    fn trim(&self) {
        let held = self.held.load(Ordering::Relaxed);
        if held != u64::MAX && held <= self.limits.total_bytes {
            return;
        }
        let Ok(found) = std::fs::read_dir(self.dir.join("blobs")) else {
            return;
        };
        let mut blobs: Vec<_> = found
            .flatten()
            // One still being written is someone's.
            .filter(|entry| entry.path().extension().is_none_or(|e| e != "part"))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), entry.path()))
            })
            .collect();
        let mut total: u64 = blobs.iter().map(|(_, size, _)| size).sum();
        self.held.store(total, Ordering::Relaxed);
        if total <= self.limits.total_bytes {
            return;
        }
        blobs.sort();
        let newest = blobs.len().saturating_sub(1);
        for (_, size, blob) in blobs.into_iter().take(newest) {
            if total <= self.limits.total_bytes {
                break;
            }
            if std::fs::remove_file(blob).is_ok() {
                total -= size;
            }
        }
        self.held.store(total, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
