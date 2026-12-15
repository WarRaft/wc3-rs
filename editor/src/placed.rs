//! What a map places, as the page draws it: the doodads and destructables
//! of `war3map.doo`, the units and items of `war3mapUnits.doo`, each with
//! its type's model, as HiveWE finds it (`doodads.ixx`, `units.ixx`):
//!
//! - a doodad's `file` (in the game's tables a name in its folder `dir`:
//!   `dir\file\file`), with its variation added to the name (even after
//!   an extension) when its type has more than one (`numVar`), else the
//!   file without one; tinted by its variation's `vertR01` ...;
//! - a destructable's `file`, its variation in place of the extension;
//!   its `texFile` in place of the model's replaceable texture `texID`
//!   (trees: 31);
//! - a unit's `file`, an item's `file` (`Units\ItemFunc.txt`).
//!
//! A path's `.mdl` is read as `.mdx`, as the game does. The models are
//! drawn as their geosets are in the file (no bones yet: step 8), those
//! hidden at the start of `Stand` left out; a geoset's material's layers
//! each with its texture (its biggest mip of 256 or less), or the
//! player's colour for replaceable 1 (the average of
//! `ReplaceableTextures\TeamColor\TeamColor<nn>.blp`). A doodad stands at
//! its height, a unit or item on the ground (or the water) under it.
//!
//! [`Objects::pick`] says what a ray from the camera meets first: each
//! thing's box (its model's vertices), turned and scaled as it stands.

use std::collections::HashMap;

use parser_rs::bin::Rawcode;
use w3abdhqtu_rs::Kind;
use wc3_server::game::Game;

use crate::terrain::Draw;
use crate::types::Types;

/// What a model is as the page draws it: mdx-rs `view`'s.
pub use mdx_rs::view::{texture, Geoset, Layer, Model, Texture, INSTANCE};

/// One thing placed, for [`Objects::pick`] and what it says.
#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    pub kind: Kind,
    pub id: Rawcode,
    /// Its index in its file (`war3map.doo` or `war3mapUnits.doo`).
    pub index: usize,
    pub player: Option<u32>,
    /// Where it is, in the game's units.
    pub world: [f32; 3],
    pub model: usize,
    pub instance: usize,
}

/// What a map places, drawn.
#[derive(Debug, Clone, Default)]
pub struct Objects {
    pub models: Vec<Model>,
    pub textures: Vec<Texture>,
    pub things: Vec<Thing>,
    pub notes: Vec<String>,
    /// The models read, by path and replaceable texture (`None`: not
    /// there); the textures read, by path; the players' colours.
    model_of: HashMap<ModelKey, Option<usize>>,
    texture_of: HashMap<String, usize>,
    colors: HashMap<u32, [f32; 3]>,
    /// A start location's model (`UI\WorldEditData.txt` `[WorldEditArt]`
    /// `StartLocation`), once read.
    start_location: Option<Option<String>>,
    /// How a random object is drawn ([`random_art`]), once read.
    random: Option<RandomArt>,
}

/// A start location's type id in `war3mapUnits.doo`.
pub const START_LOCATION: &str = "sloc";

/// World Editor's art `key` (`UI\WorldEditData.txt` `[WorldEditArt]`),
/// a model's path as the game reads it.
pub fn world_edit_art(game: &Game, key: &str) -> Option<String> {
    let doc = bni_rs::parse(&game.read_patched("UI\\WorldEditData.txt")?);
    let item = doc.section("WorldEditArt")?.items.iter().find(|i| i.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case(key)))?;
    let path = item.value_text().trim().trim_matches('"').to_string();
    (!path.is_empty()).then(|| model_path(&path))
}

/// How World Editor draws a random object (`doo_rs::RandomType`: `YYU:`,
/// `YkI/`, `uDNR` ...): its model (`[WorldEditArt]` `RandomUnitModel`,
/// a question mark) scaled by its kind (`[WorldEditMisc]`
/// `RandomUnitScale`, `RandomBuildingScale`, `RandomItemScale`).
#[derive(Debug, Clone, PartialEq)]
pub struct RandomArt {
    pub model: Option<String>,
    /// A unit's, a building's, an item's.
    pub scales: [f32; 3],
}

