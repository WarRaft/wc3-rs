//! Test Map, as World Editor's: the project's map built, copied into the
//! game's folder as `Maps\Test\WorldEditTestMap.w3x` (where World Editor
//! puts it), and the game run with it (`War3.exe -loadfile <map>`, the
//! game's command line). The game's folder is `[test] game=`, else the last
//! of `[project] game=` that has the game. A `[test]` (one of several, by
//! its `name=`: [`Project::test_named`]) says which build,
//! whether in a window, its size and place, and, if the game is to be run some other way, the
//! command that does (`command=...`).
//!
//! The classic game: 1.26a by wc3-run (the original `Game.dll` in a native
//! host) on every system, which is in `wc3` itself (`wc3 run`: [`own_run`];
//! `WC3_RUN`: a developer's own). It needs no `War3.exe` nor
//! `Storm.dll`: `Game.dll` beside the game's archives. Another version: on Windows it
//! runs itself (`War3.exe -loadfile`), elsewhere it's said, not run.
//! `[test] ujapi=1`: 1.26a with UjAPI's original DLL ([`ujapi_beside`]),
//! which wc3-run loads (`-mod`).
//!
//! Reforged (1.32 and on: a folder with `_retail_/x86_64/`) runs on macOS
//! and Windows itself: its program (`Warcraft III.app` on macOS, `Warcraft
//! III.exe` on Windows) with `-launch -loadfile <map>` (`-launch` past its
//! launcher; `-windowmode windowed` for `window=1`), the map in the user's
//! own maps (`~/Library/Application Support/Blizzard/Warcraft III/Maps` on
//! macOS, `Documents\Warcraft III\Maps` on Windows) as `Test/
//! WorldEditTestMap.w3x`, as Reforged's World Editor puts it.
//!
//! A game configuration (`[test] player<N>=`, `speed=`, `fog=`,
//! `victory=`: `crate::wgc`) is written as `Maps\Test\WorldEditTestGame.wgc`
//! beside the map and loaded instead (`-loadfile` it, `{map}` it): the
//! game started with those slots (computers with their AI, observers), no
//! lobby. `[test] map=` runs a map of the game's folder (`Maps\Melee\...`)
//! instead of the build, nothing built: the game's melee maps with
//! computers.

use std::path::{Path, PathBuf};

use crate::project::Project;

/// Where the map goes, as the game's folder has it.
pub const TEST_MAP: &str = "Maps\\Test\\WorldEditTestMap.w3x";

/// Where the game configuration goes, as the game's folder has it.
pub const TEST_GAME: &str = "Maps\\Test\\WorldEditTestGame.wgc";

/// What `-loadfile` gets, as the game's folder has it: the game
/// configuration, else `[test] map`, else the test map.
pub fn loaded(project: &Project) -> String {
    if project.test.configured() {
        TEST_GAME.into()
    } else {
        project.test.map.clone().unwrap_or_else(|| TEST_MAP.into())
    }
}

/// The game configuration of `[test]` for the map `map` (as the game
/// reads it); without slots given, Player 1 a user of a random race.
pub fn config(project: &Project, map: &str) -> crate::wgc::GameConfig {
    use crate::wgc::{Controller, GameConfig, Player, Race};
    let t = &project.test;
    let players = if t.players.is_empty() { vec![Player::new(0, Controller::User, Race::Random)] } else { t.players.clone() };
    GameConfig { fog: t.fog.unwrap_or(true), victory: t.victory.unwrap_or(true), speed: t.speed.unwrap_or(1), map: map.to_string(), players }
}

/// What Test Map runs: the program, its arguments, in which folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

