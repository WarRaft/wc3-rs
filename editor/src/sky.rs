//! The map's sky: the model its script gives `SetSkyModel`, looked for in the
//! code (`[code] sources=`), the root's `war3map.j`, its custom text and its
//! triggers (a trigger's preset by `UI\\TriggerData.txt`). The first there is:
//! what sets another while the game runs isn't known here.
//!
//! The game lights it by the light in its own model, which goes through a
//! day as the day and night models do (Game.dll 1.26a World_LightPreset
//! 0x6F38C470, 0: `light::bake`).

use wc3_server::game::Game;
use wc3_server::project::Project;

use crate::protocol::ObjectsMsg;

const NATIVE: &str = "SetSkyModel";

/// The sky's model (its first animation played) with one instance of it at
/// the origin, its light through the day; nothing without a sky.
pub fn load(project: &Project, game: &Game) -> (ObjectsMsg, Vec<f32>) {
    let Some(path) = named(project, game) else { return Default::default() };
    let missing = |why: String| (ObjectsMsg { notes: vec![format!("The sky {path}: {why}")], ..Default::default() }, Vec::new());
    let Some((name, bytes)) = crate::placed::read_model(game, &path) else { return missing("not in the map nor the game".into()) };
    let m = match mdx_rs::parse_file(&bytes) {
        Ok(m) => m,
        Err(e) => return missing(e.to_string()),
    };
    let shown = mdx_rs::view::only(&m, (!m.sequences().is_empty()).then_some(0));
    let (mut textures, mut texture_of) = (Vec::new(), Default::default());
    let mut model = crate::placed::load_parsed(&name, &shown, &[], game, &mut textures, &mut texture_of, 1024, crate::viewer::RATE, None, &[]);
    let mut one = vec![0.0f32; crate::placed::INSTANCE];
    one[4..13].fill(1.0);
    model.instances = one;
    (ObjectsMsg { textures, models: vec![model], ..Default::default() }, crate::light::bake(&m))
}

/// The model `SetSkyModel` is given, as the code writes it.
pub fn named(project: &Project, game: &Game) -> Option<String> {
    let preset = |name: &str| {
        let data = game.read("UI\\TriggerData.txt")?.0;
        let text = String::from_utf8_lossy(&data).into_owned();
        let line = text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='))?;
        Some(line.split(',').nth(2)?.trim_matches('`').replace("\\\\", "\\"))
    };
    let code = wc3_server::build::code_files(project, &["j", "zn", "lua", "as", "trg"]).into_iter().filter_map(|p| std::fs::read(p).ok());
    let map = ["war3map.j", "scripts\\war3map.j", "war3map.lua", "war3map.wct", "war3map.wtg"].into_iter().filter_map(|n| game.read(n).map(|(b, _)| b));
    code.chain(map).find_map(|b| find(&b, &preset))
}

/// The first model a text (or a `war3map.wtg`'s bytes) gives the native.
fn find(bytes: &[u8], preset: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    text.match_indices(NATIVE).find_map(|(at, _)| {
        let line = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..at];
        if line.contains("//") || line.trim_start().starts_with("--") {
            return None;
        }
        // What's given: a path, a preset's name (in a binary after its
        // lengths and kinds), in quotes or not.
        let rest: String = text[at + NATIVE.len()..].chars().take(300).take_while(|c| *c != '\n').collect();
        rest.split(|c: char| c.is_control() || matches!(c, '"' | '`' | '\'' | '(' | ')')).find_map(|w| {
            let w = w.trim();
            if w.starts_with("SkyModel") {
                return preset(w);
            }
            let l = w.to_ascii_lowercase();
            (l.ends_with(".mdl") || l.ends_with(".mdx")).then(|| w.replace("\\\\", "\\"))
        })
    })
}

#[cfg(test)]
#[path = "sky.test.rs"]
mod tests;
