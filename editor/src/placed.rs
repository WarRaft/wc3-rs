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
//! drawn as their geosets are in the file, `Stand` animated by the page, those
//! hidden at the start of `Stand` left out; a geoset's material's layers
//! each with its texture (its biggest mip of 256 or less), or the
//! player's colour for replaceable 1 (the average of
//! `ReplaceableTextures\TeamColor\TeamColor<nn>.blp`). A doodad stands at
//! its height, a unit or item on the ground (or the water) under it.
//!
//! [`Objects::hits`] says what a ray from the camera meets first: each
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
    /// Its click helper's instance in [`Objects::helper`]'s model.
    pub helper: Option<usize>,
}

/// An instance moved with the ground: how high it is now, and its lean
/// about y and x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub model: u32,
    pub instance: u32,
    pub to: [f32; 3],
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
    /// The click helpers' model ([`Helper`]), once read.
    helper: Option<Option<usize>>,
    /// The helpers' scale, once read.
    helper_scale: f32,
    /// The model of things whose own isn't there: nothing.
    nothing: Option<usize>,
    /// The longer side of a type's model, once asked ([`across`](Self::across)).
    across: HashMap<Rawcode, f32>,
    /// How far each model's animation moves it, a model each.
    reach: Vec<Reach>,
    /// What's walked on (the destructables with `walkable`: bridges,
    /// platforms): a model
    /// and its instance each.
    platforms: Vec<(usize, usize)>,
    /// What a doodad is laid on ([`surface_hit`](Self::surface_hit)): a
    /// model, its instance, its index in `war3map.doo`.
    surfaces: Vec<(usize, usize, u32)>,
    /// The special doodads (`crate::specials`), set before what's placed
    /// is ([`place`](Self::place)), and the terrain's first cliff's texture.
    pub specials: Vec<crate::specials::Drawn>,
    pub cliff_texture: Option<String>,
}

/// The replaceable texture that's a cliff's.
const CLIFF_TEXTURE: u32 = 11;

/// World Editor's click helper (`UI\WorldEditData.txt`): the cube by which
/// a thing with nothing to click is picked and moved. Its model
/// (`[WorldEditArt]` `ClickHelper`), scale and alpha (`ClickHelperScale`,
/// `ClickHelperColor`: alpha, red, green, blue).
#[derive(Debug, Clone, PartialEq)]
pub struct Helper {
    pub model: String,
    pub scale: f32,
    pub alpha: f32,
}

/// [`Helper`] as the game's files say; none without its model.
pub fn helper_art(game: &Game) -> Option<Helper> {
    let doc = bni_rs::parse(&game.read_patched("UI\\WorldEditData.txt")?);
    let value = |key: &str| doc.sections.iter().flat_map(|s| &s.items).find(|i| i.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case(key))).map(|i| i.value_text().trim().to_string());
    Some(Helper {
        model: world_edit_art(game, "ClickHelper")?,
        scale: value("ClickHelperScale").and_then(|v| v.parse().ok()).unwrap_or(0.4),
        alpha: value("ClickHelperColor").and_then(|v| v.split(',').next()?.trim().parse::<f32>().ok()).unwrap_or(96.0) / 255.0,
    })
}

/// What a click helper's instance has added to its thing's kind (the
/// instance's float 13).
pub const HELPER_KIND: f32 = 4.0;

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

/// A model's own size across x and y, by the extent its file says
/// (`MODL`); 0 for one that can't be read.
pub fn model_size(bytes: &[u8]) -> [f32; 2] {
    let model = mdx_rs::parse_file(bytes).ok();
    model.as_ref().and_then(|m| m.info()).map_or([0.0; 2], |i| [0, 1].map(|k| (i.extent.max[k] - i.extent.min[k]).max(0.0)))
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
    /// The tokens its animations have besides their own (a unit's
    /// `animProps`: a Cannon Tower's `upgrade`, `second`).
    pub props: Vec<String>,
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
        Kind::Destructable if vars > 1 => vec![format!("{}{variation}.mdx", wc3_build::resource::stem(file))],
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
    let props = if kind == Kind::Unit { types.get(kind, &id, "animProps").map(props_of).unwrap_or_default() } else { Vec::new() };
    Some(ModelOf { kind, paths, replaceable, props })
}

/// `animProps`' tokens, in lower case, in order (the same set the same).
fn props_of(list: &str) -> Vec<String> {
    let mut props: Vec<String> = list.split(',').map(|p| p.trim_matches(|c: char| c.is_whitespace() || c == '"' || c == '_').to_ascii_lowercase()).filter(|p| !p.is_empty()).collect();
    props.sort();
    props.dedup();
    props
}

/// The animation of `m` a thing with `props` stands in: of those with
/// `Stand` in their name, the one with the most of `props` and the least
/// besides (`Stand Upgrade Second`; with none, not a sea turtle's `Stand
/// Swim`, first in its file), the first of them.
fn stand(m: &mdx_rs::Model, props: &[String]) -> Option<usize> {
    let fit = |name: &str| {
        let t = crate::sprites::tokens(name);
        let has = t.iter().filter(|w| props.contains(w)).count();
        t.iter().any(|w| w == "stand").then(|| (std::cmp::Reverse(has), t.len() - 1 - has))
    };
    m.sequences().iter().enumerate().filter_map(|(i, s)| Some((fit(&s.name.text())?, i))).min().map(|(_, i)| i)
}

/// A model by its path (lower case), the stand-in for its replaceable
/// texture, if its type gives one, and its animations' tokens: one file
/// is all of the Human's towers.
type ModelKey = (String, Option<(u32, String)>, Vec<String>);