/// The game's folder: `[test] game`, else the last of the project's
/// that has `War3.exe` or a Reforged this system runs ([`reforged_in`]:
/// macOS and Windows; elsewhere its `.exe` is no program to run).
pub fn game_folder(project: &Project) -> Option<PathBuf> {
    let reforged_runs = cfg!(any(target_os = "macos", windows));
    let runs = |g: &Path| exe_in(g).is_some() || (reforged_runs && reforged_in(g, cfg!(target_os = "macos")).is_some());
    if let Some(g) = &project.test.game {
        return runs(g).then(|| g.clone());
    }
    project.game.iter().rev().find(|g| runs(g)).cloned()
}

/// Reforged's program in its folder `folder`, the one this system runs
/// (`macos`: `_retail_/x86_64/Warcraft III.app/Contents/MacOS/Warcraft III`;
/// else `_retail_/x86_64/Warcraft III.exe`).
pub fn reforged_in(folder: &Path, macos: bool) -> Option<PathBuf> {
    let bin = folder.join("_retail_").join("x86_64");
    let program = if macos { bin.join("Warcraft III.app").join("Contents").join("MacOS").join("Warcraft III") } else { bin.join("Warcraft III.exe") };
    program.is_file().then_some(program)
}

/// Where Reforged's own maps are, the user's (`home` their folder).
pub fn reforged_maps(home: &Path, macos: bool) -> PathBuf {
    if macos { home.join("Library").join("Application Support").join("Blizzard").join("Warcraft III").join("Maps") } else { home.join("Documents").join("Warcraft III").join("Maps") }
}

/// Where the test map goes for the game in `game`: Reforged's own maps'
/// `Test` folder, or the classic game's `Maps\Test`.
pub fn map_path(game: &Path, home: &Path, macos: bool) -> PathBuf {
    if exe_in(game).is_none() && reforged_in(game, macos).is_some() {
        reforged_maps(home, macos).join("Test").join("WorldEditTestMap.w3x")
    } else {
        game.join(TEST_MAP.replace('\\', std::path::MAIN_SEPARATOR_STR))
    }
}

/// `War3.exe` in `folder`, in any case. It needn't be there (wc3-run does
/// what it does): 1.26a's folder is enough.
fn exe_in(folder: &Path) -> Option<PathBuf> {
    let there = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3.exe")));
    there.or_else(|| wc3_run_knows(folder).then(|| folder.join("War3.exe")))
}

/// The program with wc3-run in it: this one, when it's `wc3` ([`own_run`]).
static OWN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// This program runs the game itself, as `<program> run <War3.exe>
/// [arguments]` (`wc3`'s `main` says so).
pub fn own_run(program: PathBuf) {
    let _ = OWN.set(program);
}

/// What runs the game: a developer's wc3-run (`WC3_RUN`), else this
/// program ([`own_run`]).
fn wc3_run() -> Option<Vec<String>> {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    match std::env::var_os("WC3_RUN").map(PathBuf::from).filter(|w| w.is_file()) {
        Some(w) => Some(vec![text(&w)]),
        None => OWN.get().map(|p| vec![text(p), "run".into()]),
    }
}

/// UjAPI.dll as the extension ships it: `ujapi/UjAPI.dll` (its `UjAPI.mpq`
/// beside it) next to the `bin` folder `program` is in; `WC3_UJAPI`, a
/// developer's folder, before it.
fn ujapi_beside(program: &Path) -> Option<PathBuf> {
    let shipped = program.parent().and_then(Path::parent).map(|d| d.join("ujapi"));
    std::env::var_os("WC3_UJAPI").map(PathBuf::from).into_iter().chain(shipped).map(|d| d.join("UjAPI.dll")).find(|f| f.is_file())
}

/// The mods a Test Map with UjAPI runs with: UjAPI.dll (`ujapi`) and, when
/// a build of the project writes AngelScript, its module.
fn ujapi_mods(project: &Project, ujapi: PathBuf) -> Result<Vec<PathBuf>, String> {
    let mut mods = vec![ujapi];
    if project.build_named(project.test.build.as_deref()).is_some_and(|b| b.script == wc3_build::jass::Script::AngelScript) || own_angelscript(project).is_some() {
        let module = mods[0].with_file_name("Modules").join("AngelScript.dll");
        if !module.is_file() {
            return Err(format!("the map's script is AngelScript: no {}", module.display()));
        }
        mods.push(module);
    }
    Ok(mods)
}