impl RandomArt {
    /// The scale of a random object of `kind`.
    pub fn scale(&self, kind: doo_rs::RandomKind) -> f32 {
        self.scales[match kind {
            doo_rs::RandomKind::Unit => 0,
            doo_rs::RandomKind::Building => 1,
            doo_rs::RandomKind::Item => 2,
        }]
    }
}

/// [`RandomArt`] as the game's `UI\WorldEditData.txt` says (World
/// Editor's own numbers without it: 2.5, 5, 1.5).
pub fn random_art(game: &Game) -> RandomArt {
    let doc = game.read_patched("UI\\WorldEditData.txt").map(|t| bni_rs::parse(&t));
    let misc = |key: &str, default: f32| {
        doc.as_ref()
            .and_then(|d| d.section("WorldEditMisc"))
            .and_then(|s| s.items.iter().find(|i| i.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case(key))))
            .and_then(|i| i.value_text().trim().parse().ok())
            .unwrap_or(default)
    };
    RandomArt {
        model: world_edit_art(game, "RandomUnitModel"),
        scales: [misc("RandomUnitScale", 2.5), misc("RandomBuildingScale", 5.0), misc("RandomItemScale", 1.5)],
    }
}

/// `path` as the game reads a model: `.mdl` as `.mdx`, `.mdx` added to a
/// name without an extension.
pub fn model_path(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match file.rfind('.') {
        Some(dot) if file[dot..].eq_ignore_ascii_case(".mdl") => format!("{}.mdx", &path[..path.len() - 4]),
        Some(_) => path.to_string(),
        None => format!("{path}.mdx"),
    }
}

/// A model's file as the game finds it ([`wc3_build::resource`]): its
/// extension dropped, `.mdx` then `.mdl` (Reforged's text model), the
/// first the layers have. Its path and bytes.
pub fn read_model(game: &Game, path: &str) -> Option<(String, Vec<u8>)> {
    game.find_resource(path, wc3_build::resource::Kind::Model).map(|(n, b, _)| (n, b))
}

fn strip_extension(path: &str) -> &str {
    let file_start = path.rfind(['\\', '/']).map_or(0, |i| i + 1);
    match path[file_start..].rfind('.') {
        Some(dot) => &path[..file_start + dot],
        None => path,
    }
}

/// A type's model as the game finds it ([`model_of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelOf {
    pub kind: Kind,
    /// The paths to try, the first first (a doodad's variation, then its
    /// file alone); `None` when its type names no model.
    pub paths: Option<Vec<String>>,
    /// A replaceable texture's id and its stand-in (a destructable's
    /// `texID` and `texFile`).
    pub replaceable: Option<(u32, String)>,
}

/// The model of type `id` placed with `variation`: in `war3map.doo` a
/// doodad or a destructable, in `war3mapUnits.doo` (`units`) a unit or
/// an item. `None` for a type `types` hasn't.
pub fn model_of(types: &Types, id: Rawcode, variation: u32, units: bool) -> Option<ModelOf> {
    let id = id.to_string();
    let kinds: [Kind; 2] = if units { [Kind::Unit, Kind::Item] } else { [Kind::Doodad, Kind::Destructable] };
    let kind = kinds.into_iter().find(|k| types.has(*k, &id))?;
    // The game's tables name a doodad's or destructable's model by its
    // folder and name (`dir` Doodads\\Terrain, `file` LordaeronTree:
    // Doodads\\Terrain\\LordaeronTree\\LordaeronTree); a path of the
    // map's object data is a path.
    let file = types.get(kind, &id, "file").map(|f| match types.get(kind, &id, "dir") {
        Some(dir) if !f.contains(['\\', '/']) => format!("{dir}\\{f}\\{f}"),
        _ => f.to_string(),
    });
    let file = file.as_deref();
    let vars = types.number(kind, &id, "numVar").unwrap_or(1.0) as u32;
    let paths = file.map(|file| match kind {
        // The variation after the name, even after an extension.
        Kind::Doodad if vars > 1 => vec![format!("{file}{variation}.mdx"), model_path(file)],
        // The variation in place of the extension.
        Kind::Destructable if vars > 1 => vec![format!("{}{variation}.mdx", strip_extension(file))],
        _ => vec![model_path(file)],
    });
    let replaceable = (kind == Kind::Destructable)
        .then(|| {
            types
                .number(kind, &id, "texID")
                .zip(types.get(kind, &id, "texFile").filter(|t| !t.eq_ignore_ascii_case("none")))
                .map(|(n, t)| (n as u32, crate::tileset::with_extension(t)))
        })
        .flatten();
    Some(ModelOf { kind, paths, replaceable })
}

