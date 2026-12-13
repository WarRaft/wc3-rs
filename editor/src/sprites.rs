//! The models the game draws in its interface, as the Console view and the
//! Frames view draw them (`extension/webview/console-models.js`): a unit's
//! portrait, the time of day's clock, the models an FDF names. How the
//! game (1.26a) draws each, measured: `../UI/README.md`, "The portrait and
//! the clock", "Models in an FDF".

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
    /// One an FDF names.
    Model(Named),
}

/// A model an FDF's frame names, as the frame has it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Named {
    /// A MODEL frame's: no animation played, its tracks at their last keys.
    pub still: bool,
    /// A status bar's: its animation at this part of it.
    pub part: Option<f32>,
    /// Looked at through this camera of its own (`SpriteCamera`).
    pub camera: Option<usize>,
}

/// A still model's one animation, all its keys in it, and how it's sampled:
/// at its end, or (its global sequences go round still) as long as the
/// longest of those.
fn last_keys(m: &mut Model) -> Rate {
    let globals = m.global_sequences().iter().copied().max().unwrap_or(0);
    let end = m.sequences().iter().map(|s| s.end).max().unwrap_or(0);
    let Some(mut one) = m.sequences().first().cloned() else { return Rate::At(0) };
    (one.start, one.end) = (0, if globals > 0 { globals } else { end });
    for c in &mut m.chunks {
        if let mdx_rs::Chunk::Sequences(v) = c {
            *v = vec![one.clone()];
        }
    }
    if globals > 0 { crate::viewer::RATE } else { Rate::At(end) }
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
    let (fit, chosen, mut rate) = match sprite {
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
        // The first one, whatever its name, as a sprite starts with.
        Sprite::Model(n) => {
            let first = seqs.first();
            let at = n.part.zip(first).map(|(p, s)| s.start + (p * (s.end - s.start) as f32) as u32);
            (first.map(|_| 0).into_iter().collect(), first.map(|_| 0), at.map_or(crate::viewer::RATE, Rate::At))
        }
    };
    let mut shown = mdx_rs::view::only(m, chosen);
    if matches!(sprite, Sprite::Model(Named { still: true, .. })) {
        shown = m.clone();
        rate = last_keys(&mut shown);
        shown = mdx_rs::view::only(&shown, Some(0));
    }
    let (mut textures, mut texture_of) = (Vec::new(), Default::default());
    let mut model = crate::placed::load_parsed(path, &shown, replaceable, game, &mut textures, &mut texture_of, cap, rate, None, &[]);
    // With no owner the team's glow has no texture either: white, all of it.
    if matches!(sprite, Sprite::Model(_)) {
        for l in model.geosets.iter_mut().flat_map(|g| &mut g.layers).filter(|l| l.glow) {
            (l.glow, l.texture) = (false, mdx_rs::view::texture::TEAM_COLOR);
        }
    }
    let mut one = vec![0.0f32; crate::placed::INSTANCE];
    one[4..10].fill(1.0);
    one[10..13].copy_from_slice(&team);
    model.instances = one;
    let tl = Timeline::of_rate(&shown, rate);
    let camera = match sprite {
        Sprite::Portrait { .. } => m.cameras().into_iter().next().zip(mdx_rs::view::anim::camera(&shown, &tl, 0)),
        Sprite::Clock { .. } => None,
        Sprite::Model(n) => n.camera.and_then(|i| m.cameras().into_iter().nth(i).zip(mdx_rs::view::anim::camera(&shown, &tl, i))),
    };
    let emits = !model.emitters.is_empty() || !model.ribbons.is_empty();
    // All it may cover: its extents, its first animation's, its vertices.
    let extents = m.info().map(|i| i.extent).into_iter().chain(seqs.first().map(|s| s.extent)).filter(|e| (0..3).all(|k| e.min[k] <= e.max[k] && e.max[k].abs() < 1e9));
    let (min, max) = extents.fold((model.min, model.max), |(lo, hi), e| (std::array::from_fn(|k| lo[k].min(e.min[k])), std::array::from_fn(|k| hi[k].max(e.max[k]))));
    let lit = m.materials().iter().flat_map(|m| &m.layers).any(|l| l.shading & 1 == 0);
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
        "min": min, "max": max, "emits": emits, "plays": tl.frames > 1 || emits,
        "once": matches!(sprite, Sprite::Model(Named { still: false, part: None, .. })) && seqs.first().is_some_and(|s| s.flags & 1 != 0),
        // Layers the light falls on: what nothing lights is black.
        "lit": lit,
    });
    (said, ObjectsMsg { textures, models: vec![model], ..Default::default() })
}

#[cfg(test)]
#[path = "sprites.test.rs"]
mod tests;
