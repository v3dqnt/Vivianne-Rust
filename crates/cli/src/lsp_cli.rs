//! `viv lsp list` and `viv lsp install <language|program>...`: the language servers and debug adapters Vivianne can install.

use vivianne_tools::langtools::{self, How, Kind, TOOLS};

pub async fn lsp(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("list") | None => {
            for t in TOOLS {
                let kind = if t.kind == Kind::LanguageServer {
                    "server  "
                } else {
                    "debugger"
                };
                let state = if langtools::installed(t) {
                    "installed"
                } else if matches!(t.how, How::Manual(_)) {
                    "missing (manual)"
                } else {
                    "missing"
                };
                println!("{kind}  {:<34} {:<18} {}", t.command, state, t.languages[0]);
            }
            Ok(())
        }
        Some("install") => {
            let names = &args[1..];
            if names.is_empty() {
                return Err("usage: viv lsp install <language|program>...".to_owned());
            }
            let mut failed = false;
            for name in names {
                let tools = langtools::lookup(name);
                if tools.is_empty() {
                    eprintln!("viv: nothing known for '{name}'; `viv lsp list` shows what is");
                    failed = true;
                }
                for t in tools {
                    if langtools::installed(t) {
                        println!("{} is already installed", t.command);
                        continue;
                    }
                    match langtools::install(t, &|line| println!("  {line}")).await {
                        Ok(at) => println!("{} installed: {at}", t.command),
                        Err(e) => {
                            eprintln!("viv: {e}");
                            failed = true;
                        }
                    }
                }
            }
            if failed {
                Err("some installs did not finish".to_owned())
            } else {
                Ok(())
            }
        }
        Some(other) => Err(format!(
            "viv lsp: unknown command '{other}' (list, install)"
        )),
    }
}
