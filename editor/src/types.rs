//! The fields of the types of what's placed (a doodad's model, a unit's
//! scale ...), as the game finds them: its tables and profile files
//! through the project's lookup, then the map's object data over them
//! (`war3map.w3d` doodads, `.w3b` destructables, `.w3u` units, `.w3t`
//! items), each change put under its field's key by the kind's metadata
//! (`umdl` is a unit's `file`), a custom object starting from its
//! standard one. Keys in any case: `file`, `numVar`, `modelScale`.

use std::collections::{HashMap, HashSet};

use w3abdhqtu_rs::{Kind, Metadata, Value};
use wc3_server::game::Game;

use crate::tileset::Slk;

/// The kinds of what's placed.
pub const PLACED: [Kind; 4] = [Kind::Doodad, Kind::Destructable, Kind::Unit, Kind::Item];

/// Each kind's tables: SLKs (a row per id) and profile files (a section
/// per id), lower ones first; since 1.32 (Reforged) a kind's art is in
/// its skins' files (`Doodads\\DoodadSkins.txt`, `Units\\UnitSkin.txt`
/// ...), over the rest.
fn files(kind: Kind) -> (&'static [&'static str], &'static [&'static str]) {
    match kind {
        Kind::Doodad => (&["Doodads\\Doodads.slk"], &["Doodads\\DoodadSkins.txt", "Doodads\\DoodadSkinsAddons.txt"]),
        Kind::Destructable => (&["Units\\DestructableData.slk"], &["Units\\DestructableSkin.txt"]),
        Kind::Unit => (
            &["Units\\UnitData.slk", "Units\\UnitBalance.slk", "Units\\UnitUI.slk", "Units\\UnitAbilities.slk"],
            &[
                "Units\\CampaignUnitFunc.txt",
                "Units\\HumanUnitFunc.txt",
                "Units\\NeutralUnitFunc.txt",
                "Units\\NightElfUnitFunc.txt",
                "Units\\OrcUnitFunc.txt",
                "Units\\UndeadUnitFunc.txt",
                "Units\\UnitSkin.txt",
            ],
        ),
        Kind::Item => (&["Units\\ItemData.slk"], &["Units\\ItemFunc.txt", "Units\\ItemSkin.txt"]),
        _ => (&[], &[]),
    }
}

/// Every type's fields, by kind.
#[derive(Debug, Default)]
pub struct Types {
    of: HashMap<Kind, HashMap<String, HashMap<String, String>>>,
    /// The game's alone, before the map's object data.
    game: HashMap<Kind, HashMap<String, HashMap<String, String>>>,
    /// Each kind's metadata: an object data field's key.
    meta: HashMap<Kind, Metadata>,
    /// A field's HD value (`file:hd`) over its own (`Game::hd`).
    pub hd: bool,
}