/// A thing to draw: its type's model (path, and a replaceable texture's
/// stand-in), where and how it stands.
struct Place {
    kind: Kind,
    id: Rawcode,
    index: usize,
    paths: Vec<String>,
    replaceable: Option<(u32, String)>,
    props: Vec<String>,
    world: [f32; 3],
    on_ground: bool,
    /// A doodad or destructable without the "fixed height" flag (4): the
    /// game puts it on the ground, whatever z the file has (tried in it:
    /// on a hill, in a hollow under water, one z 300 over flat ground).
    on_terrain: bool,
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
    /// The gameplay constants and the game interface the map changes
    /// (`war3mapMisc.txt`, `war3mapSkin.txt`: `constants::BOOKS`), each
    /// its text; `None`: the game's (no file).
    pub books: [Option<String>; 2],
    /// The layout the map's `war3map.w3i` says (1.32's skins), for new
    /// files.
    pub layout: doo_rs::Layout,
    /// Whether the special doodads' pathing is laid (one put or gone since
    /// the map was opened, as World Editor does: `crate::pathing`).
    pub specials_laid: bool,
    /// What the files made of the pathing when `pathing` was last in step
    /// with them: what a brush painted is `pathing`'s difference from it
    /// (`pathing::Manual`).
    pub pathing_made: Option<wpm_rs::Pathing>,
    /// What's painted, as last in step: with what a painted cell has
    /// under a tree that says the same (`Manual::over`).
    pub paint: crate::pathing::Manual,
    /// The pathing kept on disk as its text: what it says is painted, for
    /// the session to lay over what it makes; or why that can't be (it's
    /// not written then).
    pub painted: Option<Result<wpm_rs::text::Paint, String>>,
    /// The ground tiles' pathing the project changes, by the tile's id:
    /// what it forbids (`wc3_server::tile_pathing`), in place of the table's.
    pub tile_pathing: wc3_server::tile_pathing::Rules,
}

/// `war3map.doo` through `game`; what couldn't be read into `notes`.
pub fn doodads(game: &Game, notes: &mut Vec<String>) -> Option<doo_rs::Doodads> {
    let layout = game.read("war3map.w3i").and_then(|(b, _)| doo_rs::Layout::from_w3i(&b));
    let (bytes, _) = game.read("war3map.doo")?;
    match layout.map_or_else(|| doo_rs::parse_doodads_any(&bytes), |l| doo_rs::parse_doodads(&bytes, l)) {
        Ok(d) => Some(d),
        Err(e) => {
            notes.push(format!("Can't read war3map.doo: {e}"));
            None
        }
    }
}