/// A model by its path (lower case) and the stand-in for its
/// replaceable texture, if its type gives one.
type ModelKey = (String, Option<(u32, String)>);

/// A thing to draw: its type's model (path, and a replaceable texture's
/// stand-in), where and how it stands.
struct Place {
    kind: Kind,
    id: Rawcode,
    index: usize,
    paths: Vec<String>,
    replaceable: Option<(u32, String)>,
    world: [f32; 3],
    on_ground: bool,
    angle: f32,
    scale: [f32; 3],
    tint: [f32; 3],
    player: Option<u32>,
}

/// What a map places, its files read: `war3map.doo` (doodads and
/// destructables) and `war3mapUnits.doo` (units and items); what the
/// editor changes.
#[derive(Debug, Clone, Default)]
pub struct Files {
    pub doodads: Option<doo_rs::Doodads>,
    pub units: Option<doo_rs::Units>,
    /// The regions (`war3map.w3r`) and the pathing (`war3map.wpm`).
    pub regions: Option<w3r_rs::Regions>,
    pub pathing: Option<wpm_rs::Pathing>,
    /// The cameras (`war3map.w3c`), in the layout `war3map.w3i` says.
    pub cameras: Option<w3c_rs::Cameras>,
    /// The sounds (`war3map.w3s`).
    pub sounds: Option<w3s_rs::Sounds>,
    /// The object data (`war3map.w3u` ...: `objdata::KINDS`), by kind.
    pub objects: HashMap<w3abdhqtu_rs::Kind, w3abdhqtu_rs::ObjectData>,
    /// The map's strings (`war3map.wts`): its text (without a byte order
    /// mark) and whether it had one.
    pub strings: Option<(String, bool)>,
    /// The imported files' list (`war3map.imp`).
    pub imports: Option<imp_rs::Imports>,
    /// The gameplay constants and the game interface the map changes
    /// (`war3mapMisc.txt`, `war3mapSkin.txt`: `constants::BOOKS`), each
    /// its text; `None`: the game's (no file).
    pub books: [Option<String>; 2],
    /// Imported files to write into the map on save (by their path in
    /// it), or to take out of it (`None`).
    pub import_files: std::collections::BTreeMap<String, Option<Vec<u8>>>,
    /// The layout the map's `war3map.w3i` says (1.32's skins), for new
    /// files.
    pub layout: doo_rs::Layout,
}