impl Types {
    pub fn load(game: &Game) -> Types {
        let text = |name: &str| game.read(name).map(|(b, _)| String::from_utf8_lossy(&b).into_owned());
        let mut out = Types { hd: game.hd(), ..Types::default() };
        for kind in PLACED {
            let objects = out.of.entry(kind).or_default();
            let (slks, profiles) = files(kind);
            for name in slks {
                let Some(slk) = Slk::read(game, name) else { continue };
                for (id, row) in slk.rows() {
                    let fields = objects.entry(id.clone()).or_default();
                    for (k, v) in row {
                        if !v.is_empty() {
                            fields.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
            for name in profiles {
                let Some(t) = text(name) else { continue };
                for section in bni_rs::parse(&t).sections {
                    let id = section.name.text.trim().to_string();
                    let fields = objects.entry(id).or_default();
                    for item in section.items {
                        // Every field: a list (a skin's `vertR=255,255`) whole.
                        if let Some(k) = &item.key
                            && !item.fields.is_empty()
                        {
                            let v: Vec<String> = item.fields.iter().map(|f| f.text().trim().trim_matches('"').to_string()).collect();
                            fields.insert(k.text.trim().to_ascii_lowercase(), v.join(","));
                        }
                    }
                }
            }
            out.meta.insert(kind, Metadata::load(kind, text));
        }
        out.with_map(game)
    }

    /// Everything of `kinds`' objects as the game has it (what the console
    /// needs: abilities and upgrades too, names and tooltips): all of the
    /// tables and the profile, a text with levels its first level's.
    pub fn whole(game: &Game, kinds: &[Kind], profile: &HashMap<String, HashMap<String, String>>) -> Types {
        let text = |name: &str| game.read(name).map(|(b, _)| String::from_utf8_lossy(&b).into_owned());
        let mut out = Types { hd: game.hd(), ..Types::default() };
        for &kind in kinds {
            let objects = out.of.entry(kind).or_default();
            for name in crate::objdata::tables(kind) {
                for (id, row) in Slk::read(game, name).iter().flat_map(Slk::rows) {
                    objects.entry(id.clone()).or_default().extend(row.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), v.clone())));
                }
            }
            for (id, fields) in objects.iter_mut() {
                // (The name orders are given by: the table's.)
                if let Some(name) = fields.get("name").filter(|_| kind == Kind::Unit).cloned() {
                    fields.insert("uiname".into(), name);
                }
                fields.extend(profile.get(id).into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
            }
            out.meta.insert(kind, Metadata::load(kind, text));
        }
        out.with_map(game)
    }

    /// The game's object whose field `key` is `value`.
    pub(crate) fn standard(&self, kind: Kind, key: &str, value: &str) -> Option<&str> {
        let of = self.game.get(&kind)?;
        of.iter().filter(|(_, f)| f.get(key).is_some_and(|v| v.eq_ignore_ascii_case(value))).map(|(id, _)| id.as_str()).min()
    }

    /// The map's object data over the game's types read.
    fn with_map(mut self, game: &Game) -> Types {
        self.game = self.of.clone();
        let data: HashMap<Kind, w3abdhqtu_rs::ObjectData> = self
            .of
            .keys()
            .filter_map(|kind| {
                let (bytes, _) = game.read(&format!("war3map.{}", kind.extension()))?;
                Some((*kind, w3abdhqtu_rs::parse(&bytes, *kind).ok()?))
            })
            .collect();
        self.apply(&data);
        self
    }

    /// The game's types with `data` (the map's object data, as the editor
    /// has it now) over them.
    pub fn apply(&mut self, data: &HashMap<Kind, w3abdhqtu_rs::ObjectData>) {
        self.of = self.game.clone();
        for (kind, objects) in &mut self.of {
            let (Some(data), Some(meta)) = (data.get(kind), self.meta.get(kind)) else { continue };
            // The keys with a field for each of their values (`Buttonpos`).
            let lists: HashSet<String> = meta.fields().filter(|(_, f)| f.index.is_some_and(|i| i > 0)).map(|(_, f)| f.key.to_ascii_lowercase()).collect();
            for (o, custom) in data.originals.iter().map(|o| (o, false)).chain(data.customs.iter().map(|o| (o, true))) {
                let id = if custom { o.id } else { o.base }.to_string();
                let mut fields = objects.get(&o.base.to_string()).cloned().unwrap_or_default();
                if !custom {
                    fields = objects.get(&id).cloned().unwrap_or(fields);
                }
                for m in o.sets.iter().flat_map(|s| &s.mods) {
                    // (Version 1's copies, `dvr2`, have no key: the first's.)
                    let first = |_: &&_| *kind == Kind::Doodad && m.level == 0;
                    let Some(f) = meta
                        .get(m.field)
                        .filter(|f| !f.key.is_empty())
                        .or_else(|| meta.get(parser_rs::bin::Rawcode([m.field.0[0], m.field.0[1], m.field.0[2], b'1'])).filter(first))
                        .filter(|f| !f.key.is_empty())
                    else {
                        continue;
                    };
                    let key = f.key.to_ascii_lowercase();
                    // A doodad's colour, one a variation: the table's
                    // column of two digits (`vertr01`). Version 1 has no
                    // levels: the id's last digit (`dvr2`, `dvr0` the tenth).
                    let variation = (*kind == Kind::Doodad && f.levels && key.starts_with("vert")).then(|| {
                        let n = match (m.level, m.field.0[3]) {
                            (0, b'0') => 10,
                            (0, c @ b'1'..=b'9') => (c - b'0').into(),
                            (level, _) => level.max(1),
                        };
                        format!("{key}{n:02}")
                    });
                    // Other fields with levels: the first's.
                    if m.level > 1 && variation.is_none() {
                        continue;
                    }
                    let value = match &m.value {
                        Value::Int(i) => i.to_string(),
                        Value::Real(f) | Value::Unreal(f) => f.to_string(),
                        Value::Str(s) => s.clone(),
                    };
                    if let Some(key) = variation {
                        fields.insert(key, value);
                        continue;
                    }
                    // A level's is its own column (`dataa1`).
                    if f.levels && fields.contains_key(&format!("{key}1")) {
                        fields.insert(format!("{key}1"), value);
                        continue;
                    }
                    // One of a list's (`Buttonpos` X): the others stay.
                    let value = match f.index {
                        Some(i) if !f.levels && lists.contains(&key) => {
                            let mut list: Vec<&str> = fields.get(&key).map_or(Vec::new(), |v| v.split(',').collect());
                            list.resize(list.len().max(i as usize + 1), "0");
                            list[i as usize] = &value;
                            list.join(",")
                        }
                        _ => value,
                    };
                    fields.insert(key, value);
                }
                objects.insert(id, fields);
            }
        }
    }

    /// Every value changed by `change` (the map's strings put in).
    pub(crate) fn each_text(&mut self, change: impl Fn(&mut String)) {
        self.of.values_mut().flat_map(HashMap::values_mut).flat_map(HashMap::values_mut).for_each(change);
    }

    /// Field `key` (any case) of type `id` of `kind` (its `key:hd` first
    /// when [`hd`](Self::hd)); `None` for no value, or `_` (the tables'
    /// empty).
    pub fn get(&self, kind: Kind, id: &str, key: &str) -> Option<&str> {
        let fields = self.of.get(&kind)?.get(id)?;
        let key = key.to_ascii_lowercase();
        let value = |k: &str| fields.get(k).map(String::as_str).filter(|v| !v.is_empty() && *v != "_");
        if self.hd
            && let Some(v) = value(&format!("{key}:hd"))
        {
            return Some(v);
        }
        value(&key)
    }

    /// Item `n` (from 0) of a list field (`vertR=255,128`).
    pub fn item(&self, kind: Kind, id: &str, key: &str, n: usize) -> Option<f32> {
        self.get(kind, id, key)?.split(',').nth(n)?.trim().parse().ok()
    }

    /// [`get`](Self::get) as a number.
    pub fn number(&self, kind: Kind, id: &str, key: &str) -> Option<f32> {
        self.get(kind, id, key)?.trim().parse().ok()
    }

    /// The types of a kind.
    pub(crate) fn ids(&self, kind: Kind) -> impl Iterator<Item = &String> {
        self.of.get(&kind).into_iter().flat_map(|o| o.keys())
    }

    /// Is `id` a type of `kind`?
    pub fn has(&self, kind: Kind, id: &str) -> bool {
        self.of.get(&kind).is_some_and(|o| o.contains_key(id))
    }
}

#[cfg(test)]
#[path = "types.test.rs"]
mod tests;