impl Files {
    /// The files through `game`, and what couldn't be read.
    pub fn read(game: &Game) -> (Files, Vec<String>) {
        // One kept as its text that doesn't read (the objects' said below).
        let mut notes: Vec<String> = ["war3map.w3i", "war3map.doo", "war3mapUnits.doo", "war3map.w3r", "war3map.w3c", "war3map.w3s"].iter().filter_map(|n| game.form_error(n)).collect();
        let layout = game.read("war3map.w3i").and_then(|(b, _)| doo_rs::Layout::from_w3i(&b));
        let doodads = doodads(game, &mut notes);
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
        // (Its text form is what's painted alone: the session makes the rest.)
        let mut painted = None;
        let form = game.form("war3map.wpm");
        if let Some((text, path)) = &form {
            painted = Some(wc3_server::pathing::read(&path.to_string_lossy(), &wc3_server::document::decode(text.clone())));
        }
        let pathing = form.is_none().then(|| game.read("war3map.wpm")).flatten().and_then(|(b, _)| match wpm_rs::parse(&b) {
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
            let Some((bytes, _)) = game.read(&name) else {
                notes.extend(game.form_error(&name));
                continue;
            };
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
        let books = crate::constants::BOOKS.map(|b| game.read(b.file()).map(|(b, _)| String::from_utf8_lossy(&b).into_owned()));
        let files = Files { doodads, units, regions, pathing, cameras, sounds, objects, strings, books, layout: layout.unwrap_or_default(), specials_laid: false, pathing_made: None, painted, paint: Default::default(), tile_pathing: Default::default() };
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
        self.platforms.clear();
        self.surfaces.clear();
        self.notes.clear();
        for m in &mut self.models {
            m.instances.clear();
        }
        let mut places = Vec::new();
        let mut unknown: HashMap<String, usize> = HashMap::new();
        let mut facings = crate::pathing::Facings::default();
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
            // A destructable has one scale: the game takes its x for all
            // three (tried in it: y and z change nothing).
            let scale = match kind {
                Kind::Doodad => doodad_scale(types, &id, p.scale),
                _ => [p.scale[0]; 3],
            };
            // A destructable faces as the game has it face, whatever its
            // file says.
            let angle = if kind == Kind::Doodad { p.angle } else { facings.at(game, types, &id, p.angle) };
            places.push(Place {
                kind,
                id: p.id,
                index,
                paths,
                replaceable: found.replaceable,
                props: found.props,
                world: [p.x, p.y, p.z],
                on_ground: false,
                on_terrain: d.flags & FIXED_Z == 0,
                angle,
                scale,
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
                    props: Vec::new(),
                    world: [p.x, p.y, p.z],
                    on_ground: true,
                    on_terrain: false,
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
                    props: Vec::new(),
                    world: [p.x, p.y, p.z],
                    on_ground: true,
                    on_terrain: false,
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
                props: found.props,
                world: [p.x, p.y, p.z],
                on_ground: true,
                on_terrain: false,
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
            let key = (place.paths[0].to_ascii_lowercase(), place.replaceable.clone(), place.props.clone());
            let model = match self.model_of.get(&key) {
                Some(m) => *m,
                None => {
                    let found = place.paths.iter().find_map(|p| read_model(game, p));
                    let m = found.map(|(path, bytes)| {
                        let m = load_model(&path, &bytes, place.replaceable.as_ref(), &place.props, game, &mut self.textures, &mut self.texture_of);
                        self.models.push(m);
                        self.models.len() - 1
                    });
                    self.model_of.insert(key, m);
                    m
                }
            };
            let model = model.unwrap_or_else(|| {
                if !missing.contains(&place.paths[0]) {
                    missing.push(place.paths[0].clone());
                }
                // Nothing drawn, but there: its click helper.
                *self.nothing.get_or_insert_with(|| {
                    self.models.push(Model::default());
                    self.models.len() - 1
                })
            });
            let [x, y] = [(place.world[0] - draw.offset[0]) / 128.0, (place.world[1] - draw.offset[1]) / 128.0];
            let z = if place.on_ground {
                self.standing_at(draw, x, y)
            } else if place.on_terrain {
                // The ground's, under the water.
                terrain_at(draw, x, y)
            } else {
                place.world[2] / 128.0
            };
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
            // Its own place in its animation's loop: those beside each other
            // far apart in it (the golden ratio's).
            let phase = (place.index as f64 * 0.618_033_988_75).fract() as f32;
            let s = place.scale.map(|v| v / 128.0);
            let [about_y, about_x] = tilt(types, draw, place.kind, &place.id.to_string(), [x, y], place.angle);
            m.instances.extend([x, y, z, place.angle, s[0], s[1], s[2], place.tint[0], place.tint[1], place.tint[2], team[0], team[1], team[2], kind, place.index as f32, 0.0, about_y, about_x, phase, 0.0]);
            // World Editor's for the types that say so; here for all with
            // nothing seen too (a light, an effect, a clear texture).
            let wants = !shows(m, &self.textures) || types.number(place.kind, &place.id.to_string(), "useClickHelper").is_some_and(|v| v != 0.0);
            // Ours too: what lies flat (a carpet), lost on the floor.
            let flat = (!wants).then(|| flat(m, place.scale)).flatten();
            // (The game's list has no doodads, whatever their `walkable`:
            // Diablo III beta's 164 are its destructables alone.)
            if matches!(place.kind, Kind::Destructable | Kind::Doodad) && types.number(place.kind, &place.id.to_string(), "walkable").is_some_and(|v| v != 0.0) {
                if place.kind == Kind::Destructable {
                    self.platforms.push((model, instance));
                }
                self.surfaces.push((model, instance, place.index as u32));
            }
            let cube = if wants || flat.is_some() { self.helper_model(game) } else { None };
            let helper = cube.map(|cube| {
                let m = &mut self.models[cube];
                // As big as its thing, never smaller than World Editor's
                // of one not scaled; a flat one's a quarter as wide as it.
                let own = (m.max[0] - m.min[0]) * self.helper_scale;
                let size = match flat {
                    Some(width) if own > 0.0 => [self.helper_scale * (width / 4.0 / own).max(1.0) / 128.0; 3],
                    _ => place.scale.map(|v| self.helper_scale * v.abs().max(1.0) / 128.0),
                };
                m.instances.extend([x, y, z, place.angle, size[0], size[1], size[2], 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, kind + HELPER_KIND, place.index as f32, 0.0, about_y, about_x, 0.0, 0.0]);
                m.instances.len() / INSTANCE - 1
            });
            self.things.push(Thing { kind: place.kind, id: place.id, index: place.index, player: place.player, world: place.world, model, instance, helper });
        }
        for s in std::mem::take(&mut self.specials) {
            let id = s.id.to_string();
            let replaceable = s.texture.clone().map(|t| (CLIFF_TEXTURE, t));
            let Some(ModelOf { paths: Some(paths), .. }) = model_of(types, s.id, s.variation, false) else { continue };
            // A model of its own: lifted by the ground under it.
            let mut around = std::hash::DefaultHasher::new();
            let reach = 8;
            let (cx, cy) = (s.at[0] as i64, s.at[1] as i64);
            for j in (cy - reach).max(0)..(cy + reach).min(draw.height as i64) {
                for i in (cx - reach).max(0)..(cx + reach).min(draw.width as i64) {
                    std::hash::Hash::hash(&draw.ground[(j * draw.width as i64 + i) as usize].to_bits(), &mut around);
                }
            }
            let key = (format!("{}?{},{},{:x}", paths[0].to_ascii_lowercase(), s.at[0], s.at[1], std::hash::Hasher::finish(&around)), replaceable.clone(), Vec::new());
            let model = match self.model_of.get(&key) {
                Some(m) => *m,
                None => {
                    let m = paths.iter().find_map(|p| read_model(game, p)).map(|(path, bytes)| {
                        let mut m = load_model(&path, &bytes, replaceable.as_ref(), &[], game, &mut self.textures, &mut self.texture_of);
                        crate::specials::lift(&mut m, draw, s.at);
                        self.models.push(m);
                        self.models.len() - 1
                    });
                    self.model_of.insert(key, m);
                    m
                }
            };
            let Some(model) = model else {
                if !missing.contains(&paths[0]) {
                    missing.push(paths[0].clone());
                }
                continue;
            };
            // Not a thing: nothing picks it.
            let kind = PLACED_CODES.iter().position(|k| *k == Kind::Doodad).unwrap_or(0) as f32;
            let c = |k: &str| types.number(Kind::Doodad, &id, k).unwrap_or(255.0) / 255.0;
            let u = 1.0 / 128.0;
            self.models[model].instances.extend([s.at[0], s.at[1], s.base, 270f32.to_radians(), u, u, u, c("vertR01"), c("vertG01"), c("vertB01"), 1.0, 1.0, 1.0, kind, u32::MAX as f32, 0.0, 0.0, 0.0, 0.0, 0.0]);
        }
        self.reaches();
        if !missing.is_empty() {
            self.notes.push(format!("Models not in the game's files or the roots: {}", missing.join(", ")));
        }
    }

    /// The things on the ground of `rects` (corners) stood on it again, the
    /// ground of `draw` alone having changed there: what [`place`](Self::place)
    /// would, for less. Gives the instances it moved.
    pub fn settle(&mut self, types: &Types, draw: &Draw, files: &Files, rects: &[crate::terrain::Rect]) -> Vec<Moved> {
        // (A slope is read a quarter of a cell round.)
        let near = |x: f32, y: f32| rects.iter().any(|r| x > r.x0 as f32 - 1.0 && y > r.y0 as f32 - 1.0 && x < r.x1 as f32 && y < r.y1 as f32);
        let platforms: std::collections::HashSet<(usize, usize)> = self.platforms.iter().copied().collect();
        let mut out = Vec::new();
        // A platform moved: any unit may stand on it.
        let mut all_units = false;
        let mut things = std::mem::take(&mut self.things);
        for t in &mut things {
            let [x, y] = [(t.world[0] - draw.offset[0]) / 128.0, (t.world[1] - draw.offset[1]) / 128.0];
            let on_ground = matches!(t.kind, Kind::Unit | Kind::Item);
            if !near(x, y) && !(on_ground && all_units) {
                continue;
            }
            let doodad = if on_ground { None } else { files.doodads.as_ref().and_then(|d| d.doodads.get(t.index)) };
            if let Some(d) = doodad {
                t.world[2] = d.placement.z;
            }
            let z = match doodad {
                Some(d) if d.flags & FIXED_Z != 0 => t.world[2] / 128.0,
                Some(_) => terrain_at(draw, x, y),
                None => self.standing_at(draw, x, y),
            };
            let at = t.instance * INSTANCE;
            let own = &self.models[t.model].instances[at..at + INSTANCE];
            let [about_y, about_x] = tilt(types, draw, t.kind, &t.id.to_string(), [x, y], own[3]);
            if [own[2], own[16], own[17]] == [z, about_y, about_x] {
                continue;
            }
            all_units |= platforms.contains(&(t.model, t.instance));
            let helper = t.helper.and_then(|i| Some((self.helper.flatten()?, i)));
            for (model, instance) in std::iter::once((t.model, t.instance)).chain(helper) {
                let own = &mut self.models[model].instances[instance * INSTANCE..];
                (own[2], own[16], own[17]) = (z, about_y, about_x);
                out.push(Moved { model: model as u32, instance: instance as u32, to: [z, about_y, about_x] });
            }
        }
        self.things = things;
        out
    }

    /// The model of the first of `paths` there is, read now if it wasn't
    /// (`replaceable`, `props`: as [`ModelOf`]'s).
    pub fn model_at(&mut self, game: &Game, paths: Vec<String>, replaceable: Option<(u32, String)>, props: Vec<String>) -> Option<usize> {
        let key = (paths[0].to_ascii_lowercase(), replaceable, props);
        if let Some(m) = self.model_of.get(&key) {
            return *m;
        }
        let m = paths.iter().find_map(|p| read_model(game, p)).map(|(path, bytes)| {
            let m = load_model(&path, &bytes, key.1.as_ref(), &key.2, game, &mut self.textures, &mut self.texture_of);
            self.models.push(m);
            self.models.len() - 1
        });
        self.model_of.insert(key, m);
        self.reaches();
        m
    }

    /// What the Place tool's type `id` (of `kind`: doodad, destructable,
    /// unit, item) looks like under the mouse: its model (read now if it
    /// isn't yet) and an instance of it at (0, 0, 0) facing `angle`, as big
    /// and tinted as one placed, in `player`'s colour, picked (drawn
    /// lit); `None` when the game's files haven't its model.
    pub fn ghost(&mut self, game: &Game, types: &Types, kind: u8, id: &str, variation: u32, player: u32, angle: f32) -> Option<(usize, [f32; INSTANCE])> {
        let code = Rawcode::parse(id)?;
        let mut found = model_of(types, code, variation, kind >= 2)?;
        if kind < 2 && crate::specials::is(types, id) {
            found.replaceable = self.cliff_texture.clone().map(|t| (CLIFF_TEXTURE, t));
        }
        let paths = found.paths?;
        let model = self.model_at(game, paths, found.replaceable, found.props)?;
        let k = found.kind;
        let scale = match k {
            Kind::Doodad => doodad_scale(types, id, [1.0; 3]),
            Kind::Unit => [types.number(k, id, "modelScale").unwrap_or(1.0); 3],
            Kind::Item => [types.number(k, id, "scale").unwrap_or(1.0); 3],
            _ => [1.0; 3],
        };
        let c = |key: &str| types.number(k, id, key).unwrap_or(255.0) / 255.0;
        let tint = match k {
            Kind::Doodad => [c("vertR01"), c("vertG01"), c("vertB01")],
            Kind::Destructable => [c("colorR"), c("colorG"), c("colorB")],
            Kind::Unit => [c("red"), c("green"), c("blue")],
            _ => [1.0; 3],
        };
        let team = if k == Kind::Unit {
            *self.colors.entry(player).or_insert_with(|| {
                crate::textures::average(game, &format!("ReplaceableTextures\\TeamColor\\TeamColor{player:02}.blp")).map_or([0.5; 3], |c| c.map(|v| v as f32 / 255.0))
            })
        } else {
            [1.0; 3]
        };
        let code = PLACED_CODES.iter().position(|c| *c == k).unwrap_or(0) as f32;
        let s = scale.map(|v| v / 128.0);
        Some((model, [0.0, 0.0, 0.0, angle, s[0], s[1], s[2], tint[0], tint[1], tint[2], team[0], team[1], team[2], code, u32::MAX as f32, 1.0, 0.0, 0.0, 0.0, 0.0]))
    }

    /// The longer side of the model of doodad or destructable `id`, not
    /// scaled ([`model_size`]); 0 without one.
    pub fn across(&mut self, game: &Game, types: &Types, id: &str) -> f32 {
        let Some(code) = Rawcode::parse(id) else { return 0.0 };
        *self.across.entry(code).or_insert_with(|| {
            let paths = model_of(types, code, 0, false).and_then(|m| m.paths).unwrap_or_default();
            let read = paths.iter().find_map(|p| read_model(game, p));
            read.map_or(0.0, |(_, b)| model_size(&b).into_iter().fold(0.0, f32::max))
        })
    }

    /// The click helpers' model, read the first time (none: the game's
    /// files haven't it).
    fn helper_model(&mut self, game: &Game) -> Option<usize> {
        if let Some(known) = self.helper {
            return known;
        }
        let found = helper_art(game).and_then(|h| {
            let (path, bytes) = read_model(game, &h.model)?;
            let mut m = load_model(&path, &bytes, None, &[], game, &mut self.textures, &mut self.texture_of);
            // Seen through, and as bright in the dark.
            for l in m.geosets.iter_mut().flat_map(|g| &mut g.layers) {
                (l.filter_mode, l.shading, l.alpha) = (2, l.shading | 1, h.alpha);
            }
            self.helper_scale = h.scale;
            self.models.push(m);
            Some(self.models.len() - 1)
        });
        self.helper = Some(found);
        found
    }

    /// The reach of the models that haven't it yet.
    fn reaches(&mut self) {
        for m in &self.models[self.reach.len()..] {
            self.reach.push(Reach::of(m));
        }
    }

    /// How high a unit or an item stands at `(x, y)` (cells, layers): on the
    /// ground, or on what's walked on over it. As the game has it
    /// (`Ground_HeightOver`, +0x0126f0): down a vertical segment from 2560 to
    /// -2560 the highest of every walkable model, whichever the side and
    /// though nothing of it is seen (an invisible platform), when it's over
    /// the ground.
    pub fn standing_at(&mut self, draw: &Draw, x: f32, y: f32) -> f32 {
        self.reaches();
        let top = 2560.0 / 128.0;
        let ground = ground_at(draw, x, y);
        match self.platform_hit([x, y, top], [0.0, 0.0, -1.0]) {
            Some(t) if t <= 2.0 * top => ground.max(top - t),
            _ => ground,
        }
    }

    /// Where along the ray it first meets what's walked on.
    pub fn platform_hit(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        let pose = Pose { still: true, right: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], forward: [0.0, 1.0, 0.0], ..Default::default() };
        let met = self.platforms.iter().filter_map(|&(model, instance)| {
            let (m, reach) = (&self.models[model], self.reach.get(model)?);
            let ray = Ray::into(origin, dir, m, instance);
            ray.within(reach.all)?;
            triangles_hit(m, None, Posed::at(m, reach, instance, &pose).as_ref(), &ray)
        });
        met.min_by(f32::total_cmp)
    }

    /// Where along the ray it first meets what a doodad is laid on: what's
    /// walked on (`walkable`: stairs, a bridge, a dais; a destructable or a
    /// doodad, the map maker's word for it: no rule of the game's), where
    /// it's seen; not those of `without` (indices in `war3map.doo`).
    pub fn surface_hit(&self, origin: [f32; 3], dir: [f32; 3], without: &[u32]) -> Option<f32> {
        let pose = Pose { still: true, right: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], forward: [0.0, 1.0, 0.0], ..Default::default() };
        let met = self.surfaces.iter().filter(|s| !without.contains(&s.2)).filter_map(|&(model, instance, _)| {
            let (m, reach) = (&self.models[model], self.reach.get(model)?);
            let ray = Ray::into(origin, dir, m, instance);
            ray.within(reach.all)?;
            triangles_hit(m, Some(&self.textures), Posed::at(m, reach, instance, &pose).as_ref(), &ray)
        });
        met.min_by(f32::total_cmp)
    }

    /// What the ray from `origin` along `dir` (cells, layers) picks first:
    /// [`hits`](Self::hits)' first.
    pub fn pick(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<&Thing> {
        self.hits(origin, dir, &Pose::default(), true).into_iter().next()
    }

    /// All the ray meets, in the order clicks pick them: the nearest, but
    /// before it the smaller ones within it (a big thing's helper hides
    /// nothing inside it) that no surface hides. A thing is met by its
    /// model's triangles (a wall's arch doesn't hide what's seen through
    /// it, nor a unit what's beside it), by its box when it has none and no
    /// helper; only where something is seen (the side drawn, the texture not
    /// clear there: a glow's square isn't all of it); with `helpers`
    /// (shown) by its click helper too. What moves is met as it's drawn at
    /// `pose`.
    pub fn hits(&self, origin: [f32; 3], dir: [f32; 3], pose: &Pose, helpers: bool) -> Vec<&Thing> {
        struct Hit<'a> {
            near: f32,
            far: f32,
            /// Its box's, in cells.
            volume: f32,
            /// Met by its triangles, not a box.
            surface: bool,
            thing: &'a Thing,
        }
        let mut met: Vec<Hit> = Vec::new();
        for thing in &self.things {
            let m = &self.models[thing.model];
            if has_mesh(m) || (thing.helper.is_none() && m.min != m.max) {
                let met_at = Ray::into(origin, dir, m, thing.instance);
                let reach = self.reach.get(thing.model);
                if met_at.within(reach.map_or([m.min, m.max], |r| r.all)).is_some() {
                    let posed = reach.and_then(|r| Posed::at(m, r, thing.instance, pose));
                    let surface = has_mesh(m);
                    let at = if surface {
                        // The ray's parameter is the same in the model's space.
                        triangles_hit(m, Some(&self.textures), posed.as_ref(), &met_at).map(|at| (at, at))
                    } else {
                        met_at.within(posed.as_ref().map_or([m.min, m.max], |p| p.bounds))
                    };
                    if let Some((near, far)) = at {
                        met.push(Hit { near, far, volume: met_at.volume(m), surface, thing });
                    }
                }
            }
            if let (true, Some(i), Some(Some(cube))) = (helpers, thing.helper, self.helper) {
                let m = &self.models[cube];
                let ray = Ray::into(origin, dir, m, i);
                if let Some((near, far)) = ray.within([m.min, m.max]) {
                    met.push(Hit { near, far, volume: ray.volume(m), surface: false, thing });
                }
            }
        }
        met.sort_by(|a, b| a.near.total_cmp(&b.near));
        let mut out: Vec<&Thing> = Vec::new();
        while let Some(first) = met.first() {
            // Nothing behind a surface before it.
            let seen = met.iter().filter(|h| h.surface).map(|h| h.near).next().unwrap_or(f32::INFINITY);
            let far = first.far.min(seen);
            let next = (0..met.len()).filter(|&i| met[i].near <= far).min_by(|&a, &b| met[a].volume.total_cmp(&met[b].volume)).unwrap_or(0);
            let thing = met.remove(next).thing;
            if !out.iter().any(|t| std::ptr::eq(*t, thing)) {
                out.push(thing);
            }
        }
        out
    }
}

/// How the page draws what's animated: the time (seconds), or still at the
/// first frame; the camera's right, up and forward, for billboards.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub time: f32,
    pub still: bool,
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
}

