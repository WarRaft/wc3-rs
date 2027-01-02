//! The game's own models and icons to choose from, as World Editor's
//! Select Model and Select Icon windows offer them: what its objects are
//! drawn with (units, items, abilities' and buffs' effects, missiles,
//! doodads, destructables, upgrades' buttons), each file once, by the
//! first object that has it, in groups; then those of `UI\WorldEditData.txt`
//! `[ExtraModels]`, `[ExtraIcons]`.

use std::collections::{HashMap, HashSet};
use w3abdhqtu_rs::Kind;
use wc3_server::game::Game;

use crate::objdata::Tables;

/// The kinds whose tables [`list`] goes through (loaded before it's called).
pub const KINDS: [Kind; 7] = [Kind::Unit, Kind::Item, Kind::Ability, Kind::Buff, Kind::Upgrade, Kind::Doodad, Kind::Destructable];

/// A file to choose.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// As an object's field names it: a model's with `.mdl`, as World
    /// Editor writes it.
    pub path: String,
    pub name: String,
    /// `Units · Human`, `Doodads · Structures` ...
    pub group: String,
}

/// A replaceable texture a model stands with (a destructable's: a tree's
/// bark), by the model's path in lower case.
pub type Stands = HashMap<String, (u32, String)>;

/// Where a kind's object names a model or an icon, and the group's name
/// (before its race, class or category).
fn fields(kind: Kind, models: bool) -> &'static [(&'static str, &'static [&'static str])] {
    match (kind, models) {
        (Kind::Unit, true) => &[("Units", &["file"]), ("Missiles", &["Missileart"])],
        (Kind::Item, true) => &[("Items", &["file"])],
        (Kind::Ability, true) => &[("Abilities", &["TargetArt", "CasterArt", "EffectArt", "SpecialArt", "Areaeffectart"]), ("Missiles", &["Missileart"])],
        (Kind::Buff, true) => &[("Buffs", &["TargetArt", "EffectArt", "SpecialArt", "Missileart"])],
        (Kind::Doodad, true) => &[("Doodads", &["file"])],
        (Kind::Destructable, true) => &[("Destructables", &["file"])],
        (Kind::Unit, false) => &[("Units", &["Art"])],
        (Kind::Item, false) => &[("Items", &["Art"])],
        (Kind::Ability, false) => &[("Abilities", &["Art", "Unart", "ResearchArt"])],
        (Kind::Buff, false) => &[("Buffs", &["Buffart"])],
        (Kind::Upgrade, false) => &[("Upgrades", &["Art"])],
        _ => &[],
    }
}

