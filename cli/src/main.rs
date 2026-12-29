//! `wc3`: the one binary the extension ships for each system, a mode a
//! run:
//!
//! - `wc3 server`: the language backend the extension spawns
//!   (`wc3_server::server::run_stdio`);
//! - `wc3 mcp`: the MCP server for AI assistants (`wc3_mcp::run`);
//! - `wc3 build [name] [--project <path>]`: builds the map of the project
//!   of the current folder (or of `path`), its `[build]` `name` or its
//!   first (`wc3_server::build`);
//! - `wc3 test [name] [--build <name>] [--project <path>]`: Test Map by
//!   the project's `[test]` `name` or its default one: builds the map
//!   (the test's build, or `--build`), copies it into the game's folder
//!   and runs the game with it (`wc3_server::test_map`);
//! - `wc3 run <the game's folder, or its War3.exe> [arguments]`: the game
//!   1.26a by wc3-run, in this process, with the player's settings the
//!   launcher keeps (`wc3_run::user`); what Test Map starts;
//! - `wc3 settings [--project <path>]`: what the Project Settings page
//!   shows, as JSON: the manifest's sections and settings explained
//!   (`wc3_server::manifest_keys`) and what Test Map would run
//!   (`wc3_server::test_map::status`), the manifest's text read from
//!   stdin when it's given (`-`: unsaved), else from the disk;
//! - `wc3 game <folder>...`: each folder as the game's: whether it is
//!   one, which, its version, whether Test Map runs it
//!   (`wc3_server::game_folder::check`), a JSON list;
//! - `wc3 editor --project <path>`: the World Editor's backend of a
//!   project, one per project, speaking the editor protocol over stdio
//!   (`wc3_editor::run`);
//! - `wc3 model`: the model viewer's backend, one for a window's model
//!   views (`wc3_editor::viewer::run`);
//! - `wc3 split <file.j> [--to <folder>] [--dry] [--remove]`: a script
//!   split into files by what its parts are (`wc3_server::split`), into
//!   `folder` (the file's name without `.j` beside it); the file stays,
//!   `--remove` removes it; `--dry` only says what it would write; JSON;
//! - `wc3 asset-plan <folder> [--game <folder>] <model, texture or
//!   folder>...`: what publishing them as assets uploads (with every file
//!   they name, written to `<folder>` if it's in an archive; `--game` for
//!   those in no project), JSON;
//! - `wc3 asset-add <post> [--project <path>]`: a model or
//!   a texture of WarRaft's store (the post's address, its look picked)
//!   in the project's map: downloaded, written in its `assets.bni`
//!   (`wc3_mcp::warraft::add`), JSON;
//! - `wc3 assets [--project <path>]`: what the map's `assets.bni` names
//!   and isn't here downloaded (`wc3_mcp::warraft::fetch`; a build and
//!   Test Map do it first too), how many, JSON;
//! - `wc3 check-we [--shadows] [--game <folder>] [--jobs <n>] [--json]
//!   [--keep <folder>] <map, folder or .mpq>...`: our tools checked against the original
//!   World Editor's save of each map (`wc3_editor::check_we`);
//! - `wc3 install [project]...`: this program copied where no update
//!   moves it (`~/.wc3/bin/wc3`: `wc3_mcp::connect`, the extension does it
//!   when it starts), and each project's `.mcp.json` made to name it there,
//!   so AI agents in the project see `wc3 mcp`; JSON;
//! - `wc3 as-worker`: AngelScript's compiler for `wc3 server`, started
//!   by it, one per map, killed when a newer text comes (`as_worker`);
//! - `wc3 transitions`: the screen's transitions wc3-run's natives have,
//!   with their parameters and WebGL 2 shaders, JSON; `wc3 transitions
//!   code`: the script of one set (JSON, from stdin)
//!   (`wc3_server::transitions`);
//! - `wc3 rmbg`: background removal for the extension (`rmbg`), started
//!   when a picture's background is removed, killed to cancel.
//!
//! The server, MCP and the editor talk over stdin and stdout and end
//! when stdin closes.

mod rmbg;