impl Files {
    /// The files through `game`, and what couldn't be read.
    pub fn read(game: &Game) -> (Files, Vec<String>) {
        let mut notes = Vec::new();
        let layout = game.read("war3map.w3i").and_then(|(b, _)| doo_rs::Layout::from_w3i(&b));
        let doodads = game.read("war3map.doo").and_then(|(bytes, _)| {
            match layout.map_or_else(|| doo_rs::parse_doodads_any(&bytes), |l| doo_rs::parse_doodads(&bytes, l)) {
                Ok(d) => Some(d),
                Err(e) => {
                    notes.push(format!("Can't read war3map.doo: {e}"));
                    None
                }
            }
        });
        let units = game.read("war3mapUnits.doo").and_then(|(bytes, _)| {
            match layout.map_or_else(|| doo_rs::parse_units_any(&bytes), |l| doo_rs::parse_units(&bytes, l)) {
                Ok(u) => Some(u),
                Err(e) => {
                    notes.push(format!("Can't read war3mapUnits.doo: {e}"));
                    None
                }
            }
        });
        let regions = game.read("war3map.w3r").and_then(|(b, _)| match w3r_rs::parse(&b) {
            Ok(r) => Some(r),
            Err(e) => {
                notes.push(format!("Can't read war3map.w3r: {e}"));
                None
            }
        });
        let pathing = game.read("war3map.wpm").and_then(|(b, _)| match wpm_rs::parse(&b) {
            Ok(p) => Some(p),
            Err(e) => {
                notes.push(format!("Can't read war3map.wpm: {e}"));
                None
            }
        });
        let w3i = game.read("war3map.w3i").map(|(b, _)| b);
        let cameras = game.read("war3map.w3c").and_then(|(bytes, _)| {
            let layout = w3i.as_deref().and_then(w3c_rs::Layout::from_w3i);
            match layout.map_or_else(|| w3c_rs::parse_any(&bytes), |l| w3c_rs::parse(&bytes, l)) {
                Ok(c) => Some(c),
                Err(e) => {
                    notes.push(format!("Can't read war3map.w3c: {e}"));
                    None
                }
            }
        });
        let sounds = game.read("war3map.w3s").and_then(|(b, _)| match w3s_rs::parse(&b) {
            Ok(s) => Some(s),
            Err(e) => {
                notes.push(format!("Can't read war3map.w3s: {e}"));
                None
            }
        });
        let mut objects = HashMap::new();
        for kind in crate::objdata::KINDS {
            let name = crate::objdata::file_name(kind);
            let Some((bytes, _)) = game.read(&name) else { continue };
            match w3abdhqtu_rs::parse(&bytes, kind) {
                Ok(data) => {
                    objects.insert(kind, data);
                }
                Err(e) => notes.push(format!("Can't read {name}: {e}")),
            }
        }
        let strings = game.read("war3map.wts").map(|(b, _)| {
            let text = String::from_utf8_lossy(&b);
            let (src, bom) = wts_rs::split_bom(&text);
            (src.to_string(), bom)
        });
        let imports = game.read("war3map.imp").and_then(|(b, _)| match imp_rs::parse(&b) {
            Ok(i) => Some(i),
            Err(e) => {
                notes.push(format!("Can't read war3map.imp: {e}"));
                None
            }
        });
        let books = crate::constants::BOOKS.map(|b| game.read(b.file()).map(|(b, _)| String::from_utf8_lossy(&b).into_owned()));
        let files = Files { doodads, units, regions, pathing, cameras, sounds, objects, strings, imports, books, import_files: Default::default(), layout: layout.unwrap_or_default() };
        (files, notes)
    }
}

impl Objects {
    /// What `game` places on the terrain `draw` (heights for what stands
    /// on the ground), with `types`.
    pub fn load(game: &Game, types: &Types, draw: &Draw) -> Objects {
        let (files, notes) = Files::read(game);
        let mut out = Objects::default();
        out.place(game, types, draw, &files);
        out.notes.splice(0..0, notes);
        out
    }

