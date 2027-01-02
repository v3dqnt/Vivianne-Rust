//! Installing language servers and debug adapters where Vivianne owns them.
//!
//! The language-server and debug-adapter tables say *what* to start for each language; this says how to get those programs. Each one
//! is installed through the package manager its project publishes to, into `~/.viv/tools/`, so nothing lands in a project and nothing
//! needs administrator rights. Two exceptions change the user's own toolchain and say so: `rustup component add` and `pip install --user`.
//! Programs with no package-manager release are listed with where to get them, and are never downloaded by hand.
//!
//! Nothing here runs without being asked: `viv lsp install` and the app's Language tools page call [`install`].

use std::path::{Path, PathBuf};
use std::time::Duration;

/// A big server (pyright, jdtls-sized npm trees) on a slow link.
const INSTALL_LIMIT: Duration = Duration::from_mins(15);

/// What a program is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    LanguageServer,
    Debugger,
}

/// How a program is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// npm packages, into `~/.viv/tools/npm`.
    Npm(&'static [&'static str]),
    /// A Go module path, built into `~/.viv/tools/bin`.
    Go(&'static str),
    /// A crate, built into `~/.viv/tools/bin`.
    Cargo(&'static str),
    /// A `PyPI` package, into Vivianne's own virtual environment `~/.viv/tools/py`.
    Pip(&'static str),
    /// A `PyPI` package for the user's own Python (`pip install --user`): debugpy has to sit beside the program it debugs.
    PipUser(&'static str),
    /// A gem, into `~/.viv/tools/gem` with its programs in `~/.viv/tools/bin`.
    Gem(&'static str),
    /// A .NET tool, into `~/.viv/tools/bin`.
    Dotnet(&'static str),
    /// A rustup component, into the user's Rust toolchain.
    Rustup(&'static str),
    /// No package to install from; where to get it.
    Manual(&'static str),
}

/// One program Vivianne knows how to get.
#[derive(Debug, Clone, Copy)]
pub struct Tool {
    /// The program's name, as the server and adapter tables start it.
    pub command: &'static str,
    pub kind: Kind,
    /// The languages it serves, as `language_id`s, plus the plain names people type (`ts`, `c++`).
    pub languages: &'static [&'static str],
    pub how: How,
}

const fn lsp(command: &'static str, languages: &'static [&'static str], how: How) -> Tool {
    Tool {
        command,
        kind: Kind::LanguageServer,
        languages,
        how,
    }
}
const fn dap(command: &'static str, languages: &'static [&'static str], how: How) -> Tool {
    Tool {
        command,
        kind: Kind::Debugger,
        languages,
        how,
    }
}

/// The first tool listed for a language is the one `install <language>` picks; the commands match `lsp::server_candidates` and
/// `dap::config::builtin`.
pub const TOOLS: &[Tool] = &[
    lsp(
        "typescript-language-server",
        &[
            "typescript",
            "typescriptreact",
            "javascript",
            "javascriptreact",
            "ts",
            "js",
        ],
        How::Npm(&["typescript-language-server", "typescript"]),
    ),
    lsp(
        "pyright-langserver",
        &["python", "py"],
        How::Npm(&["pyright"]),
    ),
    lsp(
        "rust-analyzer",
        &["rust", "rs"],
        How::Rustup("rust-analyzer"),
    ),
    lsp("gopls", &["go"], How::Go("golang.org/x/tools/gopls@latest")),
    lsp("clangd", &["c", "cpp", "c++"], How::Pip("clangd")),
    lsp(
        "csharp-ls",
        &["csharp", "c#", "cs"],
        How::Dotnet("csharp-ls"),
    ),
    lsp("ruby-lsp", &["ruby", "rb"], How::Gem("ruby-lsp")),
    lsp("intelephense", &["php"], How::Npm(&["intelephense"])),
    lsp(
        "vscode-html-language-server",
        &["html", "css", "scss", "sass", "less", "json", "jsonc"],
        How::Npm(&["vscode-langservers-extracted"]),
    ),
    lsp(
        "yaml-language-server",
        &["yaml", "yml"],
        How::Npm(&["yaml-language-server"]),
    ),
    lsp(
        "bash-language-server",
        &["bash", "shellscript", "sh"],
        How::Npm(&["bash-language-server"]),
    ),
    lsp(
        "docker-langserver",
        &["dockerfile", "docker"],
        How::Npm(&["dockerfile-language-server-nodejs"]),
    ),
    lsp(
        "vue-language-server",
        &["vue"],
        How::Npm(&["@vue/language-server"]),
    ),
    lsp(
        "svelteserver",
        &["svelte"],
        How::Npm(&["svelte-language-server"]),
    ),
    lsp(
        "astro-ls",
        &["astro"],
        How::Npm(&["@astrojs/language-server"]),
    ),
    lsp(
        "graphql-lsp",
        &["graphql"],
        How::Npm(&["graphql-language-service-cli"]),
    ),
    lsp(
        "prisma-language-server",
        &["prisma"],
        How::Npm(&["@prisma/language-server"]),
    ),
    lsp("taplo", &["toml"], How::Npm(&["@taplo/cli"])),
    lsp(
        "sqls",
        &["sql"],
        How::Go("github.com/sqls-server/sqls@latest"),
    ),
    lsp(
        "lua-language-server",
        &["lua"],
        How::Manual(
            "download it from https://github.com/LuaLS/lua-language-server/releases and put it on PATH",
        ),
    ),
    lsp(
        "jdtls",
        &["java"],
        How::Manual(
            "download Eclipse JDT LS from https://download.eclipse.org/jdtls/ and put `jdtls` on PATH",
        ),
    ),
    lsp(
        "kotlin-language-server",
        &["kotlin", "kt"],
        How::Manual(
            "download it from https://github.com/fwcd/kotlin-language-server/releases and put it on PATH",
        ),
    ),
    lsp(
        "sourcekit-lsp",
        &["swift"],
        How::Manual("it comes with the Swift toolchain (swift.org/install)"),
    ),
    lsp(
        "zls",
        &["zig"],
        How::Manual("download it from https://github.com/zigtools/zls/releases and put it on PATH"),
    ),
    lsp(
        "marksman",
        &["markdown", "md"],
        How::Manual(
            "download it from https://github.com/artempyanykh/marksman/releases and put it on PATH",
        ),
    ),
    lsp(
        "haskell-language-server-wrapper",
        &["haskell", "hs"],
        How::Manual("install it with ghcup (`ghcup install hls`)"),
    ),
    dap("debugpy", &["python", "py"], How::PipUser("debugpy")),
    dap(
        "dlv",
        &["go"],
        How::Go("github.com/go-delve/delve/cmd/dlv@latest"),
    ),
    dap("rdbg", &["ruby", "rb"], How::Gem("debug")),
    dap(
        "netcoredbg",
        &["csharp", "c#", "cs"],
        How::Manual(
            "download it from https://github.com/Samsung/netcoredbg/releases and put it on PATH",
        ),
    ),
    dap(
        "codelldb",
        &["rust", "rs", "c", "cpp", "c++", "zig"],
        How::Manual(
            "download CodeLLDB from https://github.com/vadimcn/codelldb/releases and put `codelldb` on PATH (or install LLVM for `lldb-dap`)",
        ),
    ),
];

fn tools_dir() -> PathBuf {
    crate::host::viv_home_path(&["tools"])
}

/// Where Vivianne's installs put programs, searched before PATH.
#[must_use]
pub fn bin_dirs() -> Vec<PathBuf> {
    let t = tools_dir();
    vec![
        t.join("bin"),
        t.join("npm").join("node_modules").join(".bin"),
        t.join("py")
            .join(if cfg!(windows) { "Scripts" } else { "bin" }),
    ]
}

fn find_in(command: &str, dirs: &[PathBuf], exists: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    dirs.iter()
        .flat_map(|d| exts.iter().map(move |e| d.join(format!("{command}{e}"))))
        .find(|p| exists(p))
}

/// `command` as Vivianne installed it, else as PATH finds it.
#[must_use]
pub fn find(command: &str) -> Option<String> {
    if command.contains(['/', '\\']) {
        return which::which(command).ok().map(|p| p.display().to_string());
    }
    find_in(command, &bin_dirs(), &|p| p.is_file())
        .or_else(|| which::which(command).ok())
        .map(|p| p.display().to_string())
}

/// Whether `tool` is ready to use. debugpy is a Python module, so it is asked for rather than looked up.
#[must_use]
pub fn installed(tool: &Tool) -> bool {
    match tool.how {
        How::PipUser(module) => python().is_some_and(|py| {
            crate::proc::quiet_std(&py)
                .args(["-c", &format!("import {module}")])
                .output()
                .is_ok_and(|o| o.status.success())
        }),
        _ => find(tool.command).is_some(),
    }
}

fn python() -> Option<PathBuf> {
    ["python3", "python"]
        .iter()
        .filter_map(|n| which::which(n).ok())
        .find(|p| {
            crate::proc::quiet_std(p)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
}

/// The tools for `name`: a program's own name, or a language (the language's server first, then its debugger).
#[must_use]
pub fn lookup(name: &str) -> Vec<&'static Tool> {
    let n = name.trim().to_ascii_lowercase();
    if let Some(t) = TOOLS.iter().find(|t| t.command == n) {
        return vec![t];
    }
    let mut out: Vec<&Tool> = Vec::new();
    for kind in [Kind::LanguageServer, Kind::Debugger] {
        if let Some(t) = TOOLS
            .iter()
            .find(|t| t.kind == kind && t.languages.contains(&n.as_str()))
        {
            out.push(t);
        }
    }
    out
}

/// The command lines an install runs, for showing before it starts. `None` for a tool with no package to install from.
#[must_use]
pub fn plan(tool: &Tool) -> Option<Vec<Vec<String>>> {
    let t = tools_dir();
    let s = |p: PathBuf| p.display().to_string();
    let v = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let mut steps = match tool.how {
        How::Npm(pkgs) => {
            let mut a = v(&["npm", "install", "--no-fund", "--no-audit", "--prefix"]);
            a.push(s(t.join("npm")));
            a.extend(v(pkgs));
            vec![a]
        }
        How::Go(module) => vec![v(&["go", "install", module])],
        How::Cargo(name) => vec![
            [
                v(&["cargo", "install", "--locked", "--root"]),
                vec![s(t.clone()), name.to_owned()],
            ]
            .concat(),
        ],
        How::Pip(pkg) => {
            let venv = t.join("py");
            let py = find_in(
                "python",
                &[venv.join(if cfg!(windows) { "Scripts" } else { "bin" })],
                &|p| p.is_file(),
            );
            let mut steps = Vec::new();
            if py.is_none() {
                steps.push(vec![
                    "python".to_owned(),
                    "-m".into(),
                    "venv".into(),
                    s(venv.clone()),
                ]);
            }
            let venv_py = venv.join(if cfg!(windows) {
                "Scripts/python.exe"
            } else {
                "bin/python"
            });
            steps.push(vec![
                s(venv_py),
                "-m".into(),
                "pip".into(),
                "install".into(),
                "--upgrade".into(),
                pkg.to_owned(),
            ]);
            steps
        }
        How::PipUser(pkg) => vec![v(&[
            "python",
            "-m",
            "pip",
            "install",
            "--user",
            "--upgrade",
            pkg,
        ])],
        How::Gem(gem) => {
            let mut a = v(&["gem", "install", "--no-document", "--install-dir"]);
            a.extend([
                s(t.join("gem")),
                "--bindir".into(),
                s(t.join("bin")),
                gem.to_owned(),
            ]);
            vec![a]
        }
        How::Dotnet(name) => vec![
            [
                v(&["dotnet", "tool", "install", "--tool-path"]),
                vec![s(t.join("bin")), name.to_owned()],
            ]
            .concat(),
        ],
        How::Rustup(c) => vec![v(&["rustup", "component", "add", c])],
        How::Manual(_) => return None,
    };
    // `python` in a plan means whichever Python is on PATH; the others are found the same way when run.
    for step in &mut steps {
        if step[0] == "python"
            && let Some(p) = python()
        {
            step[0] = s(p);
        }
    }
    Some(steps)
}

/// What a missing program needs before it can be installed.
fn needs(program: &str) -> &'static str {
    match program {
        "npm" => "Node.js (nodejs.org)",
        "go" => "Go (go.dev/dl)",
        "cargo" | "rustup" => "Rust (rustup.rs)",
        "python" => "Python (python.org)",
        "gem" => "Ruby (ruby-lang.org)",
        "dotnet" => "the .NET SDK (dot.net)",
        _ => "it",
    }
}

/// Install `tool`, sending each line the installer prints to `progress`. Returns where the program is now.
///
/// # Errors
/// The tool has no package to install from, the package manager it needs is missing, or the install failed or did not leave the program.
pub async fn install(tool: &Tool, progress: &(dyn Fn(&str) + Sync)) -> Result<String, String> {
    if let How::Manual(where_) = tool.how {
        return Err(format!(
            "{} can't be installed automatically: {where_}.",
            tool.command
        ));
    }
    let steps = plan(tool).unwrap_or_default();
    std::fs::create_dir_all(tools_dir().join("bin")).map_err(|e| e.to_string())?;
    for step in steps {
        let program = if Path::new(&step[0]).is_absolute() {
            Some(PathBuf::from(&step[0]))
        } else {
            which::which(&step[0]).ok()
        };
        let Some(program) = program else {
            return Err(format!(
                "Installing {} needs {}, which isn't installed.",
                tool.command,
                needs(&step[0])
            ));
        };
        progress(&format!("$ {}", step.join(" ")));
        let mut cmd = crate::proc::quiet(&program);
        cmd.args(&step[1..]).kill_on_drop(true);
        if matches!(tool.how, How::Go(_)) {
            cmd.env("GOBIN", tools_dir().join("bin"));
        }
        let out = tokio::time::timeout(INSTALL_LIMIT, cmd.output())
            .await
            .map_err(|_| format!("Installing {} took too long.", tool.command))?
            .map_err(|e| e.to_string())?;
        for line in String::from_utf8_lossy(&out.stdout)
            .lines()
            .chain(String::from_utf8_lossy(&out.stderr).lines())
        {
            if !line.trim().is_empty() {
                progress(line);
            }
        }
        if !out.status.success() {
            return Err(format!(
                "Installing {} failed ({}).",
                tool.command, out.status
            ));
        }
    }
    if !installed(tool) {
        return Err(format!(
            "The install finished but {} still isn't found.",
            tool.command
        ));
    }
    Ok(find(tool.command).unwrap_or_else(|| tool.command.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_gives_its_server_then_its_debugger() {
        let names: Vec<_> = lookup("Python").iter().map(|t| t.command).collect();
        assert_eq!(names, ["pyright-langserver", "debugpy"]);
        assert_eq!(lookup("ts")[0].command, "typescript-language-server");
        assert_eq!(
            lookup("gopls").len(),
            1,
            "a program's own name is just that program"
        );
        assert!(lookup("cobol").is_empty());
    }

    #[test]
    fn every_language_server_is_one_the_server_table_starts() {
        for t in TOOLS.iter().filter(|t| t.kind == Kind::LanguageServer) {
            let known = t.languages.iter().any(|l| {
                crate::lsp::server_candidates(l)
                    .iter()
                    .any(|(c, _)| *c == t.command)
            });
            assert!(known, "{} is not in lsp::server_candidates", t.command);
        }
    }

    #[test]
    fn installs_stay_in_the_vivianne_folder() {
        let tool = lookup("typescript")[0];
        let step = &plan(tool).unwrap()[0];
        assert_eq!(&step[..2], ["npm", "install"]);
        assert!(
            step.iter()
                .any(|a| a.ends_with("npm") && a.contains("tools"))
        );
        assert!(plan(lookup("lua")[0]).is_none(), "no package, no plan");
    }

    #[test]
    fn our_bin_dirs_come_before_path() {
        let dir = std::env::temp_dir().join(format!("viv-langtools-{}", std::process::id()));
        let hit = dir.join(if cfg!(windows) { "zls.exe" } else { "zls" });
        let exists = |p: &Path| p == hit;
        assert_eq!(
            find_in("zls", std::slice::from_ref(&dir), &exists),
            Some(hit.clone())
        );
        assert_eq!(find_in("gopls", &[dir], &exists), None);
    }
}
