//! `wc3`: the one binary the extension ships for each system, a mode a
//! run:
//!
//! - `wc3 server`: the language backend the extension spawns
//!   (`wc3_server::server::run_stdio`);
//! - `wc3 mcp`: the MCP server for AI assistants (`wc3_mcp::run`);
//! - `wc3 build [name] [--project <path>]`: builds the map of the project
//!   of the current folder (or of `path`), its `[build]` `name` or its
//!   first (`wc3_server::build`);
//! - `wc3 test [name] [--project <path>]`: Test Map: builds the map,
//!   copies it into the game's folder and runs the game with it
//!   (`wc3_server::test_map`);
//! - `wc3 settings [--project <path>]`: what the Project Settings page
//!   shows, as JSON: the manifest's sections and settings explained
//!   (`wc3_server::manifest_keys`) and what Test Map would run
//!   (`wc3_server::test_map::status`), the manifest's text read from
//!   stdin when it's given (`-`: unsaved), else from the disk;
//! - `wc3 editor --project <path>`: the World Editor's backend of a
//!   project, one per project, speaking the editor protocol over stdio
//!   (`wc3_editor::run`);
//! - `wc3 model`: the model viewer's backend, one for a window's model
//!   views (`wc3_editor::viewer::run`);
//! - `wc3 split <file.j> [--to <folder>] [--dry]`: a script split into
//!   files by what its parts are (`wc3_server::split`), into `folder` (the
//!   file's name without `.j` beside it), the file removed; `--dry` only
//!   says what it would write; JSON;
//! - `wc3 asset-plan <model or texture> <folder>`: what publishing it as
//!   an asset uploads (the files it names that aren't the game's), JSON.
//! - `wc3 as-worker`: AngelScript's compiler for `wc3 server`, started
//!   by it, one per map, killed when a newer text comes (`as_worker`);
//! - `wc3 rmbg`: background removal for the extension (`rmbg`), started
//!   when a picture's background is removed, killed to cancel.
//!
//! The server, MCP and the editor talk over stdin and stdout and end
//! when stdin closes.

mod rmbg;