    /// Everything placed again from `files` on `draw`: each thing where
    /// it is now, a model or texture not read yet read (the ones read
    /// kept, so a change costs what it changes).
    pub fn place(&mut self, game: &Game, types: &Types, draw: &Draw, files: &Files) {
        self.things.clear();
        self.notes.clear();
        for m in &mut self.models {
            m.instances.clear();
        }
        let mut places = Vec::new();
        let mut unknown: HashMap<String, usize> = HashMap::new();
        for (index, d) in files.doodads.iter().flat_map(|d| d.doodads.iter().enumerate()) {
            let p = &d.placement;
            let id = p.id.to_string();
            let Some(found) = model_of(types, p.id, p.variation, false) else {
                *unknown.entry(id).or_default() += 1;
                continue;
            };
            let Some(paths) = found.paths else { continue };
            let kind = found.kind;
            let tint = if kind == Kind::Doodad {
                let v = p.variation + 1;
                // `vertR01`: two digits.
                // The table's `vertR01`, or a skin's list `vertR`.
                let c = |k: &str| {
                    types.number(Kind::Doodad, &id, &format!("vert{k}{v:02}")).or_else(|| types.item(Kind::Doodad, &id, &format!("vert{k}"), v as usize - 1)).unwrap_or(255.0) / 255.0
                };
                [c("R"), c("G"), c("B")]
            } else {
                let c = |k: &str| types.number(Kind::Destructable, &id, &format!("color{k}")).unwrap_or(255.0) / 255.0;
                [c("R"), c("G"), c("B")]
            };
            let scale = if kind == Kind::Doodad { types.number(Kind::Doodad, &id, "defScale").unwrap_or(1.0) } else { 1.0 };
            places.push(Place {
                kind,
                id: p.id,
                index,
                paths,
                replaceable: found.replaceable,
                world: [p.x, p.y, p.z],
                on_ground: false,
                angle: p.angle,
                scale: p.scale.map(|s| s * scale),
                tint,
                player: None,
            });
        }
        for (index, u) in files.units.iter().flat_map(|u| u.units.iter().enumerate()) {
            let p = &u.placement;
            let id = p.id.to_string();
            // A start location: World Editor's own model, in its
            // player's colour.
            if id == START_LOCATION {
                let art = self.start_location.get_or_insert_with(|| world_edit_art(game, "StartLocation")).clone();
                let Some(path) = art else {
                    *unknown.entry(id).or_default() += 1;
                    continue;
                };
                places.push(Place {
                    kind: Kind::Unit,
                    id: p.id,
                    index,
                    paths: vec![path],
                    replaceable: None,
                    world: [p.x, p.y, p.z],
                    on_ground: true,
                    angle: p.angle,
                    scale: [1.0; 3],
                    tint: [1.0; 3],
                    player: Some(u.player),
                });
                continue;
            }
            // A random object (`YYU:`, `YkI/`, `uDNR` ...): World Editor's
            // question mark, scaled by its kind.
            if let Some(r) = doo_rs::RandomType::parse(p.id) {
                let art = self.random.get_or_insert_with(|| random_art(game)).clone();
                let Some(path) = art.model.clone() else {
                    *unknown.entry(id).or_default() += 1;
                    continue;
                };
                let item = r.kind == doo_rs::RandomKind::Item;
                places.push(Place {
                    kind: if item { Kind::Item } else { Kind::Unit },
                    id: p.id,
                    index,
                    paths: vec![path],
                    replaceable: None,
                    world: [p.x, p.y, p.z],
                    on_ground: true,
                    angle: p.angle,
                    scale: [art.scale(r.kind); 3],
                    tint: [1.0; 3],
                    player: (!item).then_some(u.player),
                });
                continue;
            }
            let Some(found) = model_of(types, p.id, 0, true) else {
                *unknown.entry(id).or_default() += 1;
                continue;
            };
            let (kind, Some(paths)) = (found.kind, found.paths) else { continue };
            let (scale, tint) = if kind == Kind::Unit {
                let c = |k: &str| types.number(kind, &id, k).unwrap_or(255.0) / 255.0;
                (types.number(kind, &id, "modelScale").unwrap_or(1.0), [c("red"), c("green"), c("blue")])
            } else {
                (types.number(kind, &id, "scale").unwrap_or(1.0), [1.0; 3])
            };
            places.push(Place {
                kind,
                id: p.id,
                index,
                paths,
                replaceable: None,
                world: [p.x, p.y, p.z],
                on_ground: true,
                angle: p.angle,
                scale: [scale; 3],
                tint,
                player: (kind == Kind::Unit).then_some(u.player),
            });
        }
        let mut unknown: Vec<_> = unknown.into_iter().collect();
        unknown.sort();
        if !unknown.is_empty() {
            let list: Vec<String> = unknown.iter().map(|(id, n)| if *n > 1 { format!("{id} ({n})") } else { id.clone() }).collect();
            self.notes.push(format!("Not drawn, types the game's tables and the map's object data don't have: {}", list.join(", ")));
        }

        let mut missing: Vec<String> = Vec::new();
        for place in places {
            let key = (place.paths[0].to_ascii_lowercase(), place.replaceable.clone());
            let model = match self.model_of.get(&key) {
                Some(m) => *m,
                None => {
                    let found = place.paths.iter().find_map(|p| read_model(game, p));
                    let m = found.map(|(path, bytes)| {
                        let m = load_model(&path, &bytes, place.replaceable.as_ref(), game, &mut self.textures, &mut self.texture_of);
                        self.models.push(m);
                        self.models.len() - 1
                    });
                    self.model_of.insert(key, m);
                    m
                }
            };
            let Some(model) = model else {
                if !missing.contains(&place.paths[0]) {
                    missing.push(place.paths[0].clone());
                }
                continue;
            };
            let [x, y] = [(place.world[0] - draw.offset[0]) / 128.0, (place.world[1] - draw.offset[1]) / 128.0];
            let z = if place.on_ground { ground_at(draw, x, y) } else { place.world[2] / 128.0 };
            let team = match place.player {
                Some(player) => *self.colors.entry(player).or_insert_with(|| {
                    crate::textures::average(game, &format!("ReplaceableTextures\\TeamColor\\TeamColor{player:02}.blp"))
                        .map_or([0.5; 3], |c| c.map(|v| v as f32 / 255.0))
                }),
                None => [1.0; 3],
            };
            let kind = PLACED_CODES.iter().position(|k| *k == place.kind).unwrap_or(0) as f32;
            let m = &mut self.models[model];
            let instance = m.instances.len() / INSTANCE;
            let s = place.scale.map(|v| v / 128.0);
            let [about_y, about_x] = tilt(types, draw, place.kind, &place.id.to_string(), [x, y], place.angle);
            m.instances.extend([x, y, z, place.angle, s[0], s[1], s[2], place.tint[0], place.tint[1], place.tint[2], team[0], team[1], team[2], kind, place.index as f32, 0.0, about_y, about_x, 0.0, 0.0]);
            self.things.push(Thing { kind: place.kind, id: place.id, index: place.index, player: place.player, world: place.world, model, instance });
        }
        if !missing.is_empty() {
            self.notes.push(format!("Models not in the game's files or the roots: {}", missing.join(", ")));
        }
    }

