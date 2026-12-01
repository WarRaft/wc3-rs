//! Test Map, as World Editor's: the project's map built, copied into the
//! game's folder as `Maps\Test\WorldEditTestMap.w3x` (where World Editor
//! puts it), and the game run with it (`War3.exe -loadfile <map>`, the
//! game's command line). The game's folder is the last of `[project]
//! game=` that has `War3.exe`, or `[test] game=` (a wrapper's: Porting
//! Kit's `drive_c`). `[test]` says which build, whether in a window, and
//! on a system that can't run the game itself (macOS, Linux) the command
//! that does (`command="wine","{exe}","-loadfile","{map}"`); without one,
//! Wine found by itself ([`find_wine`]) runs `War3.exe` from the game's
//! own folder, nothing copied, no wrapper.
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
    /// The environment it gets besides: Wine found by itself, quiet
    /// (`WINEDEBUG=-all`: no debug output made to be thrown away) and with
    /// macOS's fast synchronization (`WINEMSYNC=1`, Gcenx's builds).
    pub env: Vec<(String, String)>,
}

/// The game's folder: `[test] game`, else the last of the project's
/// that has `War3.exe` or a Reforged this system runs ([`reforged_in`]).
pub fn game_folder(project: &Project) -> Option<PathBuf> {
    let runs = |g: &Path| exe_in(g).is_some() || reforged_in(g, cfg!(target_os = "macos")).is_some();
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

/// `War3.exe` in `folder`, in any case.
fn exe_in(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3.exe")))
}

/// What runs the game in `game` with the test map: `[test] command`
/// filled in, else (on Windows) `War3.exe -loadfile`; `-window` with
/// `window=1`. `windows`: whether this system runs the game itself.
pub fn launch(project: &Project, game: &Path, windows: bool) -> Result<Launch, String> {
    launch_with(project, game, windows, cfg!(target_os = "macos"), &home())
}

/// Wine, where it is: `WC3_WINE`, else `wine` (or `wine64`) on the
/// `PATH`, in `/usr/local/bin` or `/opt/homebrew/bin`, else on macOS a
/// WineHQ (or Gcenx's) `Wine Devel`, `Wine Staging`, `Wine Stable` app in
/// `/Applications`, `home`'s `Applications` or our own place for it,
/// `~/Library/Application Support/wc3/wine`.
pub fn find_wine(home: &Path, macos: bool) -> Option<PathBuf> {
    if let Some(w) = std::env::var_os("WC3_WINE").map(PathBuf::from).filter(|w| w.is_file()) {
        return Some(w);
    }
    let mut places: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    places.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    for dir in &places {
        for name in ["wine", "wine64"] {
            let w = dir.join(name);
            if w.is_file() {
                return Some(w);
            }
        }
    }
    if macos {
        // Our own place for it too (Gcenx's build unpacked there).
        let ours = home.join("Library/Application Support/wc3/wine");
        for apps in [PathBuf::from("/Applications"), home.join("Applications"), ours] {
            for app in ["Wine Devel.app", "Wine Staging.app", "Wine Stable.app"] {
                let w = apps.join(app).join("Contents/Resources/wine/bin/wine");
                if w.is_file() {
                    return Some(w);
                }
            }
        }
    }
    None
}

/// The user's folder.
fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map_or_else(|| PathBuf::from("."), PathBuf::from)
}

/// [`launch`] on a system that is or isn't macOS (`macos`), for the user
/// whose folder is `home`.
pub fn launch_with(project: &Project, game: &Path, windows: bool, macos: bool, home: &Path) -> Result<Launch, String> {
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
        return Ok(Launch { program: program.to_string_lossy().into_owned(), args, cwd: game.to_path_buf(), env: Vec::new() });
    }
    let exe = exe_in(game).ok_or_else(|| format!("{}: no War3.exe, no Reforged", game.display()))?;
    let loaded = loaded(project);
    let fill = |a: &str| a.replace("{game}", &game.to_string_lossy()).replace("{exe}", &exe.to_string_lossy()).replace("{map}", &loaded);
    let mut env = Vec::new();
    let mut argv: Vec<String> = if !project.test.command.is_empty() {
        project.test.command.iter().map(|a| fill(a)).collect()
    } else if windows {
        vec![exe.to_string_lossy().into_owned(), "-loadfile".into(), loaded.clone()]
    } else if let Some(wine) = find_wine(home, macos) {
        env = vec![("WINEDEBUG".into(), "-all".into())];
        if macos {
            env.push(("WINEMSYNC".into(), "1".into()));
        }
        vec![wine.to_string_lossy().into_owned(), exe.to_string_lossy().into_owned(), "-loadfile".into(), loaded.clone()]
    } else {
        return Err("Test Map runs the Windows game, which this system can't run by itself: install Wine (WC3: Set Up Test Map… says how), or say how in wc3.bni, [test] command=\"wine\",\"{exe}\",\"-loadfile\",\"{map}\"".into());
    };
    if project.test.window.unwrap_or(!windows) {
        argv.push("-window".into());
    }
    let program = argv.remove(0);
    Ok(Launch { program, args: argv, cwd: game.to_path_buf(), env })
}

/// Test Map of the project at `path`: built (`name`, else `[test] build`,
/// else the default), copied in as [`TEST_MAP`], the game started (not
/// waited for). What was done, or what's wrong.
pub fn run(path: &Path, name: Option<&str>) -> Result<String, Vec<String>> {
    let path = crate::project::normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    let probe = if path.is_dir() { path.join(crate::project::MANIFEST) } else { path.clone() };
    let manifest = crate::project::find_manifest(&probe).ok_or_else(|| vec![format!("{}: no {} here or above", path.display(), crate::project::MANIFEST)])?;
    let root = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
    let text = std::fs::read(&manifest).map(crate::document::decode).map_err(|e| vec![format!("{}: {e}", manifest.display())])?;
    let (project, _) = crate::project::load(&root, &text);
    let game = game_folder(&project).ok_or_else(|| match &project.test.game {
        Some(g) => vec![format!("{}: no War3.exe, no Reforged ([test] game=)", g.display())],
        None => vec![format!("No game folder of {} has War3.exe or Reforged ([project] game=)", manifest.display())],
    })?;
    let launch = launch(&project, &game, cfg!(windows)).map_err(|e| vec![e])?;
    let to = map_path(&game, &home(), cfg!(target_os = "macos"));
    let mut done = Vec::new();
    if project.test.map.is_none() {
        let built = crate::build::build_at(&root, name.or(project.test.build.as_deref()))?;
        if !built.errors.is_empty() {
            return Err(built.errors.iter().map(|e| format!("the script: {e}")).collect());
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
    std::process::Command::new(&launch.program)
        .args(&launch.args)
        .current_dir(&launch.cwd)
        .envs(launch.env.iter().map(|(k, v)| (k, v)))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| vec![format!("{}: {e}", launch.program)])?;
    Ok(format!("{}; {} {}", done.join("; "), launch.program, launch.args.join(" ")))
}

#[cfg(test)]
#[path = "test_map.test.rs"]
mod tests;