type Bounds = [[f32; 3]; 2];
const NOWHERE: Bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

fn widen(b: &mut Bounds, p: [f32; 3]) {
    for k in 0..3 {
        b[0][k] = b[0][k].min(p[k]);
        b[1][k] = b[1][k].max(p[k]);
    }
}

fn corners(b: Bounds) -> impl Iterator<Item = [f32; 3]> {
    (0..8).map(move |c| [b[c & 1][0], b[c >> 1 & 1][1], b[c >> 2 & 1][2]])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Three rows of four, a point taken by them.
type Rows = [[f32; 4]; 3];

fn moved(m: &Rows, p: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3])
}

/// A bone at a frame (`mdx_rs::view::anim::BONE`): its matrix, how it's
/// turned to the camera (0 it isn't) and where it's anchored.
fn bone(a: &crate::anim::Baked, frame: usize, b: usize) -> (Rows, usize, [f32; 3]) {
    let v = &a.matrices[frame * row(a) + b * crate::anim::BONE..][..crate::anim::BONE];
    ([[v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]], [v[8], v[9], v[10], v[11]]], v[12].round() as usize, [v[13], v[14], v[15]])
}

/// Floats a frame.
fn row(a: &crate::anim::Baked) -> usize {
    a.bones as usize * crate::anim::BONE + a.geosets as usize * 4 + a.texanims as usize * 8
}

