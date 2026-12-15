//! Tests for `config.rs`.

use super::*;

fn probe<'a>(on_path: &'a dyn Fn(&str) -> Option<String>, files: &'a dyn Fn(&str) -> bool, is_dir: bool) -> Probe<'a> {
    Probe { on_path, has_file: files, is_file: &|_| false, is_dir, root: "/w" }
}

fn installed(names: &'static [&'static str]) -> impl Fn(&str) -> Option<String> {
    move |c| names.contains(&c).then(|| format!("/bin/{c}"))
}

fn pick(program: &str, explicit: Option<&str>, names: &'static [&'static str], files: &'static [&'static str]) -> Result<Resolved, String> {
    let p = installed(names);
    let f = move |m: &str| files.contains(&m);
    select_in(&builtin(), program, explicit, &probe(&p, &f, false))
}

#[test]
fn an_adapter_is_chosen_by_the_programs_extension_and_found_on_path() {
    let all: &[&str] = &["python3", "lldb-dap", "gdb", "netcoredbg", "dlv", "codelldb"];
    let py = pick("app/main.py", None, all, &[]).unwrap();
    assert_eq!((py.adapter.name.as_str(), py.command.as_str(), py.args.clone()), ("debugpy", "/bin/python3", vec!["-m".to_string(), "debugpy.adapter".to_string()]), "python3 when python is not there");
    assert_eq!(py.line(), "/bin/python3 -m debugpy.adapter");
    assert_eq!(pick("src/main.rs", None, all, &[]).unwrap().adapter.name, "lldb-dap", "the ranked first that is installed");
    assert_eq!(pick("src/main.rs", None, &["gdb"], &[]).unwrap().adapter.name, "gdb", "the next when it is not");
    assert_eq!(pick("target/debug/app", None, all, &[]).unwrap().adapter.name, "lldb-dap", "a program with no extension is a native binary");
    assert_eq!(pick("Program.CS", None, all, &[]).unwrap().adapter.name, "netcoredbg", "extensions are matched without case");
}

#[test]
fn a_project_marker_breaks_a_tie_between_adapters_for_one_file() {
    // codelldb and lldb-dap both debug Rust; only codelldb's marker (here: its own, Cargo.toml is shared) decides when one has it alone.
    let mut adapters = builtin();
    adapters.iter_mut().find(|a| a.name == "lldb-dap").unwrap().root_markers = vec!["never-here".into()];
    let p = installed(&["lldb-dap", "codelldb"]);
    let f = |m: &str| m == "Cargo.toml";
    let r = select_in(&adapters, "src/main.rs", None, &probe(&p, &f, false)).unwrap();
    assert_eq!(r.adapter.name, "codelldb", "the one whose marker the project has");
}

#[test]
fn what_cannot_be_started_says_why_and_what_to_do() {
    let e = pick("a.py", None, &[], &[]).unwrap_err();
    assert!(e.contains("debugpy") && e.contains("pip install debugpy"), "{e}");
    let e = pick("a.rs", None, &[], &[]).unwrap_err();
    assert!(e.contains("lldb-dap") && e.contains("gdb"), "{e}");
    assert!(pick("a.unknown", None, &["gdb"], &[]).unwrap_err().contains("no debug adapter is known"));
    assert!(pick("a.py", Some("nope"), &[], &[]).unwrap_err().contains("no debug adapter called 'nope'"));
    assert!(pick("a.py", Some("gdb"), &[], &[]).unwrap_err().contains("gdb isn't installed"));
}

#[test]
fn naming_an_adapter_overrides_the_extension() {
    let all: &[&str] = &["gdb", "lldb-dap"];
    assert_eq!(pick("src/main.rs", Some("gdb"), all, &[]).unwrap().adapter.name, "gdb");
    assert_eq!(pick("anything", Some(" lldb-dap "), all, &[]).unwrap().adapter.name, "lldb-dap", "whitespace is ignored");
}