const USAGE: &str = "usage: wc3 <mode>\n\n  server   the language backend of the VS Code extension (stdio)\n  mcp      the MCP server for AI assistants (stdio)\n  build    builds the project's map: wc3 build [name] [--project <path>]\n  test     builds the map and runs the game with it: wc3 test [name] [--project <path>]\n  run      Warcraft III 1.26a by wc3-run: wc3 run <the game's folder> [the game's arguments]\n  settings the project's settings explained, and Test Map's state (JSON): wc3 settings [--project <path>] [-]\n  game     folders looked at as the game's: which, its version (JSON): wc3 game <folder>...\n  angelscript  the name of a map's own AngelScript, or null (JSON): wc3 angelscript <map or folder>\n  editor   the World Editor's backend of a project (stdio): wc3 editor --project <path>\n  model    the model viewer's backend (stdio)\n  split    a script split into files by what its parts are (JSON): wc3 split <file.j> [--to <folder>] [--dry] [--remove: the script removed then, else it stays]\n  asset-plan  what publishing models and textures as assets uploads (JSON): wc3 asset-plan <folder for what's in archives> [--game <folder>] <file or folder>...\n  asset-add   a model or texture of warraft.org in the project's map: wc3 asset-add <post's address> [--at <path in the map>] [--project <path>]\n  assets   downloads what the map's assets.bni names: wc3 assets [--project <path>]\n  check-we our tools against the original World Editor's save of maps: wc3 check-we [--shadows: the baked shadows too, minutes a map] [--game <1.26a folder>] [--jobs <n>] [--json] [--keep <folder>] <map, folder or .mpq>...\n  install  wc3 copied to ~/.wc3/bin, and each project's .mcp.json naming it (JSON): wc3 install [--user: Claude Code has it in every folder] [project]...\n  tool     one of the MCP server's tools, its arguments JSON from stdin, its answer JSON: wc3 tool <name>\n  transitions  the screen's transitions of wc3-run's natives (JSON): wc3 transitions [code: the script of one, set by JSON from stdin]\n  rmbg     background removal (stdio)\n  version  the version\n";