    /// What the ray from `origin` along `dir` (cells, layers) meets
    /// first: a doodad or a destructable by its model's triangles (a
    /// wall's arch doesn't hide what's seen through it), a unit or an
    /// item by its model's box (easier to hit); the box first for each.
    pub fn pick(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<&Thing> {
        let mut best: Option<(f32, &Thing)> = None;
        for t in &self.things {
            let m = &self.models[t.model];
            let i = &m.instances[t.instance * INSTANCE..][..INSTANCE];
            // Into the model's space: moved, turned back, scaled back.
            let turn = turn(i[3], i[16], i[17]);
            let local = |v: [f32; 3], point: bool| -> [f32; 3] {
                let v = if point { [v[0] - i[0], v[1] - i[1], v[2] - i[2]] } else { v };
                // The turn's transpose: its inverse.
                let back = |k: usize| turn[0][k] * v[0] + turn[1][k] * v[1] + turn[2][k] * v[2];
                [back(0) / i[4], back(1) / i[5], back(2) / i[6]]
            };
            let (o, d) = (local(origin, true), local(dir, false));
            let mut near = f32::NEG_INFINITY;
            let mut far = f32::INFINITY;
            for k in 0..3 {
                if d[k].abs() < 1e-9 {
                    if o[k] < m.min[k] || o[k] > m.max[k] {
                        far = f32::NEG_INFINITY;
                    }
                    continue;
                }
                let (a, b) = ((m.min[k] - o[k]) / d[k], (m.max[k] - o[k]) / d[k]);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            if far < near.max(0.0) || best.is_some_and(|(t0, _)| near.max(0.0) >= t0) {
                continue;
            }
            let at = if matches!(t.kind, Kind::Doodad | Kind::Destructable) && m.geosets.iter().any(|g| !g.indices.is_empty()) {
                // The ray's parameter is the same in the model's space.
                match triangles_hit(m, o, d) {
                    Some(at) => at,
                    None => continue,
                }
            } else {
                near.max(0.0)
            };
            if best.is_none_or(|(t0, _)| at < t0) {
                best = Some((at, t));
            }
        }
        best.map(|(_, t)| t)
    }
}

/// A thing's turn (rows): about z by `angle` (its facing), then about y
/// by `about_y`, then about x by `about_x`, as the game turns a model
/// (`Rz · Ry · Rx`, Waric's `ROTATE_XYZ`); the page's `placeTurn` the same.
pub fn turn(angle: f32, about_y: f32, about_x: f32) -> [[f32; 3]; 3] {
    let (sz, cz) = angle.sin_cos();
    let (sy, cy) = about_y.sin_cos();
    let (sx, cx) = about_x.sin_cos();
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let mul = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| {
        let mut m = [[0.0; 3]; 3];
        for (r, row) in m.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| a[r][k] * b[k][c]).sum();
            }
        }
        m
    };
    mul(mul(rz, ry), rx)
}