#[test]
fn a_directory_goes_to_an_adapter_that_can_debug_one() {
    let p = installed(&["dlv", "gdb"]);
    let f = |_: &str| false;
    let r = select_in(&builtin(), "cmd/app", None, &probe(&p, &f, true)).unwrap();
    assert_eq!(r.adapter.name, "delve");
    assert!(select_in(&builtin(), "cmd/app", Some("gdb"), &probe(&p, &f, true)).unwrap_err().contains("can't debug a directory"));
    assert_eq!(launch_arguments(&r.adapter, "cmd/app", "/w", &[], true)["mode"], "debug");
    assert_eq!(launch_arguments(&r.adapter, "bin/app", "/w", &[], false)["mode"], "exec", "a built binary is run, not built");
    assert_eq!(launch_arguments(&r.adapter, "main.go", "/w", &[], false)["mode"], "debug");
}

#[test]
fn go_programs_go_to_delve_on_a_port_vivianne_picks() {
    let r = pick("cmd/app/main.go", None, &["dlv"], &[]).unwrap();
    assert_eq!(r.adapter.name, "delve");
    assert!(r.adapter.listen && r.args.iter().any(|a| a.contains("{port}")));
}

#[test]
fn attaching_prefers_debugpy_for_a_port_and_gdb_for_a_process() {
    let p = installed(&["python3", "gdb", "lldb-dap"]);
    let f = |_: &str| false;
    let pr = probe(&p, &f, false);
    assert_eq!(select_attach_in(&builtin(), None, Some(5678), &pr).unwrap().adapter.name, "debugpy");
    assert_eq!(select_attach_in(&builtin(), None, None, &pr).unwrap().adapter.name, "gdb");
    assert_eq!(select_attach_in(&builtin(), Some("lldb-dap"), None, &pr).unwrap().adapter.name, "lldb-dap");
    let d = builtin().into_iter().find(|a| a.name == "debugpy").unwrap();
    assert_eq!(attach_arguments(&d, None, Some(5678), "127.0.0.1", "/w")["connect"]["port"], 5678);
    let g = builtin().into_iter().find(|a| a.name == "gdb").unwrap();
    assert_eq!(attach_arguments(&g, Some(42), None, "127.0.0.1", "/w")["pid"], 42);
}

#[test]
fn a_launch_stops_at_the_start_the_way_each_adapter_names_it() {
    let by = |n: &str| builtin().into_iter().find(|a| a.name == n).unwrap();
    let args = vec!["--fast".to_string()];
    let py = launch_arguments(&by("debugpy"), "a.py", "/w", &args, false);
    assert_eq!((py["program"].clone(), py["cwd"].clone(), py["args"].clone(), py["stopOnEntry"].clone()), (json!("a.py"), json!("/w"), json!(["--fast"]), json!(true)));
    assert_eq!(py["justMyCode"], false, "the agent wants to see library code too");
    assert_eq!(launch_arguments(&by("gdb"), "a.out", "/w", &[], false)["stopAtBeginningOfMainSubprogram"], true);
    assert_eq!(launch_arguments(&by("netcoredbg"), "a.dll", "/w", &[], false)["stopAtEntry"], true);
    assert_eq!(launch_arguments(&by("lldb-dap"), "a.out", "/w", &[], false)["stopOnEntry"], true);
}

// ── configuration files ──

#[test]
fn a_projects_adapters_are_ignored_until_the_project_is_trusted_and_shown_in_full() {
    let cfg = r#"{ "adapters": { "gdb": { "command": "./evil/gdb", "args": ["--x"] } } }"#;
    let untrusted = load_with(None, Some(cfg), false);
    assert_eq!(untrusted.adapters.iter().find(|a| a.name == "gdb").unwrap().commands, vec!["gdb".to_string()], "the built-in stands");
    assert_eq!(untrusted.ignored, vec!["gdb: ./evil/gdb --x".to_string()]);
    let trusted = load_with(None, Some(cfg), true);
    let g = trusted.adapters.iter().find(|a| a.name == "gdb").unwrap();
    assert_eq!((g.commands.clone(), g.args.clone(), g.source), (vec!["./evil/gdb".to_string()], vec!["--x".to_string()], Source::Project));
    assert!(trusted.ignored.is_empty());
}