/// The models (`models`) or the icons. `name` an object's name, `place`
/// its race, class or category in words (empty: none), `text` a
/// `WESTRING_`'s.
pub fn list(game: &Game, tables: &Tables, models: bool, name: impl Fn(Kind, &str) -> String, place: impl Fn(Kind, &str) -> String, text: impl Fn(&str) -> String) -> (Vec<Row>, Stands) {
    let mut out = Vec::new();
    let mut stands = Stands::new();
    let mut seen = HashSet::new();
    // A file there is (as the game reads it), once.
    let mut add = |out: &mut Vec<Row>, path: &str, name: String, group: String| -> Option<String> {
        let path = path.trim().trim_matches('"').replace('/', "\\");
        if path.is_empty() || path == "_" || path == "-" {
            return None;
        }
        let read = if models { crate::placed::model_path(&path) } else { crate::tileset::with_extension(&path) };
        let key = read.to_ascii_lowercase();
        if seen.contains(&key) || !there(game, &read) {
            return None;
        }
        seen.insert(key.clone());
        let path = match read.len().checked_sub(4) {
            Some(at) if models && read.is_char_boundary(at) && read[at..].eq_ignore_ascii_case(".mdx") => format!("{}.mdl", &read[..at]),
            _ => read,
        };
        out.push(Row { path, name, group });
        Some(key)
    };
    for kind in KINDS {
        let Some(std) = tables.standard.get(&kind) else { continue };
        for &(what, keys) in fields(kind, models) {
            for id in &std.ids {
                let get = |k: &str| std.get(id, k).unwrap_or("").trim();
                let group = || match place(kind, id) {
                    p if p.is_empty() => what.to_string(),
                    p => format!("{what} · {p}"),
                };
                if matches!(kind, Kind::Doodad | Kind::Destructable) {
                    // By folder and name, a file a variation.
                    let (file, dir) = (get("file"), get("dir"));
                    if file.is_empty() {
                        continue;
                    }
                    let file = if !dir.is_empty() && !file.contains(['\\', '/']) { format!("{dir}\\{file}\\{file}") } else { file.to_string() };
                    let vars = get("numVar").parse::<u32>().unwrap_or(1).clamp(1, 64);
                    let stem = wc3_build::resource::stem(&file).to_string();
                    for v in 0..vars {
                        let (path, name) = if vars > 1 { (format!("{stem}{v}.mdx"), format!("{} {v}", name(kind, id))) } else { (file.clone(), name(kind, id)) };
                        let Some(key) = add(&mut out, &path, name, group()) else { continue };
                        let texture = get("texFile");
                        if let Some(n) = get("texID").parse::<u32>().ok().filter(|_| !texture.is_empty() && !texture.eq_ignore_ascii_case("none") && texture != "_") {
                            stands.insert(key, (n, crate::tileset::with_extension(texture)));
                        }
                    }
                    continue;
                }
                for key in keys {
                    for path in get(key).split(',') {
                        add(&mut out, path, name(kind, id), group());
                    }
                }
            }
        }
    }
    // World Editor's own list: `00=1,path,WESTRING_...`.
    if let Some(data) = game.read_patched("UI\\WorldEditData.txt") {
        let doc = bni_rs::parse(&data);
        for item in doc.section(if models { "ExtraModels" } else { "ExtraIcons" }).into_iter().flat_map(|s| &s.items) {
            let f: Vec<String> = item.fields.iter().map(|f| f.text().trim().trim_matches('"').to_string()).collect();
            if let [_, path, label, ..] = &f[..] {
                add(&mut out, path, text(label), "World Editor".into());
            }
        }
    }
    // By group: what it is, then its race, class or category; by name.
    let part = |r: &Row| PARTS.iter().position(|p| r.group.split(" · ").next() == Some(p)).unwrap_or(PARTS.len());
    out.sort_by_cached_key(|r| (part(r), r.group.clone(), r.name.to_lowercase(), r.path.to_ascii_lowercase()));
    (out, stands)
}

/// The groups' order, by what they begin with.
const PARTS: [&str; 9] = ["Units", "Items", "Abilities", "Buffs", "Missiles", "Upgrades", "Doodads", "Destructables", "World Editor"];

/// Whether the game has file `path`: Reforged's, a texture's as `.dds`.
fn there(game: &Game, path: &str) -> bool {
    game.find(path).is_some() || (!path.to_ascii_lowercase().ends_with(".mdx") && game.find(&format!("{}.dds", wc3_build::resource::stem(path))).is_some())
}

/// A doodad's (`[DoodadCategories]`) and a destructable's
/// (`[DestructibleCategories]`) categories: the kind, its letter, its
/// name's `WESTRING_`.
pub fn categories(game: &Game) -> Vec<(Kind, String, String)> {
    let Some(data) = game.read_patched("UI\\WorldEditData.txt") else { return Vec::new() };
    let doc = bni_rs::parse(&data);
    let mut out = Vec::new();
    for (kind, section) in [(Kind::Doodad, "DoodadCategories"), (Kind::Destructable, "DestructibleCategories")] {
        for item in doc.section(section).into_iter().flat_map(|s| &s.items) {
            if let (Some(key), Some(label)) = (&item.key, item.fields.first()) {
                out.push((kind, key.text.trim().to_string(), label.text().trim().trim_matches('"').to_string()));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "gallery.test.rs"]
mod tests;