/// The map's own AngelScript's name, when that's its script.
fn own_angelscript(project: &Project) -> Option<String> {
    if project.roots.is_empty() {
        return None;
    }
    let (game, _) = crate::game::Lookup::of(project).open();
    crate::build::own_angelscript(&|n| game.read(n).map(|(b, _)| b)).map(|(name, _)| name)
}

/// Is this the program that runs the game too (`wc3`), not a test or a
/// part of it built alone?
pub fn is_program() -> bool {
    OWN.get().is_some()
}

/// That program.
pub fn program() -> Option<PathBuf> {
    OWN.get().cloned()
}

/// The folder of the UjAPI this program has with it (its `UjAPI.mpq`: the
/// natives' `common.j`), if it has.
pub fn ujapi_folder() -> Option<PathBuf> {
    ujapi_beside(OWN.get()?)?.parent().map(Path::to_path_buf)
}

/// What runs the game in `game` with the test map: `[test] command`
/// filled in; Reforged itself; else wc3-run (1.26a), in a window unless
/// `window=0`. On Windows another version of the classic game runs itself.
pub fn launch(project: &Project, game: &Path) -> Result<Launch, String> {
    launch_with(project, game, cfg!(windows), cfg!(target_os = "macos"), &home(), wc3_run())
}

/// wc3-we (the original World Editor with no window), where it is:
/// `WC3_WE`, else on the `PATH`, in `/usr/local/bin` or
/// `/opt/homebrew/bin`, `~/Library/Application Support/wc3` (macOS) or
/// `~/.local/share/wc3`.
pub fn find_wc3_we() -> Option<PathBuf> {
    let home = home();
    if let Some(w) = std::env::var_os("WC3_WE").map(PathBuf::from).filter(|w| w.is_file()) {
        return Some(w);
    }
    let mut places: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    places.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    places.push(if cfg!(target_os = "macos") { home.join("Library/Application Support/wc3") } else { home.join(".local/share/wc3") });
    places.into_iter().map(|d| d.join(format!("wc3-we{}", std::env::consts::EXE_SUFFIX))).find(|w| w.is_file())
}

/// The version of `Game.dll` in `folder` (its `VS_FIXEDFILEINFO`'s file
/// version: 1.26.0.6401 for 1.26a).
pub fn game_dll_version(folder: &Path) -> Option<[u16; 4]> {
    let dll = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("game.dll")))?;
    let b = std::fs::read(dll).ok()?;
    let at = b.windows(4).position(|w| w == [0xBD, 0x04, 0xEF, 0xFE])?;
    let word = |o: usize| b.get(at + o..at + o + 4).map(|v| u32::from_le_bytes(v.try_into().unwrap()));
    let (ms, ls) = (word(8)?, word(12)?);
    Some([(ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16])
}

/// Whether wc3-run knows the game in `folder`: 1.26a's `Game.dll`.
pub fn wc3_run_knows(folder: &Path) -> bool {
    game_dll_version(folder).is_some_and(|v| v[..2] == [1, 26])
}

/// The user's folder.
fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map_or_else(|| PathBuf::from("."), PathBuf::from)
}