/// Where a model is through its whole animation, and the box of each
/// bone's vertices before it moves them.
#[derive(Debug, Clone)]
struct Reach {
    all: Bounds,
    bones: Vec<Bounds>,
}

impl Reach {
    fn of(m: &Model) -> Reach {
        let Some(a) = m.anim.as_ref().filter(|a| a.bones > 0) else { return Reach { all: [m.min, m.max], bones: Vec::new() } };
        let mut bones = vec![NOWHERE; a.bones as usize];
        for g in &m.geosets {
            for (p, s) in g.positions.chunks_exact(3).zip(g.skin.chunks_exact(8)) {
                for k in 0..4 {
                    if s[4 + k] > 0
                        && let Some(b) = bones.get_mut(s[k] as usize)
                    {
                        widen(b, [p[0], p[1], p[2]]);
                    }
                }
            }
        }
        let mut all = NOWHERE;
        for (b, bounds) in bones.iter().enumerate().filter(|(_, b)| b[0][0] <= b[1][0]) {
            for frame in 0..a.frames as usize {
                let (matrix, facing, anchor) = bone(a, frame, b);
                for p in corners(*bounds) {
                    let p = moved(&matrix, p);
                    if facing == 0 {
                        widen(&mut all, p);
                    } else {
                        // Turned any way about its anchor.
                        let r = dot(p, p).sqrt();
                        widen(&mut all, anchor.map(|v| v - r));
                        widen(&mut all, anchor.map(|v| v + r));
                    }
                }
            }
        }
        Reach { all: if all[0][0] <= all[1][0] { all } else { [m.min, m.max] }, bones }
    }
}

