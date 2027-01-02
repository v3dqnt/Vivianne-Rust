//! What every case shares: a private folder, a toolbox over it, and a tally of what each call cost.
//! Invented data only, under the temp folder; `VIV_HOME` is pointed there too, never at a real `~/.viv`.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use vivianne_tools::Toolbox;

pub type Verdict = Result<(), String>;

/// One task with a known answer: it passes, or says in a sentence what was wrong.
pub struct Case {
    pub tool: &'static str,
    pub name: &'static str,
    pub run: fn(&Ctx) -> Verdict,
}

/// One tool call: who, how many characters came back, how long it took.
pub struct Sample {
    pub tool: String,
    pub chars: usize,
    pub time: Duration,
}

pub struct Out {
    pub text: String,
    pub is_error: bool,
}

/// Words a result may use to admit that it is not the whole answer.
const ADMITS: &[&str] = &[
    "truncat",
    "cut off",
    "cut to",
    "left out",
    "too large",
    "capped",
    "partial",
    "not shown",
    "omitted",
    "read on",
    "continue",
    "more result",
    "more match",
    "more line",
    "more entries",
    "showing",
    "at most",
    "stopped",
    "narrow",
    "first 1",
    "limit",
];

impl Out {
    pub fn has(&self, needle: &str) -> bool {
        self.text.contains(needle)
    }

    pub fn says_cut(&self) -> bool {
        let low = self.text.to_lowercase();
        ADMITS.iter().any(|w| low.contains(w))
    }

    /// The start of the text, for a failure message.
    pub fn brief(&self) -> String {
        let one: String = self.text.chars().take(160).collect();
        format!("{:?}", one.replace('\n', "\\n"))
    }

    pub fn must_have(&self, needle: &str) -> Verdict {
        ensure(
            self.has(needle),
            format!("missing {needle:?} in {}", self.brief()),
        )
    }

    pub fn must_lack(&self, needle: &str) -> Verdict {
        ensure(
            !self.has(needle),
            format!("unexpected {needle:?} in {}", self.brief()),
        )
    }

    pub fn must_fail(&self) -> Verdict {
        ensure(
            self.is_error,
            format!("expected an error, got {}", self.brief()),
        )
    }

    pub fn must_work(&self) -> Verdict {
        ensure(!self.is_error, format!("unexpected error {}", self.brief()))
    }

    /// Everything expected is there, or the result says it is cut.
    pub fn whole_or_says(&self, whole: bool, what: &str) -> Verdict {
        ensure(
            whole || self.says_cut(),
            format!("{what} silently incomplete: {}", self.brief()),
        )
    }
}

pub fn ensure(ok: bool, why: impl Into<String>) -> Verdict {
    if ok { Ok(()) } else { Err(why.into()) }
}

/// Points `VIV_HOME` at a private folder once, before any tool looks for it.
#[allow(unsafe_code)]
fn isolate() -> &'static PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = std::env::temp_dir().join(format!("viv-tool-tasks-home-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&home);
        // SAFETY: done once, first thing, before the toolbox starts any thread of its own.
        unsafe { std::env::set_var("VIV_HOME", &home) };
        home
    })
}

pub struct Ctx {
    root: PathBuf,
    pub dir: PathBuf,
    toolbox: Toolbox,
    rt: tokio::runtime::Runtime,
    pub samples: RefCell<Vec<Sample>>,
}

impl Ctx {
    pub fn new(label: &str) -> Result<Self, String> {
        let home = isolate();
        let root = home.join("cases").join(label);
        let dir = root.join("ws");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
        Ok(Self {
            toolbox: Toolbox::coding(&dir),
            root,
            dir,
            rt,
            samples: RefCell::new(Vec::new()),
        })
    }

    pub fn call(&self, tool: &str, args: Value) -> Out {
        let start = Instant::now();
        let got = self.rt.block_on(self.toolbox.execute(tool, &args));
        let out = match got {
            Some(r) => Out {
                text: r.content,
                is_error: r.is_error,
            },
            None => Out {
                text: format!("no such tool {tool}"),
                is_error: true,
            },
        };
        self.samples.borrow_mut().push(Sample {
            tool: tool.to_owned(),
            chars: out.text.chars().count(),
            time: start.elapsed(),
        });
        out
    }

    pub fn read(&self, path: &str) -> Out {
        self.call("read", json!({ "path": path }))
    }

    pub fn put(&self, rel: &str, bytes: impl AsRef<[u8]>) -> Verdict {
        let at = self.dir.join(rel);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(at, bytes).map_err(|e| e.to_string())
    }

    pub fn bytes(&self, rel: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.dir.join(rel)).map_err(|e| format!("{rel}: {e}"))
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.dir.join(rel).exists()
    }

    /// Turns on the arguments the economy experiment adds (`paths`, `verify`, `compact`).
    pub fn economy(&self) {
        self.toolbox.set_economy(true);
    }

    /// A git repository here, so `.gitignore` counts.
    pub fn git_init(&self) -> Verdict {
        let ok = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&self.dir)
            .status()
            .map_err(|e| e.to_string())?;
        ensure(ok.success(), "git init failed")
    }

    /// Where a path outside the workspace would land.
    pub fn outside(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `n` lines, "line 1" to "line n", each ending in a newline.
pub fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// Runs a case; a panic is a failure too. Returns the verdict and what its calls cost.
pub fn run(case: &Case) -> (Verdict, Vec<Sample>) {
    let label = format!("{}-{}", case.tool, case.name);
    let ctx = match Ctx::new(&label) {
        Ok(c) => c,
        Err(e) => return (Err(format!("setup: {e}")), Vec::new()),
    };
    let verdict = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (case.run)(&ctx)))
        .unwrap_or_else(|_| Err("panicked".to_owned()));
    let samples = ctx.samples.take();
    (verdict, samples)
}

/// The characters of the tools' specs, per tool name: name, description and parameters as the model gets them.
pub fn spec_chars() -> Vec<(String, usize)> {
    isolate();
    let dir = std::env::temp_dir();
    Toolbox::coding(&dir)
        .definitions()
        .into_iter()
        .map(|d| {
            let n = d.name.chars().count()
                + d.description.chars().count()
                + d.parameters.to_string().chars().count();
            (d.name, n)
        })
        .collect()
}
