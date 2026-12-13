//! The models the game draws in its interface, as the Console view draws
//! them (`extension/webview/console-models.js`): a unit's portrait and the
//! time of day's clock. How the game (1.26a) draws each, measured:
//! `../UI/README.md`, "The portrait and the clock".

use mdx_rs::Model;
use serde_json::{Value, json};
use wc3_server::game::Game;

use crate::anim::{Rate, Timeline};
use crate::protocol::ObjectsMsg;

/// What's drawn of a model.
#[derive(Debug, Clone, PartialEq)]
pub enum Sprite {
    /// A unit's portrait: its animation's tokens besides `Portrait` (the
    /// unit's `animProps`), which of the animations that fit.
    Portrait { props: Vec<String>, variant: usize },
    /// The clock, at an hour of the day.
    Clock { hour: f32 },
}

/// A portrait's model in the game's files: `<file>_portrait`, else the
/// unit's own, as `Game.dll` looks for them.
pub fn portrait_of(game: &Game, file: &str) -> Option<(String, Vec<u8>)> {
    let base = file.rfind('.').filter(|dot| !file[*dot..].contains(['\\', '/'])).map_or(file, |dot| &file[..dot]);
    crate::placed::read_model(game, &format!("{base}_portrait.mdx")).or_else(|| crate::placed::read_model(game, file))
}

/// An animation's name as its tokens: `Portrait Talk - 2` is `portrait`,
/// `talk`.
fn tokens(name: &str) -> Vec<String> {
    name.split(|c: char| c.is_whitespace() || c == '-' || c == ',').filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit())).map(str::to_ascii_lowercase).collect()
}

/// The animations of `m` the portrait plays, one picked anew each time
/// the last ends: `Portrait`'s that have the most of `props` and the least
/// besides (`Portrait Talk` is a speech's); without any, `Stand`'s, else
/// the first.
pub fn portrait_sequences(m: &Model, props: &[String]) -> Vec<usize> {
    let props: Vec<String> = props.iter().map(|p| p.to_ascii_lowercase()).collect();
    let names: Vec<Vec<String>> = m.sequences().iter().map(|s| tokens(&s.name.text())).collect();
    for first in ["portrait", "stand"] {
        let fit = |t: &Vec<String>| {
            let has = t.iter().filter(|w| props.contains(w)).count();
            (t.first().is_some_and(|w| w == first) && !t.contains(&"talk".to_string())).then_some((has, usize::MAX - (t.len() - 1 - has)))
        };
        if let Some(best) = names.iter().filter_map(fit).max() {
            return (0..names.len()).filter(|i| fit(&names[*i]) == Some(best)).collect();
        }
    }
    (0..names.len().min(1)).collect()
}

/// The model drawn and what the page needs to draw it so. `replaceable`:
/// its replaceable textures' files; `team`: the owner's colour.
#[allow(clippy::too_many_arguments)]
pub fn sprite(game: &Game, path: &str, m: &Model, sprite: &Sprite, replaceable: &[(u32, String)], team: [f32; 3], cap: u32) -> (Value, ObjectsMsg) {
    let seqs = m.sequences();
    let (fit, chosen, rate) = match sprite {
        Sprite::Portrait { props, variant } => {
            let fit = portrait_sequences(m, props);
            let chosen = fit.get(*variant).or(fit.first()).copied();
            (fit, chosen, crate::viewer::RATE)
        }
        Sprite::Clock { hour } => {
            // Its `Stand` as long as the day; its global sequences stand.
            let chosen = seqs.iter().position(|s| tokens(&s.name.text()) == ["stand"]).or((!seqs.is_empty()).then_some(0));
            let at = chosen.map_or(0, |i| seqs[i].start + (hour / 24.0 * (seqs[i].end - seqs[i].start) as f32) as u32);
            (Vec::new(), chosen, Rate::At(at))
        }
    };
    let shown = mdx_rs::view::only(m, chosen);
    let (mut textures, mut texture_of) = (Vec::new(), Default::default());
    let mut model = crate::placed::load_parsed(path, &shown, replaceable, game, &mut textures, &mut texture_of, cap, rate, None, &[]);
    let mut one = vec![0.0f32; crate::placed::INSTANCE];
    one[4..10].fill(1.0);
    one[10..13].copy_from_slice(&team);
    model.instances = one;
    let tl = Timeline::of_rate(&shown, rate);
    let camera = match sprite {
        Sprite::Portrait { .. } => m.cameras().into_iter().next().zip(mdx_rs::view::anim::camera(&shown, &tl, 0)),
        Sprite::Clock { .. } => None,
    };
    let said = json!({
        "path": path,
        "seconds": tl.frames as f32 / tl.fps(),
        "fps": tl.fps(),
        "variants": fit.iter().map(|i| json!({"name": seqs[*i].name.text(), "rarity": seqs[*i].rarity})).collect::<Vec<_>>(),
        "camera": camera.map(|(c, at)| json!({
            "fov": c.field_of_view, "near": c.near, "far": c.far,
            "at": at.iter().map(|a| json!([a.position, a.target, a.roll])).collect::<Vec<_>>(),
        })),
        "errors": textures.iter().filter(|t| !t.error.is_empty()).map(|t| t.error.clone()).collect::<Vec<_>>(),
        "min": model.min, "max": model.max,
    });
    (said, ObjectsMsg { textures, models: vec![model], ..Default::default() })
}

#[cfg(test)]
#[path = "sprites.test.rs"]
mod tests;