/// An animated model as the page's shader (`objects.js`) draws an instance
/// of it at a moment: each bone's matrix, between its two frames.
struct Posed<'a> {
    anim: &'a crate::anim::Baked,
    frame: usize,
    next: usize,
    t: f32,
    bones: Vec<Rows>,
    /// The box of it all now.
    bounds: Bounds,
}

impl<'a> Posed<'a> {
    fn at(m: &'a Model, reach: &Reach, instance: usize, pose: &Pose) -> Option<Posed<'a>> {
        let anim = m.anim.as_ref()?;
        let i = &m.instances[instance * INSTANCE..][..INSTANCE];
        let n = (anim.frames as i64).max(1);
        let at = pose.time * anim.fps + i[18] * n as f32;
        let (frame, next, t) = if pose.still {
            (0, 0, 0.0)
        } else {
            let f = (at.floor() as i64).rem_euclid(n);
            (f as usize, ((f + 1) % n) as usize, at - at.floor())
        };
        let turn = turn(i[3], i[16], i[17]);
        // Into the thing's own space: the turn's transpose.
        let unturn = |v: [f32; 3]| [0, 1, 2].map(|k| turn[0][k] * v[0] + turn[1][k] * v[1] + turn[2][k] * v[2]);
        let (toward, right, up) = (unturn(pose.forward.map(|v| -v)), unturn(pose.right), unturn(pose.up));
        let one = |frame: usize, b: usize| -> Rows {
            let (matrix, kind, anchor) = bone(anim, frame, b);
            if kind == 0 {
                return matrix;
            }
            let axes = facing(kind, toward, right, up);
            let mut out = [[0.0; 4]; 3];
            for (r, out) in out.iter_mut().enumerate() {
                for (c, v) in out.iter_mut().enumerate() {
                    *v = (0..3).map(|k| axes[k][r] * matrix[k][c]).sum();
                }
                out[3] += anchor[r];
            }
            out
        };
        let mut bounds = NOWHERE;
        let bones = (0..anim.bones as usize)
            .map(|b| {
                let (from, to) = (one(frame, b), one(next, b));
                let mut rows = from;
                for r in 0..3 {
                    for c in 0..4 {
                        rows[r][c] += (to[r][c] - from[r][c]) * t;
                    }
                }
                if let Some(b) = reach.bones.get(b).filter(|b| b[0][0] <= b[1][0]) {
                    corners(*b).for_each(|p| widen(&mut bounds, moved(&rows, p)));
                }
                rows
            })
            .collect();
        let bounds = if bounds[0][0] <= bounds[1][0] { bounds } else { [m.min, m.max] };
        Some(Posed { anim, frame, next, t, bones, bounds })
    }

    /// The geoset isn't drawn now (its alpha).
    fn hidden(&self, g: &Geoset) -> bool {
        self.alpha(g) <= 0.001
    }

    /// A texture animation's two texels now: its move, turn; its scale, how
    /// faded the layer is.
    fn texture(&self, index: i32) -> Option<[f32; 8]> {
        let index = u32::try_from(index).ok().filter(|i| *i < self.anim.texanims)?;
        let at = |frame: usize, k: usize| self.anim.matrices[frame * row(self.anim) + self.anim.bones as usize * crate::anim::BONE + (self.anim.geosets as usize + index as usize * 2) * 4 + k];
        Some([0, 1, 2, 3, 4, 5, 6, 7].map(|k| at(self.frame, k) + (at(self.next, k) - at(self.frame, k)) * self.t))
    }

    /// The geoset's alpha now.
    fn alpha(&self, g: &Geoset) -> f32 {
        let alpha = |frame: usize| {
            let at = frame * row(self.anim) + self.anim.bones as usize * crate::anim::BONE + g.index as usize * 4 + 3;
            if g.index < self.anim.geosets { self.anim.matrices[at] } else { 1.0 }
        };
        alpha(self.frame) + (alpha(self.next) - alpha(self.frame)) * self.t
    }

    /// The geoset's vertices now; none when no bone moves them.
    fn positions(&self, g: &Geoset) -> Option<Vec<f32>> {
        if self.bones.is_empty() || g.skin.len() < g.positions.len() / 3 * 8 {
            return None;
        }
        let mut out = Vec::with_capacity(g.positions.len());
        for (p, s) in g.positions.chunks_exact(3).zip(g.skin.chunks_exact(8)) {
            let mut sum = [0.0; 3];
            for k in 0..4 {
                if s[4 + k] > 0
                    && let Some(b) = self.bones.get(s[k] as usize)
                {
                    let at = moved(b, [p[0], p[1], p[2]]);
                    (0..3).for_each(|c| sum[c] += at[c] * s[4 + k] as f32 / 255.0);
                }
            }
            out.extend(sum);
        }
        Some(out)
    }
}

/// A billboard's axes in its thing's space, as the shader's `facing`: its x
/// to the camera, y to its right, z up; or about its x, y or z alone (2, 3,
/// 4).
pub(crate) fn facing(kind: usize, toward: [f32; 3], right: [f32; 3], up: [f32; 3]) -> [[f32; 3]; 3] {
    let norm = |v: [f32; 3]| {
        let l = dot(v, v).sqrt();
        if l > 0.0 { v.map(|c| c / l) } else { v }
    };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    match kind {
        2 => {
            let y = norm([0.0, right[1], right[2]]);
            [[1.0, 0.0, 0.0], y, cross([1.0, 0.0, 0.0], y)]
        }
        3 => {
            let x = norm([toward[0] + 1e-5, 0.0, toward[2]]);
            [x, [0.0, 1.0, 0.0], cross(x, [0.0, 1.0, 0.0])]
        }
        4 => {
            let x = norm([toward[0] + 1e-5, toward[1], 0.0]);
            [x, cross([0.0, 0.0, 1.0], x), [0.0, 0.0, 1.0]]
        }
        _ => [toward, right, up],
    }
}

/// Does the model have a triangle to draw (and click)?
fn has_mesh(m: &Model) -> bool {
    m.geosets.iter().any(|g| !g.indices.is_empty())
}

/// How wide (its smaller side, the game's units) a thing that lies flat is:
/// one not thicker than 8.
fn flat(m: &Model, scale: [f32; 3]) -> Option<f32> {
    let size: [f32; 3] = std::array::from_fn(|k| (m.max[k] - m.min[k]) * scale[k].abs());
    (has_mesh(m) && size[2] <= 8.0).then(|| size[0].min(size[1]))
}

/// Is anything of its mesh seen: a texel of a layer at least?
fn shows(m: &Model, textures: &[Texture]) -> bool {
    m.geosets.iter().filter(|g| !g.indices.is_empty()).any(|g| {
        g.layers.is_empty()
            || g.layers.iter().any(|l| match usize::try_from(l.texture).ok().and_then(|i| textures.get(i)) {
                Some(t) if !t.rgba.is_empty() => t.rgba.chunks_exact(4).any(|p| texel_seen(l, p, l.alpha)),
                _ => l.texture != texture::NONE,
            })
    })
}

/// Is a texel seen as the layer blends it (the page's `blend`, its cutout)
/// at `alpha` of its own?
fn texel_seen(l: &Layer, p: &[u8], alpha: f32) -> bool {
    /// The least that's seen.
    const LEAST: f32 = 0.1;
    let [r, g, b, a] = [p[0], p[1], p[2], p[3]].map(|v| v as f32 / 255.0);
    let a = a * alpha;
    match l.filter_mode {
        0 => true,
        1 => a >= 0.75,
        2 => a >= LEAST,
        3 | 4 => a * r.max(g).max(b) >= LEAST,
        5 => r.min(g).min(b) <= 1.0 - LEAST,
        _ => [r, g, b].iter().any(|v| (v * 2.0 - 1.0).abs() >= LEAST),
    }
}

/// A ray in a model's space: moved, scaled back and turned back as its
/// instance is (turned, then scaled along the map's axes: the game's).
struct Ray {
    origin: [f32; 3],
    dir: [f32; 3],
    scale: [f32; 3],
}

impl Ray {
    fn into(origin: [f32; 3], dir: [f32; 3], m: &Model, instance: usize) -> Ray {
        let i = &m.instances[instance * INSTANCE..][..INSTANCE];
        let turn = turn(i[3], i[16], i[17]);
        let back = |v: [f32; 3]| -> [f32; 3] {
            let v = [v[0] / i[4], v[1] / i[5], v[2] / i[6]];
            // The turn's transpose: its inverse.
            [0, 1, 2].map(|k| turn[0][k] * v[0] + turn[1][k] * v[1] + turn[2][k] * v[2])
        };
        Ray { origin: back([origin[0] - i[0], origin[1] - i[1], origin[2] - i[2]]), dir: back(dir), scale: [i[4], i[5], i[6]] }
    }