const USAGE: &str = "usage: wc3 <mode>\n\n  server   the language backend of the VS Code extension (stdio)\n  mcp      the MCP server for AI assistants (stdio)\n  build    builds the project's map: wc3 build [name] [--project <path>]\n  test     builds the map and runs the game with it: wc3 test [name] [--project <path>]\n  settings the project's settings explained, and Test Map's state (JSON): wc3 settings [--project <path>] [-]\n  editor   the World Editor's backend of a project (stdio): wc3 editor --project <path>\n  model    the model viewer's backend (stdio)\n  split    a script split into files by what its parts are (JSON): wc3 split <file.j> [--to <folder>] [--dry]\n  asset-plan  what publishing a model or texture as an asset uploads (JSON): wc3 asset-plan <file> <folder>\n  rmbg     background removal (stdio)\n  version  the version\n";

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    match mode.as_str() {
        "server" => wc3_server::server::run_stdio(),
        // The server's AngelScript compiler, started by it (not in USAGE).
        "as-worker" => wc3_server::as_worker::run_stdio(),
        "mcp" => wc3_mcp::run(),
        "build" => build(std::env::args().skip(2).collect()),
        "editor" => editor(std::env::args().skip(2).collect()),
        "model" => std::process::exit(wc3_editor::viewer::run()),
        "rmbg" => rmbg::run(),
        "split" => split(std::env::args().skip(2).collect()),
        "asset-plan" => asset_plan(std::env::args().skip(2).collect()),
        "test" => test(std::env::args().skip(2).collect()),
        "settings" => settings(std::env::args().skip(2).collect()),
        "version" | "--version" | "-V" => println!("wc3 {}", env!("CARGO_PKG_VERSION")),
        "help" | "--help" | "-h" => print!("{USAGE}"),
        other => {
            if !other.is_empty() {
                eprintln!("wc3: no mode {other:?}");
            }
            eprint!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// `wc3 asset-plan <model or texture> <folder>`: what publishing it as
/// an asset uploads (`wc3_server::asset_upload::plan`), as JSON; 1 when
/// it can't be read.
fn asset_plan(args: Vec<String>) {
    let [file, folder] = &args[..] else {
        eprintln!("usage: wc3 asset-plan <model or texture> <folder>");
        std::process::exit(2);
    };
    let file = std::path::absolute(file).unwrap_or(file.into());
    match wc3_server::asset_upload::plan(&file, std::path::Path::new(folder)) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("wc3: {e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 split <file.j> [--to <folder>] [--dry]`: 1 when it can't.
fn split(args: Vec<String>) {
    let (mut file, mut to, mut dry) = (None, None, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--to" => to = it.next().map(std::path::PathBuf::from),
            "--dry" => dry = true,
            _ => file = Some(std::path::PathBuf::from(a)),
        }
    }
    let Some(file) = file else {
        eprintln!("usage: wc3 split <file.j> [--to <folder>] [--dry]");
        std::process::exit(2);
    };
    let to = to.unwrap_or_else(|| file.with_extension(""));
    match wc3_server::split::split_file(&file, &to, dry) {
        Ok(parts) => println!("{}", serde_json::json!({ "to": to, "dry": dry, "files": parts.iter().map(|p| p.json()).collect::<Vec<_>>() })),
        Err(e) => {
            eprintln!("wc3: {e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 editor --project <path>`: exits as `wc3_editor::run` says.
fn editor(args: Vec<String>) {
    let mut project = std::path::PathBuf::from(".");
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--project" || a == "-p" {
            project = it.next().map(Into::into).unwrap_or(project);
        }
    }
    std::process::exit(wc3_editor::run(&project));
}

/// `wc3 test [name] [--project <path>] [--no-start]`: 1 when it can't;
/// `--no-start`: built and copied, what starts the game printed (JSON).
fn test(args: Vec<String>) {
    let mut name = None;
    let mut project = std::path::PathBuf::from(".");
    let mut start = true;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--project" | "-p" => project = it.next().map(Into::into).unwrap_or(project),
            // Built and copied, not started: what starts it, as JSON (the
            // editor starts it itself).
            "--no-start" => start = false,
            _ => name = Some(a),
        }
    }
    let r = if start {
        wc3_server::test_map::run(&project, name.as_deref())
    } else {
        wc3_server::test_map::prepare(&project, name.as_deref()).map(|(done, l)| serde_json::json!({"done": done, "program": l.program, "args": l.args, "cwd": l.cwd}).to_string())
    };
    match r {
        Ok(done) => println!("{done}"),
        Err(errors) => {
            for e in errors.iter().take(50) {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    }
}

/// `wc3 settings [--project <path>] [-]`: `-` reads the manifest's text
/// from stdin.
fn settings(args: Vec<String>) {
    let mut project = std::path::PathBuf::from(".");
    let mut stdin = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--project" | "-p" => project = it.next().map(Into::into).unwrap_or(project),
            "-" => stdin = true,
            _ => {}
        }
    }
    let root = std::path::absolute(&project).unwrap_or(project);
    let text = if stdin {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
        s
    } else {
        std::fs::read(root.join(wc3_server::project::MANIFEST)).map(wc3_server::document::decode).unwrap_or_default()
    };
    let out = serde_json::json!({"sections": wc3_server::manifest_keys::json(), "test": wc3_server::test_map::status(&root, &text), "full": wc3_server::manifest_keys::full(&text).json()});
    println!("{out}");
}

/// `wc3 build [name] [--project <path>]`.
fn build(args: Vec<String>) {
    let mut name = None;
    let mut project = std::path::PathBuf::from(".");
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--project" | "-p" => project = it.next().map(Into::into).unwrap_or(project),
            _ => name = Some(a),
        }
    }
    let start = std::time::Instant::now();
    match wc3_server::build::build_at(&project, name.as_deref()) {
        Ok(b) => {
            for n in &b.notes {
                eprintln!("note: {n}");
            }
            let base = b.base.map_or(String::new(), |p| format!(", over {}", p.display()));
            let name = if b.name.is_empty() { "default" } else { b.name.as_str() };
            println!("{name}: {} ({} files{base}; triggers: {}; {} {} lines) in {:.1?}", b.out.display(), b.files, b.triggers, b.script, b.script_lines, start.elapsed());
            // Written, with what's wrong in it: 2.
            if !b.errors.is_empty() {
                for e in &b.errors {
                    eprintln!("error: {e}");
                }
                std::process::exit(2);
            }
        }
        Err(errors) => {
            for e in errors.iter().take(50) {
                eprintln!("error: {e}");
            }
            if errors.len() > 50 {
                eprintln!("... and {} more", errors.len() - 50);
            }
            std::process::exit(1);
        }
    }
}