/// [`launch`] on a system that is Windows, macOS or neither, for the user
/// whose folder is `home`, `run` what runs 1.26a.
pub fn launch_with(project: &Project, game: &Path, windows: bool, macos: bool, home: &Path, run: Option<Vec<String>>) -> Result<Launch, String> {
    // Reforged, on a system it runs on itself, unless the project says how.
    if exe_in(game).is_none()
        && project.test.command.is_empty()
        && let Some(program) = reforged_in(game, macos)
    {
        let map = if project.test.configured() {
            map_path(game, home, macos).with_file_name("WorldEditTestGame.wgc")
        } else if let Some(m) = &project.test.map {
            PathBuf::from(m)
        } else {
            map_path(game, home, macos)
        };
        let mut args: Vec<String> = vec!["-launch".into(), "-loadfile".into(), map.to_string_lossy().into_owned()];
        if project.test.window.unwrap_or(!windows) {
            args.extend(["-windowmode".into(), "windowed".into()]);
        }
        return Ok(Launch { program: program.to_string_lossy().into_owned(), args, cwd: game.to_path_buf() });
    }
    let exe = exe_in(game).ok_or_else(|| format!("{}: no Warcraft III", game.display()))?;
    let loaded = loaded(project);
    let fill = |a: &str| a.replace("{game}", &game.to_string_lossy()).replace("{exe}", &exe.to_string_lossy()).replace("{map}", &loaded);
    let mut argv: Vec<String> = if !project.test.command.is_empty() {
        project.test.command.iter().map(|a| fill(a)).collect()
    } else if windows && !wc3_run_knows(game) {
        // Another version: not wc3-run's, and Windows runs it.
        vec![exe.to_string_lossy().into_owned(), "-loadfile".into(), loaded.clone()]
    } else {
        // wc3-run, the game being 1.26a.
        if !wc3_run_knows(game) {
            let version = game_dll_version(game).map_or("no Game.dll".into(), |v| format!("Game.dll {}.{}.{}.{}", v[0], v[1], v[2], v[3]));
            return Err(format!("{}: {version}; Test Map runs Warcraft III 1.26a (wc3-run)", game.display()));
        }
        let mut argv = run.ok_or("no wc3-run in this program (`wc3`, the VS Code extension's, has it): give its path in WC3_RUN")?;
        let ujapi = match project.test.ujapi {
            true => ujapi_mods(project, ujapi_beside(Path::new(&argv[0])).ok_or("[test] ujapi=1: this program has no UjAPI with it (WC3_UJAPI: its folder)")?)?,
            false => match own_angelscript(project) {
                Some(name) => return Err(format!("the map's script is AngelScript ({name}), which the game runs only with UjAPI: [test] ujapi=1")),
                None => Vec::new(),
            },
        };
        argv.extend([exe.to_string_lossy().into_owned(), "-loadfile".into(), loaded.clone()]);
        argv.extend(ujapi.into_iter().flat_map(|f| ["-mod".into(), f.to_string_lossy().into_owned()]));
        if let Some((w, h)) = project.test.window_size {
            argv.extend(["-windowsize".into(), format!("{w},{h}")]);
        }
        if let Some((x, y)) = project.test.window_pos {
            argv.extend(["-windowpos".into(), format!("{x},{y}")]);
        }
        argv
    };
    if project.test.window.unwrap_or(!windows || wc3_run_knows(game)) {
        argv.push("-window".into());
    }
    let program = argv.remove(0);
    Ok(Launch { program, args: argv, cwd: game.to_path_buf() })
}

/// What of the test's settings the game in `game` isn't given, said: the
/// window's size and place, which only wc3-run takes.
pub fn not_taken(project: &Project, game: &Path) -> Option<String> {
    let t = &project.test;
    let set: Vec<&str> = [("window_size", t.window_size.is_some()), ("window_pos", t.window_pos.is_some())].into_iter().filter(|(_, on)| *on).map(|(n, _)| n).collect();
    (!set.is_empty() && !(t.command.is_empty() && wc3_run_knows(game))).then(|| format!("{} not used: only wc3-run (Warcraft III 1.26a, no command=) takes {}", set.join(", "), if set.len() == 1 { "it" } else { "them" }))
}