    /// Where along the ray it's in the box (least, most), from 0 on.
    fn within(&self, [min, max]: [[f32; 3]; 2]) -> Option<(f32, f32)> {
        let (mut near, mut far) = (0f32, f32::INFINITY);
        for k in 0..3 {
            let (o, d) = (self.origin[k], self.dir[k]);
            if d.abs() < 1e-9 {
                if o < min[k] || o > max[k] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((min[k] - o) / d, (max[k] - o) / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (far >= near).then_some((near, far))
    }

    fn volume(&self, m: &Model) -> f32 {
        (0..3).map(|k| ((m.max[k] - m.min[k]) * self.scale[k]).abs()).product()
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
/// `maxPitch` and `maxRoll`: a value below 0 is a fixed turn (maps lay a
/// wall down as a floor with `maxRoll=-180.64`: 3π/2 more 28 turns); above
/// 0 the most it leans with the ground, the ground's slope 32 units before
/// and behind it (beside it for the roll). A doodad's and a destructable's
/// are in radians (the tables' 10 limits nothing), a unit's in degrees, and
/// a unit with no `elevPts` doesn't lean: tried in 1.26a on a slope of 45°.
fn tilt(types: &Types, draw: &Draw, kind: Kind, id: &str, [x, y]: [f32; 2], angle: f32) -> [f32; 2] {
    let unit = kind == Kind::Unit;
    let leans = !unit || types.number(kind, id, "elevPts").is_some_and(|n| n > 0.0);
    let max = |key: &str| match types.number(kind, id, key).unwrap_or(0.0) {
        m if m > 0.0 && !leans => 0.0,
        m if unit => m.to_radians(),
        m => m,
    };
    let (max_pitch, max_roll) = (max("maxPitch"), max("maxRoll"));
    let (s, c) = angle.sin_cos();
    // The ground's slope along (dx, dy), 32 units each way.
    let slope = |dx: f32, dy: f32| {
        let r = 32.0 / 128.0;
        let (h1, h2) = (terrain_at(draw, x - r * dx, y - r * dy), terrain_at(draw, x + r * dx, y + r * dy));
        ((h2 - h1) * 128.0).atan2(64.0)
    };
    let lean = |max: f32, dx: f32, dy: f32| slope(dx, dy).clamp(-max, max);
    let pitch = if max_pitch < 0.0 { max_pitch } else if max_pitch > 0.0 { lean(max_pitch, c, s) } else { 0.0 };
    let roll = if max_roll < 0.0 { -max_roll } else if max_roll > 0.0 { lean(max_roll, -s, c) } else { 0.0 };
    [-pitch, roll]
}

/// Is the layer seen at `uv` of the geoset now: its texture moved and faded as
/// the shader does.
fn layer_seen(l: &Layer, textures: &[Texture], posed: Option<&Posed>, g: &Geoset, uv: [f32; 2]) -> bool {
    let Ok(i) = usize::try_from(l.texture) else { return l.texture != texture::NONE };
    let Some(t) = textures.get(i).filter(|t| t.width > 0 && t.rgba.len() >= (t.width * t.height * 4) as usize) else { return true };
    let (mut uv, mut alpha) = (uv, l.alpha);
    if let Some(p) = posed {
        alpha *= p.alpha(g);
        if let Some([tx, ty, turn, _, sx, sy, fade, _]) = p.texture(l.texture_animation) {
            let q = [uv[0] * sx, uv[1] * sy];
            let (s, c) = turn.sin_cos();
            uv = [q[0] * c - q[1] * s + tx, q[0] * s + q[1] * c + ty];
            alpha *= 1.0 - fade;
        }
    }
    let at = |v: f32, n: u32| ((v.rem_euclid(1.0) * n as f32) as usize).min(n as usize - 1);
    let k = (at(uv[1], t.height) * t.width as usize + at(uv[0], t.width)) * 4;
    texel_seen(l, &t.rgba[k..k + 4], alpha)
}

/// Where along the ray (`o + t·d`, the model's space) it first meets a
/// triangle of the model's geosets (as `posed`, if it moves), if it does:
/// where a layer's seen: from the side it's drawn on (one-sided but with
/// 0x10), so what's seen from inside a pillar is picked, not its walls that
/// aren't there; where its texture isn't clear. Without `textures`: any
/// triangle that isn't `unselectable`, from either side, as the game's own
/// rays (+0x50b790, +0x7b75a0).
fn triangles_hit(m: &Model, textures: Option<&[Texture]>, posed: Option<&Posed>, ray: &Ray) -> Option<f32> {
    let (o, d) = (ray.origin, ray.dir);
    // A mirrored thing's front is its triangles' other side.
    let front = ray.scale.iter().map(|s| s.signum()).product::<f32>();
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut best: Option<f32> = None;
    for g in &m.geosets {
        if posed.is_some_and(|p| p.hidden(g)) || (textures.is_none() && g.unselectable) {
            continue;
        }
        let moved = posed.and_then(|p| p.positions(g));
        let positions = moved.as_ref().unwrap_or(&g.positions);
        let p = |i: u16| {
            let k = i as usize * 3;
            [positions[k], positions[k + 1], positions[k + 2]]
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
            let uv = || {
                let at = |i: u16, k: usize| g.uvs.get(i as usize * 2 + k).copied().unwrap_or(0.0);
                [0, 1].map(|k| at(tri[0], k) * (1.0 - u - v) + at(tri[1], k) * u + at(tri[2], k) * v)
            };
            let seen = || textures.is_none_or(|textures| g.layers.is_empty() || g.layers.iter().any(|l| (l.shading & 0x10 != 0 || det * front > 0.0) && layer_seen(l, textures, posed, g, uv())));
            if t >= 0.0 && best.is_none_or(|b| t < b) && seen() {
                best = Some(t);
            }
        }
    }
    best
}

/// The kinds by their code in an instance.
pub const PLACED_CODES: [Kind; 4] = [Kind::Doodad, Kind::Destructable, Kind::Unit, Kind::Item];

/// The scales a doodad's file may give it: its type's `minScale` to
/// `maxScale` (the map's object data's), each way; none without them.
pub fn scale_limits(types: &Types, id: &str) -> (f32, f32) {
    let of = |key: &str| types.number(Kind::Doodad, id, key);
    (of("minScale").unwrap_or(0.0), of("maxScale").unwrap_or(f32::INFINITY))
}

/// A doodad's size as the game draws it: each way its file's scale kept
/// within [`scale_limits`], then times its type's `defScale` (tried in
/// 1.26a: a cauldron, 1 to 1.4, of 0.5, 1, 1.2, 2.4 and of its three ways
/// apart, custom ones of other limits; a destructable's isn't kept in its).
pub(crate) fn doodad_scale(types: &Types, id: &str, scale: [f32; 3]) -> [f32; 3] {
    let (low, high) = scale_limits(types, id);
    let own = types.number(Kind::Doodad, id, "defScale").unwrap_or(1.0);
    scale.map(|s| s.max(low).min(high) * own)
}

/// A doodad's scale once it's turned `by` radians: the game scales along the
/// map's axes, whatever it faces, so by an odd number of quarters its x and
/// y change places and it keeps its shape; by anything else no scale would
/// keep it, and it stays.
pub fn turned_scale([x, y, z]: [f32; 3], by: f32) -> [f32; 3] {
    let quarters = by / std::f32::consts::FRAC_PI_2;
    let odd = (quarters - quarters.round()).abs() < 1e-3 && quarters.round() as i32 % 2 != 0;
    if odd { [y, x, z] } else { [x, y, z] }
}

/// A doodad's flag: its z is its height (else the game puts it on the
/// ground).
pub const FIXED_Z: u8 = 4;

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
    props: &[String],
    game: &Game,
    textures: &mut Vec<Texture>,
    texture_of: &mut HashMap<String, usize>,
) -> Model {
    match mdx_rs::parse_file(bytes) {
        Ok(mut m) => {
            // (Alone in the model only where the first `Stand` isn't it.)
            let first = m.sequences().iter().position(|s| s.name.text().to_ascii_lowercase().starts_with("stand"));
            if let Some(i) = stand(&m, props).filter(|i| Some(*i) != first) {
                m = mdx_rs::view::only(&m, Some(i));
            }
            load_parsed(path, &m, replaceable.map(std::slice::from_ref).unwrap_or(&[]), game, textures, texture_of, 256, crate::anim::WORLD_EDITOR, None, &[])
        }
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
