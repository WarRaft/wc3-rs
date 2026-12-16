//! A game's folder looked at: whether it is one, which game, its version,
//! and whether Test Map can run it. Every place that takes a folder for
//! the game asks here: the extension's `game-folder.js` (`wc3 game
//! <folder>...`), MCP's `project_new` and `project_info`.

use std::path::Path;

use serde_json::{Value, json};

use crate::test_map;

/// What makes a folder a game's: Warcraft III's archives, or Reforged's
/// storage.
const MARKS: [&str; 4] = ["war3.mpq", "war3x.mpq", "war3patch.mpq", ".build.info"];

/// Is `dir` a game's folder: a Warcraft III install (its archives) or a
/// Reforged one (CASC storage)?
pub fn is_game(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| MARKS.contains(&e.file_name().to_string_lossy().to_lowercase().as_str())))
}

/// Why `dir` isn't one, said.
pub fn not_a_game(dir: &Path) -> String {
    format!("{} isn't a game's folder: no War3.mpq, War3x.mpq, War3Patch.mpq (Warcraft III) nor .build.info (Reforged) in it", dir.display())
}

/// `dir` as a game: `{folder, game, kind, version, error, runs}`: `kind`
/// `classic` or `reforged`; `version` its `Game.dll`'s (1.26.0.6401) or
/// its storage's build (3.0.1.24371), none when there's no telling;
/// `error` why it's no game; `runs` null when Test Map can run it, else
/// why not (its files are read all the same).
pub fn check(dir: &Path) -> Value {
    if !is_game(dir) {
        return json!({"folder": dir, "game": false, "kind": null, "version": null, "error": not_a_game(dir), "runs": null});
    }
    let reforged = crate::casc::is_storage(dir);
    let version = if reforged { casc_rs::version(dir).ok() } else { test_map::game_dll_version(dir).map(|v| v.map(|n| n.to_string()).join(".")) };
    let project = crate::project::Project::of_game(Some(dir));
    let runs = match test_map::game_folder(&project) {
        Some(game) => test_map::launch(&project, &game, cfg!(windows)).err(),
        None => Some("nothing in it this system runs".into()),
    };
    json!({"folder": dir, "game": true, "kind": if reforged { "reforged" } else { "classic" }, "version": version, "error": null, "runs": runs})
}

#[cfg(test)]
#[path = "game_folder.test.rs"]
mod tests;