fn main() {
    if let Ok(me) = std::env::current_exe() {
        wc3_server::test_map::own_run(me);
    }
    // What a build makes that World Editor makes on save: the editor's.
    let _ = wc3_server::build::DERIVED.set(wc3_editor::derived);
    let _ = wc3_server::text_form::PATHING.set(wc3_editor::pathing::of_game);
    let mode = std::env::args().nth(1).unwrap_or_default();
    // `wc3 <mode> --help`: the mode's lines of the usage (the game's
    // arguments are its own).
    if mode != "run"
        && std::env::args().skip(2).any(|a| a == "--help" || a == "-h")
        && let Some(line) = USAGE.lines().find(|l| l.strip_prefix("  ").and_then(|l| l.split_whitespace().next()) == Some(mode.as_str()))
    {
        println!("wc3 {}", line.trim());
        return;
    }
    match mode.as_str() {
        "server" => wc3_server::server::run_stdio(),
        // The server's AngelScript compiler, started by it (not in USAGE).
        "as-worker" => wc3_server::as_worker::run_stdio(),
        "mcp" => {
            wc3_mcp::own_version(env!("WC3_VERSION"));
            wc3_mcp::run()
        }
        "build" => build(std::env::args().skip(2).collect()),
        "editor" => editor(std::env::args().skip(2).collect()),
        "model" => std::process::exit(wc3_editor::viewer::run()),
        "rmbg" => rmbg::run(),
        "check-we" => check_we(std::env::args().skip(2).collect()),
        "install" => install(std::env::args().skip(2).collect()),
        "split" => split(std::env::args().skip(2).collect()),
        "asset-add" => asset_add(std::env::args().skip(2).collect()),
        "assets" => assets(std::env::args().skip(2).collect()),
        "asset-plan" => asset_plan(std::env::args().skip(2).collect()),
        "test" => test(std::env::args().skip(2).collect()),
        "run" => std::process::exit(run(&std::env::args().skip(2).collect::<Vec<_>>())),
        // A map's own AngelScript's name, or null (JSON): a new project of it is for UjAPI.
        "angelscript" => println!("{}", serde_json::json!(std::env::args().nth(2).and_then(|m| wc3_server::map::angelscript_of(std::path::Path::new(&m))))),
        "game" => println!("{}", serde_json::Value::from(std::env::args().skip(2).map(|f| wc3_server::game_folder::check(std::path::Path::new(&f))).collect::<Vec<_>>())),
        "settings" => settings(std::env::args().skip(2).collect()),
        "tool" => tool(std::env::args().nth(2).as_deref()),
        "transitions" => transitions(std::env::args().nth(2).as_deref()),
        "version" | "--version" | "-V" => println!("wc3 {}", env!("WC3_VERSION")),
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

/// `wc3 tool <name>`: what the editor's commands run, an agent's tools by
/// the same code.
fn tool(name: Option<&str>) {
    let mut asked = String::new();
    let done = std::io::Read::read_to_string(&mut std::io::stdin(), &mut asked)
        .map_err(|e| e.to_string())
        .and_then(|_| if asked.trim().is_empty() { Ok(serde_json::json!({})) } else { serde_json::from_str(&asked).map_err(|e| format!("the arguments aren't JSON: {e}")) })
        .and_then(|args| wc3_mcp::tool(name.unwrap_or(""), &args));
    say(done);
}

/// `wc3 transitions [code]`.
fn transitions(what: Option<&str>) {
    let done = match what {
        None => Ok(wc3_server::transitions::catalogue().to_string()),
        Some("code") => {
            let mut asked = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut asked)
                .map_err(|e| e.to_string())
                .and_then(|_| serde_json::from_str(&asked).map_err(|e| e.to_string()))
                .and_then(|v| wc3_server::transitions::code(&v))
        }
        Some(o) => Err(format!("wc3 transitions: no {o:?}")),
    };
    match done {
        Ok(text) => println!("{}", text.trim_end()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 install [project]...`: `{installed, projects: {<project>: made |
/// kept | <why not>}, user: made | kept | by hand: ...}`; fails (2) when the copy can't be made.
fn install(mut projects: Vec<String>) {
    let user = projects.iter().any(|p| p == "--user");
    projects.retain(|p| p != "--user");
    let installed = match wc3_mcp::connect::install() {
        Ok(to) => to,
        Err(e) => {
            eprintln!("wc3 install: {e}");
            std::process::exit(2);
        }
    };
    let mut each = serde_json::Map::new();
    for p in projects {
        let said = match wc3_mcp::connect::mcp_json(std::path::Path::new(&p)) {
            Ok(true) => "made".to_string(),
            Ok(false) => "kept".to_string(),
            Err(e) => e,
        };
        each.insert(p, said.into());
    }
    let mut said = serde_json::json!({"installed": installed, "projects": each, "next": wc3_mcp::connect::NEXT});
    if user {
        said["user"] = match wc3_mcp::connect::everywhere() {
            Ok(s) => s.into(),
            Err(e) => {
                eprintln!("wc3 install: {e}");
                std::process::exit(1);
            }
        };
    }
    println!("{said}");
}

/// `wc3 run <folder> [arguments]`: ends as the game does.
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn run(args: &[String]) -> i32 {
    wc3_run::game::assets::fetch_by(wc3_mcp::warraft::fetch_names);
    wc3_run::user::run("wc3", args)
}

/// On Apple Silicon: the game's host is x86-64 (its memory is the low 4 GB,
/// which macOS gives no arm64 program), so this universal program's
/// x86-64 half, under Rosetta 2.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn run(args: &[String]) -> i32 {
    use std::os::unix::process::CommandExt;
    if !std::path::Path::new("/Library/Apple/usr/libexec/oah/libRosettaRuntime").exists() {
        eprintln!("error: the game runs under Rosetta 2, which isn't installed: softwareupdate --install-rosetta");
        return 1;
    }
    let me = match std::env::current_exe() {
        Ok(me) => me,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let e = std::process::Command::new("/usr/bin/arch").arg("-x86_64").arg(me).arg("run").args(args).exec();
    eprintln!("error: /usr/bin/arch: {e}");
    1
}

/// `wc3 asset-add <post> [--project <path>]`.
fn asset_add(args: Vec<String>) {
    let (mut post, mut project) = (String::new(), std::path::PathBuf::from("."));
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--project" | "-p" => project = it.next().map(Into::into).unwrap_or(project),
            _ => post = a,
        }
    }
    say(wc3_mcp::warraft::add(&project, &post));
}

/// `wc3 assets [--project <path>]`.
fn assets(args: Vec<String>) {
    let project = match args.as_slice() {
        [flag, p, ..] if flag == "--project" || flag == "-p" => p.into(),
        _ => std::path::PathBuf::from("."),
    };
    say(wc3_mcp::warraft::fetch(&project).map(|n| serde_json::json!({ "downloaded": n })));
}

fn say(r: Result<serde_json::Value, String>) {
    match r {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

/// A build's: what the map's `assets.bni` names downloaded first.
fn fetched(project: &std::path::Path) {
    match wc3_mcp::warraft::fetch(project) {
        Ok(0) => {}
        Ok(n) => eprintln!("note: {n} assets downloaded"),
        Err(e) => {
            eprintln!("error: the map's assets: {e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 asset-plan <folder> <files>...`: what publishing them as
/// an asset uploads (`wc3_server::asset_upload::plan`), as JSON; 1 when
/// it can't be read.
fn asset_plan(args: Vec<String>) {
    let (folder, game, files) = match &args[..] {
        [folder, flag, game, files @ ..] if flag == "--game" => (folder, Some(std::path::Path::new(game)), files),
        [folder, files @ ..] => (folder, None, files),
        [] => (&String::new(), None, &[][..]),
    };
    if files.is_empty() {
        eprintln!("usage: wc3 asset-plan <folder> [--game <folder>] <model, texture or folder>...");
        std::process::exit(2);
    }
    let files: Vec<_> = files.iter().map(|f| std::path::absolute(f).unwrap_or(f.into())).collect();
    match wc3_server::asset_upload::plan(&files, std::path::Path::new(folder), game) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("wc3: {e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 check-we`: 0 when every map is the same, 2 when something
/// differs, 1 when it can't run.
fn check_we(args: Vec<String>) {
    let (mut game, mut keep, mut jobs, mut json, mut shadows, mut maps) = (None, None, 4usize, false, false, Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game" => game = it.next().map(std::path::PathBuf::from),
            "--keep" => keep = it.next().map(std::path::PathBuf::from),
            "--jobs" => jobs = it.next().and_then(|n| n.parse().ok()).unwrap_or(jobs),
            "--json" => json = true,
            "--shadows" => shadows = true,
            _ => maps.push(std::path::absolute(&a).unwrap_or(a.into())),
        }
    }
    let here = std::path::absolute(".").unwrap_or_default();
    let done = |c: &wc3_editor::check_we::Checked| {
        if !json {
            println!("{}", c.text(5));
        }
    };
    let checked = wc3_editor::check_we::game_for(game.as_deref(), &here).and_then(|g| wc3_editor::check_we::check(&g, &maps, shadows, jobs, keep.as_deref(), &done));
    match checked {
        Ok(all) => {
            let same = all.iter().filter(|c| c.same()).count();
            if json {
                println!("{}", serde_json::json!({"maps": all.len(), "same": same, "checked": all.iter().map(|c| c.json(20)).collect::<Vec<_>>()}));
            } else {
                println!("{same} of {} maps the same", all.len());
            }
            std::process::exit(if same == all.len() { 0 } else { 2 });
        }
        Err(e) => {
            eprintln!("wc3: {e}");
            std::process::exit(1);
        }
    }
}

/// `wc3 split <file.j> [--to <folder>] [--dry] [--remove]`: 1 when it can't.
fn split(args: Vec<String>) {
    let (mut file, mut to, mut dry, mut remove) = (None, None, false, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--to" => to = it.next().map(std::path::PathBuf::from),
            "--dry" => dry = true,
            "--remove" => remove = true,
            _ => file = Some(std::path::PathBuf::from(a)),
        }
    }
    let Some(file) = file else {
        eprintln!("usage: wc3 split <file.j> [--to <folder>] [--dry] [--remove]");
        std::process::exit(2);
    };
    let to = to.unwrap_or_else(|| file.with_extension(""));
    match wc3_server::split::split_file(&file, &to, dry, remove) {
        Ok(parts) => println!("{}", serde_json::json!({ "to": to, "dry": dry, "removed": remove && !dry, "files": parts.iter().map(|p| p.json()).collect::<Vec<_>>() })),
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

/// `wc3 test [name] [--build <name>] [--project <path>] [--no-start]`: 1 when it can't;
/// `--no-start`: built and copied, what starts the game printed (JSON).
fn test(args: Vec<String>) {
    let (mut name, mut build) = (None, None);
    let mut project = std::path::PathBuf::from(".");
    let mut start = true;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--project" | "-p" => project = it.next().map(Into::into).unwrap_or(project),
            "--build" => build = it.next(),
            // Built and copied, not started: what starts it, as JSON (the
            // editor starts it itself).
            "--no-start" => start = false,
            _ => name = Some(a),
        }
    }
    fetched(&project);
    let r = if start {
        wc3_server::test_map::run(&project, name.as_deref(), build.as_deref())
    } else {
        wc3_server::test_map::prepare(&project, name.as_deref(), build.as_deref()).map(|(done, l)| serde_json::json!({"done": done, "program": l.program, "args": l.args, "cwd": l.cwd}).to_string())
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
        let main = std::fs::read(root.join(wc3_server::project::MANIFEST)).map(wc3_server::document::decode).unwrap_or_default();
        wc3_server::project::in_force(&main, &wc3_server::project::local_text(&root))
    };
    let out = serde_json::json!({"sections": wc3_server::manifest_keys::json(), "tests": wc3_server::test_map::status(&root, &text), "full": wc3_server::manifest_keys::full(&text).json()});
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
    fetched(&project);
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