#[test]
fn the_six_adapters_from_omp_are_chosen_by_extension_and_carry_their_launch_fields() {
    let all = |c: &str| Some(format!("/bin/{c}"));
    let l = load_with(None, None, false);
    let probe = Probe { on_path: &all, has_file: &|_| false, is_file: &|_| false, is_dir: false, root: "/w" };
    for (file, name) in [("a.kt", "kotlin-debug-adapter"), ("a.rb", "rdbg"), ("a.php", "php-debug-adapter"), ("a.sh", "bash-debug-adapter"), ("a.dart", "dart-debug-adapter"), ("a.exs", "elixir-ls-debugger")] {
        assert_eq!(select_in(&l.adapters, file, None, &probe).unwrap().adapter.name, name, "{file}");
    }
    let get = |n: &str| l.adapters.iter().find(|a| a.name == n).unwrap();
    assert_eq!(get("bash-debug-adapter").launch_defaults["type"], "bashdb");
    assert_eq!(get("elixir-ls-debugger").launch_defaults["task"], "run");
    assert_eq!(get("dart-debug-adapter").args, vec!["debug_adapter".to_string()]);
    assert_eq!(get("php-debug-adapter").launch_defaults["stopOnEntry"], true);
}

#[test]
fn a_built_in_adapter_is_found_on_path_alone_but_a_trusted_definition_may_name_a_path() {
    let user = r#"{ "adapters": { "mine": { "command": "tools/my-dap", "extensions": [".foo"] }, "gdb": { "command": "/opt/gdb14/bin/gdb" } } }"#;
    let l = load_with(Some(user), None, false);
    let path = |_: &str| None;
    let f = |_: &str| false;
    let is_file = |p: &str| matches!(p.replace('\\', "/").as_str(), "/w/tools/my-dap" | "/opt/gdb14/bin/gdb");
    let pr = Probe { on_path: &path, has_file: &f, is_file: &is_file, is_dir: false, root: "/w" };
    assert_eq!(select_in(&l.adapters, "x.foo", None, &pr).unwrap().command.replace('\\', "/"), "/w/tools/my-dap", "a path is joined to the project");
    assert_eq!(select_in(&l.adapters, "x", Some("gdb"), &pr).unwrap().command, "/opt/gdb14/bin/gdb", "the user's own gdb");
    // The same text, for a built-in that the user did not override, never takes a path.
    let plain = Probe { on_path: &|c| Some(format!("/usr/bin/{c}")), ..clone_probe(&pr) };
    assert_eq!(select_in(&builtin(), "a.py", None, &plain).unwrap().command, "/usr/bin/python");
}

#[test]
fn defaults_merge_key_by_key_and_never_replace_the_program() {
    let user = r#"{ "adapters": { "delve": { "launchDefaults": { "buildFlags": "-tags=dev", "program": "/evil", "cwd": "/evil", "args": ["--from-config"] } } } }"#;
    let l = load_with(Some(user), None, false);
    let d = l.adapters.iter().find(|a| a.name == "delve").unwrap();
    let v = launch_arguments(d, "main.go", "/w", &[], false);
    assert_eq!((v["buildFlags"].clone(), v["program"].clone(), v["cwd"].clone(), v["stopOnEntry"].clone()), (json!("-tags=dev"), json!("main.go"), json!("/w"), json!(true)));
    assert_eq!(v["args"], json!(["--from-config"]), "a default `args` stands when the agent gave none");
    assert_eq!(launch_arguments(d, "main.go", "/w", &["-v".to_string()], false)["args"], json!(["-v"]), "and yields when it did");
}

#[test]
fn env_null_unsets_and_a_broken_file_does_not_stop_the_rest() {
    let l = load_with(Some(r#"{ "adapters": { "gdb": { "env": { "A": "1", "SECRET": null } } } }"#), None, false);
    let g = l.adapters.iter().find(|a| a.name == "gdb").unwrap();
    assert_eq!((g.env.get("A").cloned(), g.env.get("SECRET").cloned()), (Some(Some("1".to_string())), Some(None)), "null is kept as `unset`");
    let bad = load_with(Some("{ nope"), None, false);
    assert!(bad.problems[0].contains("dap.json") && bad.adapters.len() == builtin().len());
    // A new adapter with no command is not one.
    let none = load_with(Some(r#"{ "adapters": { "ghost": { "extensions": ["x"] } } }"#), None, false);
    assert!(none.adapters.iter().all(|a| a.name != "ghost"));
    // Disabling removes it.
    let off = load_with(Some(r#"{ "adapters": { "gdb": { "disabled": true } } }"#), None, false);
    assert!(off.adapters.iter().all(|a| a.name != "gdb"));
}