/// What Test Map would do for the project in `root` (its manifest's text
/// `text`: the settings in force, [`crate::project::in_force`]), for the
/// settings page: a list, one per `[test]` (one for none), the default
/// first: its name, the game's folder and version, what runs it, or what's
/// wrong.
pub fn status(root: &Path, text: &str) -> serde_json::Value {
    let (project, _) = crate::project::load_with(root, text, "");
    let default = project.test.clone();
    let rest: Vec<_> = project.tests.iter().filter(|t| t.name != default.name).cloned().collect();
    let of = |test| {
        let mut p = project.clone();
        p.test = test;
        status_of(p)
    };
    std::iter::once(default).chain(rest).map(of).collect()
}

fn status_of(project: Project) -> serde_json::Value {
    let path = |p: Option<PathBuf>| p.map(|p| p.to_string_lossy().into_owned());
    let game = game_folder(&project);
    let version = game.as_deref().and_then(game_dll_version).map(|v| format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]));
    let reforged = game.as_deref().is_some_and(|g| exe_in(g).is_none());
    let launch = match &game {
        Some(g) => launch(&project, g).map(|l| format!("{} {}", l.program, l.args.join(" "))),
        None => Err("no game folder with Warcraft III: [project] game=".into()),
    };
    let runner = match &launch {
        Ok(_) if !project.test.command.is_empty() => "command",
        Ok(_) if reforged => "reforged",
        Ok(_) if game.as_deref().is_some_and(wc3_run_knows) => "wc3-run",
        Ok(_) => "game",
        Err(_) => "",
    };
    serde_json::json!({
        "name": project.test.name,
        "note": game.as_deref().and_then(|g| not_taken(&project, g)),
        "platform": std::env::consts::OS,
        "game": path(game.clone()),
        "version": version,
        "reforged": reforged,
        "runner": runner,
        "launch": launch.as_ref().ok(),
        "error": launch.as_ref().err(),
        "wc3RunKnows": game.as_deref().is_some_and(wc3_run_knows),
        "chosen": project.test.game.is_some() || !project.game.is_empty(),
    })
}

/// Test Map of the project at `path` by its `[test]` `name` (else the
/// default): built (`build`, else the test's, else the default), copied in as [`TEST_MAP`], the game started (not
/// waited for). What was done, or what's wrong.
pub fn run(path: &Path, name: Option<&str>, build: Option<&str>) -> Result<String, Vec<String>> {
    let (done, launch) = prepare(path, name, build)?;
    let started = start(&launch, &std::env::temp_dir().join(LOG), std::time::Duration::from_secs(3))?;
    Ok(format!("{done}; {} {}; {started}", launch.program, launch.args.join(" ")))
}

/// The game's output (wc3-run's log) of the last [`run`], in the system's
/// temporary folder: overwritten each run.
pub const LOG: &str = "wc3-test-map.log";

/// Starts `launch`, its output (stdout and stderr) into `log`, and watches
/// it for `watch`: one that ends failing by then (wc3-run that can't start:
/// an AppImage that can't mount, no Game.dll ...) is an error with what it
/// said; one still running, or ended well (Reforged's handing over to its
/// launcher), what it is and where its output goes. Waited for after, so a
/// long-lived caller (the MCP server) leaves no zombie.
pub fn start(launch: &Launch, log: &Path, watch: std::time::Duration) -> Result<String, Vec<String>> {
    let file = std::fs::File::create(log).map_err(|e| vec![format!("{}: {e}", log.display())])?;
    let err = file.try_clone().map_err(|e| vec![format!("{}: {e}", log.display())])?;
    let mut child = std::process::Command::new(&launch.program)
        .args(&launch.args)
        .current_dir(&launch.cwd)
        .stdin(std::process::Stdio::null())
        .stdout(file)
        .stderr(err)
        .spawn()
        .map_err(|e| vec![format!("{}: {e}", launch.program)])?;
    let until = std::time::Instant::now() + watch;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => break None,
        }
    };
    match status {
        None => {
            std::thread::spawn(move || child.wait());
            Ok(format!("the game's output in {}", log.display()))
        }
        Some(s) if s.success() => Ok(format!("ended at once, well; its output in {}", log.display())),
        Some(s) => {
            let said = std::fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
            let mut out = vec![format!("{} ended at once ({s}); its output in {}", launch.program, log.display())];
            out.extend(lines[lines.len().saturating_sub(20)..].iter().map(|l| l.to_string()));
            Err(out)
        }
    }
}