/// A thing's tilt, `[about y, about x]` in radians, by its type's
/// `maxPitch` and `maxRoll` (a doodad's, a destructable's, a unit's): a
/// value below 0 is a fixed turn, in radians (maps lay a wall down as a
/// floor with `maxRoll=-180.64`: 3π/2 more 28 turns); above 0 the most it
/// leans with the ground, in degrees, the ground's slope 32 units before
/// and behind it (beside it for the roll). As Waric's
/// `G_ApplyObjectTerrainTilt`, its fixed turn in radians.
fn tilt(types: &Types, draw: &Draw, kind: Kind, id: &str, [x, y]: [f32; 2], angle: f32) -> [f32; 2] {
    let max_pitch = types.number(kind, id, "maxPitch").unwrap_or(0.0);
    let max_roll = types.number(kind, id, "maxRoll").unwrap_or(0.0);
    let (s, c) = angle.sin_cos();
    // The ground's slope (degrees) along (dx, dy), 32 units each way.
    let slope = |dx: f32, dy: f32| {
        let r = 32.0 / 128.0;
        let (h1, h2) = (terrain_at(draw, x - r * dx, y - r * dy), terrain_at(draw, x + r * dx, y + r * dy));
        ((h2 - h1) * 128.0).atan2(64.0).to_degrees()
    };
    let lean = |max: f32, dx: f32, dy: f32| slope(dx, dy).clamp(-max, max).to_radians();
    let pitch = if max_pitch < 0.0 { max_pitch } else if max_pitch > 0.0 { lean(max_pitch, c, s) } else { 0.0 };
    let roll = if max_roll < 0.0 { -max_roll } else if max_roll > 0.0 { lean(max_roll, -s, c) } else { 0.0 };
    [-pitch, roll]
}