/// [`run`] but the game's start: what was done and what starts it (the
/// editor runs it itself: its output in a terminal, a debugger with it).
pub fn prepare(path: &Path, name: Option<&str>, build: Option<&str>) -> Result<(String, Launch), Vec<String>> {
    let path = crate::project::normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    let probe = if path.is_dir() { path.join(crate::project::MANIFEST) } else { path.clone() };
    let manifest = crate::project::find_manifest(&probe).ok_or_else(|| vec![format!("{}: no {} here or above", path.display(), crate::project::MANIFEST)])?;
    let root = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
    let text = std::fs::read(&manifest).map(crate::document::decode).map_err(|e| vec![format!("{}: {e}", manifest.display())])?;
    let (project, _) = crate::project::load(&root, &text);
    let mut project = project.with_test(name).map_err(|e| vec![format!("{}: {e}", manifest.display())])?;
    if let Some(b) = build {
        project.test.build = Some(b.into());
    }
    let game = game_folder(&project).ok_or_else(|| match &project.test.game {
        Some(g) => vec![format!("{}: no Warcraft III ([test] game=)", g.display())],
        None => vec![format!("No game folder of {} has Warcraft III ([project] game=)", manifest.display())],
    })?;
    let launch = launch(&project, &game).map_err(|e| vec![e])?;
    let to = map_path(&game, &home(), cfg!(target_os = "macos"));
    let mut done = Vec::new();
    if project.test.map.is_none() {
        let built = crate::build::build_at(&root, project.test.build.as_deref())?;
        if !built.errors.is_empty() {
            return Err(built.errors.iter().map(|e| format!("the script: {e}")).collect());
        }
        // The game would stay in its menu, saying nothing. A command of the
        // project's own, or UjAPI, may run a game that has them.
        if !built.foreign.is_empty() && project.test.command.is_empty() && !project.test.ujapi {
            return Err(vec![format!("{}: the game doesn't load a map with such, and says nothing. Declare only what the game has (functions in place of the others: MCP `code_cut` with stubs, or by hand), or give what has them: [test] command= or its folder in [project] game=", crate::build::foreign_said(&built.foreign))]);
        }
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| vec![format!("{}: {e}", to.display())])?;
        std::fs::copy(&built.out, &to).map_err(|e| vec![format!("{} → {}: {e}", built.out.display(), to.display())])?;
        done.push(format!("{} → {}", built.out.display(), to.display()));
    }
    if project.test.configured() {
        let reforged = exe_in(&game).is_none();
        // Reforged's maps are the user's, not under its folder: by their path.
        let map = match &project.test.map {
            Some(m) => m.clone(),
            None if reforged => to.to_string_lossy().into_owned(),
            None => TEST_MAP.into(),
        };
        let wgc = to.with_file_name("WorldEditTestGame.wgc");
        std::fs::create_dir_all(wgc.parent().unwrap()).map_err(|e| vec![format!("{}: {e}", wgc.display())])?;
        std::fs::write(&wgc, config(&project, &map).write()).map_err(|e| vec![format!("{}: {e}", wgc.display())])?;
        done.push(format!("{} ({map}, {} players)", wgc.display(), project.test.players.len().max(1)));
    }
    done.extend(not_taken(&project, &game));
    Ok((done.join("; "), launch))
}

#[cfg(test)]
#[path = "test_map.test.rs"]
mod tests;