/// Where along the ray (`o + t·d`, the model's space) it first meets a
/// triangle of the model's geosets (either side), if it does.
fn triangles_hit(m: &Model, o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut best: Option<f32> = None;
    for g in &m.geosets {
        let p = |i: u16| {
            let k = i as usize * 3;
            [g.positions[k], g.positions[k + 1], g.positions[k + 2]]
        };
        for tri in g.indices.chunks_exact(3) {
            if tri.iter().any(|&i| i as usize * 3 + 2 >= g.positions.len()) {
                continue;
            }
            // Möller–Trumbore.
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            let (e1, e2) = (sub(b, a), sub(c, a));
            let h = cross(d, e2);
            let det = dot(e1, h);
            if det.abs() < 1e-12 {
                continue;
            }
            let f = 1.0 / det;
            let s = sub(o, a);
            let u = f * dot(s, h);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = cross(s, e1);
            let v = f * dot(d, q);
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = f * dot(e2, q);
            if t >= 0.0 && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
    }
    best
}

/// The kinds by their code in an instance.
pub const PLACED_CODES: [Kind; 4] = [Kind::Doodad, Kind::Destructable, Kind::Unit, Kind::Item];

/// The ground's height (or the water's, over it) at `(x, y)` cells,
/// between its corners.
pub fn ground_at(draw: &Draw, x: f32, y: f32) -> f32 {
    surface_at(draw, x, y, true)
}

/// The terrain's height at `(x, y)` without the water over it: what a
/// camera's target stands on (its z offset over it), as Waric reads the
/// game (`CM_GetHeightAtPoint`).
pub fn terrain_at(draw: &Draw, x: f32, y: f32) -> f32 {
    surface_at(draw, x, y, false)
}

fn surface_at(draw: &Draw, x: f32, y: f32, water: bool) -> f32 {
    let (w, h) = (draw.width as usize, draw.height as usize);
    if w < 2 || h < 2 {
        return 0.0;
    }
    let cx = x.clamp(0.0, w as f32 - 1.001);
    let cy = y.clamp(0.0, h as f32 - 1.001);
    let (ix, iy) = (cx as usize, cy as usize);
    let (fx, fy) = (cx - ix as f32, cy - iy as f32);
    let at = |i: usize, j: usize| {
        let k = j * w + i;
        let wet = water && draw.corners[k] & crate::terrain::corner::WATER != 0;
        if wet { draw.heights[k].max(draw.water[k]) } else { draw.heights[k] }
    };
    let bottom = at(ix, iy) * (1.0 - fx) + at(ix + 1, iy) * fx;
    let top = at(ix, iy + 1) * (1.0 - fx) + at(ix + 1, iy + 1) * fx;
    bottom * (1.0 - fy) + top * fy
}

fn load_model(
    path: &str,
    bytes: &[u8],
    replaceable: Option<&(u32, String)>,
    game: &Game,
    textures: &mut Vec<Texture>,
    texture_of: &mut HashMap<String, usize>,
) -> Model {
    match mdx_rs::parse_file(bytes) {
        Ok(m) => load_parsed(path, &m, replaceable.map(std::slice::from_ref).unwrap_or(&[]), game, textures, texture_of, 256, crate::anim::WORLD_EDITOR, None, &[]),
        Err(e) => Model { path: path.to_string(), error: format!("{path}: {e}"), ..Default::default() },
    }
}

/// A model read, as the page draws it (`replaceable`: the files of its
/// replaceable textures, by id: a tree's, a cliff's): its geosets and layers, its
/// textures (added to `textures`, each once by `texture_of`; `cap` pixels
/// a side at most; not in the game's files, looked for in `beside`, the
/// model's folder), its `Stand` baked (as `rate` says, `layers` played
/// over it), its particles.
pub fn load_parsed(
    path: &str,
    m: &mdx_rs::Model,
    replaceable: &[(u32, String)],
    game: &Game,
    textures: &mut Vec<Texture>,
    texture_of: &mut HashMap<String, usize>,
    cap: u32,
    rate: crate::anim::Rate,
    beside: Option<&std::path::Path>,
    layers: &[crate::anim::Layer],
) -> Model {
    let mut texture = |file: &str| -> i32 {
        let key = file.to_ascii_lowercase();
        if let Some(&i) = texture_of.get(&key) {
            return i as i32;
        }
        let t = match crate::textures::capped_beside(game, file, cap, beside) {
            Ok((width, height, rgba)) => Texture { path: file.to_string(), width, height, rgba, error: String::new() },
            Err(error) => Texture { path: file.to_string(), error, ..Default::default() },
        };
        textures.push(t);
        texture_of.insert(key, textures.len() - 1);
        textures.len() as i32 - 1
    };
    mdx_rs::view::draw(path, m, replaceable, &mut texture, rate, layers)
}

#[cfg(test)]
#[path = "placed.test.rs"]
mod tests;
