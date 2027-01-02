//! The map an editor has open: its project's (`wc3.bni`), each file read
//! through the project's lookup (`game::Lookup`: the game's folders, then
//! the map's roots, the last that has it wins), as the build reads it.

use std::path::{Path, PathBuf};

use wc3_server::build::SHADOWS;
use wc3_server::game::{Game, Lookup};
use wc3_server::names::Names;
use wc3_server::project::{self, Project};

use crate::protocol::{CliffsMsg, ConstantMsg, GroundMsg, IconEntry, LightMsg, MapInfo, MapSettingsMsg, TileEntry, ObjectEntry, ObjectsMsg, PaletteEntry, PaletteMsg, PickedMsg, ServerMsg, StateMsg, ThingMsg, WaterMsg};
use crate::spread::Spread;
use crate::terrain::{self, Draw, Grounds};
use crate::tileset::Tileset;

/// The fog as the page has it: style, start, end, density, red, green,
/// blue, alpha; `None` off.
type Fog = Option<(i32, f32, f32, f32, [u8; 4])>;
/// See [`Session::look`].
type Look = ([u8; 4], char, Fog);

/// The cliffs and ramps of `terrain` (the map's, or a piece of it), their
/// models read once (`files`).
fn cliffs_of(game: &Game, files: &mut std::collections::HashMap<String, Option<Vec<u8>>>, terrain: &w3e_rs::Terrain, tileset: &Tileset) -> crate::cliffs::Cliffs {
    // A model or a texture as the game finds it (its kind by its name).
    let mut read = |path: &str| {
        files
            .entry(path.to_ascii_lowercase())
            .or_insert_with(|| match wc3_build::resource::Kind::of(path) {
                Some(kind) => game.find_resource(path, kind).map(|(_, b, _)| b),
                None => game.read(path).map(|(b, _)| b),
            })
            .clone()
    };
    crate::cliffs::Cliffs::with(&mut read, terrain, tileset)
}

/// The terrain as the page was last shown it, beside `Session::drawn`: by
/// what differs from it only that is shown again.
struct Shown {
    points: Vec<w3e_rs::Point>,
    /// How many special doodads there were.
    specials: usize,
    cliffs: crate::cliffs::Cliffs,
}

/// What the brush laid and the page wasn't shown yet ([`Session::lay`]).
#[derive(Default)]
struct Unshown {
    terrain: bool,
    pathing: bool,
    /// The doodads near it, each with the ground's height under it as last
    /// shown.
    near: std::collections::BTreeMap<usize, f32>,
    /// Why the brush laid nothing.
    message: String,
}

/// A project's map, open.
pub struct Session {
    /// What of the info the page has ([`look`](Self::look)).
    look_sent: Look,
    /// Where a `Save` puts the files none of the roots has (`SaveInto`):
    /// without one, it asks (`ServerMsg::Missing`).
    pub save_into: Option<PathBuf>,
    /// The files the last `Save` found in none of the roots.
    missing: std::cell::RefCell<Vec<String>>,
    /// What a `Save` that asked where wrote, said with what the
    /// `SaveInto` after it writes.
    saved_before: Vec<String>,
    pub project: Project,
    pub game: Game,
    pub terrain: w3e_rs::Terrain,
    pub info: Option<w3i_rs::Info>,
    /// The map's strings (`war3map.wts`), for its `TRIGSTR_`s.
    pub strings: Option<wts_rs::Document>,
    pub names: Names,
    pub tileset: Tileset,
    /// What's placed, once drawn ([`draw`](Self::draw)).
    pub objects: Option<crate::placed::Objects>,
    /// The terrain as drawn, and what's over it, once drawn.
    pub drawn: Option<Draw>,
    pub overlays: Option<crate::overlays::Overlays>,
    /// The changes made, undo and redo.
    pub edits: crate::edit::Edits,
    /// The terrain's ground textures for its list (the list, the
    /// textures' ids, their pictures).
    ground_cache: Option<(Vec<parser_rs::bin::Rawcode>, Grounds, Vec<crate::textures::GroundTexture>, crate::textures::Layers)>,
    /// Files read (the cliffs' models), by path in lower case.
    files: std::collections::HashMap<String, Option<Vec<u8>>>,
    /// What's placed, as its files have it (and the edits change it).
    pub placed: crate::placed::Files,
    /// The types of what's placed, once read.
    pub(crate) types: Option<crate::types::Types>,
    /// A region's drag: the region (`None` until a new one is made) and
    /// its bounds when it started.
    region_drag: Option<(Option<usize>, [f32; 4])>,
    /// The pieces with a text form open in VS Code: each one's path and
    /// the text last taken from it or given to it (what comes back the
    /// same is an echo).
    docs: std::collections::HashMap<&'static str, (String, String)>,
    /// Of `docs` those kept on disk as their text: the file each one's text
    /// reads as (none: it doesn't read), worked out once.
    doc_bytes: std::collections::HashMap<&'static str, Option<Vec<u8>>>,
    /// Each piece's bytes as the editor last read or wrote them, hashed:
    /// a change on disk is one that isn't the editor's.
    disk: std::collections::HashMap<&'static str, Option<u64>>,
    /// A terrain brush's stroke is going on (its end works out the
    /// overlays again).
    terrain_stroke: bool,
    /// What the brush laid since the page was last shown.
    unshown: Unshown,
    /// The terrain the page has.
    shown: Option<Shown>,
    /// Icons read, by path in lower case (`None`: not there).
    /// The map's assets as `game` has them (`assets`).
    assets: Vec<wc3_build::assets::Asset>,
    icon_cache: std::collections::HashMap<String, Option<crate::textures::Icon>>,
    /// The models and textures the page has (the ones after are new);
    /// `None` before it has any.
    sent: Option<(usize, usize)>,
    /// The map's own shadows (`war3map.shd`, a build has `keep=` it; else
    /// they're made: `made_shadows`), when it has them at the
    /// terrain's size.
    pub shadows: Option<shd_rs::Shadows>,
    /// The shadows as last made (opened, saved); `None` before.
    baked: Option<shd_rs::Shadows>,
    /// What was read with a problem, gone past.
    pub notes: Vec<String>,
    /// Whether the page has the object editor's field types' values
    /// (`ObjectEnums`), since it (re)loaded.
    enums_sent: bool,
    /// The things copied (`Copy`), as they were then, for `Paste`.
    clipboard: Vec<Copied>,
    /// The ground copied with them, and where its middle was (the game's units).
    block: Option<(crate::block::Block, (f32, f32))>,
    /// The groups of things (`groups.bni` beside `wc3.bni`).
    groups: Vec<crate::groups::Group>,
    /// The symmetry's areas (`symmetry.bni` beside `wc3.bni`).
    pub symmetry: Vec<crate::symmetry::Area>,
    /// `tiles.bni` as last read or written: what changed in it on disk.
    tiles_disk: wc3_server::tile_pathing::Rules,
    /// The brushes saved (`brushes.bni` beside `wc3.bni`).
    pub brushes: Vec<crate::brushes::Brush>,
    /// The gameplay constants' fields and the game's values, once asked.
    constants: [Option<crate::constants::Constants>; 2],
    /// Things shifted by numbers ([`group_shift`](Session::group_shift)): as they were at its first.
    group_shifted: Option<Vec<Was>>,
    /// A group's drag: where it started on the ground and how each thing
    /// stood then.
    group_drag: Option<([f32; 2], Vec<Was>)>,
    /// The drag's things' footprints, and the room among the others.
    group_room: Option<(Vec<Option<crate::pathing::Footprint>>, Option<crate::pathing::Room>)>,
    /// The room as it is now, kept while nothing of it changes (asked at
    /// every move of the mouse).
    place_room: Option<crate::pathing::Room>,
    /// The stroke that places things, while the button is held.
    place_stroke: Option<PlaceStroke>,
    /// Whether what's placed changed since the page was told what it covers.
    footprints_stale: bool,
    /// The special doodads' shapes read (`crate::specials`).
    special_shapes: crate::specials::Shapes,
    /// The shadows of what's placed.
    shades: crate::shades::Shades,
    /// A doodad's drag: which, how far over what it lay on it was.
    thing_drag: Option<(u32, f32)>,
    /// The game's tables the object editor reads, once asked.
    object_tables: crate::objdata::Tables,
    /// What the models of the game's list stand with (`gallery`).
    gallery_stands: crate::gallery::Stands,
}

/// How far into what it lies on a doodad can be sunk and still be on it, the
/// game's units.
const SUNK: f32 = 32.0;

/// How far over its floor a thing turned or scaled with others still gets
/// up onto what's there (steps, a platform); what's higher is over it: a
/// bridge, a cliff's layer (128) up.
const STEP_UP: f32 = 96.0;

/// A kind's bit in a pick's filter: 1 doodads, 2 destructables, 4 units
/// (start locations among them), 8 items.
fn kind_bit(kind: w3abdhqtu_rs::Kind) -> u8 {
    use w3abdhqtu_rs::Kind;
    match kind {
        Kind::Doodad => 1,
        Kind::Destructable => 2,
        Kind::Item => 8,
        _ => 4,
    }
}

/// Said of what has a `fixedRot`.
const NOT_TURNED: &str = "It can't be turned: its type's facing is fixed (fixedRot).";

/// The doodads (`war3map.doo`) among `things` (file, index).
fn doodads_of(things: &[(u8, u32)]) -> Vec<u32> {
    things.iter().filter(|t| t.0 == 0).map(|t| t.1).collect()
}

/// The step things are dragged by with Shift: half a tile (the grid's lines and its tiles' middles).
const SNAP: f32 = 64.0;

/// Where things `from` there go, moved by `by`: what has a footprint on the
/// grid; the rest as far as the first of those went, so that they stay
/// together. None of them with one: by `step`, the first to a multiple of it.
fn on_grid(t: &w3e_rs::Terrain, prints: &[Option<crate::pathing::Footprint>], from: &[(f32, f32)], by: (f32, f32), step: Option<f32>) -> Vec<(f32, f32)> {
    let snapped = |f: &crate::pathing::Footprint, (x, y): (f32, f32)| f.snap(t, x + by.0, y + by.1);
    let free = prints.iter().zip(from).find_map(|(f, &at)| f.as_ref().map(|f| snapped(f, at)).map(|(x, y)| (x - at.0, y - at.1))).unwrap_or_else(|| match (step, from.first()) {
        (Some(step), Some(at)) => {
            let to = |at: f32, by: f32| ((at + by) / step).round() * step - at;
            (to(at.0, by.0), to(at.1, by.1))
        }
        _ => by,
    });
    prints.iter().zip(from).map(|(f, &at)| f.as_ref().map_or((at.0 + free.0, at.1 + free.1), |f| snapped(f, at))).collect()
}

/// A player's slot as World Editor gives a new one, starting at `(x, y)`.
fn new_player(number: i32, x: f32, y: f32) -> w3i_rs::Player {
    w3i_rs::Player { number, kind: 1, race: 0, fixed_start: 0, name: format!("Player {}", number + 1), start_x: x, start_y: y, ..Default::default() }
}

/// A stroke that places things: those it made of `war3map.doo` (the next
/// don't lie on them), where all of them stand, where the mouse was.
#[derive(Debug, Clone, Default)]
struct PlaceStroke {
    made: Vec<u32>,
    spots: Vec<(f32, f32)>,
    last: (f32, f32),
    /// What its own cover, for one that asks nothing of the others
    /// (`Meet::Ignored`): they still don't pile up on each other.
    own: Option<crate::pathing::Room>,
}

/// What a thing is put on by the mouse.
#[derive(Clone, Copy)]
enum On<'a> {
    /// The ground: what's walked on itself (stairs beside stairs).
    Ground,
    /// What a unit stands on: the ground or a platform, its height the
    /// ground's all the same, which World Editor writes for what stands on a
    /// bridge.
    Platform,
    /// What a doodad lies on (`Objects::surface_hit`): the ground, stairs, a
    /// bridge, but for these of `war3map.doo` (moved with it).
    Surface(&'a [u32]),
}

/// A thing copied: a doodad or destructable (`war3map.doo`) and
/// how far over what it lay on it was, a unit or item
/// (`war3mapUnits.doo`).
#[derive(Debug, Clone)]
enum Copied {
    Doodad(doo_rs::Doodad, f32),
    Unit(doo_rs::Unit),
}

/// [`Session::missing_msg`] of a project (one that couldn't be opened
/// too).
pub fn missing_msg(project: &Project, what: &str, names: &[String]) -> ServerMsg {
    let mut rows: Vec<(String, String)> = names.iter().map(|n| (what.to_string(), n.clone())).collect();
    if names.is_empty() {
        rows.push((what.to_string(), String::new()));
    }
    rows.extend(project.roots.iter().map(|r| ("root".to_string(), r.display().to_string())));
    ServerMsg::Missing(rows)
}

/// Neutral Passive's number (`war3mapUnits.doo`'s owner).
const NEUTRAL_PASSIVE: u32 = 15;

/// A player's start location's type.
const START_LOCATION: parser_rs::bin::Rawcode = parser_rs::bin::Rawcode(*b"sloc");

/// Why a project's map can't be opened: it names no root ...
pub const NO_ROOT: &str = "The project has no map: its wc3.bni names no [map] root=.";
/// ... or its roots have no terrain.
pub const NO_TERRAIN: &str = "The map has no terrain: no war3map.w3e in its roots.";
/// What `write_file` says of a file none of the roots has, without a
/// root to put it in.
const NOT_IN_ROOTS: &str = "in none of the map's roots: say where to create it";

/// What a doodad's or destructable's scale by chance is between, its
/// `minScale` and `maxScale`; none where its `canPlaceRandScale` is 0.
fn random_scale(types: &crate::types::Types, k: w3abdhqtu_rs::Kind, id: &str) -> Option<(f32, f32)> {
    let (low, high) = (types.number(k, id, "minScale").unwrap_or(1.0), types.number(k, id, "maxScale").unwrap_or(1.0));
    (types.number(k, id, "canPlaceRandScale") != Some(0.0)).then_some((low.min(high), low.max(high)))
}

/// A doodad's or destructable's category's key in the names of values.
fn category_key(kind: w3abdhqtu_rs::Kind, v: &str) -> String {
    format!("{}:{}", if kind == w3abdhqtu_rs::Kind::Doodad { "doodadCategory" } else { "destructableCategory" }, v.to_ascii_lowercase())
}

impl Session {
    /// Opens the map of the project at `root`. The error says why it
    /// can't be: no `wc3.bni`, no `[map] root=`, no terrain.
    pub fn open(root: &Path) -> Result<Session, String> {
        let manifest = root.join("wc3.bni");
        let src = std::fs::read_to_string(&manifest).map_err(|e| format!("Can't read {}: {e}", manifest.display()))?;
        let (project, issues) = project::load(root, &src);
        let mut notes: Vec<String> = issues
            .iter()
            .filter(|i| i.level == parser_rs::Level::Error)
            .map(ToString::to_string)
            .collect();
        if project.roots.is_empty() {
            return Err(NO_ROOT.into());
        }
        if let Some(missing) = project.roots.iter().find(|r| !r.exists()) {
            notes.push(format!("The root {} doesn't exist.", missing.display()));
        }
        let (game, errors) = Lookup::of(&project).open();
        notes.extend(errors);

        let read = |name: &str| game.read(name).map(|(bytes, _)| bytes);
        let terrain = read("war3map.w3e").ok_or_else(|| game.form_error("war3map.w3e").unwrap_or_else(|| NO_TERRAIN.into()))?;
        let terrain = w3e_rs::parse(&terrain).map_err(|e| format!("Can't read war3map.w3e: {e}"))?;
        let info = match read("war3map.w3i").map(|b| w3i_rs::parse(&b)) {
            Some(Ok(info)) => Some(info),
            Some(Err(e)) => {
                notes.push(format!("Can't read war3map.w3i: {e}"));
                None
            }
            None => {
                notes.push("The map has no war3map.w3i.".into());
                None
            }
        };
        let strings = read("war3map.wts").map(|b| wts_rs::parse(&String::from_utf8_lossy(&b)));
        // With the objects' names (the game's and the map's), for what
        // a pick says.
        let names = wc3_server::names::with_objects_in(&Lookup::of(&project), &game);
        let tileset = Tileset::load(&game, terrain.tileset as char);
        let disk = Self::disk_hashes(&game);
        notes.extend(tileset.notes.iter().cloned());
        let (sw, sh) = shd_rs::size_for_terrain(terrain.width, terrain.height);
        let kept = |b: &project::Build| b.keep.iter().any(|k| k.eq_ignore_ascii_case(SHADOWS));
        let shadows = match read(SHADOWS).filter(|_| project.builds.iter().any(kept)).map(|b| shd_rs::parse(&b, sw, sh)) {
            Some(Ok(s)) => Some(s),
            Some(Err(e)) => {
                notes.push(format!("Can't read war3map.shd: {e}"));
                None
            }
            None => None,
        };
        // What the pathing kept as its text is read with.
        let _ = wc3_server::text_form::PATHING.set(crate::pathing::of_game);
        let mut session = Session {
            assets: wc3_server::assets::read(&project).map(|r| r.0).unwrap_or_default(),
            look_sent: ([255; 4], ' ', None),
            save_into: None,
            missing: Default::default(),
            saved_before: Vec::new(),
            project,
            game,
            terrain,
            info,
            strings,
            names,
            tileset,
            objects: None,
            drawn: None,
            overlays: None,
            edits: Default::default(),
            ground_cache: None,
            files: Default::default(),
            placed: Default::default(),
            types: None,
            sent: None,
            icon_cache: Default::default(),
            region_drag: None,
            terrain_stroke: false,
            unshown: Unshown::default(),
            shown: None,
            disk,
            docs: Default::default(),
            doc_bytes: Default::default(),
            shadows,
            baked: None,
            notes,
            object_tables: Default::default(),
            gallery_stands: Default::default(),
            enums_sent: false,
            clipboard: Vec::new(),
            block: None,
            groups: Vec::new(),
            symmetry: Vec::new(),
            tiles_disk: Default::default(),
            brushes: Vec::new(),
            group_shifted: None,
            group_drag: None,
            group_room: None,
            place_room: None,
            place_stroke: None,
            footprints_stale: false,
            special_shapes: Default::default(),
            shades: Default::default(),
            thing_drag: None,
            constants: [None, None],
        };
        session.look_sent = session.look();
        if let Ok(text) = std::fs::read_to_string(session.groups_path()) {
            session.groups = crate::groups::read(&text);
        }
        if let Ok(text) = std::fs::read_to_string(session.symmetry_path()) {
            session.symmetry = crate::symmetry::read(&text);
        }
        if let Ok(text) = std::fs::read_to_string(session.brushes_path()) {
            session.brushes = crate::brushes::read(&text);
        }
        Ok(session)
    }

    /// `text` with its `TRIGSTR_`s replaced by the map's strings.
    pub fn text(&self, text: &str) -> String {
        match &self.strings {
            Some(strings) => strings.resolve(text),
            None => text.to_string(),
        }
    }

    pub fn root(&self) -> &PathBuf {
        &self.project.root
    }

    /// The ground textures of the terrain's list, read again only when
    /// the list changes; whether they were.
    fn grounds(&mut self) -> bool {
        if self.ground_cache.as_ref().is_some_and(|c| c.0 == self.terrain.ground) {
            return false;
        }
        let grounds = Grounds::of(&self.terrain, &self.tileset);
        let paths: Vec<(String, Option<String>)> = grounds
            .ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let path = if i == grounds.blight { self.tileset.blight.clone() } else { self.tileset.ground_path(id) };
                (id.clone(), path)
            })
            .collect();
        let (textures, layers) = crate::textures::ground(&self.game, &paths);
        self.ground_cache = Some((self.terrain.ground.clone(), grounds, textures, layers));
        true
    }

    /// The cliff types' textures, and each one's path and error.
    fn cliff_textures(&self) -> (crate::textures::Layers, Vec<(String, String)>) {
        let paths = self.cliff_paths();
        let (layers, errors) = crate::textures::whole(&self.game, &paths);
        (layers, paths.into_iter().zip(errors).collect())
    }

    fn cliff_paths(&self) -> Vec<String> {
        self
            .terrain
            .cliffs
            .iter()
            .map(|c| {
                let t = self.tileset.cliffs.as_ref();
                let id = c.to_string();
                match (t.and_then(|t| t.get(&id, "texDir")), t.and_then(|t| t.get(&id, "texFile"))) {
                    (Some(dir), Some(file)) => format!("{dir}\\{file}.blp"),
                    _ => format!("{id}: not in TerrainArt\\CliffTypes.slk"),
                }
            })
            .collect()
    }

    /// The cells under the special doodads, and each as it's drawn.
    fn specials(&mut self) -> (Vec<bool>, Vec<crate::specials::Drawn>) {
        let paths = self.cliff_paths();
        let (Some(types), Some(d)) = (self.types.as_ref(), self.placed.doodads.as_ref()) else { return Default::default() };
        crate::specials::drawn(&self.game, types, &mut self.special_shapes, &self.terrain, &d.specials, &paths)
    }

    /// Whether each special doodad has the ground's shape under it.
    fn specials_match(&mut self) -> Vec<bool> {
        let (Some(types), Some(d)) = (self.types.as_ref(), self.placed.doodads.as_ref()) else { return Vec::new() };
        d.specials.iter().map(|s| self.special_shapes.of(&self.game, types, &s.id.to_string()).is_some_and(|f| f.matches(&self.terrain, s.x, s.y))).collect()
    }

    /// The special doodads the stroke going on took the ground's shape from
    /// (`had`: which had it before) gone, with it.
    fn specials_follow(&mut self, had: &[bool]) {
        let has = self.specials_match();
        let gone: Vec<bool> = had.iter().zip(&has).map(|(had, has)| *had && !has).collect();
        let Some(d) = self.placed.doodads.as_mut().filter(|_| gone.contains(&true)) else { return };
        self.edits.stroke_specials(&d.specials);
        let mut gone = gone.into_iter();
        d.specials.retain(|_| !gone.next().unwrap_or(false));
        self.placed.specials_laid = true;
    }

    /// Whether doodads of type `id` are special (`crate::specials`).
    pub fn is_special(&mut self, id: &str) -> bool {
        crate::specials::is(self.types.get_or_insert_with(|| crate::types::Types::load(&self.game)), id)
    }

    /// Special doodad `id` put with its middle at `(x, y)` (the game's
    /// units): the ground shaped to it, those it covers gone, one undo.
    fn place_special(&mut self, id: &str, x: f32, y: f32, variation: Option<u8>) -> Vec<ServerMsg> {
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let variations = types.number(w3abdhqtu_rs::Kind::Doodad, id, "numVar").unwrap_or(1.0).max(1.0) as u32;
        let Some((shape, code)) = self.special_shapes.of(&self.game, types, id).zip(parser_rs::bin::Rawcode::parse(id)) else {
            return vec![ServerMsg::State(self.state(format!("{id} has no pathing texture (pathTex), its shape: it can't be put.")))];
        };
        let (cx, cy) = ((x - self.terrain.offset_x) / 128.0, (y - self.terrain.offset_y) / 128.0);
        let (x, y) = shape.origin(cx, cy);
        let mut terrain = self.terrain.clone();
        if let Err(why) = shape.lay(&mut terrain, x, y) {
            return vec![ServerMsg::State(self.state(why.into()))];
        }
        let (nx, ny) = shape.cells();
        let near = self.doodads_near(&[(cx, cy)], nx.max(ny) as f32 / 2.0 + 2.0);
        let had = self.specials_match();
        self.edits.begin(&self.terrain);
        self.terrain = terrain;
        let layout = self.placed.layout;
        let list = &mut self.placed.doodads.get_or_insert_with(|| crate::edit::new_doodads(layout)).specials;
        self.edits.stroke_specials(list);
        // Those it covers, and those whose ground it changed.
        let sizes: Vec<(i64, i64)> = {
            let types = self.types.as_ref().expect("loaded");
            list.iter().map(|s| self.special_shapes.of(&self.game, types, &s.id.to_string()).map_or((1, 1), |f| (f.cells().0 as i64, f.cells().1 as i64))).collect()
        };
        let has = self.specials_match();
        let list = &mut self.placed.doodads.as_mut().expect("there now").specials;
        let mut i = 0;
        list.retain(|s| {
            let (sx, sy, (w, h)) = (s.x as i64, s.y as i64, sizes[i]);
            let covered = sx < x + nx as i64 && x < sx + w && sy < y + ny as i64 && y < sy + h;
            let kept = !covered && (has[i] || !had[i]);
            i += 1;
            kept
        });
        let variation = variation.map_or((x as u32).wrapping_mul(31).wrapping_add(y as u32) % variations, |v| (v as u32).min(variations - 1));
        list.push(doo_rs::Special { id: code, variation, x: x as u32, y: y as u32 });
        self.placed.specials_laid = true;
        self.terrain_stroke = true;
        let mut out = self.terrain_msgs(false);
        self.doodads_follow(&near);
        out.extend(self.place_objects());
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// The terrain worked out again: its ground textures (`Ground`, when
    /// they changed or `all`), its cliffs (their textures with `all`),
    /// the terrain.
    fn terrain_msgs(&mut self, all: bool) -> Vec<ServerMsg> {
        let changed = self.grounds() || all;
        let mut cliffs = cliffs_of(&self.game, &mut self.files, &self.terrain, &self.tileset);
        let (under, _) = self.specials();
        cliffs.without(&under, self.terrain.width as usize);
        let (textures, texture_paths) = if all { self.cliff_textures() } else { Default::default() };
        let cliffs_msg = CliffsMsg { textures, texture_paths, meshes: crate::cliffs::meshes(&cliffs), notes: cliffs.notes.clone() };
        let (_, grounds, ground_textures, _) = self.ground_cache.as_ref().expect("read just now");
        let extended = |t: usize| ground_textures.get(t).is_some_and(|g| g.extended);
        let height = self.tileset.water.as_ref().map_or(0.0, |w| w.height);
        let draw = Draw::new(&self.terrain, grounds, cliffs.tile_flags.clone(), &extended, height);
        self.drawn = Some(draw.clone());
        self.shown = Some(Shown { points: self.terrain.points.clone(), specials: self.placed.doodads.as_ref().map_or(0, |d| d.specials.len()), cliffs });
        let mut out = Vec::new();
        if changed {
            let (_, _, textures, layers) = self.ground_cache.as_ref().unwrap();
            out.push(ServerMsg::Ground(GroundMsg { textures: textures.clone(), layers: layers.clone() }));
        }
        out.push(ServerMsg::Cliffs(cliffs_msg));
        out.push(ServerMsg::Terrain(draw));
        out
    }

    /// The terrain worked out and shown again only where its points changed
    /// since the page was last shown it (a brush's): there, the terrain, its
    /// cliffs and what stands on it are what [`terrain_msgs`](Self::terrain_msgs)
    /// and [`place_objects`](Self::place_objects) make, by the same rules on
    /// that piece of it. `None`, all of it is to be: most of it changed, its
    /// textures did, or a special doodad is by.
    fn terrain_part(&mut self) -> Option<Vec<ServerMsg>> {
        let shown = self.shown.as_ref()?;
        let specials = self.placed.doodads.as_ref().map_or(&[][..], |d| &d.specials);
        let (_, _, ground_textures, _) = self.ground_cache.as_ref().filter(|c| c.0 == self.terrain.ground)?;
        let size = self.drawn.as_ref().map(|d| (d.width, d.height));
        if size != Some((self.terrain.width, self.terrain.height)) || shown.points.len() != self.terrain.points.len() || shown.specials != specials.len() {
            return None;
        }
        self.objects.as_ref()?;
        let rects = terrain::changed(&shown.points, &self.terrain)?;
        // (A special doodad's model is lifted by the ground 8 cells round.)
        let by = |r: &terrain::Rect| {
            let r = r.wider(16, &self.terrain);
            specials.iter().any(|s| (r.x0..r.x1).contains(&(s.x as usize)) && (r.y0..r.y1).contains(&(s.y as usize)))
        };
        if rects.iter().any(by) {
            return None;
        }
        let extended: Vec<bool> = ground_textures.iter().map(|g| g.extended).collect();
        let height = self.tileset.water.as_ref().map_or(0.0, |w| w.height);
        let mut shown = self.shown.take()?;
        let (known, mut touched, mut out) = (shown.cliffs.models.len(), std::collections::BTreeSet::new(), Vec::new());
        for r in &rects {
            let wide = r.wider(terrain::REACH, &self.terrain);
            let piece = terrain::crop(&self.terrain, wide);
            let cliffs = cliffs_of(&self.game, &mut self.files, &piece, &self.tileset);
            let (_, grounds, _, _) = self.ground_cache.as_ref().expect("seen above");
            let drawn = Draw::new(&piece, grounds, cliffs.tile_flags.clone(), &|t| extended.get(t) == Some(&true), height);
            let mut part = drawn.cut(terrain::Rect { x0: r.x0 - wide.x0, y0: r.y0 - wide.y0, x1: r.x1 - wide.x0, y1: r.y1 - wide.y0 });
            let whole = self.drawn.as_mut().expect("seen above");
            part.offset = whole.offset;
            whole.put(r.x0, r.y0, &part);
            touched.extend(shown.cliffs.patch(cliffs, (wide.x0, wide.y0), *r));
            out.push(ServerMsg::TerrainPart { x: r.x0 as u32, y: r.y0 as u32, part });
        }
        if !touched.is_empty() {
            let meshes = crate::cliffs::changed_meshes(&shown.cliffs, &touched, known);
            out.insert(0, ServerMsg::CliffsPart(CliffsMsg { textures: Default::default(), texture_paths: Vec::new(), meshes, notes: shown.cliffs.notes.clone() }));
        }
        shown.points.clone_from(&self.terrain.points);
        self.shown = Some(shown);
        // What stands on it.
        self.place_room = None;
        self.footprints_stale = true;
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let moved = self.objects.as_mut()?.settle(types, self.drawn.as_ref()?, &self.placed, &rects);
        if !moved.is_empty() {
            out.push(ServerMsg::InstancesPart(moved));
        }
        Some(out)
    }

    /// The terrain as the page draws it: its ground textures, its water,
    /// its cliffs, then the terrain, whose layers index those textures;
    /// what's placed; the overlays; the palette and the state.
    pub fn draw(&mut self) -> Vec<ServerMsg> {
        let water = self.water();
        // (Before the terrain: what's under special doodads isn't drawn.)
        if self.types.is_none() {
            let (files, notes) = crate::placed::Files::read(&self.game);
            self.placed = files;
            self.tiles_disk = wc3_server::tile_pathing::of(&self.project.root);
            self.placed.tile_pathing = self.tiles_disk.clone();
            self.notes.extend(notes);
            self.types = Some(crate::types::Types::load(&self.game));
        }
        let mut terrain = self.terrain_msgs(true);
        // Water before the cliffs and the terrain, after the ground.
        terrain.insert(1, ServerMsg::Water(water));
        let draw = self.drawn.clone().expect("drawn just now");
        if self.placed.pathing_made.is_none() {
            self.lay_pathing();
        }
        // All of it again: the page (re)loaded.
        self.enums_sent = false;
        self.objects = None;
        self.shades = Default::default();
        self.sent = None;
        let objects_msg = self.place_objects();
        let objects = self.objects.as_ref().unwrap();
        let (_, grounds, textures, layers) = self.ground_cache.as_ref().unwrap();
        let minimap = crate::picture::paint(&self.terrain, grounds, textures, layers, &draw, self.tileset.water.as_ref(), 1);
        let mut overlays = crate::overlays::Overlays::load(&self.terrain, &draw, objects, &self.placed, self.info.as_ref(), minimap);
        overlays.destructables = self.destructables_pathing();
        self.overlays = Some(overlays.clone());
        terrain.extend(objects_msg);
        terrain.push(ServerMsg::Overlays(overlays));
        terrain.push(ServerMsg::Palette(self.palette()));
        terrain.push(ServerMsg::ObjectPalette(self.object_palette()));
        terrain.push(self.sounds_msg());
        terrain.push(ServerMsg::Follow(self.follow()));
        terrain.push(ServerMsg::Light(self.light()));
        let (sky, light) = crate::sky::load(&self.project, &self.game);
        terrain.push(ServerMsg::Sky(sky, light));
        terrain.push(ServerMsg::State(self.state(String::new())));
        terrain
    }

    /// The letter of the tileset whose tables are read.
    fn tileset_letter(&self) -> u8 {
        self.tileset.letter
    }

    /// The tileset's water.
    fn water(&self) -> WaterMsg {
        match &self.tileset.water {
            Some(w) => {
                let (frames, error) = crate::textures::water(&self.game, &w.texture, w.count);
                // As the game (Game.dll 0x6F752AB0): the depth's colour
                // times the map's, each channel.
                let tint = self.water_tint();
                let colors = w.colors.map(|c| std::array::from_fn(|k| (c[k] as u32 * tint[k] as u32 / 255) as u8));
                WaterMsg { rate: w.rate, colors, frames, error }
            }
            None => WaterMsg { error: "No water for this tileset in TerrainArt\\Water.slk.".into(), ..Default::default() },
        }
    }

    /// The water's colour of the map's info ("use water tinting color",
    /// the flag 0x10000); white without it.
    fn water_tint(&self) -> [u8; 4] {
        self.info.as_ref().filter(|i| i.flags & 0x1_0000 != 0).map_or([255; 4], |i| i.water_color)
    }

    /// All of the map drawn again on the page as it is (its size or
    /// tiles changed), the models the page has kept: the map, the
    /// terrain (the water too when the tileset changed), what's placed,
    /// the overlays, the palette, the light, the map's settings, the
    /// state with `message`.
    fn redraw(&mut self, water: bool, message: String) -> Vec<ServerMsg> {
        let mut out = vec![self.map_msg()];
        out.extend(self.terrain_msgs(true));
        if water {
            out.insert(2, ServerMsg::Water(self.water()));
        }
        out.extend(self.place_objects());
        out.push(ServerMsg::Overlays(self.overlays()));
        out.push(ServerMsg::Palette(self.palette()));
        out.push(ServerMsg::Light(self.light()));
        out.push(ServerMsg::MapSettings(self.map_settings()));
        out.push(ServerMsg::State(self.state(message)));
        out
    }

    /// The ground, the cliffs, the water and the palette, of another
    /// tileset's art ([`art_follows`](Self::art_follows)).
    fn art_msgs(&mut self) -> Vec<ServerMsg> {
        let mut out = self.terrain_msgs(true);
        out.push(ServerMsg::Water(self.water()));
        out.push(ServerMsg::Palette(self.palette()));
        out
    }

    /// What the map's settings show: its size and playable area, its
    /// tiles, the game's tilesets and tiles.
    pub fn map_settings(&self) -> MapSettingsMsg {
        let mut tilesets: Vec<(String, String)> = self.names.tilesets.iter().map(|(l, n)| (l.to_string(), n.clone())).collect();
        tilesets.sort();
        let tiles = crate::tiles::all(&self.tileset)
            .into_iter()
            .map(|t| TileEntry { name: self.names.ground.get(&t.id).cloned().unwrap_or_else(|| t.id.clone()), cliff: t.cliff.is_some(), pathing: self.placed.tile_pathing.get(&t.id).copied().unwrap_or(t.pathing), id: t.id })
            .collect();
        MapSettingsMsg {
            width: self.terrain.width,
            height: self.terrain.height,
            info: self.info.is_some(),
            margins: self.info.as_ref().map_or([0; 4], |i| i.camera_complements),
            tileset: (self.terrain.tileset as char).to_string(),
            max_tiles: self.terrain.flags_version().textures() as u32,
            tilesets,
            map_tiles: self.terrain.ground.iter().map(|g| g.to_string()).collect(),
            tiles,
        }
    }

    /// The map made bigger or smaller by `sides`, its playable area set
    /// to `margins` (or kept): the terrain, the pathing, the shadows,
    /// `war3map.w3i`, what's placed off it removed; nothing to undo
    /// after it (as World Editor's).
    pub fn resize(&mut self, sides: crate::resize::Sides, margins: Option<[i32; 4]>) -> Vec<ServerMsg> {
        let mut terrain = self.terrain.clone();
        let mut seed = self.terrain.points.len() as u32;
        if let Err(e) = crate::resize::terrain(&mut terrain, sides, &mut seed) {
            return vec![ServerMsg::State(self.state(e))];
        }
        let mut info = self.info.clone();
        if let Some(i) = info.as_mut() {
            crate::resize::info(i, &terrain, sides);
        }
        if let Some(m) = margins
            && let Err(e) = crate::resize::set_playable(&mut terrain, info.as_mut(), m)
        {
            return vec![ServerMsg::State(self.state(e))];
        }
        let resized = sides != crate::resize::Sides::default();
        let removed = crate::resize::placed(&mut self.placed, &terrain, sides);
        if let Some((w, h)) = self.placed.pathing.as_ref().map(|p| (p.width, p.height)) {
            crate::resize::paint(&mut self.placed.paint, w, h, sides);
        }
        for p in [self.placed.pathing.as_mut(), self.placed.pathing_made.as_mut()].into_iter().flatten() {
            crate::resize::pathing(p, sides);
        }
        if let Some(sh) = self.shadows.as_mut() {
            crate::resize::shadows(sh, sides);
        }
        self.terrain = terrain;
        self.info = info;
        self.edits.forget();
        let d = &mut self.edits.dirty;
        d.terrain = true;
        d.info |= self.info.is_some();
        d.pathing |= resized && self.placed.pathing.is_some();
        d.shadows |= resized && self.shadows.is_some();
        // The doodads: some removed, or the special ones moved.
        d.doodads |= (removed.things > 0 || sides.left != 0 || sides.bottom != 0) && self.placed.doodads.is_some();
        d.units |= removed.things > 0 && self.placed.units.is_some();
        d.regions |= removed.regions > 0;
        d.cameras |= removed.cameras > 0;
        let message = format!(
            "The map is {} by {} cells{}.",
            self.terrain.width - 1,
            self.terrain.height - 1,
            if removed.things + removed.regions + removed.cameras > 0 {
                format!("; off it, removed: {} things, {} regions, {} cameras", removed.things, removed.regions, removed.cameras)
            } else {
                String::new()
            }
        );
        self.redraw(false, message)
    }

    /// The tile setter's: the terrain's tiles `ids`, each old tile's
    /// points to `to[old]`, the tileset `letter`'s (its tables read
    /// again when it changes); undone as one.
    pub fn set_tiles(&mut self, ids: &[String], to: &[u8], letter: u8) -> Vec<ServerMsg> {
        let mut terrain = self.terrain.clone();
        if let Err(e) = crate::tiles::set(&mut terrain, &self.tileset, ids, to, letter) {
            return vec![ServerMsg::State(self.state(e))];
        }
        let before = std::mem::replace(&mut self.terrain, terrain);
        let changed = before.tileset != letter;
        self.edits.record(crate::edit::Snapshot::Whole(Box::new(before)));
        self.retileset(changed);
        self.redraw(changed, format!("The map's tiles: {}.", ids.join(", ")))
    }

    /// The tileset's tables read again (`changed`) after the terrain's
    /// tileset did, and `war3map.w3i`'s with it.
    fn retileset(&mut self, changed: bool) {
        if !changed {
            return;
        }
        let letter = self.terrain.tileset;
        if let Some(i) = self.info.as_mut()
            && i.tileset != letter
        {
            i.tileset = letter;
            self.edits.dirty.info = true;
        }
        self.art_follows();
    }

    /// The tileset's archive (its cliffs, water, splats, creeps' skins) and
    /// tables as the map has its tileset now: other than they were, all
    /// that's read of the game's art read anew, and true: it's to be shown
    /// again.
    fn art_follows(&mut self) -> bool {
        let now = self.game.by_map();
        let tileset = wc3_server::game::letter(self.info.as_ref().map_or(self.terrain.tileset, |i| i.tileset));
        let archive = now.tileset != tileset;
        if !archive && self.tileset.letter == self.terrain.tileset {
            return false;
        }
        if archive {
            self.game = Lookup::of(&self.project).open_as(wc3_server::game::ByMap { tileset, ..now }).0;
            self.files.clear();
            self.icon_cache.clear();
            self.shades = Default::default();
            self.objects = None;
            // (The page's all taken away with the first.)
            self.sent = self.sent.map(|_| (0, 0));
        }
        self.tileset = Tileset::load(&self.game, self.terrain.tileset as char);
        self.ground_cache = None;
        true
    }

    /// Where the tiles' own pathing is kept: beside `wc3.bni`.
    fn tiles_path(&self) -> PathBuf {
        self.project.root.join(wc3_server::tile_pathing::FILE)
    }

    /// The pathing in step with the files as they are: made of them again,
    /// what a brush painted over it. Before each change of it and at a
    /// save: a cell is painted over what it is now, not over what it was.
    fn pathing_in_step(&mut self) {
        let made = self.made_pathing();
        let mut now = made.clone();
        self.placed.paint = self.painted();
        self.placed.paint.apply(&mut now);
        self.placed.pathing = Some(now);
        self.placed.pathing_made = Some(made);
    }

    /// What's painted of the pathing as it is now, over what the files made
    /// when it was last in step with them.
    fn painted(&self) -> crate::pathing::Manual {
        match (&self.placed.pathing_made, &self.placed.pathing) {
            (Some(made), Some(now)) => self.placed.paint.over(made, now),
            _ => self.placed.paint.clone(),
        }
    }

    /// What the files make of the pathing worked out, once they're read;
    /// where it's kept as its text, the pathing made so too, with what the
    /// text says is painted.
    fn lay_pathing(&mut self) {
        let said = match &self.placed.painted {
            Some(Ok(paint)) => {
                self.placed.specials_laid = paint.specials;
                Some(paint.clone())
            }
            _ => None,
        };
        let mut made = self.made_pathing();
        if let Some(paint) = said {
            match wc3_server::pathing::fits(&paint, &made) {
                Ok(()) => self.placed.paint = paint.manual,
                Err(e) => self.placed.painted = Some(Err(format!("war3map.wpm.bni: {e}"))),
            }
        }
        if let Some(Err(e)) = &self.placed.painted {
            self.notes.push(e.clone());
        }
        self.placed.pathing_made = Some(made.clone());
        if self.placed.painted.is_some() {
            self.placed.paint.apply(&mut made);
            self.placed.pathing = Some(made);
        }
    }

    /// What `war3map.wpm.bni` has: what's painted, once in step.
    fn paint_file(&self) -> Option<wpm_rs::text::Paint> {
        let p = self.placed.pathing.as_ref().filter(|_| !matches!(self.placed.painted, Some(Err(_))))?;
        let mut manual = self.painted();
        if manual.set.is_empty() {
            manual = crate::pathing::Manual { set: vec![0; p.cells.len()], clear: vec![0; p.cells.len()] };
        }
        Some(wpm_rs::text::Paint { width: p.width, height: p.height, specials: self.placed.specials_laid, manual })
    }

    /// What's painted taken off `cells`: what's there now is what's made,
    /// or a stroke's over it.
    fn unpaint(&mut self, cells: impl Iterator<Item = usize>) {
        let m = &mut self.placed.paint;
        for i in cells.filter(|i| *i < m.set.len()).collect::<Vec<_>>() {
            (m.set[i], m.clear[i]) = (0, 0);
        }
    }

    /// The tile pather's: ground tile `index` of the terrain's list
    /// forbids `forbids` (walking, flying, building) wherever it lies, now
    /// and painted later, over what was painted there; the table's own
    /// again when it's as that. Undone as one.
    pub fn tile_pathing(&mut self, index: u8, forbids: u8) -> Vec<ServerMsg> {
        let Some(id) = self.terrain.ground.get(index as usize).map(ToString::to_string) else {
            return vec![ServerMsg::State(self.state(format!("The terrain has no tile {index}.")))];
        };
        self.edits.record(crate::edit::Laid::of(&self.placed));
        self.pathing_in_step();
        let forbids = forbids & crate::edit::PATHING_MASK;
        if forbids == crate::tiles::pathing(&self.tileset, &id) {
            self.placed.tile_pathing.remove(&id);
        } else {
            self.placed.tile_pathing.insert(id.clone(), forbids);
        }
        let made = self.made_pathing();
        let cells = crate::tiles::cells_of(&self.terrain, self.drawn.as_ref().expect("drawn"), index as usize);
        let p = self.placed.pathing.as_mut().expect("in step");
        crate::tiles::repath(p, &made, &cells);
        self.placed.pathing_made = Some(made);
        self.unpaint(cells.iter().copied());
        vec![
            ServerMsg::Overlays(self.overlays()),
            ServerMsg::MapSettings(self.map_settings()),
            ServerMsg::State(self.state(format!("{id}'s pathing set: {} cells now, and wherever it's painted.", cells.len()))),
        ]
    }

    /// Exports `war3map.wpm` to `path` (HiveWE's Export Pathing): a north-up
    /// PNG picture (red no walking, green no flying, blue no building), or
    /// the binary `.wpm` when `path` ends with `.wpm`.
    pub fn pathing_export(&mut self, path: &str) -> Vec<ServerMsg> {
        if self.placed.pathing.is_none() {
            return vec![ServerMsg::State(self.state("The map has no war3map.wpm to export.".into()))];
        }
        self.pathing_in_step();
        let p = self.placed.pathing.as_ref().expect("checked");
        let is_wpm = std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("wpm"));
        let bytes = if is_wpm {
            p.to_bytes().map_err(|e| e.to_string())
        } else {
            Ok(crate::png::encode(p.width, p.height, &p.to_rgba()))
        };
        let message = match bytes.and_then(|b| std::fs::write(path, b).map_err(|e| format!("{path}: {e}"))) {
            Ok(()) => format!("Exported {} by {} pathing cells to {path}.", p.width, p.height),
            Err(e) => format!("Not exported: {e}"),
        };
        vec![ServerMsg::State(self.state(message))]
    }

    /// Imports pathing from `path` (HiveWE's Import Pathing: an image of
    /// `width` by `height`, north up, red > 250 no walking, green > 250 no
    /// flying, blue > 250 no building; or a `.wpm` file) onto `war3map.wpm`;
    /// water and blight kept, `0x80` kept in step with `NO_WALK` on dry land;
    /// an undo.
    pub fn pathing_import(&mut self, path: &str) -> Vec<ServerMsg> {
        let Some((pw, ph)) = self.placed.pathing.as_ref().map(|p| (p.width, p.height)) else {
            return vec![ServerMsg::State(self.state("The map has no war3map.wpm to replace.".into()))];
        };
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return vec![ServerMsg::State(self.state(format!("Not imported: {path}: {e}")))],
        };
        // The picture's rows are north first.
        let read = if bytes.starts_with(&wpm_rs::MAGIC) {
            wpm_rs::parse(&bytes).map_err(|e| e.to_string())
        } else {
            let tex = wc3_server::texture::decode(&bytes);
            match tex.mips.into_iter().next().filter(|m| !m.rgba.is_empty()) {
                Some(m) => {
                    let flags = |px: &[u8]| [wpm_rs::NO_WALK, wpm_rs::NO_FLY, wpm_rs::NO_BUILD].into_iter().zip(px).filter(|(_, v)| **v > 250).fold(0, |all, (f, _)| all | f);
                    let cells = m.rgba.chunks_exact(m.width as usize * 4).rev().flat_map(|row| row.chunks_exact(4).map(flags)).collect();
                    Ok(wpm_rs::Pathing { version: wpm_rs::VERSION, width: m.width, height: m.height, cells })
                }
                None if tex.error.is_empty() => Err("couldn't decode the picture".into()),
                None => Err(tex.error),
            }
        };
        let imported = match read {
            Ok(p) if (p.width, p.height) == (pw, ph) => p,
            Ok(p) => return vec![ServerMsg::State(self.state(format!("Not imported: {path} is {} by {}, war3map.wpm is {pw} by {ph}.", p.width, p.height)))],
            Err(e) => return vec![ServerMsg::State(self.state(format!("Not imported: {path}: {e}")))],
        };
        self.edits.record(crate::edit::Laid::of(&self.placed));
        self.pathing_in_step();
        let p = self.placed.pathing.as_mut().expect("checked");
        let all: Vec<usize> = (0..p.cells.len()).collect();
        crate::tiles::repath(p, &imported, &all);
        self.unpaint(all.into_iter());
        vec![ServerMsg::Overlays(self.overlays()), ServerMsg::State(self.state(format!("Imported {pw} by {ph} pathing cells from {path}.")))]
    }

    /// Everything placed, placed again on the terrain as it is: the
    /// models and textures the page hasn't (`Objects`), then where each
    /// stands (`Instances`).
    fn place_objects(&mut self) -> Vec<ServerMsg> {
        self.place_room = None;
        self.footprints_stale = true;
        // (Not as the map opens: it's left as it is.)
        if self.sent.is_some() {
            self.starts_follow();
        }
        let draw = self.drawn.clone().expect("the terrain drawn first");
        let paths = self.cliff_paths();
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let specials = self.placed.doodads.as_ref().map_or(&[][..], |d| &d.specials);
        let (_, specials) = crate::specials::drawn(&self.game, types, &mut self.special_shapes, &self.terrain, specials, &paths);
        let objects = self.objects.get_or_insert_with(Default::default);
        objects.specials = specials;
        objects.cliff_texture = paths.into_iter().next();
        objects.place(&self.game, types, &draw, &self.placed);
        let mut out: Vec<ServerMsg> = self.new_models().into_iter().collect();
        let objects = self.objects.as_ref().expect("placed");
        out.push(ServerMsg::Instances(objects.models.iter().map(|m| m.instances.clone()).collect()));
        let types = self.types.as_ref().expect("loaded just now");
        out.extend(self.shades.msg(&self.game, &self.terrain, types, &self.placed).map(ServerMsg::Shades));
        out.push(self.groups_msg());
        out
    }

    /// The models and textures read since the page was last told (all
    /// the first time), to tell it.
    fn new_models(&mut self) -> Option<ServerMsg> {
        let objects = self.objects.as_ref()?;
        let (models, textures) = self.sent.unwrap_or((0, 0));
        if objects.models.len() <= models && objects.textures.len() <= textures && self.sent.is_some() {
            return None;
        }
        let msg = ServerMsg::Objects(ObjectsMsg {
            first_texture: textures as u32,
            first_model: models as u32,
            textures: objects.textures[textures..].to_vec(),
            models: objects.models[models..].iter().map(|m| crate::placed::Model { instances: Vec::new(), ..m.clone() }).collect(),
            notes: objects.notes.clone(),
        });
        self.sent = Some((objects.models.len(), objects.textures.len()));
        Some(msg)
    }

    /// What the Place tool's type looks like under the mouse: its model
    /// told the page (read now if need be) and an instance of it facing as
    /// one placed would (`Ghost`; model -1: none to draw).
    pub fn ghost(&mut self, kind: u8, id: &str, player: u32, spread: &Spread) -> Vec<ServerMsg> {
        let k = if kind == 1 { w3abdhqtu_rs::Kind::Destructable } else { w3abdhqtu_rs::Kind::Doodad };
        self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let angle = if kind < 2 { self.facing_of(k, id).at(270f32.to_radians()) } else { 270f32.to_radians() };
        let gap = if kind < 2 { self.spread_gap(k, id, spread) } else { 0.0 };
        let types = self.types.as_ref().expect("loaded");
        let variations = if kind < 2 { types.number(k, id, "numVar").unwrap_or(1.0).max(1.0) as u32 } else { 1 };
        let scale = if kind < 2 && !crate::specials::is(types, id) { random_scale(types, k, id).map_or([1.0; 2], |(low, high)| [low, high]) } else { [1.0; 2] };
        let objects = self.objects.get_or_insert_with(Default::default);
        let found = objects.ghost(&self.game, types, kind, id, spread.variation(variations, || 0.0), player, angle);
        let mut out: Vec<ServerMsg> = self.new_models().into_iter().collect();
        out.push(match found {
            Some((model, floats)) => ServerMsg::Ghost { model: model as i32, floats: floats.to_vec(), spots: spread.spots(gap).into_iter().flat_map(|(x, y)| [x, y]).collect(), variations, scale },
            None => ServerMsg::Ghost { model: -1, floats: Vec::new(), spots: Vec::new(), variations, scale },
        });
        out
    }

    /// Where the brushes saved are kept: beside `wc3.bni`.
    fn brushes_path(&self) -> PathBuf {
        self.project.root.join("brushes.bni")
    }

    /// The brushes saved, in their order.
    pub fn brushes_msg(&self) -> ServerMsg {
        ServerMsg::Brushes(self.brushes.iter().map(|b| crate::protocol::BrushMsg { name: b.name.clone(), fields: b.fields.clone() }).collect())
    }

    /// A brush saved changed (`op`: 0 a new one, named `name`, of `fields`;
    /// 1 brush `index` set to them; 2 it deleted; 3 moved a place up the
    /// list, 4 down), written to `brushes.bni` at once (no undo, no save,
    /// as the groups). Keys not the file's are left out, a value's comma.
    pub fn brush_edit(&mut self, op: u8, index: u32, name: &str, fields: Vec<(String, String)>) -> Vec<ServerMsg> {
        let i = index as usize;
        let fields: Vec<(String, String)> = fields.into_iter().filter(|(k, _)| crate::brushes::key_ok(k)).map(|(k, v)| (k, crate::brushes::value(&v))).collect();
        let named = |wanted: &str, but: Option<usize>| {
            let taken: Vec<&str> = self.brushes.iter().enumerate().filter(|(j, _)| Some(*j) != but).map(|(_, b)| b.name.as_str()).collect();
            crate::groups::name(if wanted.trim().is_empty() { "Brush" } else { wanted }, &taken)
        };
        let said = match op {
            0 => {
                let name = named(name, None);
                let said = format!("Brush {name} saved: key {} takes it.", self.brushes.len() + 1);
                self.brushes.push(crate::brushes::Brush { name, fields });
                said
            }
            1..=4 if i >= self.brushes.len() => return vec![ServerMsg::State(self.state(format!("no brush {index}")))],
            1 => {
                let name = named(name, Some(i));
                self.brushes[i] = crate::brushes::Brush { name, fields };
                format!("Brush {} saved.", self.brushes[i].name)
            }
            2 => format!("Brush {} deleted.", self.brushes.remove(i).name),
            3 | 4 => {
                let j = if op == 3 { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.brushes.len()) };
                let Some(j) = j else { return vec![self.brushes_msg()] };
                self.brushes.swap(i, j);
                format!("Brush {} moved {}.", self.brushes[j].name, if op == 3 { "up" } else { "down" })
            }
            _ => return Vec::new(),
        };
        let path = self.brushes_path();
        let written = write_kept(&path, self.brushes.is_empty(), crate::brushes::write(&self.brushes));
        let said = match written {
            Ok(()) => said,
            Err(e) => format!("{said} Not written to {}: {e}", path.display()),
        };
        vec![self.brushes_msg(), ServerMsg::State(self.state(said))]
    }

    /// Where the symmetry's areas are kept: beside `wc3.bni`.
    fn symmetry_path(&self) -> PathBuf {
        self.project.root.join("symmetry.bni")
    }

    /// The symmetry's areas, their lines on the ground (each box, its
    /// middle lines; an area off dim) and which overlap.
    pub fn symmetry_msg(&self) -> ServerMsg {
        let mut lines = Vec::new();
        if let Some(d) = self.drawn.as_ref() {
            for a in &self.symmetry {
                let [l, b, r, t] = a.cells.map(|v| v as f32);
                let (color, axis) = if a.on { ([0.3, 1.0, 0.8, 1.0], [0.3, 1.0, 0.8, 1.0]) } else { ([0.45, 0.5, 0.5, 1.0], [0.35, 0.4, 0.4, 1.0]) };
                crate::overlays::rectangle(d, [l, b, r, t], color, &mut lines);
                let (mx, my) = ((l + r) / 2.0, (b + t) / 2.0);
                if matches!(a.kind, crate::symmetry::Kind::Vertical | crate::symmetry::Kind::Quad) {
                    crate::overlays::rectangle(d, [mx, b, mx, t], axis, &mut lines);
                }
                if matches!(a.kind, crate::symmetry::Kind::Horizontal | crate::symmetry::Kind::Quad) {
                    crate::overlays::rectangle(d, [l, my, r, my], axis, &mut lines);
                }
            }
        }
        ServerMsg::Symmetry {
            areas: self.symmetry.iter().map(|a| crate::protocol::AreaMsg { name: a.name.clone(), kind: a.kind.index(), on: a.on, cells: a.cells }).collect(),
            lines,
            overlaps: crate::symmetry::overlaps(&self.symmetry),
        }
    }

    /// A symmetry area changed (`op`: 0 a new one, named `name`, of
    /// `kind` over `cells`; 1 area `index` set to all of them and `on`;
    /// 2 it deleted; 3 moved a place up the list, 4 down), written to
    /// `symmetry.bni` at once (no undo, no save, as the groups).
    pub fn symmetry_edit(&mut self, op: u8, index: u32, name: &str, kind: u8, on: bool, cells: [i32; 4]) -> Vec<ServerMsg> {
        let i = index as usize;
        let (w, h) = (self.terrain.width as i32 - 1, self.terrain.height as i32 - 1);
        // On the map's grid, a cell across at least.
        let [l, b, r, t] = cells;
        let cells = [l.min(r).clamp(0, w), b.min(t).clamp(0, h), l.max(r).clamp(0, w), b.max(t).clamp(0, h)];
        let small = cells[0] >= cells[2] || cells[1] >= cells[3];
        let names = |but: Option<usize>| -> Vec<String> { self.symmetry.iter().enumerate().filter(|(j, _)| Some(*j) != but).map(|(_, a)| a.name.clone()).collect() };
        let named = |wanted: &str, taken: Vec<String>| {
            let wanted = if wanted.trim().is_empty() { "Symmetry" } else { wanted };
            crate::groups::name(wanted, &taken.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let kind = crate::symmetry::Kind::of(kind);
        let said = match op {
            0 if small => return vec![ServerMsg::State(self.state("A symmetry area is a cell across at least.".into()))],
            0 => {
                let name = named(name, names(None));
                let said = format!("Symmetry {name}: {} over {} by {} cells.", crate::symmetry::Kind::NAMES[kind.index() as usize], cells[2] - cells[0], cells[3] - cells[1]);
                self.symmetry.push(crate::symmetry::Area { name, kind, on: true, cells });
                said
            }
            1..=4 if i >= self.symmetry.len() => return vec![ServerMsg::State(self.state(format!("no symmetry area {index}")))],
            1 => {
                let name = named(name, names(Some(i)));
                let a = &mut self.symmetry[i];
                if !small {
                    a.cells = cells;
                }
                (a.name, a.kind, a.on) = (name, kind, on);
                format!("Symmetry {}: {}, {}.", a.name, crate::symmetry::Kind::NAMES[a.kind.index() as usize], if a.on { "on" } else { "off" })
            }
            2 => format!("Symmetry {} deleted.", self.symmetry.remove(i).name),
            3 | 4 => {
                let j = if op == 3 { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.symmetry.len()) };
                let Some(j) = j else { return vec![self.symmetry_msg()] };
                self.symmetry.swap(i, j);
                format!("Symmetry {} moved {}.", self.symmetry[j].name, if op == 3 { "up" } else { "down" })
            }
            _ => return Vec::new(),
        };
        let path = self.symmetry_path();
        let written = write_kept(&path, self.symmetry.is_empty(), crate::symmetry::write(&self.symmetry));
        let said = match written {
            Ok(()) => said,
            Err(e) => format!("{said} Not written to {}: {e}", path.display()),
        };
        vec![self.symmetry_msg(), ServerMsg::State(self.state(said))]
    }

    /// Where the thing at `(x, y)` (the game's units) is made again by the
    /// symmetry: each place, its mirror.
    fn thing_images(&self, x: f32, y: f32) -> Vec<((f32, f32), crate::symmetry::Flip)> {
        let (ox, oy) = (self.terrain.offset_x, self.terrain.offset_y);
        crate::symmetry::images(&self.symmetry, (x - ox) / 128.0, (y - oy) / 128.0).into_iter().map(|((cx, cy), f)| ((ox + cx * 128.0, oy + cy * 128.0), f)).collect()
    }

    /// The twins of the things `things` (file, index): of the same type,
    /// where the symmetry mirrors each (a half cell off at most).
    fn twins(&self, things: &[(u8, u32)]) -> Vec<(u8, u32)> {
        self.twins_mirrored(things).into_iter().map(|(t, _)| t).collect()
    }

    /// [`twins`](Self::twins), each with the mirror it's in.
    fn twins_mirrored(&self, things: &[(u8, u32)]) -> Vec<((u8, u32), crate::symmetry::Flip)> {
        let mut out: Vec<((u8, u32), crate::symmetry::Flip)> = Vec::new();
        for &(file, index) in things {
            let list: Vec<(&doo_rs::Placement, usize)> = match file {
                0 => self.placed.doodads.as_ref().map(|d| d.doodads.iter().enumerate().map(|(i, d)| (&d.placement, i)).collect()).unwrap_or_default(),
                _ => self.placed.units.as_ref().map(|u| u.units.iter().enumerate().map(|(i, u)| (&u.placement, i)).collect()).unwrap_or_default(),
            };
            let Some((p, _)) = list.get(index as usize) else { continue };
            for ((x, y), flip) in self.thing_images(p.x, p.y) {
                let near = list.iter().filter(|(q, i)| q.id == p.id && *i != index as usize).map(|(q, i)| (((q.x - x).powi(2) + (q.y - y).powi(2)).sqrt(), *i)).filter(|(d, _)| *d <= 64.0).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, i)) = near {
                    let t = (file, i as u32);
                    if !things.contains(&t) && !out.iter().any(|(o, _)| *o == t) {
                        out.push((t, flip));
                    }
                }
            }
        }
        out
    }

    /// Where the groups of things are kept: beside `wc3.bni`.
    fn groups_path(&self) -> PathBuf {
        self.project.root.join("groups.bni")
    }

    /// The groups as they are now: each its things there (file, index)
    /// and how many of its aren't (deleted).
    pub fn groups_msg(&self) -> ServerMsg {
        let numbers = |file: u8| -> std::collections::HashMap<i32, u32> {
            let list: Vec<i32> = match file {
                0 => self.placed.doodads.as_ref().map(|d| d.doodads.iter().map(|d| d.number).collect()).unwrap_or_default(),
                _ => self.placed.units.as_ref().map(|u| u.units.iter().map(|u| u.number).collect()).unwrap_or_default(),
            };
            // The first of a number, as the script's name finds it.
            let mut m = std::collections::HashMap::new();
            for (i, n) in list.into_iter().enumerate() {
                m.entry(n).or_insert(i as u32);
            }
            m
        };
        let at = [numbers(0), numbers(1)];
        ServerMsg::Groups(
            self.groups
                .iter()
                .map(|g| {
                    let things: Vec<(u8, u32)> = g.things.iter().filter_map(|&(f, n)| at[f as usize].get(&n).map(|&i| (f, i))).collect();
                    crate::protocol::GroupMsg { name: g.name.clone(), missing: (g.things.len() - things.len()) as u32, things }
                })
                .collect(),
        )
    }

    /// A group changed (`op`: 0 a new one of `things` named `name`, 1
    /// `things` added to group `group`, 2 taken out of it, 3 it renamed,
    /// 4 it deleted, its things left as they are), written to
    /// `groups.bni` at once (the map's files aren't changed: no undo, no
    /// save); answered by `Groups` and `State`.
    pub fn group_edit_named(&mut self, op: u8, group: u32, name: &str, things: &[(u8, u32)]) -> Vec<ServerMsg> {
        let numbered: Vec<(u8, i32)> = things
            .iter()
            .filter_map(|&(file, index)| {
                let n = match file {
                    0 => self.placed.doodads.as_ref()?.doodads.get(index as usize)?.number,
                    _ => self.placed.units.as_ref()?.units.get(index as usize)?.number,
                };
                Some((file.min(1), n))
            })
            .collect();
        let g = group as usize;
        let taken = |groups: &[crate::groups::Group], but: Option<usize>| -> Vec<String> { groups.iter().enumerate().filter(|(i, _)| Some(*i) != but).map(|(_, g)| g.name.clone()).collect() };
        let said = match op {
            0 => {
                let names = taken(&self.groups, None);
                let name = crate::groups::name(name, &names.iter().map(String::as_str).collect::<Vec<_>>());
                let mut list = Vec::new();
                for t in numbered {
                    if !list.contains(&t) {
                        list.push(t);
                    }
                }
                let said = format!("Group {name}: {} things.", list.len());
                self.groups.push(crate::groups::Group { name, things: list });
                said
            }
            1..=4 if g >= self.groups.len() => return vec![ServerMsg::State(self.state(format!("no group {group}")))],
            1 => {
                let list = &mut self.groups[g].things;
                let before = list.len();
                for t in numbered {
                    if !list.contains(&t) {
                        list.push(t);
                    }
                }
                format!("{} added to {}: {} things.", list.len() - before, self.groups[g].name, self.groups[g].things.len())
            }
            2 => {
                let list = &mut self.groups[g].things;
                let before = list.len();
                list.retain(|t| !numbered.contains(t));
                format!("{} taken out of {}: {} things.", before - list.len(), self.groups[g].name, self.groups[g].things.len())
            }
            3 => {
                let names = taken(&self.groups, Some(g));
                let name = crate::groups::name(name, &names.iter().map(String::as_str).collect::<Vec<_>>());
                let said = format!("Group {} renamed {name}.", self.groups[g].name);
                self.groups[g].name = name;
                said
            }
            4 => format!("Group {} deleted (its things are where they were).", self.groups.remove(g).name),
            _ => return Vec::new(),
        };
        let path = self.groups_path();
        let written = write_kept(&path, self.groups.is_empty(), crate::groups::write(&self.groups));
        let said = match written {
            Ok(()) => said,
            Err(e) => format!("{said} Not written to {}: {e}", path.display()),
        };
        vec![self.groups_msg(), ServerMsg::State(self.state(said))]
    }

    /// The light through the day (the tileset's whose light the map uses:
    /// `war3map.w3i`'s, else the terrain's), the shadows
    /// (`war3map.shd`: as World Editor bakes them, at the last save), the
    /// fog (when the map's options use it, the colour stored blue, green,
    /// red, alpha).
    pub fn light(&mut self) -> LightMsg {
        let size = shd_rs::size_for_terrain(self.terrain.width, self.terrain.height);
        if self.shadows.is_none() && self.has_shadows() && self.baked.as_ref().is_none_or(|s| (s.width, s.height) != size) {
            self.baked = Some(self.made_shadows());
        }
        let (terrain, units, notes) = crate::light::load(&self.game, self.light_letter());
        let shadows = self.shadows.as_ref().or(self.baked.as_ref()).map(|s| crate::overlays::Grid { width: s.width, height: s.height, data: s.cells.clone() }).unwrap_or_default();
        LightMsg { terrain: terrain.samples, units: units.samples, shadows, fog: self.fog(), notes }
    }

    /// The tileset whose light the map is in: its info's, else its
    /// terrain's.
    fn light_letter(&self) -> char {
        self.info.as_ref().map(|i| i.light_tileset).filter(|l| *l != 0).unwrap_or(self.terrain.tileset) as char
    }

    /// The map's fog, when it's on.
    fn fog(&self) -> Fog {
        self.info.as_ref().filter(|i| i.flags & 0x2000 != 0).map(|i| {
            let [b, g, r, a] = i.fog.color;
            (i.fog.style, i.fog.start_z, i.fog.end_z, i.fog.density, [r, g, b, a])
        })
    }

    /// What the terrain palette offers: the tileset's ground textures
    /// (`UI\\WorldEditData.txt` `[TileSets]`, after its name and blight)
    /// and the terrain's own, each with a picture (its full cell, 32
    /// pixels); the terrain's cliff types.
    pub fn palette(&self) -> PaletteMsg {
        let mut ids: Vec<String> = self.tileset.tiles.clone();
        for g in &self.terrain.ground {
            let id = g.to_string();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let paths: Vec<(String, Option<String>)> = ids.iter().map(|id| (id.clone(), self.tileset.ground_path(id))).collect();
        let (textures, layers) = crate::textures::ground(&self.game, &paths);
        let grounds = textures
            .iter()
            .map(|g| {
                let full = g.first + 15.min(g.count.saturating_sub(1));
                // A variation's picture: the cell a whole tile of it shows (as the terrain draws it).
                let cell = |v: u8| g.first + crate::terrain::variation(g.extended, v).min(g.count.saturating_sub(1));
                let variations = (0..18).map(|v| crate::textures::icon(&layers, cell(v), 24)).collect();
                PaletteEntry { id: g.id.clone(), name: self.names.ground.get(&g.id).cloned().unwrap_or_else(|| g.id.clone()), icon: crate::textures::icon(&layers, full, 32), variations }
            })
            .collect();
        let (cliff_textures, _) = self.cliff_textures();
        let cliffs = self
            .terrain
            .cliffs
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let id = c.to_string();
                let dir = self.tileset.cliffs.as_ref().and_then(|t| t.get(&id, "cliffModelDir")).unwrap_or("Cliffs");
                let variations = crate::cliffs::pictures(&mut |path| self.game.read(path).map(|(b, _)| b), dir, &cliff_textures, i as u32, 64);
                PaletteEntry { name: self.names.cliffs.get(&id).cloned().unwrap_or_else(|| id.clone()), id, icon: Default::default(), variations }
            })
            .collect();
        PaletteMsg { grounds, cliffs }
    }

    /// The edits' state, with `message` (what a save or a brush said).
    pub fn state(&self, message: String) -> StateMsg {
        StateMsg { dirty: self.edits.dirty.any(), undo: self.edits.can_undo(), redo: self.edits.can_redo(), message }
    }

    /// A brush laid where the ray meets the ground, and shown
    /// ([`lay`](Self::lay), [`show`](Self::show)).
    pub fn brush(&mut self, origin: [f32; 3], dir: [f32; 3], brush: &crate::edit::Brush, start: bool) -> Vec<ServerMsg> {
        self.lay(origin, dir, brush, start);
        self.show()
    }

    /// A brush laid where the ray meets the ground (as last shown): only the
    /// map's data, what follows it left to [`show`](Self::show). Working it
    /// out takes a hundred times what the brush does, so that a run of steps
    /// is laid, then shown once.
    pub fn lay(&mut self, origin: [f32; 3], dir: [f32; 3], brush: &crate::edit::Brush, start: bool) {
        let Some([x, y, _]) = self.drawn.as_ref().and_then(|d| crate::overlays::ground_hit(d, origin, dir)) else { return };
        if matches!(brush.tool, crate::edit::Tool::PathingReplace | crate::edit::Tool::PathingOn | crate::edit::Tool::PathingOff) {
            if self.placed.pathing.is_none() {
                self.unshown.message = "The map has no war3map.wpm to paint.".into();
                return;
            }
            if start {
                self.edits.pathing_start(&self.placed);
                self.pathing_in_step();
            }
            let pathing = self.placed.pathing.as_mut().expect("checked");
            self.edits.pathing(pathing, x, y, brush, false);
            // The symmetry's mirrors, in the same stroke.
            for ((mx, my), _) in crate::symmetry::images(&self.symmetry, x, y) {
                self.edits.pathing(pathing, mx, my, brush, false);
            }
            self.unshown.pathing = true;
            return;
        }
        // The doodads near the brush (and its mirrors) and the ground
        // under each as last shown, to move them with it.
        let spots: Vec<(f32, f32)> = std::iter::once((x, y)).chain(crate::symmetry::images(&self.symmetry, x, y).into_iter().map(|(p, _)| p)).collect();
        let near = self.doodads_near(&spots, brush.size / 2.0 + 1.0);
        let shaped = self.specials_match();
        match self.edits.apply(&mut self.terrain, x, y, brush, start) {
            Ok(()) => {
                // The symmetry's mirrors, in the same stroke (a copy isn't
                // mirrored again).
                for ((mx, my), _) in crate::symmetry::images(&self.symmetry, x, y) {
                    let _ = self.edits.apply(&mut self.terrain, mx, my, brush, false);
                }
                self.terrain_stroke = true;
                self.specials_follow(&shaped);
                self.unshown.terrain = true;
                self.unshown.near.extend(near);
            }
            Err(message) => self.unshown.message = message,
        }
    }

    /// The doodads the brush raised or lowered the ground under go with it
    /// (as World Editor's and HiveWE's), in the stroke going on.
    fn lift_doodads(&mut self) {
        let near = std::mem::take(&mut self.unshown.near);
        if near.is_empty() {
            return;
        }
        if let Some(d) = self.drawn.as_mut() {
            d.heights = crate::terrain::heights(&self.terrain);
        }
        self.doodads_follow(&near.into_iter().collect::<Vec<_>>());
    }

    /// What was laid since the last time worked out and shown, and the state.
    pub fn show(&mut self) -> Vec<ServerMsg> {
        self.lift_doodads();
        let unshown = std::mem::take(&mut self.unshown);
        let mut out = Vec::new();
        if unshown.terrain {
            // What stands on the ground stands on it as it is now.
            out = self.terrain_part().unwrap_or_else(|| {
                let mut all = self.terrain_msgs(false);
                all.extend(self.place_objects());
                all
            });
        }
        if unshown.pathing {
            out.push(ServerMsg::Overlays(self.overlays()));
        }
        out.push(ServerMsg::State(self.state(unshown.message)));
        out
    }

    /// The doodads within `reach` cells of one of `spots` (cells), each
    /// with the ground's height under it now.
    fn doodads_near(&self, spots: &[(f32, f32)], reach: f32) -> Vec<(usize, f32)> {
        let (Some(d), Some(doodads)) = (self.drawn.as_ref(), self.placed.doodads.as_ref()) else { return Vec::new() };
        doodads
            .doodads
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                let p = &o.placement;
                let (cx, cy) = ((p.x - d.offset[0]) / 128.0, (p.y - d.offset[1]) / 128.0);
                let near = spots.iter().any(|&(x, y)| (cx - x).abs() <= reach && (cy - y).abs() <= reach);
                near.then(|| Some((i, self.ground_z(p.x, p.y)?))).flatten()
            })
            .collect()
    }

    /// The doodads of `near` moved by as much as the ground under each
    /// has (the stroke undoes it with the terrain).
    fn doodads_follow(&mut self, near: &[(usize, f32)]) {
        let moved: Vec<(usize, f32)> = near
            .iter()
            .filter_map(|&(i, was)| {
                let d = self.placed.doodads.as_ref()?.doodads.get(i)?;
                // A fixed height stays, as in the game.
                if d.flags & crate::placed::FIXED_Z != 0 {
                    return None;
                }
                let p = &d.placement;
                let by = self.ground_z(p.x, p.y)? - was;
                (by.abs() > 0.001).then_some((i, by))
            })
            .collect();
        if moved.is_empty() {
            return;
        }
        let Some(doodads) = self.placed.doodads.as_mut() else { return };
        self.edits.stroke_doodads(&doodads.doodads);
        for (i, by) in moved {
            doodads.doodads[i].placement.z += by;
        }
    }

    /// A stroke done, nothing shown: the next one is there already.
    pub fn stroke_done(&mut self) {
        self.lift_doodads();
        self.edits.end();
        self.group_drag = None;
        self.group_room = None;
        self.place_stroke = None;
        self.group_shifted = None;
        self.thing_drag = None;
    }

    /// A stroke done: what's not shown of it, and what follows the terrain
    /// once it's done (the bounds' lines, the minimap) worked out again
    /// after a terrain brush's.
    pub fn stroke_end(&mut self) -> Vec<ServerMsg> {
        self.stroke_done();
        let mut out = self.show();
        if std::mem::take(&mut self.terrain_stroke) {
            out.insert(out.len() - 1, ServerMsg::Overlays(self.overlays()));
        }
        out
    }

    /// Undo (or redo): the terrain as it was, worked out again.
    pub fn undo(&mut self, redo: bool) -> Vec<ServerMsg> {
        let target = crate::edit::Target { terrain: &mut self.terrain, files: &mut self.placed, info: &mut self.info };
        let done = if redo { self.edits.redo(target) } else { self.edits.undo(target) };
        let mut out = Vec::new();
        if let Some(what) = done
            && let Some(all) = self.undone(&what, &mut out)
        {
            return all;
        }
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// The history window's list: the steps undo goes back through, then
    /// redo's, the next of each first.
    pub fn history_msg(&self) -> ServerMsg {
        let (undo, redo) = self.edits.history();
        ServerMsg::History { undo: undo.into_iter().rev().collect(), redo: redo.into_iter().rev().collect() }
    }

    /// `steps` undone (or redone) at once: the history window's click.
    pub fn history_go(&mut self, redo: bool, steps: u32) -> Vec<ServerMsg> {
        let mut out = Vec::new();
        for _ in 0..steps.max(1) {
            if self.edits.next(redo).is_none() {
                break;
            }
            out.extend(self.undo(redo));
        }
        if out.is_empty() {
            out.push(ServerMsg::State(self.state(String::new())));
        }
        out
    }

    /// What the page is told after `what` was undone or redone, into
    /// `out`; or all of it (the whole terrain: the map drawn again).
    fn undone(&mut self, what: &crate::edit::Snapshot, out: &mut Vec<ServerMsg>) -> Option<Vec<ServerMsg>> {
        match what {
            crate::edit::Snapshot::Regions(_) | crate::edit::Snapshot::Cameras(_) | crate::edit::Snapshot::Pathing(_) => out.push(ServerMsg::Overlays(self.overlays())),
            crate::edit::Snapshot::Laid(_) => {
                out.push(ServerMsg::Overlays(self.overlays()));
                out.push(ServerMsg::MapSettings(self.map_settings()));
            }
            crate::edit::Snapshot::Sounds(_) => out.push(self.sounds_msg()),
            crate::edit::Snapshot::Book(b, _) => out.push(self.constants_msg(*b)),
            crate::edit::Snapshot::Strings(_) => {
                self.strings_changed();
                out.push(self.info_msg());
                out.push(self.map_msg());
                // The game interface's texts are often the map's strings.
                out.push(self.constants_msg(crate::constants::Book::Skin));
            }
            crate::edit::Snapshot::Info(_) => {
                out.push(self.info_msg());
                out.push(self.map_msg());
                out.extend(self.info_changed());
                out.push(ServerMsg::Overlays(self.overlays()));
            }
            crate::edit::Snapshot::Many(all) => {
                for s in all {
                    if let Some(whole) = self.undone(s, out) {
                        return Some(whole);
                    }
                }
            }
            crate::edit::Snapshot::Objects(kind, _) => {
                let k = crate::objdata::KINDS.iter().position(|x| x == kind).unwrap_or(0) as u8;
                out.push(self.object_list(k));
                out.extend(self.object_types_changed(*kind));
            }
            crate::edit::Snapshot::Whole(_) => {
                let changed = self.tileset_letter() != self.terrain.tileset;
                self.retileset(changed);
                return Some(self.redraw(changed, String::new()));
            }
            crate::edit::Snapshot::Terrain(..) => {
                out.extend(self.terrain_msgs(false));
                out.extend(self.place_objects());
                out.push(ServerMsg::Overlays(self.overlays()));
            }
            _ => out.extend(self.place_objects()),
        }
        None
    }

    /// The pathing the map's files make as they are now.
    pub fn made_pathing(&mut self) -> wpm_rs::Pathing {
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        crate::pathing::compute(&self.game, &self.terrain, &self.tileset, types, &self.placed)
    }

    /// Has a build of the project's the baked shadows in its map
    /// (`build::has_shadows`)?
    fn has_shadows(&self) -> bool {
        self.project.builds.is_empty() || self.project.builds.iter().any(|b| wc3_server::build::has_shadows(&self.project, b))
    }

    /// The shadows the map's files make as they are now
    /// (`war3map.shd`, `crate::shadows`); once drawn (`draw` reads what's
    /// placed).
    pub fn made_shadows(&mut self) -> shd_rs::Shadows {
        self.shadows_made(true)
    }

    /// `made_shadows`; without `billboards`, those things' faces that turn
    /// to the camera cast none (`wc3-we`'s way: it has no camera).
    pub fn shadows_made(&mut self, billboards: bool) -> shd_rs::Shadows {
        self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let mut cliffs = cliffs_of(&self.game, &mut self.files, &self.terrain, &self.tileset);
        let (under, specials) = self.specials();
        cliffs.without(&under, self.terrain.width as usize);
        self.grounds();
        let (_, grounds, ..) = self.ground_cache.as_ref().expect("read just now");
        let draw = Draw::new(&self.terrain, grounds, cliffs.tile_flags.clone(), &|_| false, 0.0);
        let ground = crate::shadows::Ground { terrain: &self.terrain, draw: &draw, cliffs: &cliffs, specials: &specials };
        crate::shadows::compute(&self.game, self.types.as_ref().expect("loaded"), &ground, &self.placed, billboards)
    }

    /// What World Editor makes again on save, made from the map's files
    /// as they are now and written where they came from (as `save`
    /// writes): the pathing (`war3map.wpm`, made anew: what a
    /// brush painted is lost, the files having changed outside the editor
    /// leaving nothing to tell it by, but where it's kept as its text,
    /// which says it), the minimap's picture
    /// (`war3mapMap.blp`), its icons (`war3map.mmp`) and the shadows
    /// (`war3map.shd`; asked for, whatever the builds have). Each written
    /// file, or why the first that wasn't.
    pub fn derive(&mut self, pathing: bool, minimap: bool, icons: bool, shadows: bool) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        if pathing {
            // (Kept as its text, it says what's painted: that stays.)
            let mut paint = crate::pathing::Manual::default();
            if self.placed.painted.is_some() {
                self.pathing_in_step();
                paint = self.placed.paint.clone();
            }
            let made = self.made_pathing();
            self.placed.paint = paint;
            let mut now = made.clone();
            self.placed.paint.apply(&mut now);
            self.placed.pathing = Some(now.clone());
            self.placed.pathing_made = Some(made);
            let bytes = now.to_bytes().map_err(|e| format!("war3map.wpm: {e}"))?;
            let h = hash(&bytes);
            let to = self.write_file("war3map.wpm", bytes)?;
            self.disk.insert("war3map.wpm", Some(on_disk(&to, h)));
            out.push(to.display().to_string());
            self.edits.dirty.pathing = false;
        }
        if minimap {
            let b = self.minimap_blp().map_err(|e| format!("war3mapMap.blp: {e}"))?;
            out.push(self.write_derived("war3mapMap.blp", b)?.display().to_string());
        }
        if icons {
            let b = self.minimap_icons().map_err(|e| format!("war3map.mmp: {e}"))?;
            out.push(self.write_derived("war3map.mmp", b)?.display().to_string());
        }
        if shadows {
            let made = self.made_shadows();
            out.push(self.write_derived(SHADOWS, made.to_bytes())?.display().to_string());
            self.baked = Some(made);
        }
        Ok(out)
    }

    /// `save`, what none of the roots has put in `root` (a folder or a
    /// map: one of the roots, or one the project adds).
    pub fn save_into(&mut self, root: PathBuf) -> Vec<ServerMsg> {
        self.save_into = Some(root);
        let out = self.save();
        self.save_into = None;
        out
    }

    /// What isn't in the map's roots, for the editor to ask where it
    /// goes: `what` and each name, then the roots.
    pub fn missing_msg(&self, what: &str, names: &[String]) -> ServerMsg {
        missing_msg(&self.project, what, names)
    }

    pub fn save(&mut self) -> Vec<ServerMsg> {
        self.missing.borrow_mut().clear();
        // The pathing made again, as World Editor makes it when it saves,
        // with what a brush painted over it.
        let d = self.edits.dirty;
        let mut pathing_redone = false;
        if d.terrain || d.doodads || d.pathing {
            let before = self.placed.pathing.clone();
            self.pathing_in_step();
            pathing_redone = self.placed.pathing != before;
            // (Its text open in VS Code: the document saves it.)
            self.edits.dirty.pathing = !self.docs.contains_key("war3map.wpm");
        }
        if d.terrain || d.doodads || d.units || d.info {
            self.edits.dirty.minimap = true;
        }
        if (d.terrain || d.doodads) && self.has_shadows() {
            self.edits.dirty.baked = true;
        }
        let dirty = self.edits.dirty;
        // The pieces with a text form open: VS Code saves them.
        let docs: Vec<String> = self.docs.values().map(|(p, _)| p.clone()).collect();
        let mut saved = Vec::new();
        let mut failed = Vec::new();
        let files: [FileToSave; 10] = [
            (dirty.terrain, "war3map.w3e", self.terrain.to_bytes().map_err(|e| e.to_string())),
            (dirty.doodads, "war3map.doo", self.placed.doodads.as_ref().map_or(Ok(Vec::new()), |d| d.to_bytes().map_err(|e| e.to_string()))),
            (dirty.units, "war3mapUnits.doo", self.placed.units.as_ref().map_or(Ok(Vec::new()), |u| u.to_bytes().map_err(|e| e.to_string()))),
            (dirty.regions, "war3map.w3r", self.placed.regions.as_ref().map_or(Ok(Vec::new()), |r| r.to_bytes().map_err(|e| e.to_string()))),
            (dirty.pathing, "war3map.wpm", self.placed.pathing.as_ref().map_or(Ok(Vec::new()), |p| p.to_bytes().map_err(|e| e.to_string()))),
            (dirty.cameras && self.placed.cameras.is_some(), "war3map.w3c", self.placed.cameras.as_ref().map_or(Ok(Vec::new()), |c| c.to_bytes().map_err(|e| e.to_string()))),
            (dirty.sounds && self.placed.sounds.is_some(), "war3map.w3s", self.placed.sounds.as_ref().map_or(Ok(Vec::new()), |n| n.to_bytes().map_err(|e| e.to_string()))),
            (dirty.strings && self.placed.strings.is_some(), "war3map.wts", Ok(self.piece_bytes("war3map.wts").unwrap_or_default())),
            (dirty.info && self.info.is_some(), "war3map.w3i", self.info.as_ref().map_or(Ok(Vec::new()), |i| i.to_bytes().map_err(|e| e.to_string()))),
            (dirty.shadows && self.shadows.is_some(), "war3map.shd", Ok(self.shadows.as_ref().map_or(Vec::new(), |s| s.to_bytes()))),
        ];
        for (i, (changed, name, bytes)) in files.into_iter().enumerate() {
            if !changed {
                continue;
            }
            match bytes.and_then(|b| {
                let h = hash(&b);
                let to = self.write_file(name, b)?;
                // Our own: not a change on disk.
                if let Some(piece) = Self::PIECES.iter().find(|p| **p == name) {
                    self.disk.insert(piece, Some(on_disk(&to, h)));
                }
                Ok(to)
            }) {
                Ok(to) => {
                    saved.push(to.display().to_string());
                    let d = &mut self.edits.dirty;
                    *[&mut d.terrain, &mut d.doodads, &mut d.units, &mut d.regions, &mut d.pathing, &mut d.cameras, &mut d.sounds, &mut d.strings, &mut d.info, &mut d.shadows][i] = false;
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        // The tiles' own pathing, with the cells it made.
        let kept = wc3_server::tile_pathing::of(&self.project.root);
        if kept != self.placed.tile_pathing && !self.edits.dirty.pathing {
            let (path, rules) = (self.tiles_path(), &self.placed.tile_pathing);
            match write_kept(&path, rules.is_empty(), wc3_server::tile_pathing::write(rules)) {
                Ok(()) => {
                    self.tiles_disk = rules.clone();
                    saved.push(path.display().to_string());
                }
                Err(e) => {
                    self.edits.dirty.pathing = true;
                    failed.push(format!("tiles.bni: {e}"));
                }
            }
        }
        // The minimap's picture and icons, as World Editor makes them
        // again on save: what they show changed (the terrain, the doodads,
        // the units, the playable area), now or at a save that couldn't
        // write them. Into `.generated` (`write_derived`), nothing asked.
        if dirty.minimap {
            let mut done = true;
            for (name, bytes) in [("war3mapMap.blp", self.minimap_blp()), ("war3map.mmp", self.minimap_icons())] {
                match bytes.and_then(|b| self.write_derived(name, b)) {
                    Ok(to) => saved.push(to.display().to_string()),
                    Err(e) => {
                        done = false;
                        failed.push(format!("{name}: {e}"))
                    }
                }
            }
            if done {
                self.edits.dirty.minimap = false;
            }
        }
        // And the shadows, by the terrain and the doodads.
        let rebaked = dirty.baked;
        if rebaked {
            let made = self.made_shadows();
            match self.write_derived(SHADOWS, made.to_bytes()) {
                Ok(to) => {
                    saved.push(to.display().to_string());
                    self.edits.dirty.baked = false;
                }
                Err(e) => failed.push(format!("{SHADOWS}: {e}")),
            }
            self.baked = Some(made);
        }
        // The gameplay constants and the game interface: the map's own
        // written, the game's again (Use Custom ... off) no file. Not one
        // whose text form is open: VS Code saves that.
        for book in crate::constants::BOOKS {
            let (i, name) = (book.index(), book.file());
            if !self.edits.dirty.books[i] || self.docs.contains_key(name) {
                continue;
            }
            let done = match self.placed.books[i].clone() {
                Some(text) => {
                    let h = hash(text.as_bytes());
                    self.write_file(name, text.into_bytes()).map(|to| {
                        self.disk.insert(name, Some(h));
                        to.display().to_string()
                    })
                }
                None => self.delete_file(name).inspect(|_| {
                    self.disk.insert(name, None);
                }),
            };
            match done {
                Ok(said) => {
                    if !said.is_empty() {
                        saved.push(said);
                    }
                    self.edits.dirty.books[i] = false;
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        for kind in crate::objdata::KINDS {
            let bit = crate::objdata::bit(kind);
            if self.edits.dirty.objects & bit == 0 {
                continue;
            }
            let name = crate::objdata::file_name(kind);
            let bytes = self.placed.objects.get(&kind).map_or(Ok(None), |d| d.to_bytes().map(Some).map_err(|e| e.to_string()));
            // A file the edits emptied out of a map that had none: none.
            let Ok(Some(bytes)) = bytes else {
                if let Err(e) = bytes {
                    failed.push(format!("{name}: {e}"));
                } else {
                    self.edits.dirty.objects &= !bit;
                }
                continue;
            };
            let h = hash(&bytes);
            match self.write_file(&name, bytes) {
                Ok(to) => {
                    if let Some(piece) = Self::PIECES.iter().find(|p| **p == name) {
                        self.disk.insert(piece, Some(h));
                    }
                    saved.push(to.display().to_string());
                    self.edits.dirty.objects &= !bit;
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        let missing = std::mem::take(&mut *self.missing.borrow_mut());
        if missing.is_empty() {
            saved.splice(0..0, std::mem::take(&mut self.saved_before));
        } else {
            self.saved_before.extend(saved.iter().cloned());
        }
        let message = match (saved.is_empty(), failed.is_empty()) {
            (_, false) if !missing.is_empty() && missing.len() == failed.len() => format!(
                "{}: in none of the map's roots; say where to create {}",
                missing.join(", "),
                if missing.len() == 1 { "it" } else { "them" }
            ),
            (_, false) => format!("Not saved: {}", failed.join("; ")),
            (true, true) => "Nothing to save.".to_string(),
            (false, true) => format!("Saved {}", saved.join(", ")),
        };
        let mut out = Vec::new();
        if pathing_redone {
            out.push(ServerMsg::Overlays(self.overlays()));
        }
        if rebaked {
            out.push(ServerMsg::Light(self.light()));
        }
        if !docs.is_empty() {
            out.push(ServerMsg::SaveDocs(docs));
        }
        if !missing.is_empty() {
            out.push(self.missing_msg("save", &missing));
        }
        out.push(ServerMsg::State(self.state(message)));
        out
    }

    /// Writes `bytes` as the map's file `name` where it came from: a root
    /// folder's file, or into the root map; one only the game has (or
    /// none has) into the root `SaveInto` named, else nowhere: it's noted
    /// (`missing`) for the editor to ask where. Where it went.
    /// A file World Editor makes on save (the minimap's, the shadows) written: into
    /// the project's `.generated`, the one place of what's made of the
    /// project's files (a root's copy is never read by the build), kept
    /// out of the repository; nothing asked.
    fn write_derived(&self, name: &str, bytes: Vec<u8>) -> Result<PathBuf, String> {
        let dir = project::generated_folder(&self.project.root).map_err(|e| format!("{}: {e}", self.project.root.join(project::GENERATED).display()))?;
        let path = dir.join(name);
        std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    fn write_file(&mut self, name: &str, bytes: Vec<u8>) -> Result<PathBuf, String> {
        let to = self.write_where_it_is(name, bytes)?;
        // A map written over: its files lie elsewhere in it now, and the
        // next would be found in none of the roots.
        if let Some(map) = to.ancestors().find(|p| wc3_server::map::is_map_name(p) && p.is_file()) {
            let roots: Vec<PathBuf> = self.project.roots.iter().filter(|r| project::normalize(r) == project::normalize(map)).cloned().collect();
            for root in roots {
                self.game.reopen(&root)?;
            }
        }
        Ok(to)
    }

    fn write_where_it_is(&self, name: &str, bytes: Vec<u8>) -> Result<PathBuf, String> {
        let roots: Vec<PathBuf> = self.project.roots.iter().map(|r| project::normalize(r)).collect();
        let source = self.game.find(name);
        let into_map = |map: &Path| -> Result<PathBuf, String> {
            let path = map.join(name);
            wc3_server::mapfs::MapFs::default().write(&path, bytes.clone(), true, true).map_err(|e| format!("{}: {e:?}", path.display()))?;
            Ok(path)
        };
        let into_root = |root: &Path| -> Result<PathBuf, String> {
            if wc3_server::map::is_map_name(root) {
                into_map(root)
            } else {
                // `Sound\\Custom\\Rain.wav`: its folders made.
                let path = name.split(['\\', '/']).fold(root.to_path_buf(), |p, part| p.join(part));
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(path)
            }
        };
        match source {
            Some(wc3_server::game::Source::File(file)) if roots.iter().any(|r| project::normalize(&file).starts_with(r)) => {
                // Kept as its text: that written, only its lines that change.
                if wc3_server::text_form::binary_of(&file.to_string_lossy()).is_some() {
                    // (The terrain's text open in VS Code: its document
                    // saves it, the points are the editor's.)
                    let open = self.docs.get(name).is_some_and(|(p, _)| p.eq_ignore_ascii_case(&file.to_string_lossy()));
                    if name == "war3map.wpm" {
                        // (By what's painted: what it's made of may not be
                        // on disk yet.)
                        if let Some(Err(e)) = &self.placed.painted {
                            return Err(format!("{e} (it's kept as it is: mend it first)"));
                        }
                        let paint = self.paint_file().ok_or("no pathing")?;
                        wc3_server::text_form::save_paint(&file, &paint)?;
                    } else if open && name == "war3map.w3e" {
                        wc3_server::text_form::save_points(&file, &bytes)?;
                    } else {
                        wc3_server::text_form::save(&file, &bytes, &self.game)?;
                    }
                    return Ok(file);
                }
                std::fs::write(&file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
                Ok(file)
            }
            Some(wc3_server::game::Source::Archive(map)) if roots.contains(&project::normalize(&map)) => into_map(&map),
            _ => match &self.save_into {
                Some(root) => into_root(root),
                None => {
                    self.missing.borrow_mut().push(name.to_string());
                    Err(NOT_IN_ROOTS.into())
                }
            },
        }
    }

    /// What the object palette offers: every type of doodad, destructable,
    /// unit and item, the game's and the map's (its object data), with
    /// its name and group (a unit's race, a doodad's or destructable's
    /// category, an item's class); those World Editor hides (`Placeable
    /// In Editor` off: dummies, the game's own) marked `hidden`, the
    /// palette's to show when asked: the game places them all the same.
    pub fn object_palette(&mut self) -> Vec<ObjectEntry> {
        self.name_enums();
        let types = self.types.as_ref();
        // No type of the tables': a player's, first of the units.
        let mut out = vec![ObjectEntry { kind: 2, id: crate::placed::START_LOCATION.into(), name: self.start_location(), group: "player".into(), custom: false, hidden: false }];
        for (code, kind) in crate::placed::PLACED_CODES.iter().enumerate() {
            let Some(objects) = self.names.objects.of.get(kind) else { continue };
            for (id, named) in objects {
                let get = |k: &str| types.and_then(|t| t.get(*kind, id, k)).unwrap_or_default().to_string();
                let hidden = get("hiddenInEditor") == "1" || get("inEditor") == "0";
                let group = match kind {
                    w3abdhqtu_rs::Kind::Unit => self.enum_name(&format!("unitRace:{}", get("race").to_ascii_lowercase()), &get("race")),
                    w3abdhqtu_rs::Kind::Item => self.enum_name(&format!("itemClass:{}", get("class").to_ascii_lowercase()), &get("class")),
                    _ => self.enum_name(&category_key(*kind, &get("category")), &get("category")),
                };
                // Shown as text: the game's colours left out.
                let name = wc3_server::names::plain(&named.shown());
                out.push(ObjectEntry { kind: code as u8, id: id.clone(), name, group, custom: named.custom, hidden });
            }
        }
        out
    }

    /// The icons of types (`kind` as the object palette's, id), each its
    /// `Art` (a unit's or an item's button, the map's object data's
    /// over the game's) at 32 pixels or less, read once; none for a type
    /// without one (doodads, destructables).
    pub fn icons(&mut self, wanted: &[(u8, String)]) -> Vec<IconEntry> {
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        wanted
            .iter()
            .map(|(kind, id)| {
                let k = crate::placed::PLACED_CODES.get(*kind as usize).copied().unwrap_or(w3abdhqtu_rs::Kind::Doodad);
                // A list (`Art=a.blp,b.blp`): its first; kind 255: a path.
                let art = if *kind == 255 {
                    Some(id.clone())
                } else if id == crate::placed::START_LOCATION {
                    crate::placed::world_edit_art(&self.game, "StartLocationIcon")
                } else { types.get(k, id, "Art").map(|a| a.split(',').next().unwrap_or(a).trim().to_string())
                };
                let icon = art.and_then(|path| {
                    let path = crate::tileset::with_extension(&path);
                    self.icon_cache
                        .entry(path.to_ascii_lowercase())
                        .or_insert_with(|| {
                            crate::textures::capped(&self.game, &path, 32)
                                .ok()
                                .map(|(w, h, rgba)| crate::textures::Icon { width: w, height: h, rgba })
                        })
                        .clone()
                });
                IconEntry { kind: *kind, id: id.clone(), icon: icon.unwrap_or_default() }
            })
            .collect()
    }

    /// The map's pieces the editor changes, by name.
    pub const PIECES: [&'static str; 18] = [
        "war3map.w3e",
        "war3map.doo",
        "war3mapUnits.doo",
        "war3map.w3r",
        "war3map.wpm",
        "war3map.w3c",
        "war3map.w3s",
        "war3map.w3u",
        "war3map.w3t",
        "war3map.w3b",
        "war3map.w3d",
        "war3map.w3a",
        "war3map.w3h",
        "war3map.w3q",
        "war3map.wts",
        "war3map.w3i",
        "war3mapMisc.txt",
        "war3mapSkin.txt",
    ];

    /// Each piece's bytes as the layers have it now, hashed (`None`: no
    /// layer has it).
    fn disk_hashes(game: &Game) -> std::collections::HashMap<&'static str, Option<u64>> {
        // (The pathing's text by itself: what's made with it changes with
        // the terrain.)
        let read = |n: &str| game.form(n).filter(|_| n == "war3map.wpm").map(|(t, _)| t).or_else(|| game.read(n).map(|(b, _)| b));
        Self::PIECES.iter().map(|n| (*n, read(n).map(|b| hash(&b)))).collect()
    }

    /// Files changed on disk (`paths`): the map's pieces, `tiles.bni`.
    pub fn disk_changed(&mut self, paths: &[PathBuf]) -> Vec<ServerMsg> {
        let mut out = self.pieces_changed(paths);
        out.extend(self.rules_changed(paths));
        out
    }

    /// `tiles.bni` changed on disk (by hand, or by what a `Terrain.slk`
    /// taken away left): the tiles changed in it taken in, as a step to
    /// undo; the editor's own of the others stay, and what's painted.
    fn rules_changed(&mut self, paths: &[PathBuf]) -> Vec<ServerMsg> {
        let file = project::normalize(&self.tiles_path());
        if self.drawn.is_none() || !paths.iter().any(|p| project::normalize(p) == file) {
            return Vec::new();
        }
        let now = wc3_server::tile_pathing::of(&self.project.root);
        let before = std::mem::replace(&mut self.tiles_disk, now.clone());
        let mut rules = self.placed.tile_pathing.clone();
        for id in before.keys().chain(now.keys()).filter(|id| before.get(*id) != now.get(*id)) {
            match now.get(id) {
                Some(f) => rules.insert(id.clone(), *f),
                None => rules.remove(id),
            };
        }
        if rules == self.placed.tile_pathing {
            return Vec::new();
        }
        self.edits.record(crate::edit::Laid::of(&self.placed));
        self.pathing_in_step();
        self.placed.tile_pathing = rules;
        self.pathing_in_step();
        vec![
            ServerMsg::Overlays(self.overlays()),
            ServerMsg::MapSettings(self.map_settings()),
            ServerMsg::State(self.state("Read again, changed on disk: tiles.bni.".into())),
        ]
    }

    /// Files changed on disk (`paths`): if any is in a root, the pieces
    /// read again through the layers as they are now; each that changed
    /// (not by this editor's save) taken in when it has no changes of
    /// the editor's, else said: the editor's kept, Reload takes the
    /// disk's. The page gets what changed of it.
    fn pieces_changed(&mut self, paths: &[PathBuf]) -> Vec<ServerMsg> {
        let roots: Vec<PathBuf> = self.project.roots.iter().map(|r| project::normalize(r)).collect();
        let ours = |p: &PathBuf| {
            let p = project::normalize(p);
            roots.iter().any(|r| p == *r || p.starts_with(r))
        };
        if !paths.iter().any(ours) {
            return Vec::new();
        }
        // (In the data set the map's info has here; a changed one's after
        // it's taken in.)
        let (game, _) = Lookup::of(&self.project).open_as(self.game.by_map());
        let now = Self::disk_hashes(&game);
        let changed: Vec<&str> = Self::PIECES.iter().copied().filter(|n| now.get(n) != self.disk.get(n)).collect();
        // A text that doesn't read (being written, a merge's marks): what
        // the editor has stays till it does.
        let (broken, changed): (Vec<&str>, Vec<&str>) = changed.into_iter().partition(|n| game.form_error(n).is_some());
        let broken = broken.iter().filter_map(|n| game.form_error(n)).collect::<Vec<_>>().join("; ");
        if changed.is_empty() {
            return if broken.is_empty() { Vec::new() } else { vec![ServerMsg::State(self.state(broken))] };
        }
        self.game = game;
        // The game's values may be what changed.
        self.constants = [None, None];
        let d = self.edits.dirty;
        let dirty = |n: &str| match n {
            "war3map.w3e" => d.terrain,
            "war3map.doo" => d.doodads,
            "war3mapUnits.doo" => d.units,
            "war3map.w3r" => d.regions,
            "war3map.w3c" => d.cameras,
            "war3map.w3s" => d.sounds,
            "war3map.wts" => d.strings,
            "war3map.w3i" => d.info,
            n if crate::constants::BOOKS.iter().any(|b| b.file() == n) => crate::constants::BOOKS.iter().any(|b| b.file() == n && d.books[b.index()]),
            n if crate::objdata::kind_of(n).is_some() => d.objects & crate::objdata::bit(crate::objdata::kind_of(n).unwrap()) != 0,
            _ => d.pathing,
        };
        let (kept, taken): (Vec<&str>, Vec<&str>) = changed.iter().partition(|n| dirty(n));
        let (files, notes) = crate::placed::Files::read(&self.game);
        self.notes.extend(notes);
        let mut terrain = false;
        for name in &taken {
            self.disk.insert(name, now[name]);
            match *name {
                "war3map.w3e" => {
                    match self.game.read(name).map(|(b, _)| w3e_rs::parse(&b)) {
                        Some(Ok(t)) => {
                            self.terrain = t;
                            terrain = true;
                        }
                        _ => continue,
                    }
                }
                "war3map.doo" => self.placed.doodads = files.doodads.clone(),
                "war3mapUnits.doo" => self.placed.units = files.units.clone(),
                "war3map.w3r" => self.placed.regions = files.regions.clone(),
                "war3map.w3c" => self.placed.cameras = files.cameras.clone(),
                "war3map.w3s" => self.placed.sounds = files.sounds.clone(),
                "war3map.wts" => {
                    self.placed.strings = files.strings.clone();
                    self.strings_changed();
                }
                n if crate::constants::BOOKS.iter().any(|b| b.file() == n) => {
                    for b in crate::constants::BOOKS.iter().filter(|b| b.file() == n) {
                        self.placed.books[b.index()] = files.books[b.index()].clone();
                    }
                }
                "war3map.w3i" => {
                    if let Some(Ok(i)) = self.game.read(name).map(|(b, _)| w3i_rs::parse(&b)) {
                        self.info = Some(i);
                    }
                }
                n if crate::objdata::kind_of(n).is_some() => {
                    let kind = crate::objdata::kind_of(n).unwrap();
                    match files.objects.get(&kind) {
                        Some(d) => self.placed.objects.insert(kind, d.clone()),
                        None => self.placed.objects.remove(&kind),
                    };
                }
                _ => {
                    self.placed.pathing = files.pathing.clone();
                    self.placed.pathing_made = None;
                    self.placed.painted = files.painted.clone();
                    self.placed.paint = Default::default();
                }
            }
        }
        let mut out = Vec::new();
        if self.art_follows() {
            out.extend(self.art_msgs());
        } else if terrain {
            out.extend(self.terrain_msgs(false));
        }
        if !taken.is_empty() {
            out.extend(self.place_objects());
            if self.placed.pathing_made.is_none() {
                self.lay_pathing();
            }
            out.push(ServerMsg::Overlays(self.overlays()));
            out.push(self.sounds_msg());
            if taken.contains(&"war3map.w3i") {
                out.push(self.info_msg());
                out.push(self.map_msg());
                out.extend(self.info_changed());
            }
            for book in crate::constants::BOOKS {
                // (The interface's texts often the map's strings.)
                if taken.contains(&book.file()) || (book == crate::constants::Book::Skin && taken.contains(&"war3map.wts")) {
                    out.push(self.constants_msg(book));
                }
            }
            for name in &taken {
                if let Some(kind) = crate::objdata::kind_of(name) {
                    let k = crate::objdata::KINDS.iter().position(|x| *x == kind).unwrap_or(0) as u8;
                    out.push(self.object_list(k));
                    out.extend(self.object_types_changed(kind));
                }
            }
        }
        let message = match (taken.is_empty(), kept.is_empty()) {
            (_, false) => format!("Changed on disk: {}; your changes to it kept (Reload takes the disk's).", kept.join(", ")),
            (false, true) => format!("Read again, changed on disk: {}.", taken.join(", ")),
            _ => String::new(),
        };
        let message = [message, broken].into_iter().filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ");
        out.push(ServerMsg::State(self.state(message)));
        out
    }

    /// The pieces that have a text form (`war3map.w3e`, `war3map.doo`,
    /// `war3mapUnits.doo`, `war3map.w3r`, `war3map.w3c`, `war3map.w3s`), each with the path its file
    /// is at (or would be written to): what the page's text forms are
    /// matched by.
    pub fn follow(&self) -> Vec<(String, String)> {
        // (The pathing has a text only where it's kept so.)
        let has = |n: &str, p: &str| n != "war3map.wpm" || wc3_server::text_form::binary_of(p).is_some();
        Self::PIECES.iter().filter_map(|n| Some((n.to_string(), self.path_of(n)?.display().to_string()))).filter(|(n, p)| has(n, p)).collect()
    }

    /// Where the map's file `name` is (on disk, or inside a root map), or
    /// would be written: the top root's.
    fn path_of(&self, name: &str) -> Option<PathBuf> {
        let roots: Vec<PathBuf> = self.project.roots.iter().map(|r| project::normalize(r)).collect();
        Some(match self.game.find(name) {
            Some(wc3_server::game::Source::File(f)) if roots.iter().any(|r| project::normalize(&f).starts_with(r)) => f,
            Some(wc3_server::game::Source::Archive(map)) if roots.contains(&project::normalize(&map)) => map.join(name),
            _ => roots.last()?.join(name),
        })
    }

    /// A piece's bytes as the editor has it.
    fn piece_bytes(&self, name: &str) -> Option<Vec<u8>> {
        match name {
            "war3map.doo" => self.placed.doodads.as_ref()?.to_bytes().ok(),
            "war3mapUnits.doo" => self.placed.units.as_ref()?.to_bytes().ok(),
            "war3map.w3r" => self.placed.regions.as_ref()?.to_bytes().ok(),
            "war3map.w3c" => self.placed.cameras.as_ref()?.to_bytes().ok(),
            "war3map.w3s" => self.placed.sounds.as_ref()?.to_bytes().ok(),
            "war3map.w3i" => self.info.as_ref()?.to_bytes().ok(),
            "war3map.wts" => self.placed.strings.as_ref().map(|(text, bom)| format!("{}{text}", if *bom { "\u{FEFF}" } else { "" }).into_bytes()),
            n if book_of(n).is_some() => self.placed.books[book_of(n)?.index()].clone().map(String::into_bytes),
            n if crate::objdata::kind_of(n).is_some() => self.placed.objects.get(&crate::objdata::kind_of(n)?)?.to_bytes().ok(),
            "war3map.w3e" => self.terrain.to_bytes().ok(),
            _ => None,
        }
    }

    /// A piece's text form, as the editor has it (`name` its file's, for
    /// the layout `war3map.w3i` beside it says).
    fn piece_text(&mut self, name: &'static str, path: &str) -> Option<String> {
        let bytes = self.piece_bytes(name)?;
        if wc3_server::text_form::binary_of(path).is_some() {
            // Kept as its text: the author's, with what's changed.
            let old = std::fs::read(path).ok().map(wc3_server::document::decode)?;
            return wc3_server::text_form::updated(path, &old, &bytes, &self.game).ok();
        }
        let text = if name == "war3map.wts" {
            // The file is its own text form (without its byte order mark).
            return self.placed.strings.as_ref().map(|(t, _)| t.clone());
        } else if let Some(book) = book_of(name) {
            // The file is its own text form too.
            return self.placed.books[book.index()].clone();
        } else if let Some(kind) = crate::objdata::kind_of(name) {
            self.object_tables.load(&self.game, kind);
            wc3_server::objects::convert(wc3_server::objects::TO_TEXT, path, &bytes, &self.object_tables.meta[&kind])
        } else if name == "war3map.w3r" {
            wc3_server::regions::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        } else if name == "war3map.w3c" {
            wc3_server::cameras::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        } else if name == "war3map.w3s" {
            wc3_server::sounds::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        } else if name == "war3map.w3i" {
            wc3_server::mapinfo::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        } else if name == "war3map.w3e" {
            wc3_server::terrain::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        } else {
            wc3_server::placement::convert(wc3_server::objects::TO_TEXT, path, &bytes)
        };
        text.ok().and_then(|t| String::from_utf8(t).ok())
    }

    /// The text of a piece's text form, opened or changed in VS Code: taken
    /// in as that piece (an undo), unless it's what the editor gave it or
    /// it has an error (said).
    pub fn text_changed(&mut self, path: &str, text: &str) -> Vec<ServerMsg> {
        let Some((name, _)) = self.follow().into_iter().find(|(_, p)| p.eq_ignore_ascii_case(path)) else { return Vec::new() };
        let name: &'static str = Self::PIECES.iter().find(|p| **p == name).copied().unwrap();
        let echo = self.docs.get(name).is_some_and(|(_, last)| last == text);
        self.docs.insert(name, (path.to_string(), text.to_string()));
        if !echo {
            self.doc_bytes.remove(name);
        }
        if name == "war3map.wpm" {
            return if echo { Vec::new() } else { self.paint_text_changed(text) };
        }
        // (Kept as its text: the same when it reads as the same file.
        // The terrain's is its header, told when it's put on.)
        let same = if wc3_server::text_form::points_of(path).is_some() && name == "war3map.w3e" {
            false
        } else if wc3_server::text_form::binary_of(path).is_some() {
            !echo && self.doc_reads(name).is_some_and(|t| self.piece_bytes(name).is_some_and(|b| t == b))
        } else {
            !echo && self.piece_text(name, path).as_deref() == Some(text)
        };
        if echo || same {
            return Vec::new();
        }
        if name == "war3map.w3e" {
            return self.terrain_text_changed(text);
        }
        if let Some(kind) = crate::objdata::kind_of(name) {
            return self.objects_text_changed(kind, path, text);
        }
        if let Some(book) = book_of(name) {
            let before = self.placed.books[book.index()].replace(text.to_string());
            self.edits.record(crate::edit::Snapshot::Book(book, before));
            let mut out = vec![self.constants_msg(book)];
            out.extend(self.sync_docs());
            out.push(ServerMsg::State(self.state(String::new())));
            return out;
        }
        if name == "war3map.wts" {
            let (src, _) = wts_rs::split_bom(text);
            let bom = self.placed.strings.as_ref().is_some_and(|(_, b)| *b);
            let before = self.placed.strings.replace((src.to_string(), bom));
            self.edits.record(crate::edit::Snapshot::Strings(before));
            self.strings_changed();
            let mut out = self.sync_docs();
            out.push(ServerMsg::State(self.state(String::new())));
            return out;
        }
        let bytes = if name == "war3map.w3r" {
            wc3_server::regions::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes())
        } else if name == "war3map.w3c" {
            wc3_server::cameras::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes())
        } else if name == "war3map.w3s" {
            wc3_server::sounds::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes())
        } else if name == "war3map.w3i" {
            wc3_server::mapinfo::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes())
        } else {
            wc3_server::placement::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes())
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => return vec![ServerMsg::State(self.state(e))],
        };
        let layout = self.placed.layout;
        let taken = match name {
            "war3map.doo" => doo_rs::parse_doodads(&bytes, layout).map(|d| {
                let before = self.placed.doodads.replace(d);
                crate::edit::Snapshot::Doodads(before.map(|d| d.doodads).unwrap_or_default())
            }),
            "war3mapUnits.doo" => doo_rs::parse_units(&bytes, layout).map(|u| {
                let before = self.placed.units.replace(u);
                crate::edit::Snapshot::Units(before.map(|u| u.units).unwrap_or_default())
            }),
            "war3map.w3c" => w3c_rs::parse(&bytes, wc3_server::cameras::layout(std::path::Path::new(path))).map(|c| {
                let before = self.placed.cameras.replace(c);
                crate::edit::Snapshot::Cameras(before.map(|c| c.cameras).unwrap_or_default())
            }),
            "war3map.w3i" => w3i_rs::parse(&bytes).map(|i| {
                let before = self.info.replace(i);
                crate::edit::Snapshot::Info(Box::new(before))
            }),
            "war3map.w3s" => w3s_rs::parse(&bytes).map(|n| {
                let before = self.placed.sounds.replace(n);
                crate::edit::Snapshot::Sounds(before.map(|n| n.sounds).unwrap_or_default())
            }),
            _ => w3r_rs::parse(&bytes).map(|r| {
                let before = self.placed.regions.replace(r);
                crate::edit::Snapshot::Regions(before.map(|r| r.regions).unwrap_or_default())
            }),
        };
        let Ok(before) = taken else { return vec![ServerMsg::State(self.state(format!("Can't read {name}'s text")))] };
        self.edits.record(before);
        let mut out = match name {
            "war3map.w3r" | "war3map.w3c" => vec![ServerMsg::Overlays(self.overlays())],
            "war3map.w3s" => vec![self.sounds_msg()],
            "war3map.w3i" => vec![self.info_msg(), self.map_msg()],
            _ => self.place_objects(),
        };
        if name == "war3map.w3i" {
            out.extend(self.info_changed());
        }
        out.extend(self.sync_docs());
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// An object data file's text form changed: taken in as that kind's
    /// object data (an undo), unless it has an error (said).
    fn objects_text_changed(&mut self, kind: w3abdhqtu_rs::Kind, path: &str, text: &str) -> Vec<ServerMsg> {
        self.object_tables.load(&self.game, kind);
        let data = wc3_server::objects::convert(wc3_server::objects::TO_BYTES, path, text.as_bytes(), &self.object_tables.meta[&kind]).and_then(|b| w3abdhqtu_rs::parse(&b, kind).map_err(|e| e.to_string()));
        let data = match data {
            Ok(d) => d,
            Err(e) => return vec![ServerMsg::State(self.state(e))],
        };
        let before = self.placed.objects.insert(kind, data);
        self.edits.record(crate::edit::Snapshot::Objects(kind, before));
        let k = crate::objdata::KINDS.iter().position(|x| *x == kind).unwrap_or(0) as u8;
        let mut out = vec![self.object_list(k)];
        out.extend(self.object_types_changed(kind));
        out.extend(self.sync_docs());
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// The terrain's text form (its header: tilesets, lists, position,
    /// version; the points aren't in it) changed: put onto the terrain as
    /// the editor has it, undone as one; refused, said, when the text has
    /// an error or the points don't allow it (another size, a tile a
    /// point uses taken out of the list).
    fn terrain_text_changed(&mut self, text: &str) -> Vec<ServerMsg> {
        let parsed = w3e_rs::text::from_text(text);
        let Some(header) = parsed.header else {
            let e = &parsed.errors[0];
            return vec![ServerMsg::State(self.state(format!("war3map.w3e's text, line {}: {}", e.line + 1, e.message)))];
        };
        let mut terrain = self.terrain.clone();
        if let Err(e) = header.apply(&mut terrain) {
            return vec![ServerMsg::State(self.state(format!("war3map.w3e's text: {e}")))];
        }
        if terrain == self.terrain {
            return Vec::new();
        }
        let before = std::mem::replace(&mut self.terrain, terrain);
        let changed = before.tileset != self.terrain.tileset;
        self.edits.record(crate::edit::Snapshot::Whole(Box::new(before)));
        self.retileset(changed);
        self.redraw(changed, String::new())
    }

    /// The pathing's text (what's painted) changed: laid over what's made
    /// as the editor has it, undone as one; refused, said, when it has an
    /// error or is of another size.
    fn paint_text_changed(&mut self, text: &str) -> Vec<ServerMsg> {
        let paint = match wc3_server::pathing::read("war3map.wpm.bni", text) {
            Ok(p) => p,
            Err(e) => return vec![ServerMsg::State(self.state(e))],
        };
        if self.paint_file().as_ref() == Some(&paint) {
            return Vec::new();
        }
        if let Some(made) = &self.placed.pathing_made
            && let Err(e) = wc3_server::pathing::fits(&paint, made)
        {
            return vec![ServerMsg::State(self.state(format!("war3map.wpm.bni: {e}")))];
        }
        self.edits.record(crate::edit::Laid::of(&self.placed));
        self.placed.painted = Some(Ok(paint));
        self.lay_pathing();
        vec![ServerMsg::Overlays(self.overlays()), ServerMsg::State(self.state(String::new()))]
    }

    /// A piece's text form closed: the editor's own again.
    pub fn text_closed(&mut self, path: &str) {
        self.docs.retain(|_, (p, _)| !p.eq_ignore_ascii_case(path));
        self.doc_bytes.retain(|n, _| self.docs.contains_key(n));
    }

    /// The file the open text of `name`, kept on disk as its text, reads as.
    fn doc_reads(&mut self, name: &'static str) -> Option<Vec<u8>> {
        if !self.doc_bytes.contains_key(name) {
            let (path, text) = self.docs.get(name)?;
            let bytes = wc3_server::text_form::to_bytes(path, text.as_bytes(), &self.game).ok();
            self.doc_bytes.insert(name, bytes);
        }
        self.doc_bytes[name].clone()
    }

    /// The text of `name` ([`doc_reads`](Self::doc_reads)) with what the
    /// editor changed; none when it doesn't read (kept as it is).
    fn doc_text(&mut self, name: &'static str) -> Option<String> {
        if name == "war3map.wpm" {
            let paint = self.paint_file()?;
            let (path, old) = &self.docs[name];
            return wc3_server::text_form::updated_paint(path, old, &paint).ok();
        }
        // (The terrain's header needs no points to be read with.)
        let header = name == "war3map.w3e";
        let (was, now) = (if header { Vec::new() } else { self.doc_reads(name)? }, self.piece_bytes(name)?);
        let (path, old) = &self.docs[name];
        let text = wc3_server::text_form::updated_from(path, old, &was, &now, &self.game).ok()?;
        if !header {
            self.doc_bytes.insert(name, Some(now));
        }
        Some(text)
    }

    /// What the editor changed of the pieces with a text form open, given
    /// to them (the documents then have the changes not saved, not the
    /// editor).
    pub fn sync_docs(&mut self) -> Vec<ServerMsg> {
        let mut out = Vec::new();
        let names: Vec<&'static str> = self.docs.keys().copied().collect();
        for name in names {
            let path = self.docs[name].0.clone();
            let text = if wc3_server::text_form::binary_of(&path).is_some() {
                // (A big one takes its time: when the drag is done.)
                if self.busy() {
                    continue;
                }
                self.doc_text(name)
            } else {
                self.piece_text(name, &path)
            };
            let Some(text) = text else { continue };
            if self.docs[name].1 != text {
                self.docs.insert(name, (path.clone(), text.clone()));
                out.push(ServerMsg::TextOut { path, text });
            }
            // The document saves them; the terrain's has its header
            // alone: its points the editor saves.
            let d = &mut self.edits.dirty;
            match name {
                "war3map.doo" => d.doodads = false,
                "war3mapUnits.doo" => d.units = false,
                "war3map.w3r" => d.regions = false,
                "war3map.wpm" => d.pathing = false,
                "war3map.w3c" => d.cameras = false,
                "war3map.w3s" => d.sounds = false,
                "war3map.wts" => d.strings = false,
                "war3map.w3i" => d.info = false,
                n if book_of(n).is_some() => d.books[book_of(n).unwrap().index()] = false,
                n if crate::objdata::kind_of(n).is_some() => d.objects &= !crate::objdata::bit(crate::objdata::kind_of(n).unwrap()),
                _ => {}
            }
        }
        out
    }

    /// What the destructables lay when they stand (not in
    /// `war3map.wpm`), at the pathing's size, and which cells the things'
    /// footprints cover (`pathing::BUILDING`, `DOODAD`).
    fn destructables_pathing(&self) -> crate::overlays::Grid {
        let Some(types) = self.types.as_ref() else { return Default::default() };
        let (w, h) = ((self.terrain.width.saturating_sub(1)) * 4, (self.terrain.height.saturating_sub(1)) * 4);
        let mut data = crate::pathing::destructables(&self.game, &self.terrain, types, &self.placed);
        let room = crate::pathing::Room::new(&self.game, &self.terrain, types, &self.placed, vec![0; data.len()], &[]);
        for (cell, taken) in data.iter_mut().zip(room.footprints()) {
            *cell |= taken;
        }
        crate::overlays::Grid { width: w, height: h, data }
    }

    /// The minimap's picture (`war3mapMap.blp`, `crate::minimap`): the
    /// terrain from above, the doodads and destructables the game shows
    /// on the minimap in their colours, outside the camera bounds darker.
    pub fn minimap_blp(&mut self) -> Result<Vec<u8>, String> {
        let draw = self.drawn.clone().expect("drawn");
        let (_, grounds, textures, layers) = self.ground_cache.as_ref().expect("drawn");
        let (w, h, picture) = crate::picture::paint(&self.terrain, grounds, textures, layers, &draw, self.tileset.water.as_ref(), 1);
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let (ox, oy) = (self.terrain.offset_x, self.terrain.offset_y);
        let mut dots = Vec::new();
        for d in self.placed.doodads.iter().flat_map(|d| d.doodads.iter()) {
            let id = d.placement.id.to_string();
            let kind = if types.has(w3abdhqtu_rs::Kind::Destructable, &id) { w3abdhqtu_rs::Kind::Destructable } else { w3abdhqtu_rs::Kind::Doodad };
            let n = |k: &str| types.number(kind, &id, k).unwrap_or(0.0);
            if n("showInMM") == 1.0 && n("useMMColor") == 1.0 {
                dots.push(((d.placement.x - ox) / 128.0, (d.placement.y - oy) / 128.0, [n("MMRed") as u8, n("MMGreen") as u8, n("MMBlue") as u8]));
            }
        }
        let bounds = self.info.as_ref().map(|i| {
            let c = i.camera_bounds;
            let xs = [c[0], c[2], c[4], c[6]];
            let ys = [c[1], c[3], c[5], c[7]];
            let (l, r) = (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max));
            let (b, t) = (ys.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MIN, f32::max));
            [(l - ox) / 128.0, (b - oy) / 128.0, (r - ox) / 128.0, (t - oy) / 128.0]
        });
        let filter = self.game.read_patched("UI\\WorldEditData.txt").map(|t| crate::minimap::Filter::from_text(&t)).unwrap_or_default();
        let img = crate::minimap::image((w, h, &picture), self.playable_cells(), &dots, bounds, filter);
        crate::minimap::blp(&img, crate::minimap::SIZE, crate::minimap::SIZE)
    }

    /// The playable area in cells (left, bottom, right, top): the map
    /// less its info's `camera_complements`; all of it without one.
    fn playable_cells(&self) -> [f32; 4] {
        let (cw, ch) = ((self.terrain.width.max(2) - 1) as f32, (self.terrain.height.max(2) - 1) as f32);
        match &self.info {
            Some(i) => {
                let [l, r, b, t] = i.camera_complements.map(|c| c as f32);
                [l, b, cw - r, ch - t]
            }
            None => [0.0, 0.0, cw, ch],
        }
    }

    /// The minimap's icons (`war3map.mmp`, `crate::minimap::icons`): each
    /// gold mine (a building with the ability, or its haunted or entangled
    /// one's) and neutral building (`nbmmIcon`, of no player's race), then each start location in its
    /// player's colour, in their file's order, as World Editor writes them.
    pub fn minimap_icons(&mut self) -> Result<Vec<u8>, String> {
        let area = self.playable_cells();
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let (ox, oy) = (self.terrain.offset_x, self.terrain.offset_y);
        let mut things = Vec::new();
        let mut starts = Vec::new();
        for u in self.placed.units.iter().flat_map(|u| u.units.iter()) {
            let id = u.placement.id.to_string();
            let at = ((u.placement.x - ox) / 128.0, (u.placement.y - oy) / 128.0);
            if id == "sloc" {
                let color = crate::minimap::PLAYER_COLORS.get(u.player as usize).copied().unwrap_or([255; 3]);
                starts.push((crate::minimap::START_LOCATION, at.0, at.1, color));
                continue;
            }
            let unit = w3abdhqtu_rs::Kind::Unit;
            let is = |field: &str| types.number(unit, &id, field).is_some_and(|n| n != 0.0);
            if !is("isbldg") {
                continue;
            }
            let mines = |a: &str| {
                let code = types.get(w3abdhqtu_rs::Kind::Ability, a, "code").unwrap_or(a);
                ["Agld", "Abgm", "Aegm"].iter().any(|m| *m == a || *m == code)
            };
            let race = types.get(unit, &id, "race").unwrap_or("").to_ascii_lowercase();
            if types.get(unit, &id, "abilList").is_some_and(|a| a.split(',').any(|a| mines(a.trim()))) {
                things.push((crate::minimap::GOLD_MINE, at.0, at.1, [255; 3]));
            } else if u.player == NEUTRAL_PASSIVE && matches!(race.as_str(), "" | "_" | "other" | "unknown") && is("nbmmIcon") {
                things.push((crate::minimap::NEUTRAL_BUILDING, at.0, at.1, [255; 3]));
            }
        }
        // A map with no start locations placed (its war3mapUnits.doo made
        // by a tool): war3map.w3i has each player's.
        if starts.is_empty() {
            for p in self.info.iter().flat_map(|i| &i.players) {
                let color = crate::minimap::PLAYER_COLORS.get(p.number as usize).copied().unwrap_or([255; 3]);
                starts.push((crate::minimap::START_LOCATION, (p.start_x - ox) / 128.0, (p.start_y - oy) / 128.0, color));
            }
        }
        things.extend(starts);
        crate::minimap::icons(area, &things).to_bytes().map_err(|e| e.to_string())
    }

    /// The overlays worked out again (the regions, the pathing, the
    /// minimap as they are now), kept for picks.
    fn overlays(&mut self) -> crate::overlays::Overlays {
        let draw = self.drawn.clone().expect("drawn");
        let (_, grounds, textures, layers) = self.ground_cache.as_ref().expect("drawn");
        let minimap = crate::picture::paint(&self.terrain, grounds, textures, layers, &draw, self.tileset.water.as_ref(), 1);
        let empty = crate::placed::Objects::default();
        let objects = self.objects.as_ref().unwrap_or(&empty);
        let mut o = crate::overlays::Overlays::load(&self.terrain, &draw, objects, &self.placed, self.info.as_ref(), minimap);
        o.pathing = self.pathing_now();
        o.destructables = self.destructables_pathing();
        self.place_room = None;
        self.footprints_stale = false;
        self.overlays = Some(o.clone());
        o
    }

    /// The pathing as a save writes it: made of what's placed now, what a
    /// brush painted over it.
    fn pathing_now(&mut self) -> crate::overlays::Grid {
        if self.placed.pathing_made.is_none() || self.placed.pathing.is_none() {
            return self.placed.pathing.as_ref().map(|p| crate::overlays::Grid { width: p.width, height: p.height, data: p.cells.clone() }).unwrap_or_default();
        }
        let manual = self.painted();
        let mut now = self.made_pathing();
        manual.apply(&mut now);
        crate::overlays::Grid { width: now.width, height: now.height, data: now.cells }
    }

    /// Is the mouse still at a stroke or a drag of things?
    fn busy(&self) -> bool {
        self.terrain_stroke || self.place_stroke.is_some() || self.group_drag.is_some() || self.group_shifted.is_some() || self.thing_drag.is_some()
    }

    /// What's placed having changed: the pathing with it, what the things
    /// cover; none while the mouse is still at it (a terrain brush's stroke
    /// too: its end tells them), or when nothing did.
    pub fn footprints_msg(&mut self) -> Option<ServerMsg> {
        if self.busy() || self.drawn.is_none() || !std::mem::take(&mut self.footprints_stale) {
            return None;
        }
        Some(ServerMsg::Footprints { pathing: self.pathing_now(), destructables: self.destructables_pathing() })
    }

    /// A region edit: its state recorded for undo (`start`), `change`
    /// made, the overlays again.
    fn regions_edit(&mut self, start: bool, change: impl FnOnce(&mut w3r_rs::Regions) -> Result<(), String>) -> Vec<ServerMsg> {
        let regions = self.placed.regions.get_or_insert_with(w3r_rs::Regions::new);
        let before = regions.regions.clone();
        if let Err(message) = change(regions) {
            regions.regions = before;
            return vec![ServerMsg::State(self.state(message))];
        }
        if start {
            self.edits.record(crate::edit::Snapshot::Regions(before));
        } else {
            self.edits.dirty.regions = true;
        }
        vec![ServerMsg::Overlays(self.overlays()), ServerMsg::State(self.state(String::new()))]
    }

    /// A drag of a region from where the ray `from` meets the ground to
    /// where `to` does, its edges on World Editor's grid of 32 units:
    /// mode 0 a new one (`Region 000` ..., the next number), 1 region
    /// `index` moved, 2 its corner nearest the start moved. `start`: the
    /// drag's first step (which undo goes back to).
    pub fn region_drag(&mut self, start: bool, mode: u8, index: i32, from: ([f32; 3], [f32; 3]), to: ([f32; 3], [f32; 3])) -> Vec<ServerMsg> {
        let (Some(a), Some(b)) = (self.ground_point(from.0, from.1), self.ground_point(to.0, to.1)) else {
            return vec![ServerMsg::State(self.state(String::new()))];
        };
        let snap = |v: f32| (v / 32.0).round() * 32.0;
        if start {
            let index = match (mode, index) {
                (0, _) => None,
                (_, i) if i >= 0 => Some(i as usize),
                _ => return vec![ServerMsg::State(self.state("No region picked.".into()))],
            };
            let bounds = index.and_then(|i| self.placed.regions.as_ref()?.regions.get(i)).map(|r| [r.left, r.bottom, r.right, r.top]);
            self.region_drag = Some((index, bounds.unwrap_or_default()));
        }
        let Some((index, was)) = self.region_drag else { return vec![] };
        let mut made = None;
        let out = self.regions_edit(start, |regions| {
            let r = match index {
                Some(i) => regions.regions.get_mut(i).ok_or(format!("no region {i}"))?,
                None => {
                    let n = regions.regions.iter().filter_map(|r| r.name.strip_prefix("Region ")?.parse::<u32>().ok()).max().map_or(0, |n| n + 1);
                    let next = regions.next_index();
                    let mut r = w3r_rs::Region::new(format!("Region {n:03}"), 0.0, 0.0, 0.0, 0.0, next);
                    // A colour of its own, as World Editor gives one.
                    (r.red, r.green, r.blue) = [(255, 64, 64), (64, 160, 255), (64, 255, 64), (255, 200, 0), (200, 64, 255), (0, 220, 200)][n as usize % 6];
                    regions.regions.push(r);
                    made = Some(regions.regions.len() - 1);
                    regions.regions.last_mut().unwrap()
                }
            };
            let (ax, ay, bx, by) = (snap(a[0]), snap(a[1]), snap(b[0]), snap(b[1]));
            let [l, bo, rt, tp] = was;
            [r.left, r.bottom, r.right, r.top] = match mode {
                0 => [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)],
                1 => {
                    let (dx, dy) = (bx - ax, by - ay);
                    [l + dx, bo + dy, rt + dx, tp + dy]
                }
                _ => {
                    // The corner nearest where the drag started, to where it is.
                    let x_left = (ax - l).abs() < (ax - rt).abs();
                    let y_bottom = (ay - bo).abs() < (ay - tp).abs();
                    let (nl, nr) = if x_left { (bx, rt) } else { (l, bx) };
                    let (nb, nt) = if y_bottom { (by, tp) } else { (bo, by) };
                    [nl.min(nr), nb.min(nt), nl.max(nr), nb.max(nt)]
                }
            };
            if r.right - r.left < 32.0 || r.top - r.bottom < 32.0 {
                r.right = r.right.max(r.left + 32.0);
                r.top = r.top.max(r.bottom + 32.0);
            }
            Ok(())
        });
        // A new one: the drag's next steps resize it.
        if let Some(i) = made {
            self.region_drag = Some((Some(i), [0.0; 4]));
        }
        out
    }

    pub fn region_rename(&mut self, index: u32, name: &str) -> Vec<ServerMsg> {
        let name = name.to_string();
        self.regions_edit(true, |regions| {
            let r = regions.regions.get_mut(index as usize).ok_or(format!("no region {index}"))?;
            if name.trim().is_empty() {
                return Err("A region needs a name.".into());
            }
            r.name = name;
            Ok(())
        })
    }

    pub fn region_delete(&mut self, index: u32) -> Vec<ServerMsg> {
        self.regions_edit(true, |regions| {
            if (index as usize) >= regions.regions.len() {
                return Err(format!("no region {index}"));
            }
            regions.regions.remove(index as usize);
            Ok(())
        })
    }

    /// A camera edit: its state recorded for undo (`start`), `change`
    /// made, the overlays again. A map without `war3map.w3c` gets one in
    /// its `war3map.w3i`'s layout (a 2.0 map's version 3).
    fn cameras_edit(&mut self, start: bool, change: impl FnOnce(&mut w3c_rs::Cameras) -> Result<(), String>) -> Vec<ServerMsg> {
        let w3i = self.info.as_ref().map(|i| i.version);
        let cameras = self.placed.cameras.get_or_insert_with(|| {
            let mut c = w3c_rs::Cameras::new(w3i.map(w3c_rs::Layout::from_w3i_version).unwrap_or_default());
            if w3i.is_some_and(|v| v >= 39) {
                c.version = 3;
            }
            c
        });
        let before = cameras.cameras.clone();
        if let Err(message) = change(cameras) {
            cameras.cameras = before;
            return vec![ServerMsg::State(self.state(message))];
        }
        if start {
            self.edits.record(crate::edit::Snapshot::Cameras(before));
        } else {
            self.edits.dirty.cameras = true;
        }
        vec![ServerMsg::Overlays(self.overlays()), ServerMsg::State(self.state(String::new()))]
    }

    /// Camera `index`'s target dragged to where the ray meets the ground
    /// (its height over the ground kept). `start`: the drag's first step.
    pub fn camera_drag(&mut self, start: bool, index: u32, origin: [f32; 3], dir: [f32; 3]) -> Vec<ServerMsg> {
        let Some([x, y, _]) = self.ground_point(origin, dir) else {
            return vec![ServerMsg::State(self.state(String::new()))];
        };
        self.cameras_edit(start, |c| {
            let c = c.cameras.get_mut(index as usize).ok_or(format!("no camera {index}"))?;
            (c.target_x, c.target_y) = (x, y);
            Ok(())
        })
    }

    /// A camera made from the page's view (`index` -1: `Camera 001` ...,
    /// the next number) or camera `index` set to it: `view` the point
    /// looked at (cells, layers), the distance (cells), the horizontal
    /// and vertical angles (radians: the page looks along cos v sin h,
    /// cos v cos h, sin v), the field of view (degrees), the roll
    /// (radians; the camera's in degrees, 0 to 360). The game's
    /// rotation is then 90° − h, its angle of attack v, each 0 to 360.
    ///
    /// A camera set keeps its height over the ground (its z offset) and
    /// still looks exactly as the view does: from the same eye along the
    /// same direction, its target where that line is its height over the
    /// ground (the place nearest the view's), its distance to it. A line
    /// that never is (looking up, say) takes the view's target, said.
    pub fn camera_view(&mut self, index: i32, view: [f32; 8]) -> Vec<ServerMsg> {
        let Some(draw) = self.drawn.clone() else { return vec![] };
        let [mut x, mut y, mut z, mut distance, h, v, fov, roll] = view;
        let kept = (index >= 0).then(|| self.placed.cameras.as_ref()?.cameras.get(index as usize).map(|c| c.z_offset / 128.0)).flatten();
        let mut said = String::new();
        if let Some(height) = kept {
            let dir = [v.cos() * h.sin(), v.cos() * h.cos(), v.sin()];
            let eye = [x - dir[0] * distance, y - dir[1] * distance, z - dir[2] * distance];
            match crate::overlays::at_height(&draw, eye, dir, height, distance) {
                Some(t) => {
                    (x, y, z) = (eye[0] + dir[0] * t, eye[1] + dir[1] * t, eye[2] + dir[2] * t);
                    distance = t;
                }
                None => said = "The view never looks at the camera's height over the ground: its height is the view's.".into(),
            }
        }
        let degrees = |a: f32| {
            let d = a.to_degrees().rem_euclid(360.0);
            // Whole hundredths, as World Editor shows them.
            let d = (d * 100.0).round() / 100.0;
            if d >= 360.0 { 0.0 } else { d }
        };
        // A camera's z offset is over the terrain, the water left out.
        let ground = crate::placed::terrain_at(&draw, x, y);
        let out = self.cameras_edit(true, |cameras| {
            let c = if index < 0 {
                let n = cameras.cameras.iter().filter_map(|c| c.name.strip_prefix("Camera ")?.parse::<u32>().ok()).max().map_or(1, |n| n + 1);
                cameras.cameras.push(w3c_rs::Camera::new(format!("Camera {n:03}"), 0.0, 0.0));
                cameras.cameras.last_mut().unwrap()
            } else {
                cameras.cameras.get_mut(index as usize).ok_or(format!("no camera {index}"))?
            };
            c.target_x = draw.offset[0] + x * 128.0;
            c.target_y = draw.offset[1] + y * 128.0;
            c.z_offset = ((z - ground) * 128.0 * 100.0).round() / 100.0;
            c.distance = (distance * 128.0 * 100.0).round() / 100.0;
            c.rotation = degrees(std::f32::consts::FRAC_PI_2 - h);
            c.angle_of_attack = degrees(v);
            c.field_of_view = fov;
            c.roll = degrees(roll);
            Ok(())
        });
        match (said.is_empty(), out.last()) {
            (false, Some(ServerMsg::State(_))) => {
                let mut out = out;
                out.pop();
                out.push(ServerMsg::State(self.state(said)));
                out
            }
            _ => out,
        }
    }

    pub fn camera_rename(&mut self, index: u32, name: &str) -> Vec<ServerMsg> {
        let name = name.to_string();
        self.cameras_edit(true, |cameras| {
            let c = cameras.cameras.get_mut(index as usize).ok_or(format!("no camera {index}"))?;
            if name.trim().is_empty() {
                return Err("A camera needs a name.".into());
            }
            c.name = name;
            Ok(())
        })
    }

    /// Camera `index`'s field `field` (one of `w3c_rs::Camera::fields`)
    /// set to `value`; a field of view between 1 and 179 degrees, a
    /// distance over 0.
    pub fn camera_set(&mut self, index: u32, field: &str, value: f32) -> Vec<ServerMsg> {
        let field = field.to_string();
        self.cameras_edit(true, |cameras| {
            let c = cameras.cameras.get_mut(index as usize).ok_or(format!("no camera {index}"))?;
            let bad = match field.as_str() {
                "field_of_view" => !(1.0..=179.0).contains(&value),
                "distance" => value <= 0.0,
                _ => false,
            };
            if !value.is_finite() || bad {
                return Err(format!("A camera's {} can't be {value}.", field.replace('_', " ")));
            }
            *c.field_mut(&field).ok_or(format!("a camera has no {field}"))? = value;
            Ok(())
        })
    }

    pub fn camera_delete(&mut self, index: u32) -> Vec<ServerMsg> {
        self.cameras_edit(true, |cameras| {
            if (index as usize) >= cameras.cameras.len() {
                return Err(format!("no camera {index}"));
            }
            cameras.cameras.remove(index as usize);
            Ok(())
        })
    }

    /// Kind `k` of `objdata::KINDS` (the page's number for it), its
    /// tables read.
    fn object_kind(&mut self, k: u8) -> Option<w3abdhqtu_rs::Kind> {
        let kind = *crate::objdata::KINDS.get(k as usize)?;
        self.object_tables.load(&self.game, kind);
        Some(kind)
    }

    /// An object's name as World Editor shows it: its name field (and
    /// suffix) as the map changes it, else the game's (`WESTRING_`s and
    /// `TRIGSTR_`s resolved, colours off).
    /// An object's value of field `key` at its first level: the map's
    /// change, else the game's (a list's first).
    fn object_value(&self, kind: w3abdhqtu_rs::Kind, object: Option<&w3abdhqtu_rs::Object>, base: &str, key: &str) -> Option<String> {
        let meta = &self.object_tables.meta[&kind];
        let own = || -> Option<String> {
            let o = object?;
            let field = meta.keys(kind, o.base).field(key)?;
            o.mods().filter(|m| m.field == field && m.level <= 1).last().map(|m| crate::objdata::shown(&m.value))
        };
        own().or_else(|| self.object_tables.standard[&kind].get(base, key).map(|v| v.split(',').next().unwrap_or("").to_string()))
    }

    /// An object's icon (the list's icon view): its button's art, a
    /// buff's; none for doodads and destructables.
    fn object_icon(&self, kind: w3abdhqtu_rs::Kind, object: Option<&w3abdhqtu_rs::Object>, base: &str) -> String {
        use w3abdhqtu_rs::Kind;
        let key = match kind {
            Kind::Unit | Kind::Item | Kind::Ability | Kind::Upgrade => "Art",
            Kind::Buff => "Buffart",
            _ => return String::new(),
        };
        self.object_value(kind, object, base, key).unwrap_or_default().trim().to_string()
    }

    /// An object's race as the tables have it (`human`, `nightelf`,
    /// `creeps` …; the list's filters), empty where it has none.
    fn object_race(&self, kind: w3abdhqtu_rs::Kind, base: &str) -> String {
        self.object_tables.standard[&kind].get(base, "race").unwrap_or("").trim().to_ascii_lowercase()
    }

    fn object_name(&self, kind: w3abdhqtu_rs::Kind, object: Option<&w3abdhqtu_rs::Object>, base: &str) -> String {
        let std = &self.object_tables.standard[&kind];
        let own = |key: &str| -> Option<String> {
            let o = object?;
            let field = self.object_tables.meta[&kind].keys(kind, o.base).field(key)?;
            o.mods().filter(|m| m.field == field && m.level <= 1).last().map(|m| crate::objdata::shown(&m.value))
        };
        let game = |key: &str| std.get(base, key).map(|v| v.split(',').next().unwrap_or("").to_string());
        let name_key = crate::objdata::name_key(kind);
        let name = own(name_key)
            .filter(|n| !n.is_empty())
            .or_else(|| game(name_key))
            .or_else(|| (kind == w3abdhqtu_rs::Kind::Buff).then(|| game("Bufftip")).flatten())
            .unwrap_or_else(|| object.map_or(base.to_string(), |o| crate::objdata::id_of(o).to_string()));
        let suffix = own("EditorSuffix").or_else(|| game("EditorSuffix")).unwrap_or_default();
        let shown = |t: &str| wc3_server::names::plain(&self.names.resolve(&self.text(t)));
        let (name, suffix) = (shown(&name), shown(&suffix));
        if suffix.trim().is_empty() { name } else { format!("{name} {}", suffix.trim()) }
    }

    /// Object `id`'s name, of the first of `kinds` that has it (their
    /// tables read): as the object editor's list names it; else the id.
    fn id_name(&self, kinds: &[w3abdhqtu_rs::Kind], id: &str) -> String {
        for kind in kinds {
            let Some(std) = self.object_tables.standard.get(kind) else { continue };
            let custom = parser_rs::bin::Rawcode::parse(id).and_then(|code| self.placed.objects.get(kind)?.customs.iter().find(|o| o.id == code));
            if let Some(o) = custom {
                return self.object_name(*kind, Some(o), &o.base.to_string());
            }
            if std.has(id) {
                let changed = self.placed.objects.get(kind).and_then(|d| d.originals.iter().find(|o| o.base.to_string() == id));
                return self.object_name(*kind, changed, id);
            }
        }
        id.to_string()
    }

    /// Kind `k`'s objects, as the page asks for them: the field types'
    /// values first, when the page hasn't them.
    pub fn object_list_first(&mut self, k: u8) -> Vec<ServerMsg> {
        let mut out = Vec::new();
        if !self.enums_sent {
            self.enums_sent = true;
            let enums = crate::objdata::enums(&self.game)
                .into_iter()
                .map(|e| (e.ty, e.multi, e.values.into_iter().map(|(v, key)| (v, wc3_server::names::plain(&self.names.resolve(&key)))).collect()))
                .collect();
            out.push(ServerMsg::ObjectEnums(enums));
        }
        out.push(self.object_list(k));
        out
    }

    /// Where World Editor's tree puts the game's object `base`: a unit
    /// under melee or campaign, its race, units, buildings, heroes or
    /// special; an item under its class; an ability under units, heroes
    /// or items and its race; a buff or upgrade under its race; a doodad
    /// or destructable under its category.
    fn object_group(&self, kind: w3abdhqtu_rs::Kind, base: &str) -> String {
        use w3abdhqtu_rs::Kind;
        let std = &self.object_tables.standard[&kind];
        let g = |key: &str| std.get(base, key).unwrap_or("").trim().to_string();
        let named = |ty: &str, v: String| self.object_tables.enum_names.get(&format!("{ty}:{}", v.to_ascii_lowercase())).cloned().unwrap_or(v);
        let race = || named("unitRace", g("race"));
        match kind {
            Kind::Unit => {
                let mode = if g("campaign") == "1" { "Campaign" } else { "Melee" };
                let what = if base.starts_with(|c: char| c.is_ascii_uppercase()) {
                    "Heroes"
                } else if g("isbldg") == "1" {
                    "Buildings"
                } else if g("special") == "1" {
                    "Special"
                } else {
                    "Units"
                };
                format!("{mode} · {} · {what}", race())
            }
            Kind::Item => named("itemClass", g("class")),
            Kind::Ability => {
                let what = if g("hero") == "1" { "Heroes" } else if g("item") == "1" { "Items" } else { "Units" };
                format!("{what} · {}", race())
            }
            Kind::Buff | Kind::Upgrade => race(),
            _ => self.enum_name(&category_key(kind, &g("category")), &g("category")),
        }
    }

    /// The map's assets (`assets.bni`, `wc3_server::assets`) as they are
    /// on disk now; other than they were: the game's files read anew,
    /// with them.
    fn assets(&mut self) -> Vec<wc3_build::assets::Asset> {
        let list = wc3_server::assets::read(&self.project).map(|r| r.0).unwrap_or_default();
        if list != self.assets {
            self.game = Lookup::of(&self.project).open_as(self.game.by_map()).0;
            self.icon_cache.retain(|_, icon| icon.is_some());
            self.assets = list.clone();
        }
        list
    }

    /// The field types' values' names and the doodads' and destructables'
    /// categories' (`doodadCategory:s` Structures), once.
    fn name_enums(&mut self) {
        if !self.object_tables.enum_names.is_empty() {
            return;
        }
        let mut named = Vec::new();
        for e in crate::objdata::enums(&self.game) {
            named.extend(e.values.into_iter().map(|(v, key)| (format!("{}:{}", e.ty, v.to_ascii_lowercase()), key)));
        }
        named.extend(crate::gallery::categories(&self.game).into_iter().map(|(kind, v, key)| (category_key(kind, &v), key)));
        for (k, key) in named {
            let name = wc3_server::names::plain(&self.names.resolve(&key));
            self.object_tables.enum_names.insert(k, name);
        }
    }

    /// The name of value `v` (`key` its [`Tables::enum_names`](crate::objdata::Tables)),
    /// or itself.
    fn enum_name(&self, key: &str, v: &str) -> String {
        self.object_tables.enum_names.get(key).cloned().unwrap_or_else(|| v.to_string())
    }

    /// The game's own models or icons to choose from ([`gallery`](crate::gallery)).
    fn gallery(&mut self, models: bool) -> Vec<crate::gallery::Row> {
        use w3abdhqtu_rs::Kind;
        for kind in crate::gallery::KINDS {
            self.object_tables.load(&self.game, kind);
        }
        self.name_enums();
        let place = |kind: Kind, id: &str| {
            let v = |key: &str| self.object_tables.standard[&kind].get(id, key).unwrap_or("").trim().to_string();
            match kind {
                Kind::Item => self.enum_name(&format!("itemClass:{}", v("class").to_ascii_lowercase()), &v("class")),
                Kind::Doodad | Kind::Destructable => self.enum_name(&category_key(kind, &v("category")), &v("category")),
                _ => self.enum_name(&format!("unitRace:{}", v("race").to_ascii_lowercase()), &v("race")),
            }
        };
        let text = |t: &str| wc3_server::names::plain(&self.names.resolve(t));
        let (rows, stands) = crate::gallery::list(&self.game, &self.object_tables, models, |k, id| self.object_name(k, None, id), place, text);
        if models {
            self.gallery_stands = stands;
        }
        rows
    }

    /// Model `path` (as a field names it) told the page, to be looked at
    /// (`ModelShown`; model -1: it can't be read).
    pub fn model_shown(&mut self, path: &str) -> Vec<ServerMsg> {
        let file = crate::placed::model_path(path.split(',').next().unwrap_or(path).trim());
        let stand = self.gallery_stands.get(&file.to_ascii_lowercase()).cloned();
        let model = self.objects.get_or_insert_with(Default::default).model_at(&self.game, vec![file], stand, Vec::new());
        let mut out: Vec<ServerMsg> = self.new_models().into_iter().collect();
        out.push(ServerMsg::ModelShown { path: path.to_string(), model: model.map_or(-1, |m| m as i32) });
        out
    }

    /// Kind `k`'s objects: the game's (changed by the map or not), then
    /// the map's own.
    pub fn object_list(&mut self, k: u8) -> ServerMsg {
        if k == crate::protocol::ASSET_MODELS || k == crate::protocol::ASSET_TEXTURES {
            let objects = self.assets().into_iter().filter(|a| a.model == (k == crate::protocol::ASSET_MODELS));
            let row = |a: wc3_build::assets::Asset| (a.path(), wc3_build::assets::label(&a), a.ingame.clone().unwrap_or_default(), 2, if a.model { String::new() } else { a.reference() }, String::new());
            return ServerMsg::ObjectList(crate::protocol::ObjectListMsg { kind: k, objects: objects.map(row).collect() });
        }
        if k == crate::protocol::GAME_MODELS || k == crate::protocol::GAME_ICONS {
            let models = k == crate::protocol::GAME_MODELS;
            let row = |r: crate::gallery::Row| (r.path.clone(), r.name, r.group, 0, if models { String::new() } else { r.path }, String::new());
            return ServerMsg::ObjectList(crate::protocol::ObjectListMsg { kind: k, objects: self.gallery(models).into_iter().map(row).collect() });
        }
        let Some(kind) = self.object_kind(k) else { return ServerMsg::ObjectList(Default::default()) };
        self.name_enums();
        let data = self.placed.objects.get(&kind);
        let mut objects = Vec::new();
        for id in &self.object_tables.standard[&kind].ids {
            let changed = data.and_then(|d| d.originals.iter().find(|o| o.base.to_string() == *id));
            objects.push((id.clone(), self.object_name(kind, changed, id), self.object_group(kind, id), changed.is_some() as u8, self.object_icon(kind, changed, id), self.object_race(kind, id)));
        }
        // By their place in World Editor's tree (melee before campaign),
        // then name.
        let campaign = |g: &str| g.starts_with("Campaign");
        objects.sort_by(|a, b| (campaign(&a.2), &a.2, &a.1, &a.0).cmp(&(campaign(&b.2), &b.2, &b.1, &b.0)));
        let mut customs = Vec::new();
        for o in data.map(|d| d.customs.as_slice()).unwrap_or_default() {
            let base = o.base.to_string();
            customs.push((o.id.to_string(), self.object_name(kind, Some(o), &base), format!("Custom · {}", self.object_group(kind, &base)), 2, self.object_icon(kind, Some(o), &base), self.object_race(kind, &base)));
        }
        customs.sort_by(|a, b| (a.2.contains("Campaign"), &a.2, &a.1, &a.0).cmp(&(b.2.contains("Campaign"), &b.2, &b.1, &b.0)));
        objects.extend(customs);
        ServerMsg::ObjectList(crate::protocol::ObjectListMsg { kind: k, objects })
    }

    /// The map's strings changed (`placed::Files::strings`): read again
    /// for what resolves `TRIGSTR_`s.
    fn strings_changed(&mut self) {
        self.strings = self.placed.strings.as_ref().map(|(t, _)| wts_rs::parse(t));
    }

    /// `kind`'s object data changed: the types of what's placed (a unit's
    /// model, scale ...) as the map's object data has them now, and, for a
    /// kind that's placed, everything placed again.
    fn object_types_changed(&mut self, kind: w3abdhqtu_rs::Kind) -> Vec<ServerMsg> {
        if !crate::types::PLACED.contains(&kind) || self.drawn.is_none() {
            return Vec::new();
        }
        if let Some(t) = self.types.as_mut() {
            t.apply(&self.placed.objects);
        }
        self.objects_renamed(kind);
        let mut out = self.place_objects();
        out.push(ServerMsg::ObjectPalette(self.object_palette()));
        out
    }

    /// The palette's names: `kind`'s of the map's own objects as they are
    /// now, a changed one's name.
    fn objects_renamed(&mut self, kind: w3abdhqtu_rs::Kind) {
        self.object_tables.load(&self.game, kind);
        let mut names = std::mem::take(&mut self.names.objects);
        if let Some(of) = names.of.get_mut(&kind) {
            of.retain(|_, n| !n.custom);
        }
        if let Some(data) = self.placed.objects.get(&kind) {
            names.add_object_data(data, &self.object_tables.meta[&kind], |t| self.text(t));
        }
        self.names.objects = names;
    }

    /// The version a new object data file of the map takes: its other
    /// files' (3 since 1.33), else 2.
    fn object_version(&self) -> u32 {
        self.placed.objects.values().map(|d| d.version).max().unwrap_or(2)
    }

    /// Object `id` of kind `k`: every field it has (the metadata's, for
    /// what it's based on), a row a level for a field with levels (as
    /// many as its levels field says, a doodad's variations), its value
    /// (the map's change, else the game's) and the game's, by category
    /// and name.
    pub fn object_fields(&mut self, k: u8, id: &str) -> ServerMsg {
        let none = || ServerMsg::ObjectFields(crate::protocol::ObjectFieldsMsg { kind: k, id: id.to_string(), ..Default::default() });
        let Some(kind) = self.object_kind(k) else { return none() };
        let Some(code) = parser_rs::bin::Rawcode::parse(id) else { return none() };
        let std = &self.object_tables.standard[&kind];
        let meta = &self.object_tables.meta[&kind];
        let data = self.placed.objects.get(&kind);
        let version = data.map_or(self.object_version(), |d| d.version);
        let Some(o) = crate::objdata::rows(kind, code, std, meta, data, version) else { return none() };
        let object = data.and_then(|d| crate::objdata::find(d, code).map(|(custom, i)| if custom { &d.customs[i] } else { &d.originals[i] }));
        let (base_text, levels) = (o.base.to_string(), o.levels);
        let mut fields: Vec<crate::protocol::FieldRow> = o
            .rows
            .into_iter()
            .map(|r| crate::protocol::FieldRow {
                field: r.field,
                name: r.name,
                category: r.category,
                ty: r.ty,
                level: r.level,
                column: r.column,
                // A string of the map's (`TRIGSTR_7`) as its text.
                value: if r.changed { self.text(&r.value) } else { r.value },
                default: r.default,
                changed: r.changed,
                hint: String::new(),
            })
            .collect();
        let name = self.object_name(kind, object, &base_text);
        // An id list's objects by name, as the lists name them.
        for kinds in fields.iter().map(|r| crate::objdata::id_kinds(&r.ty)).collect::<Vec<_>>() {
            for k in kinds {
                self.object_tables.load(&self.game, *k);
            }
        }
        let assets = if fields.iter().any(|r| r.value.contains(wc3_build::assets::REFERENCE)) { self.assets() } else { Vec::new() };
        for r in &mut fields {
            if r.value.contains(wc3_build::assets::REFERENCE) {
                // The map's assets by what they're called.
                let of = |v: &str| v.strip_prefix(wc3_build::assets::REFERENCE).map(|_| assets.iter().find(|a| v.to_ascii_lowercase().starts_with(&a.reference())).map_or("not in assets.bni".to_string(), wc3_build::assets::label));
                r.hint = r.value.split(',').filter_map(|v| of(v.trim())).collect::<Vec<_>>().join(", ");
                continue;
            }
            let kinds = crate::objdata::id_kinds(&r.ty);
            if kinds.is_empty() || r.value.trim().is_empty() {
                continue;
            }
            let names: Vec<String> = r.value.split(',').map(str::trim).filter(|id| !id.is_empty()).map(|id| self.id_name(kinds, id)).collect();
            r.hint = names.join(", ");
        }
        ServerMsg::ObjectFields(crate::protocol::ObjectFieldsMsg { kind: k, id: id.to_string(), base: base_text, name, levels, fields })
    }

    /// An object data edit of `kind`: its file's state recorded for undo,
    /// `change` made (refused, said, when it errs; a message it gives
    /// said), the list again. A map without the file gets one.
    fn objects_edit(&mut self, k: u8, kind: w3abdhqtu_rs::Kind, change: impl FnOnce(&mut w3abdhqtu_rs::ObjectData, &w3abdhqtu_rs::Metadata) -> Result<String, String>) -> Vec<ServerMsg> {
        let before = self.placed.objects.get(&kind).cloned();
        let mut data = before.clone().unwrap_or_else(|| w3abdhqtu_rs::ObjectData { version: self.object_version(), ..w3abdhqtu_rs::ObjectData::new(kind) });
        let mut out = Vec::new();
        let message = match change(&mut data, &self.object_tables.meta[&kind]) {
            Ok(said) => {
                self.edits.record(crate::edit::Snapshot::Objects(kind, before));
                self.placed.objects.insert(kind, data);
                out = self.object_types_changed(kind);
                said
            }
            Err(message) => message,
        };
        out.insert(0, self.object_list(k));
        out.push(ServerMsg::State(self.state(message)));
        out
    }

    /// Object `id`'s field `field` (an id) at `level` in data `column`
    /// set to `value` (as text, in World Editor's limits for it), or,
    /// empty, the game's again. An undo each.
    pub fn object_set(&mut self, k: u8, id: &str, field: &str, level: u32, column: u32, value: &str) -> Vec<ServerMsg> {
        let Some(kind) = self.object_kind(k) else { return vec![ServerMsg::State(self.state(format!("no kind {k}")))] };
        let (Some(code), Some(field_id)) = (parser_rs::bin::Rawcode::parse(id), parser_rs::bin::Rawcode::parse(field)) else {
            return vec![ServerMsg::State(self.state(format!("{id}'s {field}: not ids")))];
        };
        let known = self.object_tables.standard[&kind].has(id) || self.placed.objects.get(&kind).is_some_and(|d| d.customs.iter().any(|o| o.id == code));
        if !known {
            return vec![ServerMsg::State(self.state(format!("No object {id}.")))];
        }
        // A field that's a string of the map's (`TRIGSTR_7`): the string
        // set, as World Editor does, the field still naming it.
        let string = self.placed.objects.get(&kind).and_then(|d| {
            let (custom, i) = crate::objdata::find(d, code)?;
            let o = if custom { &d.customs[i] } else { &d.originals[i] };
            let m = o.mods().filter(|m| m.field == field_id && m.level == level && m.column == column).last()?;
            match &m.value {
                w3abdhqtu_rs::Value::Str(s) => s.strip_prefix("TRIGSTR_")?.parse::<u32>().ok(),
                _ => None,
            }
        });
        if let Some(n) = string.filter(|_| !value.is_empty()) {
            let mut out = self.string_set(n, value);
            out.insert(0, self.object_list(k));
            return out;
        }
        let value = value.to_string();
        self.objects_edit(k, kind, |data, meta| {
            let f = meta.get(field_id);
            let name = f.map_or(field_id.to_string(), |f| wc3_server::names::plain(&f.name));
            let v = if value.is_empty() { None } else { Some(crate::objdata::to_value(&value, f).map_err(|e| format!("{id}'s {name}: {e}."))?) };
            crate::objdata::set(data, code, field_id, level, column, v);
            Ok(crate::objdata::beyond(&value, f).map(|why| format!("{id}'s {name}: {value}, {why}.")).unwrap_or_default())
        })
    }

    /// The map's string `n` (`TRIGSTR_n`) set to `text`, as `war3map.wts`
    /// writes it; an undo. Said when the map has no such string.
    fn string_set(&mut self, n: u32, text: &str) -> Vec<ServerMsg> {
        let Some((src, bom)) = self.placed.strings.clone() else { return vec![ServerMsg::State(self.state(format!("The map has no war3map.wts for string {n}.")))] };
        let doc = wts_rs::parse(&src);
        let edits = match wts_rs::set_string(&doc, n, text) {
            Ok(e) => e,
            Err(e) => return vec![ServerMsg::State(self.state(format!("String {n}: {e}")))],
        };
        let before = self.placed.strings.replace((wts_rs::apply(&src, &edits), bom));
        self.edits.record(crate::edit::Snapshot::Strings(before));
        self.strings_changed();
        vec![ServerMsg::State(self.state(String::new()))]
    }

    /// A custom object of `kind` based on the game's `base` (with the
    /// map's changes to it, as World Editor copies them), or a copy of the
    /// map's own `base` (its base, its changes: Copy and Paste), its id
    /// the next World Editor would give (`objdata::new_id`).
    pub fn object_new(&mut self, k: u8, base: &str) -> Vec<ServerMsg> {
        let Some(kind) = self.object_kind(k) else { return vec![ServerMsg::State(self.state(format!("no kind {k}")))] };
        let std = &self.object_tables.standard[&kind];
        // One of the map's own: a copy of it (its base, its changes).
        let own = parser_rs::bin::Rawcode::parse(base).and_then(|code| self.placed.objects.get(&kind)?.customs.iter().find(|o| o.id == code)).map(|o| (o.base, o.sets.clone()));
        let Some(base_code) = own.as_ref().map(|o| o.0).or_else(|| parser_rs::bin::Rawcode::parse(base).filter(|_| std.has(base))) else {
            return vec![ServerMsg::State(self.state(format!("{base} isn't an object to base one on.")))];
        };
        let taken: std::collections::HashSet<String> = crate::objdata::KINDS
            .iter()
            .flat_map(|k| self.object_tables.standard.get(k).map(|s| s.ids.clone()).unwrap_or_default())
            .chain(self.placed.objects.values().flat_map(|d| d.customs.iter().map(|o| o.id.to_string())))
            .collect();
        let Some(id) = crate::objdata::new_id(kind, base_code, |id| taken.contains(&id.to_string())) else {
            return vec![ServerMsg::State(self.state("No id left.".to_string()))];
        };
        let before = self.placed.objects.get(&kind).cloned();
        let mut data = before.clone().unwrap_or_else(|| w3abdhqtu_rs::ObjectData { version: self.object_version(), ..w3abdhqtu_rs::ObjectData::new(kind) });
        // The base's changes (or the one copied's), as World Editor copies them.
        let changed = own.map(|o| o.1).or_else(|| data.originals.iter().find(|o| o.base == base_code).map(|o| o.sets.clone()));
        let mut sets = changed.unwrap_or_else(|| if data.version < 3 { vec![w3abdhqtu_rs::Set { flags: 0, mods: Vec::new() }] } else { Vec::new() });
        // A string of the map's it names copied too, a new one each: the
        // copy's own, as World Editor makes them.
        let strings_before = self.placed.strings.clone();
        if let Some((mut src, bom)) = self.placed.strings.clone() {
            let mut next = wts_rs::parse(&src).strings.iter().filter_map(|e| e.id).max().map_or(0, |n| n + 1);
            let mut copied = false;
            for m in sets.iter_mut().flat_map(|s| s.mods.iter_mut()) {
                let w3abdhqtu_rs::Value::Str(v) = &m.value else { continue };
                let Some(n) = v.strip_prefix("TRIGSTR_").and_then(|n| n.parse::<u32>().ok()) else { continue };
                let doc = wts_rs::parse(&src);
                let Some(text) = doc.get(n).map(|e| e.text.clone()) else { continue };
                let Ok(edits) = wts_rs::set_string(&doc, next, &text) else { continue };
                src = wts_rs::apply(&src, &edits);
                m.value = w3abdhqtu_rs::Value::Str(format!("TRIGSTR_{next:03}"));
                next += 1;
                copied = true;
            }
            if copied {
                self.placed.strings = Some((src, bom));
                self.strings_changed();
            }
        }
        data.customs.push(w3abdhqtu_rs::Object { base: base_code, id, sets });
        self.placed.objects.insert(kind, data);
        let snapshot = if self.placed.strings != strings_before {
            crate::edit::Snapshot::Many(vec![crate::edit::Snapshot::Strings(strings_before), crate::edit::Snapshot::Objects(kind, before)])
        } else {
            crate::edit::Snapshot::Objects(kind, before)
        };
        self.edits.record(snapshot);
        let mut out = vec![self.object_list(k), self.object_fields(k, &id.to_string())];
        out.extend(self.object_types_changed(kind));
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// A kind's object data written to `path` (World Editor's File >
    /// Export: `.w3u` ...): the map's changes, a string of the map's
    /// (`TRIGSTR_7`) as its text (another map's strings aren't these).
    pub fn objects_export(&mut self, k: u8, path: &str) -> Vec<ServerMsg> {
        let Some(kind) = self.object_kind(k) else { return vec![ServerMsg::State(self.state(format!("no kind {k}")))] };
        let Some(mut data) = self.placed.objects.get(&kind).cloned() else {
            return vec![ServerMsg::State(self.state("The map changes none of these: nothing to export.".into()))];
        };
        for o in data.originals.iter_mut().chain(data.customs.iter_mut()) {
            for m in o.sets.iter_mut().flat_map(|s| s.mods.iter_mut()) {
                if let w3abdhqtu_rs::Value::Str(v) = &mut m.value
                    && v.starts_with("TRIGSTR_")
                {
                    *v = self.text(v);
                }
            }
        }
        let message = match data.to_bytes().map_err(|e| e.to_string()).and_then(|b| std::fs::write(path, b).map_err(|e| format!("{path}: {e}"))) {
            Ok(()) => format!("Exported {} changed and {} custom to {path}.", data.originals.len(), data.customs.len()),
            Err(e) => format!("Not exported: {e}"),
        };
        vec![ServerMsg::State(self.state(message))]
    }

    /// A kind's object data read from `path` (World Editor's File >
    /// Import: another map's `.w3u` ...) in place of the map's; an undo.
    pub fn objects_import(&mut self, k: u8, path: &str) -> Vec<ServerMsg> {
        let Some(kind) = self.object_kind(k) else { return vec![ServerMsg::State(self.state(format!("no kind {k}")))] };
        let read = std::fs::read(path).map_err(|e| format!("{path}: {e}")).and_then(|b| w3abdhqtu_rs::parse(&b, kind).map_err(|e| format!("{path}: {e}")));
        let imported = match read {
            Ok(d) => d,
            Err(e) => return vec![ServerMsg::State(self.state(format!("Not imported: {e}")))],
        };
        let said = format!("Imported {} changed and {} custom from {path}.", imported.originals.len(), imported.customs.len());
        self.objects_edit(k, kind, move |data, _| {
            *data = imported;
            Ok(said)
        })
    }

    /// Object `id` of `kind` taken away (one of the map's), or its
    /// changes (one of the game's): the game's again.
    pub fn object_delete(&mut self, k: u8, id: &str) -> Vec<ServerMsg> {
        let Some(kind) = self.object_kind(k) else { return vec![ServerMsg::State(self.state(format!("no kind {k}")))] };
        let Some(code) = parser_rs::bin::Rawcode::parse(id) else { return vec![ServerMsg::State(self.state(format!("{id} isn't an id")))] };
        self.objects_edit(k, kind, |data, _| {
            match crate::objdata::find(data, code) {
                Some((true, i)) => {
                    data.customs.remove(i);
                }
                Some((false, i)) => {
                    data.originals.remove(i);
                }
                None => return Err(format!("{id} has no changes to take out.")),
            }
            Ok(String::new())
        })
    }

    /// The gameplay constants (`war3mapMisc.txt`) or the game interface
    /// (`war3mapSkin.txt`), as their panel shows them: whether the map has
    /// its own, and each field (its id, name, key, type, the value it has,
    /// the game's, its limits). A value that's a string of the map's
    /// (`TRIGSTR_919`) as its text.
    pub fn constants_msg(&mut self, book: crate::constants::Book) -> ServerMsg {
        let names = &self.names;
        let c = self.constants[book.index()].get_or_insert_with(|| crate::constants::Constants::load(&self.game, book, &|s| wc3_server::names::plain(&names.resolve(s))));
        let text = self.placed.books[book.index()].as_deref().unwrap_or("");
        let strings = &self.strings;
        let fields = c
            .fields
            .iter()
            .map(|f| {
                let game = c.game_value(f);
                let value = crate::constants::get(text, &f.section, &f.key).map(|v| strings.as_ref().map_or(v.clone(), |s| s.resolve(&v))).unwrap_or_else(|| game.clone());
                ConstantMsg { id: f.id.clone(), name: f.name.clone(), key: f.key.clone(), ty: f.ty.clone(), value, game, min: f.min.clone(), max: f.max.clone() }
            })
            .collect();
        ServerMsg::Constants { book: book as u8, custom: self.placed.books[book.index()].is_some(), fields }
    }

    /// A gameplay constant or a game interface's field set (`id`; checked
    /// by its type and limits): on its line of the map's file, or taken
    /// out when it's the game's; one that's a string of the map's
    /// (`TRIGSTR_919`) sets that string. `custom` 1 the map's own (a file,
    /// empty), 0 the game's again (no file). An undo each.
    pub fn constant_set(&mut self, book: crate::constants::Book, id: &str, value: &str) -> Vec<ServerMsg> {
        let i = book.index();
        let next = if id == "custom" {
            match value {
                "1" => Ok(Some(self.placed.books[i].clone().unwrap_or_else(|| book.first().to_string()))),
                "0" => Ok(None),
                _ => Err(format!("custom can't be {value}: 0 or 1")),
            }
        } else {
            self.constants_msg(book);
            let c = self.constants[i].as_ref().unwrap();
            let text = self.placed.books[i].clone();
            match c.field(id) {
                None => Err(format!("No such field {id} in {}.", book.file())),
                Some(f) => {
                    // A string of the map's: that string set.
                    let raw = text.as_deref().and_then(|t| crate::constants::get(t, &f.section, &f.key));
                    if let Some(n) = raw.as_deref().and_then(|r| r.strip_prefix("TRIGSTR_")).and_then(|n| n.parse::<u32>().ok()) {
                        let mut out = self.string_set(n, value);
                        out.insert(0, self.constants_msg(book));
                        return out;
                    }
                    crate::constants::check(f, value).map(|v| {
                        let text = text.unwrap_or_else(|| book.first().to_string());
                        let game = c.game_value(f);
                        let set = if crate::constants::same(&v, &game) { None } else { Some(v.as_str()) };
                        Some(crate::constants::set(&text, &f.section, &f.key, set))
                    })
                }
            }
        };
        let next = match next {
            Ok(n) => n,
            Err(e) => return vec![self.constants_msg(book), ServerMsg::State(self.state(e))],
        };
        if next == self.placed.books[i] {
            return vec![self.constants_msg(book), ServerMsg::State(self.state(String::new()))];
        }
        let before = std::mem::replace(&mut self.placed.books[i], next);
        self.edits.record(crate::edit::Snapshot::Book(book, before));
        let mut out = vec![self.constants_msg(book)];
        out.extend(self.sync_docs());
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// The map's info as the page shows it ([`info_fields`](Self::info_fields)).
    pub fn info_msg(&self) -> ServerMsg {
        ServerMsg::Info(self.info_fields())
    }

    /// The map's info, a field each as text: `name`, `author`,
    /// `description`, `players_recommended` (a string of the map's as its
    /// text); `loading_screen` (-1 none), `loading_screen_model`,
    /// `loading_text`, `loading_title`, `loading_subtitle`,
    /// `game_data_set`, `prologue_path`, `prologue_text`, `prologue_title`,
    /// `prologue_subtitle`; `flags` (`w3i_rs::FLAGS`' bits); The Frozen
    /// Throne's `fog_style`, `fog_start`, `fog_end`, `fog_density`,
    /// `fog_color` and `water_color` (`r,g,b,a`), `weather` (an id, empty
    /// none), `sound_environment`, `light_tileset` (a letter, empty the
    /// map's own); each player's `player.<i>.name`, `.kind`, `.race`,
    /// `.fixed_start` and its `.number`; each force's `force.<i>.name`,
    /// `.flags`, `.players` (a bit a player). And what to choose from:
    /// `version`, `tft` (1: its fields), `weathers` and `tilesets` (a line
    /// each, id and name by a tab).
    pub fn info_fields(&self) -> Vec<(String, String)> {
        let Some(i) = self.info.as_ref() else { return Vec::new() };
        let has = w3i_rs::Has::of(i.version);
        let text = |t: &str| self.text(t);
        let rgba = |c: [u8; 4]| format!("{},{},{},{}", c[0], c[1], c[2], c[3]);
        let mut out: Vec<(String, String)> = vec![
            ("version".into(), i.version.to_string()),
            ("tft".into(), (has.tft as u8).to_string()),
            ("name".into(), text(&i.name)),
            ("author".into(), text(&i.author)),
            ("description".into(), text(&i.description)),
            ("players_recommended".into(), text(&i.players_recommended)),
            ("loading_screen".into(), i.loading_screen.to_string()),
            ("loading_text".into(), text(&i.loading_text)),
            ("loading_title".into(), text(&i.loading_title)),
            ("loading_subtitle".into(), text(&i.loading_subtitle)),
            ("game_data_set".into(), i.game_data_set.to_string()),
            ("prologue_text".into(), text(&i.prologue_text)),
            ("prologue_title".into(), text(&i.prologue_title)),
            ("prologue_subtitle".into(), text(&i.prologue_subtitle)),
            ("flags".into(), i.flags.to_string()),
        ];
        // The camera bounds by their sides (its bottom left and top right
        // corners), and the map's extent they're within.
        let b = i.camera_bounds;
        let t = &self.terrain;
        let extent = [t.offset_x, t.offset_y, t.offset_x + (t.width as f32 - 1.0) * w3e_rs::CELL, t.offset_y + (t.height as f32 - 1.0) * w3e_rs::CELL];
        for (k, v) in [("camera.left", b[0]), ("camera.bottom", b[1]), ("camera.right", b[2]), ("camera.top", b[3])] {
            out.push((k.into(), format!("{}", v.round())));
        }
        out.push(("camera.extent".into(), extent.map(|v| v.round().to_string()).join(",")));
        if has.tft {
            // The fog's colour is stored blue, green, red, alpha.
            let f = i.fog.color;
            out.extend([
                ("loading_screen_model".into(), i.loading_screen_model.clone()),
                ("prologue_path".into(), i.prologue_path.clone()),
                ("fog_style".into(), i.fog.style.to_string()),
                ("fog_start".into(), i.fog.start_z.to_string()),
                ("fog_end".into(), i.fog.end_z.to_string()),
                ("fog_density".into(), i.fog.density.to_string()),
                ("fog_color".into(), rgba([f[2], f[1], f[0], f[3]])),
                ("weather".into(), if i.weather.0 == [0; 4] { String::new() } else { i.weather.to_string() }),
                ("sound_environment".into(), i.sound_environment.clone()),
                ("light_tileset".into(), if i.light_tileset == 0 { String::new() } else { (i.light_tileset as char).to_string() }),
                ("water_color".into(), rgba(i.water_color)),
            ]);
        }
        for (n, p) in i.players.iter().enumerate() {
            for (k, v) in [("number", p.number.to_string()), ("name", text(&p.name)), ("kind", p.kind.to_string()), ("race", p.race.to_string()), ("fixed_start", p.fixed_start.to_string())] {
                out.push((format!("player.{n}.{k}"), v));
            }
        }
        for (n, f) in i.forces.iter().enumerate() {
            for (k, v) in [("name", text(&f.name)), ("flags", f.flags.to_string()), ("players", f.players.to_string())] {
                out.push((format!("force.{n}.{k}"), v));
            }
        }
        // The random groups: a column's kind each (0 a unit, 1 a building,
        // 2 an item), a row each its chance and an id a column.
        for (n, t) in i.unit_tables.iter().enumerate() {
            let columns = t.columns.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
            let id = |id: &parser_rs::bin::Rawcode| if *id == parser_rs::bin::Rawcode::NONE { String::new() } else { id.to_string() };
            let rows = t.rows.iter().map(|(c, ids)| format!("{c}:{}", ids.iter().map(id).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(";");
            for (k, v) in [("name", text(&t.name)), ("columns", columns), ("rows", rows)] {
                out.push((format!("unit_table.{n}.{k}"), v));
            }
        }
        // The tech tree's objects made unavailable (an id, its players a bit
        // each) and the upgrades' levels made unavailable, available or
        // researched (an id, its level from 0, 0 1 2, its players).
        out.push(("techs".into(), i.techs.iter().map(|t| format!("{}:{}", t.id, t.players)).collect::<Vec<_>>().join(";")));
        out.push(("upgrades".into(), i.upgrades.iter().map(|u| format!("{}:{}:{}:{}", u.id, u.level, u.availability, u.players)).collect::<Vec<_>>().join(";")));
        // The item tables: their sets as a thing's drops are written.
        for (n, t) in i.item_tables.iter().enumerate() {
            let sets = t.sets.iter().map(|set| set.iter().map(|(c, id)| format!("{id}:{c}")).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";");
            for (k, v) in [("name", text(&t.name)), ("sets", sets)] {
                out.push((format!("item_table.{n}.{k}"), v));
            }
        }
        let mut weathers: Vec<(&String, &String)> = self.names.weather.iter().collect();
        weathers.sort_by(|a, b| a.1.cmp(b.1));
        out.push(("weathers".into(), weathers.iter().map(|(id, n)| format!("{id}\t{n}")).collect::<Vec<_>>().join("\n")));
        let mut tilesets: Vec<(&char, &String)> = self.names.tilesets.iter().collect();
        tilesets.sort();
        out.push(("tilesets".into(), tilesets.iter().map(|(l, n)| format!("{l}\t{n}")).collect::<Vec<_>>().join("\n")));
        out
    }

    /// The map's info's `field` ([`info_fields`](Self::info_fields)') set
    /// from `value`; a text that names a string of the map's (`TRIGSTR_3`)
    /// sets that string. An undo each; said when it doesn't read.
    pub fn info_set(&mut self, field: &str, value: &str) -> Vec<ServerMsg> {
        let Some(info) = self.info.as_ref() else { return vec![ServerMsg::State(self.state("The map has no war3map.w3i.".into()))] };
        // A text that's a string of the map's: the string set.
        let raw = match field {
            "name" => Some(&info.name),
            "author" => Some(&info.author),
            "description" => Some(&info.description),
            "players_recommended" => Some(&info.players_recommended),
            "loading_text" => Some(&info.loading_text),
            "loading_title" => Some(&info.loading_title),
            "loading_subtitle" => Some(&info.loading_subtitle),
            "prologue_text" => Some(&info.prologue_text),
            "prologue_title" => Some(&info.prologue_title),
            "prologue_subtitle" => Some(&info.prologue_subtitle),
            f if f.starts_with("player.") && f.ends_with(".name") => f.split('.').nth(1).and_then(|n| n.parse::<usize>().ok()).and_then(|n| info.players.get(n)).map(|p| &p.name),
            f if f.starts_with("unit_table.") && f.ends_with(".name") => f.split('.').nth(1).and_then(|n| n.parse::<usize>().ok()).and_then(|n| info.unit_tables.get(n)).map(|t| &t.name),
            f if f.starts_with("item_table.") && f.ends_with(".name") => f.split('.').nth(1).and_then(|n| n.parse::<usize>().ok()).and_then(|n| info.item_tables.get(n)).map(|t| &t.name),
            f if f.starts_with("force.") && f.ends_with(".name") => f.split('.').nth(1).and_then(|n| n.parse::<usize>().ok()).and_then(|n| info.forces.get(n)).map(|p| &p.name),
            _ => None,
        };
        if let Some(n) = raw.and_then(|r| r.strip_prefix("TRIGSTR_")).and_then(|n| n.parse::<u32>().ok()) {
            let mut out = self.string_set(n, value);
            out.insert(0, self.info_msg());
            out.insert(1, self.map_msg());
            return out;
        }
        let mut info = info.clone();
        let tft = w3i_rs::Has::of(info.version).tft;
        let int = |v: &str| v.trim().parse::<i32>().map_err(|_| format!("{v:?} isn't a whole number"));
        let real = |v: &str| v.trim().parse::<f32>().ok().filter(|f| f.is_finite()).ok_or(format!("{v:?} isn't a number"));
        let rgba = |v: &str| -> Result<[u8; 4], String> {
            let parts: Vec<u8> = v.split(',').map(|p| p.trim().parse::<u8>()).collect::<Result<_, _>>().map_err(|_| format!("{v:?}: r,g,b,a, each 0 to 255"))?;
            <[u8; 4]>::try_from(parts).map_err(|_| format!("{v:?}: r,g,b,a, each 0 to 255"))
        };
        let changed: Result<(), String> = (|| {
            let tft_only = || if tft { Ok(()) } else { Err(format!("{field} is The Frozen Throne's")) };
            match field {
                "name" => info.name = value.into(),
                "author" => info.author = value.into(),
                "description" => info.description = value.into(),
                "players_recommended" => info.players_recommended = value.into(),
                "loading_screen" => info.loading_screen = int(value)?.max(-1),
                "loading_text" => info.loading_text = value.into(),
                "loading_title" => info.loading_title = value.into(),
                "loading_subtitle" => info.loading_subtitle = value.into(),
                "game_data_set" => info.game_data_set = int(value)?,
                "prologue_text" => info.prologue_text = value.into(),
                "prologue_title" => info.prologue_title = value.into(),
                "prologue_subtitle" => info.prologue_subtitle = value.into(),
                "flags" => info.flags = value.trim().parse().map_err(|_| format!("{value:?} isn't flags"))?,
                "loading_screen_model" => (tft_only()?, info.loading_screen_model = value.into()).1,
                "prologue_path" => (tft_only()?, info.prologue_path = value.into()).1,
                "fog_style" => {
                    tft_only()?;
                    let v = int(value)?;
                    if !(0..=2).contains(&v) {
                        return Err("a fog style is 0 to 2".into());
                    }
                    info.fog.style = v;
                }
                // A side of the camera bounds (its corners kept a rectangle,
                // within the map), or all of them as World Editor works them
                // out from the playable area.
                "camera.reset" => info.camera_bounds = crate::resize::camera_bounds(&self.terrain, info.camera_complements),
                f if f.starts_with("camera.") => {
                    let side = ["camera.left", "camera.bottom", "camera.right", "camera.top"].iter().position(|s| *s == f).ok_or(format!("no field {f}"))?;
                    let mut sides = [info.camera_bounds[0], info.camera_bounds[1], info.camera_bounds[2], info.camera_bounds[3]];
                    sides[side] = real(value)?;
                    let t = &self.terrain;
                    let (x0, y0) = (t.offset_x, t.offset_y);
                    let (x1, y1) = (x0 + (t.width as f32 - 1.0) * w3e_rs::CELL, y0 + (t.height as f32 - 1.0) * w3e_rs::CELL);
                    let [l, b, r, tp] = sides;
                    if !(x0 <= l && l < r && r <= x1 && y0 <= b && b < tp && tp <= y1) {
                        return Err(format!("{l}, {b} to {r}, {tp} isn't within the map ({x0}, {y0} to {x1}, {y1}), left of and below its other corner"));
                    }
                    info.camera_bounds = [l, b, r, tp, l, tp, r, b];
                }
                "fog_start" => (tft_only()?, info.fog.start_z = real(value)?).1,
                "fog_end" => (tft_only()?, info.fog.end_z = real(value)?).1,
                "fog_density" => (tft_only()?, info.fog.density = real(value)?).1,
                "fog_color" => {
                    tft_only()?;
                    let [r, g, b, a] = rgba(value)?;
                    info.fog.color = [b, g, r, a];
                }
                "water_color" => (tft_only()?, info.water_color = rgba(value)?).1,
                "weather" => {
                    tft_only()?;
                    info.weather = if value.trim().is_empty() { parser_rs::bin::Rawcode([0; 4]) } else { parser_rs::bin::Rawcode::parse(value.trim()).ok_or(format!("{value:?} isn't an id"))? };
                }
                "sound_environment" => (tft_only()?, info.sound_environment = value.into()).1,
                "light_tileset" => {
                    tft_only()?;
                    info.light_tileset = match value.trim().as_bytes() {
                        [] => 0,
                        [c] if c.is_ascii_alphabetic() => *c,
                        _ => return Err(format!("{value:?} isn't a tileset's letter")),
                    };
                }
                "player.add" => {
                    // A player slot of its own: World Editor's defaults,
                    // its start where a start location of its is.
                    let number = int(value)?;
                    let most = if w3i_rs::Has::of(info.version).v31 { 24 } else { 12 };
                    if !(0..most).contains(&number) {
                        return Err(format!("a player is 1 to {most}"));
                    }
                    if info.players.iter().any(|p| p.number == number) {
                        return Err(format!("Player {} is there already", number + 1));
                    }
                    let start = self.placed.units.as_ref().and_then(|u| u.units.iter().find(|u| u.placement.id.to_string() == crate::placed::START_LOCATION && u.player == number as u32)).map(|u| (u.placement.x, u.placement.y));
                    let (start_x, start_y) = start.unwrap_or_default();
                    let at = info.players.iter().position(|p| p.number > number).unwrap_or(info.players.len());
                    info.players.insert(at, new_player(number, start_x, start_y));
                }
                "techs" => {
                    let mut techs = Vec::new();
                    for t in value.split(';').filter(|t| !t.trim().is_empty()) {
                        let (id, players) = t.split_once(':').unwrap_or((t, "0"));
                        let id = parser_rs::bin::Rawcode::parse(id.trim()).ok_or(format!("{t:?}: an id is four characters"))?;
                        let players: u32 = players.trim().parse().map_err(|_| format!("{t:?}: players are a number"))?;
                        techs.push(w3i_rs::Tech { players, id });
                    }
                    info.techs = techs;
                }
                "upgrades" => {
                    let mut ups = Vec::new();
                    for u in value.split(';').filter(|u| !u.trim().is_empty()) {
                        let p: Vec<&str> = u.split(':').collect();
                        let [id, level, availability, players] = p[..] else { return Err(format!("{u:?}: id:level:availability:players")) };
                        let id = parser_rs::bin::Rawcode::parse(id.trim()).ok_or(format!("{u:?}: an id is four characters"))?;
                        let level = int(level)?;
                        let availability = int(availability)?;
                        if level < 0 || !(0..=2).contains(&availability) {
                            return Err(format!("{u:?}: a level from 0, availability 0 to 2"));
                        }
                        let players: u32 = players.trim().parse().map_err(|_| format!("{u:?}: players are a number"))?;
                        ups.push(w3i_rs::Upgrade { players, id, level, availability });
                    }
                    info.upgrades = ups;
                }
                "unit_table.add" => {
                    let number = info.unit_tables.iter().map(|t| t.number).max().map_or(0, |n| n + 1);
                    let name = if value.trim().is_empty() { format!("Random Group {}", number + 1) } else { value.to_string() };
                    info.unit_tables.push(w3i_rs::UnitTable { number, name, columns: vec![0], rows: Vec::new() });
                }
                "item_table.add" => {
                    tft_only()?;
                    let number = info.item_tables.iter().map(|t| t.number).max().map_or(0, |n| n + 1);
                    let name = if value.trim().is_empty() { format!("Item Table {}", number + 1) } else { value.to_string() };
                    info.item_tables.push(w3i_rs::ItemTable { number, name, sets: Vec::new() });
                }
                "force.add" => {
                    let name = if value.trim().is_empty() { format!("Force {}", info.forces.len() + 1) } else { value.to_string() };
                    info.forces.push(w3i_rs::Force { flags: 0, players: 0, name });
                }
                f => {
                    let parts: Vec<&str> = f.split('.').collect();
                    let [list, n, key] = parts[..] else { return Err(format!("no field {f}")) };
                    let n: usize = n.parse().map_err(|_| format!("no field {f}"))?;
                    match (list, key) {
                        ("player", _) => {
                            let p = info.players.get_mut(n).ok_or(format!("no player {n}"))?;
                            match key {
                                "name" => p.name = value.into(),
                                "kind" => p.kind = int(value)?.clamp(1, 4),
                                "race" => p.race = int(value)?.clamp(0, 4),
                                "fixed_start" => p.fixed_start = int(value)?.clamp(0, 1),
                                "remove" => {
                                    // Out of the forces too.
                                    let bit = 1u32.checked_shl(p.number as u32).unwrap_or(0);
                                    info.players.remove(n);
                                    for force in &mut info.forces {
                                        force.players &= !bit;
                                    }
                                }
                                _ => return Err(format!("no field {f}")),
                            }
                        }
                        ("unit_table", _) => {
                            let t = info.unit_tables.get_mut(n).ok_or(format!("no random group {n}"))?;
                            match key {
                                "name" => t.name = value.into(),
                                "columns" => {
                                    let columns: Vec<i32> = value.split(',').filter(|c| !c.trim().is_empty()).map(|c| c.trim().parse::<i32>().ok().filter(|c| (0..=2).contains(c)).ok_or(format!("{c:?}: a column is 0 a unit, 1 a building, 2 an item"))).collect::<Result<_, _>>()?;
                                    // Its rows' ids a column each: cut or filled.
                                    for (_, ids) in &mut t.rows {
                                        ids.resize(columns.len(), parser_rs::bin::Rawcode::NONE);
                                    }
                                    t.columns = columns;
                                }
                                "rows" => {
                                    let mut rows = Vec::new();
                                    for row in value.split(';').filter(|r| !r.trim().is_empty()) {
                                        let (c, ids) = row.split_once(':').unwrap_or((row, ""));
                                        let c: i32 = c.trim().parse().map_err(|_| format!("{row:?}: a row is its chance, then its ids"))?;
                                        let ids: Vec<parser_rs::bin::Rawcode> = ids.split(',').map(|id| if id.trim().is_empty() { Some(parser_rs::bin::Rawcode::NONE) } else { parser_rs::bin::Rawcode::parse(id.trim()) }).collect::<Option<_>>().ok_or(format!("{row:?}: an id is four characters"))?;
                                        if ids.len() != t.columns.len() {
                                            return Err(format!("{row:?}: {} ids for {} columns", ids.len(), t.columns.len()));
                                        }
                                        rows.push((c, ids));
                                    }
                                    let total: i32 = rows.iter().map(|(c, _)| c).sum();
                                    if total > 100 {
                                        return Err(format!("its chances are {total}%, over 100"));
                                    }
                                    t.rows = rows;
                                }
                                "remove" => {
                                    info.unit_tables.remove(n);
                                }
                                _ => return Err(format!("no field {f}")),
                            }
                        }
                        ("item_table", _) => {
                            let t = info.item_tables.get_mut(n).ok_or(format!("no item table {n}"))?;
                            match key {
                                "name" => t.name = value.into(),
                                "sets" => {
                                    let mut sets = Vec::new();
                                    for set in value.split(';').filter(|s| !s.trim().is_empty()) {
                                        let mut items = Vec::new();
                                        for e in set.split(',').filter(|e| !e.trim().is_empty()) {
                                            let (id, c) = e.split_once(':').unwrap_or((e, "100"));
                                            let c: i32 = c.trim().parse().map_err(|_| format!("{e:?}: a chance is a number"))?;
                                            items.push((c, parser_rs::bin::Rawcode::parse(id.trim()).ok_or(format!("{e:?}: an id is four characters"))?));
                                        }
                                        let total: i32 = items.iter().map(|(c, _)| c).sum();
                                        if total > 100 {
                                            return Err(format!("a set's chances are {total}%, over 100"));
                                        }
                                        sets.push(items);
                                    }
                                    t.sets = sets;
                                }
                                "remove" => {
                                    info.item_tables.remove(n);
                                }
                                _ => return Err(format!("no field {f}")),
                            }
                        }
                        ("force", _) => {
                            let force = info.forces.get_mut(n).ok_or(format!("no force {n}"))?;
                            match key {
                                "name" => force.name = value.into(),
                                "flags" => force.flags = value.trim().parse().map_err(|_| format!("{value:?} isn't flags"))?,
                                "players" => force.players = value.trim().parse().map_err(|_| format!("{value:?} isn't players"))?,
                                "remove" => {
                                    info.forces.remove(n);
                                }
                                _ => return Err(format!("no field {f}")),
                            }
                        }
                        _ => return Err(format!("no field {f}")),
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = changed {
            let what = if field.starts_with("camera.") { "camera bounds".to_string() } else { field.replace('_', " ") };
            return vec![ServerMsg::State(self.state(format!("The map's {what}: {e}.")))];
        }
        let before = self.info.replace(info);
        self.edits.record(crate::edit::Snapshot::Info(Box::new(before)));
        // (The overlays: the bounds' lines.)
        let mut out = vec![self.info_msg(), self.map_msg(), ServerMsg::Overlays(self.overlays())];
        out.extend(self.info_changed());
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// What follows the map's info, once changed (an edit, an undo, its
    /// file): the game data set, then the light and the fog, the water's
    /// colour, each told when it's another than `look_sent`.
    fn info_changed(&mut self) -> Vec<ServerMsg> {
        let mut out = Vec::new();
        if self.art_follows() && self.drawn.is_some() {
            out.extend(self.art_msgs());
            out.extend(self.place_objects());
        }
        out.extend(self.data_set_changed());
        let look = self.look();
        if look != self.look_sent {
            if look.0 != self.look_sent.0 {
                out.push(ServerMsg::Water(self.water()));
            }
            if (look.1, &look.2) != (self.look_sent.1, &self.look_sent.2) {
                out.push(ServerMsg::Light(self.light()));
            }
            self.look_sent = look;
        }
        out
    }

    /// What of the map's info the view is drawn by: the water's colour,
    /// the light's tileset, the fog.
    fn look(&self) -> Look {
        (self.water_tint(), self.light_letter(), self.fog())
    }

    /// The map's info may name another game data set now (itself, or by
    /// being a melee map or not): the game's tables that set's then, as a
    /// running game has them, all that's read from them again; nothing
    /// when it's the same.
    fn data_set_changed(&mut self) -> Vec<ServerMsg> {
        let set = self.info.as_ref().and_then(wc3_server::game::data_set);
        if set == self.game.set() {
            return Vec::new();
        }
        let lookup = Lookup::of(&self.project);
        self.game = lookup.open_as(wc3_server::game::ByMap { set, ..self.game.by_map() }).0;
        self.names = wc3_server::names::with_objects_in(&lookup, &self.game);
        self.object_tables = Default::default();
        self.constants = [None, None];
        let mut types = crate::types::Types::load(&self.game);
        types.apply(&self.placed.objects);
        self.types = Some(types);
        let mut out = Vec::new();
        for (k, kind) in crate::objdata::KINDS.into_iter().enumerate() {
            self.objects_renamed(kind);
            out.push(self.object_list(k as u8));
        }
        out.extend(crate::constants::BOOKS.map(|b| self.constants_msg(b)));
        if self.drawn.is_some() {
            out.extend(self.place_objects());
            out.push(ServerMsg::ObjectPalette(self.object_palette()));
        }
        out
    }

    /// Takes the map's file `name` out of where it is: a root folder's
    /// file, or the root map's; what was done (empty: nothing had it).
    fn delete_file(&self, name: &str) -> Result<String, String> {
        let roots: Vec<PathBuf> = self.project.roots.iter().map(|r| project::normalize(r)).collect();
        match self.game.find(name) {
            Some(wc3_server::game::Source::File(file)) if roots.iter().any(|r| project::normalize(&file).starts_with(r)) => {
                std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                Ok(format!("{} removed", file.display()))
            }
            Some(wc3_server::game::Source::Archive(map)) if roots.contains(&project::normalize(&map)) => {
                let path = map.join(name);
                wc3_server::mapfs::MapFs::default().delete(&path, false).map_err(|e| format!("{}: {e:?}", path.display()))?;
                Ok(format!("{} removed", path.display()))
            }
            _ => Ok(String::new()),
        }
    }

    /// The map's sounds (`war3map.w3s`), as the page lists them.
    pub fn sounds_msg(&self) -> ServerMsg {
        ServerMsg::Sounds(self.placed.sounds.as_ref().map(|s| s.sounds.clone()).unwrap_or_default())
    }

    /// A sound edit: its state recorded for undo, `change` made (refused,
    /// said, when it errs), the sounds again. A map without
    /// `war3map.w3s` gets one.
    fn sounds_edit(&mut self, change: impl FnOnce(&mut w3s_rs::Sounds) -> Result<String, String>) -> Vec<ServerMsg> {
        let sounds = self.placed.sounds.get_or_insert_with(w3s_rs::Sounds::new);
        let before = sounds.sounds.clone();
        let message = match change(sounds) {
            Ok(said) => {
                self.edits.record(crate::edit::Snapshot::Sounds(before));
                said
            }
            Err(message) => {
                sounds.sounds = before;
                message
            }
        };
        vec![self.sounds_msg(), ServerMsg::State(self.state(message))]
    }

    /// Whether the game's files or the map's have `file`; said when not.
    fn sound_file_note(&self, file: &str) -> String {
        // As the game finds it: `.ogg`, `.flac`, then `.wav`, whatever is written.
        if self.game.find_resource(file, wc3_build::resource::Kind::Sound).is_some() { String::new() } else { format!("{file} isn't in the game's files or the map's (as .ogg, .flac or .wav).") }
    }

    /// A sound of `file` (a path in the game's files or the map's) made
    /// as World Editor makes one ([`w3s_rs::Sound::new`]: 3D, stopping out
    /// of range, the rest its label's defaults), its variable `gg_snd_`
    /// and the file's name (`_2` ... when that's taken).
    pub fn sound_new(&mut self, file: &str) -> Vec<ServerMsg> {
        let file = file.trim().replace('/', "\\");
        if file.is_empty() {
            return vec![ServerMsg::State(self.state("A sound needs a file.".to_string()))];
        }
        let note = self.sound_file_note(&file);
        self.sounds_edit(|sounds| {
            let stem = file.rsplit('\\').next().unwrap_or(&file);
            let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
            let base: String = format!("gg_snd_{}", stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect::<String>());
            let taken = |n: &str| sounds.sounds.iter().any(|s| s.name.eq_ignore_ascii_case(n));
            let name = if taken(&base) { (2..).map(|k| format!("{base}_{k}")).find(|n| !taken(n)).unwrap() } else { base };
            sounds.sounds.push(w3s_rs::Sound::new(name, file.clone()));
            Ok(note)
        })
    }

    /// Sound `index`'s `field` set to `value`: `name` (its variable:
    /// `gg_snd_` and a name, no other sound's), `file`, `eax` (a label of
    /// `UI\\SoundInfo\\EAXDefs.slk`), `flags` (a number:
    /// `w3s_rs::FLAGS`' bits), or a number of `w3s_rs::Sound::numbers`
    /// (empty: "use default"; `volume` 0 to 127, `channel` one of
    /// `w3s_rs::CHANNELS`, a distance, fade or cone angle not below 0,
    /// `pitch` over 0). An undo each.
    pub fn sound_set(&mut self, index: u32, field: &str, value: &str) -> Vec<ServerMsg> {
        let note = if field == "file" { self.sound_file_note(value.trim()) } else { String::new() };
        let (field, value) = (field.to_string(), value.trim().to_string());
        self.sounds_edit(move |sounds| {
            let i = index as usize;
            if i >= sounds.sounds.len() {
                return Err(format!("no sound {index}"));
            }
            let bad = || format!("A sound's {} can't be {value:?}.", field.replace('_', " "));
            match field.as_str() {
                "name" => {
                    let rest = value.strip_prefix("gg_snd_").unwrap_or("");
                    let fine = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !rest.ends_with('_');
                    if !fine {
                        return Err(format!("A sound's name is gg_snd_ and letters, digits, underscores (not last): not {value:?}."));
                    }
                    if sounds.sounds.iter().enumerate().any(|(k, s)| k != i && s.name.eq_ignore_ascii_case(&value)) {
                        return Err(format!("Another sound is {value}."));
                    }
                    sounds.sounds[i].name = value.clone();
                }
                "file" if !value.is_empty() => sounds.sounds[i].file = value.replace('/', "\\"),
                "eax" if !value.is_empty() => sounds.sounds[i].eax = value.clone(),
                "flags" => sounds.sounds[i].flags = value.parse::<u32>().map_err(|_| bad())?,
                _ => {
                    let s = &mut sounds.sounds[i];
                    let Some((_, kind)) = s.numbers().into_iter().find(|(n, _)| *n == field) else { return Err(bad()) };
                    let v = if value.is_empty() {
                        match kind {
                            w3s_rs::Value::Int(_) => w3s_rs::Value::Int(w3s_rs::DEFAULT_INT),
                            w3s_rs::Value::Real(_) => w3s_rs::Value::Real(w3s_rs::DEFAULT_REAL),
                        }
                    } else {
                        let x: f64 = value.parse().map_err(|_| bad())?;
                        let fine = x.is_finite()
                            && match field.as_str() {
                                "volume" | "cone_outside_volume" => (0.0..=127.0).contains(&x),
                                "channel" => w3s_rs::CHANNELS.iter().any(|(c, _)| *c as f64 == x),
                                "pitch" => x > 0.0,
                                "cone_x" | "cone_y" | "cone_z" => true,
                                _ => x >= 0.0,
                            };
                        match kind {
                            w3s_rs::Value::Int(_) if fine && x.fract() == 0.0 => w3s_rs::Value::Int(x as i32),
                            w3s_rs::Value::Real(_) if fine => w3s_rs::Value::Real(x as f32),
                            _ => return Err(bad()),
                        }
                    };
                    s.set_number(&field, v);
                }
            }
            Ok(note)
        })
    }

    /// Sound `index` taken away.
    pub fn sound_delete(&mut self, index: u32) -> Vec<ServerMsg> {
        self.sounds_edit(|sounds| {
            if (index as usize) >= sounds.sounds.len() {
                return Err(format!("no sound {index}"));
            }
            sounds.sounds.remove(index as usize);
            Ok(String::new())
        })
    }

    /// The sound files the game's and the map's layers have (`.wav`,
    /// `.mp3`, `.flac`, `.ogg`), and the ones to be imported: what a
    /// sound is made of, to pick from.
    pub fn sound_files(&self) -> Vec<(String, bool)> {
        let sound = |n: &str| {
            let n = n.to_ascii_lowercase();
            [".wav", ".mp3", ".flac", ".ogg"].iter().any(|e| n.ends_with(e))
        };
        let mut out: Vec<String> = self.game.names().into_iter().filter(|n| sound(n)).collect();
        out.sort_by_key(|n| n.to_ascii_lowercase());
        let own = |n: &str| match self.game.find(n) {
            Some(storm_rs::archive::Source::Archive(at) | storm_rs::archive::Source::File(at)) => self.project.roots.iter().any(|r| at.starts_with(r)),
            _ => false,
        };
        out.into_iter().map(|n| (own(&n), n)).map(|(own, n)| (n, own)).collect()
    }

    /// A sound file's bytes, for the page to play: through the layers (a
    /// `.wav` the game has as `.flac` or `.mp3` too); empty, and why, when
    /// none has it.
    pub fn sound_data(&self, file: &str) -> ServerMsg {
        let file = file.replace('/', "\\");
        let stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s);
        let found = std::iter::once(file.clone()).chain(["flac", "mp3", "wav"].iter().map(|e| format!("{stem}.{e}"))).find_map(|n| self.game.read(&n).map(|(b, _)| b));
        match found {
            Some(bytes) => ServerMsg::SoundData { file, bytes, error: String::new() },
            None => ServerMsg::SoundData { error: format!("{file} isn't in the game's files or the map's."), file, bytes: Vec::new() },
        }
    }

    /// The ground's point a ray meets, in the game's units.
    fn ground_point(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<[f32; 3]> {
        let d = self.drawn.as_ref()?;
        let [x, y, z] = crate::overlays::ground_hit(d, origin, dir)?;
        Some([d.offset[0] + x * 128.0, d.offset[1] + y * 128.0, z * 128.0])
    }

    /// An edit of what's placed in file `file` (0 `war3map.doo`, 1
    /// `war3mapUnits.doo`): its state recorded for undo, `change` made,
    /// everything placed again.
    fn things_edit(&mut self, file: u8, change: impl FnOnce(&mut crate::placed::Files) -> Result<(), String>) -> Vec<ServerMsg> {
        let layout = self.placed.layout;
        let before = if file == 0 {
            crate::edit::Snapshot::Doodads(self.placed.doodads.get_or_insert_with(|| crate::edit::new_doodads(layout)).doodads.clone())
        } else {
            crate::edit::Snapshot::Units(self.placed.units.get_or_insert_with(|| crate::edit::new_units(layout)).units.clone())
        };
        let mut probe = self.placed.clone();
        if let Err(message) = change(&mut probe) {
            return vec![ServerMsg::State(self.state(message))];
        }
        self.edits.record(before);
        self.placed = probe;
        let mut out = self.place_objects();
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// How a doodad's or destructable's type lets it face.
    fn facing_of(&mut self, kind: w3abdhqtu_rs::Kind, id: &str) -> crate::pathing::Facing {
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        crate::pathing::Facing::of(&self.game, types, kind, id)
    }

    /// How a thing of type `id` in `file` may face: a unit anyhow.
    fn thing_facing(&mut self, file: u8, id: &str) -> crate::pathing::Facing {
        use w3abdhqtu_rs::Kind;
        if file != 0 {
            return crate::pathing::Facing::Any;
        }
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let kind = if types.has(Kind::Doodad, id) { Kind::Doodad } else { Kind::Destructable };
        self.facing_of(kind, id)
    }

    /// Where a thing at `(x, y)` stands turned from `was` to `angle`: what
    /// lies the other way on the grid now, put on it anew.
    fn turned_at(&mut self, file: u8, id: &str, was: f32, angle: f32, (x, y): (f32, f32)) -> (f32, f32) {
        use crate::pathing::quarter;
        if file != 0 || (quarter(was) - quarter(angle)) % 180 == 0 {
            return (x, y);
        }
        self.footprint(file, id, angle).map_or((x, y), |f| f.turned(&self.terrain, x, y))
    }

    /// A step of a stroke that places things of type `id` (`kind`: 0
    /// doodad, 1 destructable, 2 unit, 3 item): the button down (`start`)
    /// puts one where the ray meets the ground (or what it stands or lies on,
    /// `On`), the mouse moved with it held one at every free spot on the way
    /// since the last step, all of it one undo. Facing 270° as World
    /// Editor places them; a unit owned by `player`; a doodad a variation
    /// of its type's, the brush's or by chance. What has a footprint goes on the grid, and
    /// only where there's room ([`room`](Self::room); `meet`: how
    /// it's asked); what has none [`apart`](Self::apart) from the stroke's others. A
    /// doodad or destructable as the doodad palette's `random` buttons say
    /// (`Random`): facing anywhere, scaled by chance between its type's
    /// `minScale` and `maxScale` (where its `canPlaceRandScale` isn't 0;
    /// else, and without the buttons, 1); its `fixedRot` kept
    /// all the same. A brush (`spread`) of doodads or destructables tries
    /// each of its spots, every one with its own chances; what has no room
    /// is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn place_step(&mut self, start: bool, meet: crate::pathing::Meet, kind: u8, id: &str, player: u32, random: Random, spread: &Spread, origin: [f32; 3], dir: [f32; 3]) -> Vec<ServerMsg> {
        /// How far apart the spots tried on the way are.
        const STEP: f32 = 32.0;
        let done = |s: &mut Self, why: &str| vec![ServerMsg::State(s.state(why.into()))];
        let file = if kind < 2 { 0 } else { 1 };
        if kind == 0 && self.is_special(id) {
            // One a click: a piece of the terrain.
            return match self.place_point(On::Ground, origin, dir) {
                Some([x, y, _]) if start => self.place_special(id, x, y, spread.variation),
                _ => done(self, ""),
            };
        }
        let k = crate::placed::PLACED_CODES.get(kind as usize).copied().unwrap_or(w3abdhqtu_rs::Kind::Doodad);
        let walked = self.types.as_ref().and_then(|t| t.number(k, id, "walkable")).is_some_and(|v| v != 0.0);
        // (A stroke all of which was refused goes on as one.)
        let going = if start { None } else { self.place_stroke.clone() };
        let start_location = id == crate::placed::START_LOCATION;
        if !start && start_location {
            return done(self, "");
        }
        let mut stroke = going.clone().unwrap_or_default();
        let on = if file != 0 { On::Platform } else if walked { On::Ground } else { On::Surface(&stroke.made) };
        let Some([x, y, z]) = self.place_point(on, origin, dir) else { return done(self, "") };
        let Some(code) = parser_rs::bin::Rawcode::parse(id) else { return done(self, &format!("{id} isn't a type id")) };
        // The brush: how far apart its things are, where each is.
        let gap = self.spread_gap(k, id, spread);
        let of_brush = spread.spots(gap);
        let many = spread.size > 1 && gap > 0.0;
        let step = if many { STEP.max(gap / 2.0) } else { STEP };
        // Where to try: here, or all the way here.
        let ways: Vec<(f32, f32, Option<f32>)> = match &going {
            None => vec![(x, y, Some(z))],
            Some(s) => {
                let (dx, dy) = (x - s.last.0, y - s.last.1);
                let n = (dx.hypot(dy) / step).ceil().clamp(1.0, 1024.0) as u32;
                (1..=n).map(|i| i as f32 / n as f32).map(|t| (s.last.0 + dx * t, s.last.1 + dy * t, None)).collect()
            }
        };
        let spots: Vec<(f32, f32, Option<f32>)> =
            ways.into_iter().flat_map(|(x, y, z)| of_brush.iter().map(move |&(dx, dy)| (x + dx, y + dy, z.filter(|_| (dx, dy) == (0.0, 0.0))))).collect();
        stroke.last = (x, y);
        // (A brush's own neighbours stand, whatever rounding made of them.)
        let apart = if many { gap * 0.99 } else { self.apart(k, id) };
        let mut prints: [Option<Option<crate::pathing::Footprint>>; 4] = Default::default();
        let ignored = meet == crate::pathing::Meet::Ignored;
        let mut room = None;
        let mut made: Vec<doo_rs::Placement> = Vec::new();
        let mut why = "";
        for (x, y, z) in spots {
            let (angle, scale) = self.placed_so(file, k, id, random);
            let quarter = (crate::pathing::quarter(angle) / 90) as usize % 4;
            if prints[quarter].is_none() {
                prints[quarter] = Some(if kind == 3 { None } else { self.footprint(file, id, angle) });
            }
            let (mut x, mut y) = (x, y);
            let mut taken = None;
            if let Some(Some(f)) = &prints[quarter] {
                (x, y) = f.snap(&self.terrain, x, y);
                if stroke.spots.contains(&(x, y)) || !f.covers() && !f.building && stroke.spots.iter().any(|s| (s.0 - x).hypot(s.1 - y) < apart) {
                    continue;
                }
                if room.is_none() {
                    room = Some(match if ignored { stroke.own.take() } else { self.place_room.take() } {
                        Some(room) => room,
                        None if ignored => crate::pathing::Room::empty(&self.terrain),
                        None => self.room(&[]),
                    });
                }
                if let Some(no) = room.as_ref().and_then(|r| r.blocked(&self.terrain, f, x, y, if ignored { Default::default() } else { meet })) {
                    why = no;
                    continue;
                }
                taken = Some(f);
            } else if stroke.spots.iter().any(|s| (s.0 - x).hypot(s.1 - y) < apart) {
                continue;
            }
            // (The brush's edge past the map's.)
            if many && self.ground_z(x, y).is_none() {
                continue;
            }
            let height = if file == 0 && !walked { self.surface_z(x, y, z, &stroke.made) } else { self.ground_z(x, y) };
            // (Without a footprint: where the ray met it.)
            let z = if taken.is_none() { z.or(height) } else { height.or(z) }.unwrap_or(0.0);
            if start_location {
                return self.place_start(player, [x, y, z]);
            }
            if let (Some(f), Some(room)) = (taken, room.as_mut()) {
                room.take(&self.terrain, f, x, y);
            }
            stroke.spots.push((x, y));
            let mut p = doo_rs::Placement::new(code, x, y);
            (p.z, p.angle) = (z, angle);
            if file == 0 {
                let variations = self.types.as_ref().and_then(|t| t.number(k, id, "numVar")).unwrap_or(1.0).max(1.0) as u32;
                p.variation = spread.variation(variations, chance);
                p.scale = scale;
            }
            made.push(p);
        }
        if made.is_empty() {
            if ignored {
                stroke.own = room;
            } else {
                self.place_room = room;
            }
            self.place_stroke = Some(stroke);
            // (On the way it's not said: there's room further on.)
            return done(self, if start { why } else { "" });
        }
        // The symmetry's mirrors of each, as high over the ground there
        // (a copy isn't mirrored again; one there of the type already isn't
        // made twice).
        let faces = if made.is_empty() { crate::pathing::Facing::Any } else { self.thing_facing(file, id) };
        let mirrored: Vec<doo_rs::Placement> = made
            .iter()
            .flat_map(|p| {
                let lift = p.z - self.ground_z(p.x, p.y).unwrap_or(0.0);
                self.thing_images(p.x, p.y).into_iter().map(move |((x, y), f)| (p.clone(), x, y, f, lift))
            })
            .filter_map(|(mut p, x, y, f, lift)| {
                (p.x, p.y, p.angle) = (x, y, faces.at(crate::symmetry::facing(p.angle, f)));
                p.z = self.ground_z(x, y)? + lift;
                Some(p)
            })
            .collect();
        made.extend(mirrored);
        let first = going.is_none_or(|s| s.spots.is_empty());
        if file == 0 {
            let from = self.placed.doodads.as_ref().map_or(0, |d| d.doodads.len()) as u32;
            stroke.made.extend(from..from + made.len() as u32);
        }
        // On something (a bridge, a wall) or lifted: its height fixed, as
        // the game puts one without the flag on the ground.
        let fixed: Vec<bool> = made.iter().map(|p| file == 0 && self.off_ground(p.x, p.y, p.z)).collect();
        let put = |files: &mut crate::placed::Files| {
            if file == 0 {
                let list = &mut files.doodads.as_mut().unwrap().doodads;
                let number = list.iter().map(|d| d.number).max().unwrap_or(-1) + 1;
                list.extend(made.into_iter().zip(fixed).zip(number..).map(|((placement, fixed), number)| doo_rs::Doodad {
                    placement,
                    flags: if fixed { 2 | crate::placed::FIXED_Z } else { 2 },
                    life: 100,
                    item_table: -1,
                    item_sets: Vec::new(),
                    number,
                    reforged: Default::default(),
                }));
            } else {
                let list = &mut files.units.as_mut().unwrap().units;
                let number = list.iter().map(|u| u.number).max().unwrap_or(-1) + 1;
                list.extend(made.into_iter().zip(number..).map(|(p, number)| {
                    let mut unit = doo_rs::Unit::new(code, p.x, p.y, if kind == 3 { 15 } else { player });
                    (unit.placement.z, unit.placement.angle, unit.number) = (p.z, p.angle, number);
                    unit
                }));
            }
            Ok(())
        };
        let out = if first {
            self.things_edit(file, put)
        } else {
            let _: Result<(), String> = put(&mut self.placed);
            let mut out = self.place_objects();
            out.push(ServerMsg::State(self.state(String::new())));
            out
        };
        if ignored {
            stroke.own = room;
        } else {
            self.place_room = room;
        }
        self.place_stroke = Some(stroke);
        out
    }

    /// How a thing of type `id` is placed: its facing, a doodad's scale.
    fn placed_so(&mut self, file: u8, k: w3abdhqtu_rs::Kind, id: &str, random: Random) -> (f32, [f32; 3]) {
        let angle = 270f32.to_radians();
        if file != 0 {
            return (angle, [1.0; 3]);
        }
        let wanted = if random.rotation { chance() * std::f32::consts::TAU } else { angle };
        let angle = self.facing_of(k, id).at(wanted);
        let types = self.types.as_ref().expect("loaded");
        let (low, high) = (types.number(k, id, "minScale").unwrap_or(1.0), types.number(k, id, "maxScale").unwrap_or(1.0));
        let (low, high) = (low.min(high), low.max(high));
        let allowed = random_scale(types, k, id);
        let by_chance = allowed.map_or(1.0, |(low, high)| low + (high - low) * chance());
        // Its own size: 1, as World Editor's (the game times it a doodad's
        // `defScale`: not written, it would be twice), within its type's;
        // by chance only where its type allows it.
        let own = if k == w3abdhqtu_rs::Kind::Doodad { 1f32.max(low).min(high) } else { 1.0 };
        // A destructable's one scale is its x.
        let by = match random.scale {
            Scale::Xy if k == w3abdhqtu_rs::Kind::Destructable => Scale::Symmetric,
            Scale::Z if k == w3abdhqtu_rs::Kind::Destructable => Scale::Fixed,
            by => by,
        };
        let scale = match if allowed.is_some() { by } else { Scale::Fixed } {
            Scale::Fixed => [own; 3],
            Scale::Symmetric => [by_chance; 3],
            Scale::Z => [1.0, 1.0, by_chance],
            Scale::Xy => [by_chance, by_chance, 1.0],
        };
        (angle, scale)
    }

    /// How far from each other a stroke puts things without a footprint: a
    /// unit the width of its `collision` (64 at least), the rest a
    /// terrain cell.
    fn apart(&self, k: w3abdhqtu_rs::Kind, id: &str) -> f32 {
        match k {
            w3abdhqtu_rs::Kind::Unit => self.types.as_ref().and_then(|t| t.number(k, id, "collision")).map_or(64.0, |c| (c * 2.0).max(64.0)),
            _ => 128.0,
        }
    }

    /// How far apart a brush puts things of type `id`, as World Editor: its
    /// pathing texture's longer side, else its model's (by the extent its
    /// file says, not scaled); 0 (it's put alone) for a brush of one, what
    /// isn't a doodad or a destructable, and a model without a size.
    fn spread_gap(&mut self, k: w3abdhqtu_rs::Kind, id: &str, spread: &Spread) -> f32 {
        use w3abdhqtu_rs::Kind;
        if spread.size <= 1 || !matches!(k, Kind::Doodad | Kind::Destructable) || self.is_special(id) {
            return 0.0;
        }
        if let Some(side) = self.footprint(0, id, 0.0).and_then(|f| f.side()) {
            return side;
        }
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let objects = self.objects.get_or_insert_with(Default::default);
        objects.across(&self.game, types, id)
    }

    /// The cells the things of type `id` placed where the ray meets the
    /// ground would cover (facing as they're placed without chance; all of a
    /// brush's), and why none can stand there; none for what has no
    /// footprint.
    pub fn place_spot(&mut self, meet: crate::pathing::Meet, kind: u8, id: &str, spread: &Spread, origin: [f32; 3], dir: [f32; 3]) -> crate::protocol::SpotMsg {
        let file = if kind < 2 { 0 } else { 1 };
        let k = crate::placed::PLACED_CODES.get(kind as usize).copied().unwrap_or(w3abdhqtu_rs::Kind::Doodad);
        let mut out = crate::protocol::SpotMsg::default();
        if kind == 3 || self.drawn.is_none() {
            return out;
        }
        let (angle, _) = self.placed_so(file, k, id, Random::default());
        let Some(f) = self.footprint(file, id, angle) else { return out };
        let walked = self.types.as_ref().and_then(|t| t.number(k, id, "walkable")).is_some_and(|v| v != 0.0);
        let on = if file != 0 { On::Platform } else if walked { On::Ground } else { On::Surface(&[]) };
        let Some([x, y, _]) = self.place_point(on, origin, dir) else { return out };
        let gap = self.spread_gap(k, id, spread);
        let spots = spread.spots(gap);
        let kept = match self.place_room.take() {
            Some(room) => room,
            None => self.room(&[]),
        };
        // (A brush's take room from each other.)
        let mut with = (spots.len() > 1).then(|| kept.clone());
        let (mut pictures, mut stands) = (Vec::new(), false);
        for (dx, dy) in spots {
            let (x, y) = f.snap(&self.terrain, x + dx, y + dy);
            let Some(picture) = f.picture(&self.terrain, x, y) else { continue };
            let why = with.as_ref().unwrap_or(&kept).blocked(&self.terrain, &f, x, y, meet);
            match why {
                Some(why) if out.why.is_empty() => out.why = why.into(),
                Some(_) => {}
                None => {
                    stands = true;
                    if let Some(room) = &mut with {
                        room.take(&self.terrain, &f, x, y);
                    }
                }
            }
            pictures.push((picture, why.is_some()));
        }
        self.place_room = Some(kept);
        if stands {
            out.why.clear();
        }
        let edge = |of: fn(&(u32, u32, u32, u32, Vec<u8>)) -> u32| pictures.iter().map(move |p| of(&p.0));
        let (Some(left), Some(bottom), Some(right), Some(top)) = (edge(|p| p.0).min(), edge(|p| p.1).min(), edge(|p| p.0 + p.2).max(), edge(|p| p.1 + p.3).max()) else { return out };
        (out.x, out.y, out.width, out.height) = (left, bottom, right - left, top - bottom);
        out.cells = vec![0; (out.width * out.height) as usize];
        // (Those that stand last: over what those without room share with them.)
        pictures.sort_by_key(|p| !p.1);
        for ((x, y, w, _, cells), refused) in pictures {
            for (i, _) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
                let i = i as u32;
                out.cells[((y - bottom + i / w) * out.width + x - left + i % w) as usize] = if refused && stands { 2 } else { 1 };
            }
        }
        out
    }

    /// `player`'s start location put at `at`: the one it has moved there (a
    /// player has one), else a new one; a player the map hasn't is added to
    /// its info, as World Editor has the players whose start locations are
    /// there. One undo.
    fn place_start(&mut self, player: u32, at: [f32; 3]) -> Vec<ServerMsg> {
        let most = if self.info.as_ref().is_some_and(|i| w3i_rs::Has::of(i.version).v31) { 24 } else { 12 };
        if player >= most {
            return vec![ServerMsg::State(self.state(format!("A start location is a player's: pick Player 1 to {most}.")))];
        }
        let layout = self.placed.layout;
        let units = &mut self.placed.units.get_or_insert_with(|| crate::edit::new_units(layout)).units;
        let mut before = vec![crate::edit::Snapshot::Units(units.clone())];
        match units.iter_mut().find(|u| u.placement.id == START_LOCATION && u.player == player) {
            Some(u) => (u.placement.x, u.placement.y, u.placement.z) = at.into(),
            None => {
                let mut unit = doo_rs::Unit::new(START_LOCATION, at[0], at[1], player);
                (unit.placement.z, unit.placement.angle) = (at[2], 270f32.to_radians());
                unit.number = units.iter().map(|u| u.number).max().unwrap_or(-1) + 1;
                units.push(unit);
            }
        }
        let mut said = String::new();
        let number = player as i32;
        if let Some(info) = self.info.as_mut().filter(|i| i.players.iter().all(|p| p.number != number)) {
            before.push(crate::edit::Snapshot::Info(Box::new(Some(info.clone()))));
            let place = info.players.iter().position(|p| p.number > number).unwrap_or(info.players.len());
            info.players.insert(place, new_player(number, at[0], at[1]));
            said = format!("Player {} added to the map's players.", number + 1);
        }
        let added = before.len() > 1;
        self.edits.record(if added { crate::edit::Snapshot::Many(before) } else { before.remove(0) });
        let mut out = self.place_objects();
        if added {
            out.extend([self.info_msg(), self.map_msg()]);
            out.extend(self.info_changed());
        }
        out.push(ServerMsg::State(self.state(said)));
        out
    }

    /// The players start where their start locations are (`war3map.w3i`,
    /// which the script is built of): kept so as those are put, moved and
    /// undone. A player without one starts where its info says.
    fn starts_follow(&mut self) {
        let (Some(info), Some(units)) = (self.info.as_mut(), self.placed.units.as_ref()) else { return };
        for u in units.units.iter().filter(|u| u.placement.id == START_LOCATION) {
            let at = (u.placement.x, u.placement.y);
            if let Some(p) = info.players.iter_mut().find(|p| p.number == u.player as i32 && ((p.start_x - at.0).abs() > 0.01 || (p.start_y - at.1).abs() > 0.01)) {
                (p.start_x, p.start_y) = at;
                self.edits.dirty.info = true;
            }
        }
    }

    /// Things (file, index) copied, as they are now (a cut deletes them
    /// after), for [`paste`](Self::paste), with the ground of `area`. Not a
    /// start location: a player has one.
    pub fn copy(&mut self, things: &[(u8, u32)], area: Option<crate::block::Area>) -> Vec<ServerMsg> {
        let (mut copied, mut without_start) = (Vec::new(), false);
        let without = doodads_of(things);
        for &(file, index) in things {
            let c = match file {
                0 => self.placed.doodads.as_ref().and_then(|d| d.doodads.get(index as usize)).cloned().map(|d| {
                    let lift = self.lift(&d.placement, d.flags & crate::placed::FIXED_Z != 0, &without);
                    Copied::Doodad(d, lift)
                }),
                _ => self.placed.units.as_ref().and_then(|u| u.units.get(index as usize)).cloned().map(Copied::Unit),
            };
            match c {
                None => return vec![ServerMsg::State(self.state(format!("no thing {index} to copy")))],
                // (Of an area, the rest is.)
                Some(Copied::Unit(u)) if u.placement.id == START_LOCATION && area.is_some() => without_start = true,
                Some(Copied::Unit(u)) if u.placement.id == START_LOCATION => {
                    return vec![ServerMsg::State(self.state("A start location isn't copied: a player has one.".into()))];
                }
                Some(c) => copied.push(c),
            }
        }
        let block = match area.map(|a| (self.copied_ground(a), a.cells)) {
            None => None,
            Some((Err(why), _)) => return vec![ServerMsg::State(self.state(why))],
            Some((Ok(b), [l, b0, r, u])) => {
                let (x, y) = (l.min(r).max(0) as f32 + b.width as f32 / 2.0, b0.min(u).max(0) as f32 + b.height as f32 / 2.0);
                Some((b, (self.terrain.offset_x + x * 128.0, self.terrain.offset_y + y * 128.0)))
            }
        };
        if !copied.is_empty() || block.is_some() {
            self.clipboard = copied;
            self.block = block;
        }
        vec![ServerMsg::State(self.state(if without_start { "Copied without the start location: a player has one.".into() } else { String::new() }))]
    }

    /// The things copied placed anew, their middle where the ray meets
    /// the ground and each as far from it as it was (the doodads' heights:
    /// `heights_together`), all else as it was (a unit's items, abilities, drops
    /// ...), a number no other has; an undo for all; then `Pasted`, which
    /// they are. On the grid and only where there's room, as when moved
    /// (`meet`: how it's asked). `turn` (radians, counter-clockwise): all
    /// of them turned so around their middle, each its facing too (the
    /// stamp brush's Q/E).
    /// With ground copied: see [`paste_ground`](Self::paste_ground).
    pub fn paste(&mut self, origin: [f32; 3], dir: [f32; 3], meet: crate::pathing::Meet, turn: f32) -> Vec<ServerMsg> {
        if let Some((block, middle)) = self.block.clone() {
            return self.paste_ground(&block, middle, origin, dir, meet, turn);
        }
        if self.clipboard.is_empty() {
            return vec![ServerMsg::State(self.state("Nothing copied to paste.".into()))];
        }
        let on = if self.clipboard.iter().all(|c| matches!(c, Copied::Unit(_))) { On::Platform } else { On::Surface(&[]) };
        let Some([x, y, _]) = self.place_point(on, origin, dir) else { return vec![ServerMsg::State(self.state(String::new()))] };
        let at = |c: &Copied| match c {
            Copied::Doodad(d, _) => (d.placement.x, d.placement.y),
            Copied::Unit(u) => (u.placement.x, u.placement.y),
        };
        let n = self.clipboard.len() as f32;
        let (mx, my) = self.clipboard.iter().map(at).fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        self.paste_things((mx, my), (x, y), meet, turn)
    }

    /// `area`'s ground as it is, with what was painted of its pathing.
    fn copied_ground(&self, area: crate::block::Area) -> Result<crate::block::Block, String> {
        let painted = self.placed.pathing_made.is_some().then(|| self.painted()).filter(|_| self.placed.pathing.is_some());
        crate::block::Block::of(&self.terrain, painted.as_ref(), area)
    }

    /// The ground copied put on whole cells with its middle by where the ray
    /// meets the ground, turned to the nearest quarter, and the things copied
    /// with it on it, each where it was of it; what stands there stays, up or
    /// down with the ground. All one undo; the things have no room: none of
    /// it. Made again in the symmetry's mirrors.
    fn paste_ground(&mut self, block: &crate::block::Block, middle: (f32, f32), origin: [f32; 3], dir: [f32; 3], meet: crate::pathing::Meet, turn: f32) -> Vec<ServerMsg> {
        use crate::block::part;
        let Some([x, y, _]) = self.ground_point(origin, dir) else { return vec![ServerMsg::State(self.state(String::new()))] };
        let quarters = (turn / std::f32::consts::FRAC_PI_2).round();
        let block = block.turned(quarters as i32);
        let (ox, oy) = (self.terrain.offset_x, self.terrain.offset_y);
        let half = (block.width as f32 / 2.0, block.height as f32 / 2.0);
        let corner = block.corner((x - ox) / 128.0, (y - oy) / 128.0);
        let (cx, cy) = (corner.0 as f32 + half.0, corner.1 as f32 + half.1);
        let mut laid = vec![(block.clone(), corner)];
        laid.extend(crate::symmetry::images(&self.symmetry, cx, cy).into_iter().map(|((mx, my), flip)| {
            let b = block.mirrored(flip);
            let at = b.corner(mx, my);
            (b, at)
        }));
        // The mirrors first: over each other, what's put is as it was.
        let mut terrain = self.terrain.clone();
        for (b, at) in laid.iter().rev() {
            if let Err(why) = b.lay(&mut terrain, *at) {
                return vec![ServerMsg::State(self.state(why))];
            }
        }
        let (depth, dirty) = (self.edits.depth(), self.edits.dirty);
        // (The cliffs around are pulled up to twice as far as layers are.)
        let reach = half.0.max(half.1) + 9.0;
        let spots: Vec<(f32, f32)> = laid.iter().map(|(b, at)| (at.0 as f32 + b.width as f32 / 2.0, at.1 as f32 + b.height as f32 / 2.0)).collect();
        let near = self.doodads_near(&spots, reach);
        let had = self.specials_match();
        self.edits.begin(&self.terrain);
        self.terrain = terrain;
        self.specials_follow(&had);
        self.terrain_stroke = true;
        self.unshown.terrain = true;
        self.unshown.near.extend(near);
        let mut out = self.stroke_end();
        if block.parts & part::PATHING != 0 {
            out.extend(self.paint_ground(&laid));
        }
        let mut made = Vec::new();
        if !self.clipboard.is_empty() {
            let things = self.paste_things(middle, (ox + cx * 128.0, oy + cy * 128.0), meet, quarters * std::f32::consts::FRAC_PI_2);
            let Some(ServerMsg::Pasted(pasted)) = things.last() else {
                // No room for them: the ground as it was.
                let why = things.iter().rev().find_map(|m| if let ServerMsg::State(s) = m { Some(s.message.clone()) } else { None }).unwrap_or_default();
                self.edits.join(depth);
                out.extend(self.undo(false));
                self.edits.no_redo();
                self.edits.dirty = dirty;
                out.push(ServerMsg::State(self.state(why)));
                return out;
            };
            made = pasted.clone();
            out.extend(things);
            out.pop();
        }
        self.edits.join(depth);
        out.push(ServerMsg::State(self.state(String::new())));
        out.push(ServerMsg::Pasted(made));
        out
    }

    /// The pathing painted on the blocks put (each at its corner) in place of
    /// what was painted there; nothing was on either: nothing.
    fn paint_ground(&mut self, laid: &[(crate::block::Block, (i32, i32))]) -> Vec<ServerMsg> {
        let Some((_, now)) = self.placed.pathing_made.as_ref().zip(self.placed.pathing.as_ref()) else { return Vec::new() };
        let cells: Vec<(usize, u8, u8)> = laid.iter().rev().flat_map(|(b, at)| b.painted(*at, now.width as usize, now.height as usize)).collect();
        let was = self.painted();
        if was.set.is_empty() || cells.iter().all(|&(i, set, clear)| (set, clear) == (was.set[i], was.clear[i])) {
            return Vec::new();
        }
        self.edits.record(crate::edit::Laid::of(&self.placed));
        self.pathing_in_step();
        if let (Some(made), Some(now)) = (self.placed.pathing_made.as_ref(), self.placed.pathing.as_mut()) {
            for (i, set, clear) in cells {
                now.cells[i] = (made.cells[i] | set) & !clear;
                if let Some((s, c)) = self.placed.paint.set.get_mut(i).zip(self.placed.paint.clear.get_mut(i)) {
                    (*s, *c) = (set, clear);
                }
            }
        }
        vec![ServerMsg::Overlays(self.overlays())]
    }

    /// The things copied placed anew, `(mx, my)` where they were put at
    /// `(x, y)`: [`paste`](Self::paste); refused, no `Pasted`.
    fn paste_things(&mut self, (mx, my): (f32, f32), (x, y): (f32, f32), meet: crate::pathing::Meet, turn: f32) -> Vec<ServerMsg> {
        // Turned around their middle: where each is, its facing.
        let (sin, cos) = turn.sin_cos();
        let turned = |x: f32, y: f32| (mx + (x - mx) * cos - (y - my) * sin, my + (x - mx) * sin + (y - my) * cos);
        let facing = |a: f32| (a + turn).rem_euclid(std::f32::consts::TAU);
        // (Untouched when they aren't turned: a copy is as it was.)
        let mut faces: std::collections::HashMap<parser_rs::bin::Rawcode, crate::pathing::Facing> = Default::default();
        for id in self.clipboard.iter().filter_map(|c| if let Copied::Doodad(d, _) = c { Some(d.placement.id) } else { None }).collect::<Vec<_>>() {
            if !faces.contains_key(&id) {
                faces.insert(id, self.thing_facing(0, &id.to_string()));
            }
        }
        let ruled = |c: &Copied, angle: f32| match c {
            Copied::Doodad(d, _) => faces.get(&d.placement.id).map_or(angle, |f| f.at(angle)),
            Copied::Unit(_) => angle,
        };
        let was: Vec<(u8, String, f32, f32, f32)> = self
            .clipboard
            .iter()
            .map(|c| {
                let (file, p) = match c {
                    Copied::Doodad(d, _) => (0, &d.placement),
                    Copied::Unit(u) => (1, &u.placement),
                };
                let (x, y) = turned(p.x, p.y);
                (file, p.id.to_string(), if turn == 0.0 { p.angle } else { ruled(c, facing(p.angle)) }, x, y)
            })
            .collect();
        let prints: Vec<_> = was.iter().map(|(file, id, angle, ..)| self.footprint(*file, id, *angle)).collect();
        let from: Vec<(f32, f32)> = was.iter().map(|w| (w.3, w.4)).collect();
        let to = on_grid(&self.terrain, &prints, &from, (x - mx, y - my), None);
        if prints.iter().any(Option::is_some) {
            let room = self.room(&[]);
            if let Some(why) = prints.iter().zip(&to).find_map(|(f, (x, y))| room.blocked(&self.terrain, f.as_ref()?, *x, *y, meet)) {
                return vec![ServerMsg::State(self.state(why.into()))];
            }
        }
        let put: Vec<Put> = self
            .clipboard
            .iter()
            .zip(&to)
            .filter_map(|(c, &(x, y))| match c {
                Copied::Doodad(d, lift) => Some(Put { was: d.placement.clone(), fixed: d.flags & crate::placed::FIXED_Z != 0, lift: *lift, x, y }),
                Copied::Unit(_) => None,
            })
            .collect();
        let mut heights = self.heights_together(&put, &[]).into_iter();
        let placed: Vec<(Copied, f32, f32, f32)> = self
            .clipboard
            .clone()
            .into_iter()
            .zip(to)
            .map(|(c, (nx, ny))| {
                let z = match &c {
                    Copied::Doodad(..) => heights.next(),
                    Copied::Unit(_) => self.ground_z(nx, ny),
                };
                (c, nx, ny, z.unwrap_or(0.0))
            })
            .collect();
        // The symmetry's mirrors of each pasted (as high over the ground).
        let turned = |c: &Copied| {
            let a = match c {
                Copied::Doodad(d, _) => d.placement.angle,
                Copied::Unit(u) => u.placement.angle,
            };
            if turn == 0.0 { a } else { ruled(c, facing(a)) }
        };
        let placed: Vec<(Copied, f32, f32, f32)> = placed
            .into_iter()
            .map(|(mut c, x, y, z)| {
                let angle = turned(&c);
                match &mut c {
                    Copied::Doodad(d, _) => {
                        d.placement.scale = crate::placed::turned_scale(d.placement.scale, angle - d.placement.angle);
                        d.placement.angle = angle;
                    }
                    Copied::Unit(u) => u.placement.angle = angle,
                }
                (c, x, y, z)
            })
            .collect();
        let mirrored: Vec<(Copied, f32, f32, f32)> = placed
            .iter()
            .flat_map(|(c, x, y, z)| {
                let lift = z - self.ground_z(*x, *y).unwrap_or(0.0);
                self.thing_images(*x, *y).into_iter().filter_map(move |((mx, my), f)| {
                    let mut c = c.clone();
                    let angle = ruled(&c, crate::symmetry::facing(if let Copied::Doodad(d, _) = &c { d.placement.angle } else if let Copied::Unit(u) = &c { u.placement.angle } else { 0.0 }, f));
                    match &mut c {
                        Copied::Doodad(d, _) => d.placement.angle = angle,
                        Copied::Unit(u) => u.placement.angle = angle,
                    }
                    Some((c, mx, my, lift))
                })
            })
            .collect();
        let placed: Vec<(Copied, f32, f32, f32)> = placed.into_iter().chain(mirrored.into_iter().filter_map(|(c, x, y, lift)| Some((c, x, y, self.ground_z(x, y)? + lift)))).collect();
        let files: Vec<u8> = placed.iter().map(|(c, ..)| if matches!(c, Copied::Doodad(..)) { 0 } else { 1 }).collect();
        // Off the ground (raised, on a bridge): its height fixed; on it: not,
        // but one raised that a hill there just reaches.
        let fixed: Vec<bool> = placed.iter().map(|(c, x, y, z)| matches!(c, Copied::Doodad(_, lift) if lift.abs() > 0.5) || self.off_ground(*x, *y, *z)).collect();
        let mut made = Vec::new();
        let mut out = self.group_edit(&files, |f| {
            for ((c, x, y, z), fixed) in placed.into_iter().zip(fixed) {
                match c {
                    Copied::Doodad(mut d, _) => {
                        let list = &mut f.doodads.as_mut().unwrap().doodads;
                        (d.placement.x, d.placement.y, d.placement.z) = (x, y, z);
                        d.number = list.iter().map(|d| d.number).max().unwrap_or(-1) + 1;
                        list.push(d);
                        let index = list.len() as u32 - 1;
                        fix_z(f, index, fixed);
                        made.push((0, index));
                    }
                    Copied::Unit(mut u) => {
                        let list = &mut f.units.as_mut().unwrap().units;
                        (u.placement.x, u.placement.y, u.placement.z) = (x, y, z);
                        u.number = list.iter().map(|u| u.number).max().unwrap_or(-1) + 1;
                        list.push(u);
                        made.push((1, list.len() as u32 - 1));
                    }
                }
            }
            Ok(())
        });
        out.push(ServerMsg::Pasted(made));
        out
    }

    /// Where the ray meets what a thing is put on (`On`), in the game's
    /// units.
    fn place_point(&self, on: On, origin: [f32; 3], dir: [f32; 3]) -> Option<[f32; 3]> {
        let ground = self.ground_point(origin, dir);
        let d = self.drawn.as_ref()?;
        let met = self.objects.as_ref().and_then(|o| match on {
            On::Ground => None,
            On::Platform => o.platform_hit(origin, dir),
            On::Surface(without) => o.surface_hit(origin, dir, without),
        });
        let Some(t) = met else { return ground };
        let at = |k: usize| origin[k] + dir[k] * t;
        // Farther than the ground: under it.
        let far = |p: [f32; 3]| (0..3).map(|k| (p[k] - origin[k]) * dir[k]).sum::<f32>();
        if crate::overlays::ground_hit(d, origin, dir).is_some_and(|g| far(g) <= far([at(0), at(1), at(2)])) {
            return ground;
        }
        let (x, y) = (d.offset[0] + at(0) * 128.0, d.offset[1] + at(1) * 128.0);
        let z = match on {
            // On the tread, though the ray met a step's side.
            On::Surface(without) => self.surface_z(x, y, Some(at(2) * 128.0), without),
            _ => self.ground_z(x, y),
        };
        Some([x, y, z?])
    }

    /// The height of what a doodad lies on at `(x, y)`: of the surfaces
    /// (`Objects::surface_hit`) over the ground the highest, or with `z` the
    /// highest not over it (a little sunk is on it still: [`SUNK`]); else
    /// the ground's.
    fn surface_z(&self, x: f32, y: f32, z: Option<f32>, without: &[u32]) -> Option<f32> {
        let ground = self.ground_z(x, y)?;
        let d = self.drawn.as_ref()?;
        let top = z.map_or(1000.0, |z| (z + SUNK) / 128.0);
        let from = [(x - d.offset[0]) / 128.0, (y - d.offset[1]) / 128.0, top];
        let met = self.objects.as_ref().and_then(|o| o.surface_hit(from, [0.0, 0.0, -1.0], without));
        Some(met.map_or(ground, |t| ground.max((top - t) * 128.0)))
    }

    /// Is what's placed there walked on itself (a piece of stairs)? It's
    /// moved along the ground: not onto the piece beside it.
    fn walked(&self, p: &doo_rs::Placement) -> bool {
        use w3abdhqtu_rs::Kind;
        let id = p.id.to_string();
        self.types.as_ref().is_some_and(|t| [Kind::Destructable, Kind::Doodad].iter().any(|k| t.has(*k, &id) && t.number(*k, &id, "walkable").is_some_and(|v| v != 0.0)))
    }

    /// How far over what it lies on (under it: less than 0) a doodad was
    /// put (a lamp on a wall): kept when it's moved or pasted. `without`:
    /// what's moved with it, not what it lies on. 0 for one whose height
    /// isn't `fixed`: it stands on the ground, whatever z its file has.
    fn lift(&self, p: &doo_rs::Placement, fixed: bool, without: &[u32]) -> f32 {
        if !fixed {
            return 0.0;
        }
        let on = if self.walked(p) { self.ground_z(p.x, p.y) } else { self.surface_z(p.x, p.y, Some(p.z), without) };
        let lift = p.z - on.unwrap_or(p.z);
        // The file's rounding, not a height.
        if lift.abs() < 0.01 { 0.0 } else { lift }
    }

    /// Is doodad `index`'s height fixed (`placed::FIXED_Z`)?
    fn fixed_z(&self, file: u8, index: u32) -> bool {
        file == 0 && self.placed.doodads.as_ref().and_then(|d| d.doodads.get(index as usize)).is_some_and(|d| d.flags & crate::placed::FIXED_Z != 0)
    }

    /// The heights of doodads put together at new places: one of no fixed
    /// height on what it lies on there; those of a fixed one all up or
    /// down by as much, as the lowest of them goes to be as far over what
    /// it lies on as it was (a roof and its chimney stay one house on
    /// uneven ground).
    fn heights_together(&self, put: &[Put], without: &[u32]) -> Vec<f32> {
        let floor = |p: &Put| if self.walked(&p.was) { self.ground_z(p.x, p.y) } else { self.surface_z(p.x, p.y, None, without) };
        let by = put
            .iter()
            .filter(|p| p.fixed)
            .min_by(|a, b| a.was.z.total_cmp(&b.was.z))
            .map_or(0.0, |p| floor(p).map_or(0.0, |z| z + p.lift - p.was.z));
        put.iter().map(|p| if p.fixed { p.was.z + by } else { floor(p).unwrap_or(p.was.z) }).collect()
    }

    /// Is height `z` at `(x, y)` neither the ground's nor the water's
    /// over it (a doodad there needs its height fixed)?
    fn off_ground(&self, x: f32, y: f32, z: f32) -> bool {
        let Some(terrain) = self.terrain_z(x, y) else { return false };
        (z - terrain).abs() > 0.5 && self.ground_z(x, y).is_none_or(|g| (z - g).abs() > 0.5)
    }

    /// The terrain's height at `(x, y)`, under the water too: where the
    /// game puts a doodad whose height isn't fixed.
    fn terrain_z(&self, x: f32, y: f32) -> Option<f32> {
        let d = self.drawn.as_ref()?;
        Some(crate::placed::terrain_at(d, (x - d.offset[0]) / 128.0, (y - d.offset[1]) / 128.0) * 128.0)
    }

    /// The ground's height at `(x, y)` (the game's units).
    fn ground_z(&self, x: f32, y: f32) -> Option<f32> {
        let d = self.drawn.as_ref()?;
        let (cx, cy) = ((x - d.offset[0]) / 128.0, (y - d.offset[1]) / 128.0);
        let inside = cx >= 0.0 && cy >= 0.0 && cx <= d.width as f32 - 1.0 && cy <= d.height as f32 - 1.0;
        inside.then(|| crate::placed::ground_at(d, cx, cy) * 128.0)
    }

    /// How a thing of type `id` in `file` stands on the grid
    /// (`pathing::Footprint`); none for what stands anywhere.
    fn footprint(&mut self, file: u8, id: &str, angle: f32) -> Option<crate::pathing::Footprint> {
        use w3abdhqtu_rs::Kind;
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        let kind = if file != 0 {
            Kind::Unit
        } else if types.has(Kind::Doodad, id) {
            Kind::Doodad
        } else {
            Kind::Destructable
        };
        crate::pathing::Footprint::of(&self.game, types, kind, id, angle, false)
    }

    /// Where buildings can stand, but for the things `without` (moved): the
    /// terrain as it is now with what a brush painted, and what stands on it.
    fn room(&mut self, without: &[(u8, u32)]) -> crate::pathing::Room {
        let painted = self.painted();
        let types = self.types.get_or_insert_with(|| crate::types::Types::load(&self.game));
        // (The special doodads are of the terrain.)
        let specials = crate::placed::Files {
            doodads: self.placed.doodads.as_ref().map(|d| doo_rs::Doodads { doodads: Vec::new(), ..d.clone() }),
            specials_laid: self.placed.specials_laid,
            tile_pathing: self.placed.tile_pathing.clone(),
            ..Default::default()
        };
        let mut ground = crate::pathing::compute(&self.game, &self.terrain, &self.tileset, types, &specials);
        painted.apply(&mut ground);
        crate::pathing::Room::new(&self.game, &self.terrain, types, &self.placed, ground.cells, without)
    }

    /// An edit of things in `files` (each 0 `war3map.doo` or 1
    /// `war3mapUnits.doo`): one undo for the files it touches.
    fn group_edit(&mut self, files: &[u8], change: impl FnOnce(&mut crate::placed::Files) -> Result<(), String>) -> Vec<ServerMsg> {
        let layout = self.placed.layout;
        let mut before = Vec::new();
        if files.contains(&0) {
            before.push(crate::edit::Snapshot::Doodads(self.placed.doodads.get_or_insert_with(|| crate::edit::new_doodads(layout)).doodads.clone()));
        }
        if files.contains(&1) {
            before.push(crate::edit::Snapshot::Units(self.placed.units.get_or_insert_with(|| crate::edit::new_units(layout)).units.clone()));
        }
        let mut probe = self.placed.clone();
        if let Err(message) = change(&mut probe) {
            return vec![ServerMsg::State(self.state(message))];
        }
        self.edits.record(if before.len() == 1 { before.pop().unwrap() } else { crate::edit::Snapshot::Many(before) });
        self.placed = probe;
        let mut out = self.place_objects();
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// Things moved together by a drag: as far as the ray's point on the
    /// ground from where the drag's first (`start`) met it; a doodad as far
    /// over what it lies on as it was ([`lift`](Self::lift)). What has a
    /// footprint goes on the grid, the rest as far as the first of those
    /// ([`on_grid`]); where one has no room (`meet`: how it's asked) they stay
    /// where they last had it: moved less than the grid, that's where they
    /// were, on others or not. `snap`: things without a footprint by steps
    /// of [`SNAP`]. One undo for the drag.
    pub fn group_move(&mut self, start: bool, things: &[(u8, u32)], origin: [f32; 3], dir: [f32; 3], meet: crate::pathing::Meet, snap: bool) -> Vec<ServerMsg> {
        // With a doodad among them, over what doodads lie on.
        let without = doodads_of(things);
        let on = if without.is_empty() { On::Platform } else { On::Surface(&without) };
        let Some([x, y, _]) = self.place_point(on, origin, dir) else { return vec![ServerMsg::State(self.state(String::new()))] };
        let start = start || self.group_drag.is_none();
        if start {
            let mut was = Vec::new();
            for &(file, index) in things {
                match placement(&mut self.placed, file, index) {
                    Ok(p) => {
                        let p = p.clone();
                        let fixed = self.fixed_z(file, index);
                        let lift = if file == 0 { self.lift(&p, fixed, &without) } else { 0.0 };
                        was.push((file, index, p, lift, fixed));
                    }
                    Err(message) => return vec![ServerMsg::State(self.state(message))],
                }
            }
            self.group_drag = Some(([x, y], was));
            let types: Vec<(u8, String, f32)> = things.iter().filter_map(|&(file, index)| placement(&mut self.placed, file, index).ok().map(|p| (file, p.id.to_string(), p.angle))).collect();
            let prints: Vec<_> = types.iter().map(|(file, id, angle)| self.footprint(*file, id, *angle)).collect();
            let room = prints.iter().any(Option::is_some).then(|| self.room(things));
            self.group_room = Some((prints, room));
        }
        let ([fx, fy], was) = self.group_drag.clone().unwrap();
        let from: Vec<(f32, f32)> = was.iter().map(|w| (w.2.x, w.2.y)).collect();
        let mut still = false;
        let mut to = from.clone();
        let mut said = String::new();
        if let Some((prints, room)) = &self.group_room {
            to = on_grid(&self.terrain, prints, &from, (x - fx, y - fy), snap.then_some(SNAP));
            let why = room.as_ref().and_then(|room| prints.iter().zip(&to).find_map(|(f, (x, y))| room.blocked(&self.terrain, f.as_ref()?, *x, *y, meet)));
            if let Some(why) = why {
                if !start {
                    return vec![ServerMsg::State(self.state(why.into()))];
                }
                (to, said, still) = (from, why.into(), true);
            }
        }
        let put: Vec<Put> = was.iter().zip(&to).filter(|(w, _)| w.0 == 0).map(|((_, _, p, lift, fixed), &(x, y))| Put { was: p.clone(), fixed: *fixed, lift: *lift, x, y }).collect();
        let mut doodads = self.heights_together(&put, &without).into_iter();
        let heights: Vec<Option<(f32, bool)>> = was
            .iter()
            .zip(&to)
            .map(|((file, _, p, lift, fixed), &(x, y))| {
                let z = if *file == 0 { doodads.next()? } else { return None };
                // (No room: as they were.)
                Some(if still { (p.z, *fixed) } else { (z, lift.abs() > 0.5 || self.off_ground(x, y, z)) })
            })
            .collect();
        let set = move |files: &mut crate::placed::Files| -> Result<(), String> {
            for (((file, index, ..), z), at) in was.iter().zip(&heights).zip(&to) {
                let p = placement(files, *file, *index)?;
                (p.x, p.y) = *at;
                if let Some((z, fixed)) = z {
                    p.z = *z;
                    fix_z(files, *index, *fixed);
                }
            }
            Ok(())
        };
        if start {
            let files: Vec<u8> = things.iter().map(|t| t.0).collect();
            let mut out = self.group_edit(&files, set);
            if !said.is_empty() {
                out.push(ServerMsg::State(self.state(said)));
            }
            return out;
        }
        if let Err(message) = set(&mut self.placed) {
            return vec![ServerMsg::State(self.state(message))];
        }
        let mut out = self.place_objects();
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// Things shifted by numbers: each moved `by` (z a doodad's only: a
    /// unit stands where its ground is), turned by `turn` radians,
    /// a doodad's scale times `scale`, a destructable's (it has one) times
    /// `one`; `around` their common centre (the
    /// mean of where they stand: a turn leaves it there) or each in
    /// place. Around it, a doodad stands on the floor of its new place,
    /// its height over it times the scale (none of them is the others'
    /// floor: they go as one), and `scale` is along the map's axes; all from where they were at the
    /// first (`start`), the next ones in its undo.
    pub fn group_shift(&mut self, start: bool, things: &[(u8, u32)], by: [f32; 3], turn: f32, around: bool, scale: [f32; 3], one: f32) -> Vec<ServerMsg> {
        if !by.iter().chain([&turn, &one]).chain(&scale).all(|v| v.is_finite()) || scale.iter().chain([&one]).any(|s| *s <= 0.0) {
            return vec![ServerMsg::State(self.state("Things can't be shifted by that.".into()))];
        }
        let start = start || self.group_shifted.is_none();
        let without = doodads_of(things);
        if start {
            let mut was = Vec::new();
            for &(file, index) in things {
                match placement(&mut self.placed, file, index) {
                    Ok(p) => {
                        let mut p = p.clone();
                        let fixed = self.fixed_z(file, index);
                        // Not fixed: from where it stands, not its file's z.
                        if file == 0 && !fixed {
                            p.z = self.terrain_z(p.x, p.y).unwrap_or(p.z);
                        }
                        let lift = if file == 0 { self.lift(&p, fixed, &without) } else { 0.0 };
                        was.push((file, index, p, lift, fixed));
                    }
                    Err(message) => return vec![ServerMsg::State(self.state(message))],
                }
            }
            self.group_shifted = Some(was);
        }
        let was = self.group_shifted.clone().unwrap();
        let files: Vec<u8> = was.iter().map(|t| t.0).collect();
        let mean = |v: fn(&doo_rs::Placement) -> f32| was.iter().map(|t| v(&t.2) as f64).sum::<f64>() / was.len().max(1) as f64;
        let (cx, cy) = (mean(|p| p.x), mean(|p| p.y));
        let (sin, cos) = (turn as f64).sin_cos();
        // Each one's times.
        let one_scale: Vec<bool> = was.iter().map(|(file, _, p, ..)| *file == 0 && self.one_scale(p)).collect();
        let times: Vec<[f32; 3]> = one_scale.iter().map(|o| if *o { [one; 3] } else { scale }).collect();
        // How far apart they go: all by the one scale, a destructable by its
        // own when it's given.
        let spreads: Vec<[f32; 3]> = one_scale.iter().map(|o| if *o && one != 1.0 { [one; 3] } else { scale }).collect();
        // How each faces then (as its type lets it).
        let angles: Vec<f32> = was.iter().map(|(file, _, p, ..)| if turn == 0.0 { p.angle } else { self.thing_facing(*file, &p.id.to_string()).at((p.angle + turn).rem_euclid(std::f32::consts::TAU)) }).collect();
        let fixed_all = turn != 0.0 && (!around || was.len() == 1) && was.iter().all(|(file, _, p, ..)| matches!(self.thing_facing(*file, &p.id.to_string()), crate::pathing::Facing::Fixed(_)));
        // Where it stands on the grid, turned: around the centre the nearest
        // place on it, in its own place `turned_at`.
        let alone = was.len() == 1;
        let on_grid: Vec<Option<(f32, f32)>> = was
            .iter()
            .zip(&angles)
            .zip(&spreads)
            .map(|(((file, _, p, ..), &angle), scale)| {
                let id = p.id.to_string();
                let spread = around && !alone && (turn != 0.0 || *scale != [1.0; 3]);
                if (turn == 0.0 && !spread) || *file != 0 {
                    None
                } else if spread {
                    let (dx, dy) = ((p.x as f64 - cx) * scale[0] as f64, (p.y as f64 - cy) * scale[1] as f64);
                    let (x, y) = ((cx + dx * cos - dy * sin) as f32, (cy + dx * sin + dy * cos) as f32);
                    self.footprint(*file, &id, angle).map(|f| {
                        // (Where it goes in the end.)
                        let (x, y) = f.snap(&self.terrain, x + by[0], y + by[1]);
                        (x - by[0], y - by[1])
                    })
                } else {
                    Some(self.turned_at(*file, &id, p.angle, angle, (p.x, p.y)))
                }
            })
            .collect();
        // Where each goes, and a doodad's height there.
        let places: Vec<(f32, f32, f32, bool)> = was
            .iter()
            .zip(&spreads)
            .zip(&on_grid)
            .map(|(((file, _, was, lift, fixed), scale), on_grid)| {
                let moved = around && (turn != 0.0 || *scale != [1.0; 3]);
                let (x, y) = if let Some(at) = on_grid {
                    *at
                } else if moved {
                    let (dx, dy) = ((was.x as f64 - cx) * scale[0] as f64, (was.y as f64 - cy) * scale[1] as f64);
                    ((cx + dx * cos - dy * sin) as f32, (cy + dx * sin + dy * cos) as f32)
                } else {
                    (was.x, was.y)
                };
                let z = if *file == 0 && moved {
                    let floor = was.z - lift;
                    let new = if self.walked(was) { self.ground_z(x, y) } else { self.surface_z(x, y, Some(floor + STEP_UP - SUNK), &without) };
                    new.unwrap_or(floor) + lift * scale[2]
                } else if *file == 0 && !fixed {
                    // On the ground of its new place.
                    self.terrain_z(x + by[0], y + by[1]).unwrap_or(was.z)
                } else {
                    was.z
                };
                let (x, y, z) = (x + by[0], y + by[1], z + by[2]);
                (x, y, z, (*fixed && !moved) || self.off_ground(x, y, z))
            })
            .collect();
        let set = move |f: &mut crate::placed::Files| -> Result<(), String> {
            for (at, (((file, index, was, ..), (x, y, z, fixed)), scale)) in was.into_iter().zip(places).zip(times).enumerate() {
                let p = placement(f, file, index)?;
                (p.x, p.y) = (x, y);
                p.angle = angles[at];
                if file == 0 {
                    p.z = z;
                    // (By the map's axes, as the game scales it; the turn is after.)
                    p.scale = crate::placed::turned_scale(std::array::from_fn(|i| was.scale[i] * scale[i]), angles[at] - was.angle);
                    if one_scale[at] && one != 1.0 {
                        p.scale = [was.scale[0] * one; 3];
                    }
                    fix_z(f, index, fixed);
                }
            }
            Ok(())
        };
        let scaled = scale != [1.0; 3];
        if start {
            let mut out = self.group_edit(&files, set);
            if let Some(said) = self.past_scale(things).filter(|_| scaled).or(fixed_all.then(|| NOT_TURNED.into())) {
                out.push(ServerMsg::State(self.state(said)));
            }
            return out;
        }
        if let Err(message) = set(&mut self.placed) {
            return vec![ServerMsg::State(self.state(message))];
        }
        let mut out = self.place_objects();
        let said = self.past_scale(things).filter(|_| scaled).or(fixed_all.then(|| NOT_TURNED.into())).unwrap_or_default();
        out.push(ServerMsg::State(self.state(said)));
        out
    }

    /// Things taken away (those after each move up); one undo.
    pub fn group_delete(&mut self, things: &[(u8, u32)]) -> Vec<ServerMsg> {
        // Their twins by the symmetry with them.
        let mut things = things.to_vec();
        things.extend(self.twins(&things));
        let files: Vec<u8> = things.iter().map(|t| t.0).collect();
        // The last first, so the indices before stay.
        things.sort_unstable_by(|a, b| b.cmp(a));
        things.dedup();
        self.group_edit(&files, |f| {
            for (file, index) in things {
                let i = index as usize;
                let len = if file == 0 { f.doodads.as_ref().map_or(0, |d| d.doodads.len()) } else { f.units.as_ref().map_or(0, |u| u.units.len()) };
                if i >= len {
                    return Err(format!("no thing {index} to delete"));
                }
                if file == 0 {
                    f.doodads.as_mut().unwrap().doodads.remove(i);
                } else {
                    f.units.as_mut().unwrap().units.remove(i);
                }
            }
            Ok(())
        })
    }

    /// Thing `index` of `file` moved to where the ray meets the ground, a
    /// doodad what it lies on (`On`), as far over it as it was
    /// ([`lift`](Self::lift));
    /// `start`: a drag's first, which is what undo goes back to (the
    /// steps after it change what the first recorded).
    pub fn move_thing(&mut self, file: u8, index: u32, origin: [f32; 3], dir: [f32; 3], start: bool) -> Vec<ServerMsg> {
        let doodad = self.placed.doodads.as_ref().and_then(|d| d.doodads.get(index as usize)).filter(|_| file == 0).map(|d| d.placement.clone());
        // Under the mouse at its own height: the ray meets what it lies on
        // lifted as much.
        let lift = match (&doodad, self.thing_drag) {
            (Some(_), Some((of, lift))) if of == index && !start => lift,
            (Some(p), _) => self.lift(p, self.fixed_z(file, index), &[]),
            (None, _) => 0.0,
        };
        self.thing_drag = doodad.is_some().then_some((index, lift));
        let on = match &doodad {
            None => On::Platform,
            Some(p) if self.walked(p) => On::Ground,
            Some(_) => On::Surface(&[]),
        };
        let origin = [origin[0], origin[1], origin[2] - lift / 128.0];
        let Some([mut x, mut y, mut z]) = self.place_point(on, origin, dir) else { return vec![ServerMsg::State(self.state(String::new()))] };
        // On the grid and only where there's room, as `group_move`.
        if let Some((id, angle)) = placement(&mut self.placed, file, index).ok().map(|p| (p.id.to_string(), p.angle))
            && let Some(f) = self.footprint(file, &id, angle)
        {
            (x, y) = f.snap(&self.terrain, x, y);
            z = if matches!(on, On::Surface(_)) { self.surface_z(x, y, Some(z), &[index]) } else { self.ground_z(x, y) }.unwrap_or(z);
            if let Some(why) = self.room(&[(file, index)]).blocked(&self.terrain, &f, x, y, Default::default()) {
                return vec![ServerMsg::State(self.state(why.into()))];
            }
        }
        let fixed = self.off_ground(x, y, z + lift);
        let set = move |files: &mut crate::placed::Files| -> Result<(), String> {
            let p = placement(files, file, index)?;
            (p.x, p.y) = (x, y);
            if file == 0 {
                p.z = z + lift;
                fix_z(files, index, fixed);
            }
            Ok(())
        };
        if start {
            return self.things_edit(file, set);
        }
        if let Err(message) = set(&mut self.placed) {
            return vec![ServerMsg::State(self.state(message))];
        }
        let mut out = self.place_objects();
        out.push(ServerMsg::State(self.state(String::new())));
        out
    }

    /// Thing `index` of `file` turned by `delta` radians; what turns by
    /// quarters by one at least, what doesn't turn not (said).
    pub fn rotate(&mut self, file: u8, index: u32, delta: f32) -> Vec<ServerMsg> {
        use crate::pathing::Facing;
        let (id, was, at) = match placement(&mut self.placed, file, index) {
            Ok(p) => (p.id.to_string(), p.angle, (p.x, p.y)),
            Err(message) => return vec![ServerMsg::State(self.state(message))],
        };
        let faces = self.thing_facing(file, &id);
        let quarter = std::f32::consts::FRAC_PI_2;
        let angle = match faces {
            Facing::Quarters if delta != 0.0 && delta.abs() < quarter => faces.at(faces.at(was) + quarter * delta.signum()),
            _ => faces.at((was + delta).rem_euclid(std::f32::consts::TAU)),
        };
        if matches!(faces, Facing::Fixed(_)) && (angle - was).abs() < 1e-3 {
            return vec![ServerMsg::State(self.state(NOT_TURNED.into()))];
        }
        let (x, y) = self.turned_at(file, &id, was, angle, at);
        self.things_edit(file, |files| {
            let p = placement(files, file, index)?;
            (p.x, p.y, p.angle) = (x, y, angle);
            if file == 0 {
                p.scale = crate::placed::turned_scale(p.scale, angle - was);
            }
            Ok(())
        })
    }

    /// Thing `index` of `file`'s fields, as the panel shows them: where
    /// (`x`, `y`, a doodad's `z`, the game's units; `fixed_z` 1 when that
    /// height was given, 0 when it stands on the ground), `facing` (degrees),
    /// `scale_x` ...; a doodad's `variation`, `state` (its flags: 0
    /// invisible and walkable, 1 visible and walkable, 2 normal), a
    /// destructable's `life` (percent); a unit's, building's or start
    /// location's `player` (0 Player 1); a unit's or building's `hp`
    /// (percent) and `mana` (-1 its type's), `target_acquisition` (-1
    /// normal, -2 camp), `color` (-1 its owner's); a hero's (an id of a
    /// capital letter first, as the game tells them) `level`,
    /// `strength`, `agility`, `intelligence` (0 its type's); a gold
    /// mine's (an ability `Agld`) `gold`. None for no such thing.
    pub fn thing(&self, file: u8, index: u32) -> ThingMsg {
        let fields = self.thing_fields(file, index).unwrap_or_default();
        let mut texts = self.thing_texts(file, index).unwrap_or_default();
        // What the map's script names it (`gg_unit_hfoo_0012`), for what
        // uses it: a unit, an item, a destructable.
        if let Some(name) = self.thing_script_name(file, index) {
            texts.push(("script_name", name));
        }
        // Its type, for the object editor: the id, the list it's in
        // (`units`, `items`, `destructables`, `doodads`); none for a
        // start location's or a random one's.
        let placed = self.objects.as_ref().and_then(|o| o.things.iter().find(|t| t.index == index as usize && (file == 0) == matches!(t.kind, w3abdhqtu_rs::Kind::Doodad | w3abdhqtu_rs::Kind::Destructable)));
        if let Some(t) = placed.filter(|t| t.id.to_string() != crate::placed::START_LOCATION && doo_rs::RandomType::parse(t.id).is_none()) {
            let list = match t.kind {
                w3abdhqtu_rs::Kind::Unit => "units",
                w3abdhqtu_rs::Kind::Item => "items",
                w3abdhqtu_rs::Kind::Destructable => "destructables",
                _ => "doodads",
            };
            texts.push(("type", t.id.to_string()));
            texts.push(("type_list", list.to_string()));
        }
        // What it is in words, as a click says it.
        if let Some(t) = placed {
            texts.push(("said", self.said(t)));
        }
        ThingMsg { file, index, frame: self.thing_frame(file, index), fields: fields.into_iter().map(|(n, v)| (n.to_string(), v)).collect(), texts: texts.into_iter().map(|(n, v)| (n.to_string(), v)).collect() }
    }

    /// The first of `things`' fields, with the frame of handles of them all.
    pub fn things_asked(&self, things: &[(u8, u32)]) -> Option<ThingMsg> {
        let &(file, index) = things.first()?;
        let mut msg = self.thing(file, index);
        if things.len() > 1 {
            msg.frame = self.things_frame(things);
        }
        Some(msg)
    }

    /// The frame of several things: as many times as all their doodads can
    /// be scaled (one past its type's limits already doesn't hold the rest).
    fn things_frame(&self, things: &[(u8, u32)]) -> Option<crate::protocol::ThingFrame> {
        let mut all = crate::protocol::ThingFrame { count: things.len() as u32, low: [0.0; 3], high: [f32::INFINITY; 3], on_grid: false, turns: false };
        let mut limits: std::collections::HashMap<parser_rs::bin::Rawcode, ([f32; 2], bool)> = Default::default();
        for &(file, index) in things {
            if file != 0 {
                all.turns = true;
                continue;
            }
            let p = &self.placed.doodads.as_ref()?.doodads.get(index as usize)?.placement;
            // (Each type's once: there may be thousands of things.)
            let ([low, high], turns) = match limits.get(&p.id) {
                Some(l) => *l,
                None => {
                    let f = self.thing_frame(file, index)?;
                    *limits.entry(p.id).or_insert(([f.low[0], f.high[0]], f.turns))
                }
            };
            all.turns |= turns;
            for k in 0..3 {
                if p.scale[k] > 0.0 {
                    all.low[k] = all.low[k].max((low / p.scale[k]).min(1.0));
                    all.high[k] = all.high[k].min((high / p.scale[k]).max(1.0));
                }
            }
        }
        Some(all)
    }

    /// What the page's frame of handles may do with thing `index` of `file`.
    fn thing_frame(&self, file: u8, index: u32) -> Option<crate::protocol::ThingFrame> {
        use w3abdhqtu_rs::Kind;
        let mut frame = crate::protocol::ThingFrame { count: 1, low: [0.0; 3], high: [f32::INFINITY; 3], on_grid: false, turns: true };
        if file != 0 {
            return Some(frame);
        }
        let p = &self.placed.doodads.as_ref()?.doodads.get(index as usize)?.placement;
        let types = self.types.as_ref()?;
        let id = p.id.to_string();
        let kind = if types.has(Kind::Doodad, &id) { Kind::Doodad } else { Kind::Destructable };
        if kind == Kind::Doodad {
            let (low, high) = crate::placed::scale_limits(types, &id);
            (frame.low, frame.high) = ([low; 3], [high; 3]);
        }
        frame.on_grid = crate::pathing::Footprint::of(&self.game, types, kind, &id, p.angle, false).is_some();
        frame.turns = !matches!(crate::pathing::Facing::of(&self.game, types, kind, &id), crate::pathing::Facing::Fixed(_));
        Some(frame)
    }

    /// The name the map's script gives thing `index` of `file`: `gg_unit_`,
    /// `gg_item_` or `gg_dest_`, its type and number; none for a doodad or
    /// a start location.
    fn thing_script_name(&self, file: u8, index: u32) -> Option<String> {
        let i = index as usize;
        let types = self.types.as_ref();
        if file == 0 {
            let d = self.placed.doodads.as_ref()?.doodads.get(i)?;
            let id = d.placement.id.to_string();
            return types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Destructable, &id)).then(|| format!("gg_dest_{id}_{:04}", d.number));
        }
        let u = self.placed.units.as_ref()?.units.get(i)?;
        let id = u.placement.id.to_string();
        if id == crate::placed::START_LOCATION {
            return None;
        }
        let item = id == "iDNR" || types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Item, &id));
        Some(format!("gg_{}_{id}_{:04}", if item { "item" } else { "unit" }, u.number))
    }

    /// What a thing is, for its lists: a destructable (file 0), a unit
    /// or building, a hero; `None` for a doodad, an item, a start
    /// location.
    fn thing_sort(&self, file: u8, index: u32) -> Option<ThingSort> {
        let i = index as usize;
        let types = self.types.as_ref();
        if file == 0 {
            let id = self.placed.doodads.as_ref()?.doodads.get(i)?.placement.id.to_string();
            return types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Destructable, &id)).then_some(ThingSort::Destructable);
        }
        let id = self.placed.units.as_ref()?.units.get(i)?.placement.id.to_string();
        match id.as_str() {
            "uDNR" | "bDNR" => return Some(ThingSort::RandomUnit),
            "iDNR" => return Some(ThingSort::RandomItem),
            _ => {}
        }
        if id == crate::placed::START_LOCATION || types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Item, &id)) {
            return None;
        }
        Some(if id.starts_with(|c: char| c.is_ascii_uppercase()) { ThingSort::Hero } else { ThingSort::Unit })
    }

    /// A thing's lists as text: a hero's `items` (its inventory's six
    /// slots, an item id or none each: `ratc,,ckng,,,`); a unit's or
    /// hero's `abilities` changed (`AHhb:2:0`: id, level, autocast on);
    /// a unit's or destructable's `drops` (its item sets: `;` between
    /// sets, `id:chance` in percent by `,`: `ratc:50,ckng:50;sreg:100`).
    fn thing_texts(&self, file: u8, index: u32) -> Option<Vec<(&'static str, String)>> {
        let sort = self.thing_sort(file, index)?;
        let i = index as usize;
        let drops = |sets: &[doo_rs::ItemSet]| sets.iter().map(|set| set.iter().map(|(id, c)| format!("{id}:{c}")).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";");
        if sort == ThingSort::Destructable {
            return Some(vec![("drops", drops(&self.placed.doodads.as_ref()?.doodads[i].item_sets))]);
        }
        let u = &self.placed.units.as_ref()?.units[i];
        let mut out = Vec::new();
        if matches!(sort, ThingSort::RandomUnit | ThingSort::RandomItem) {
            let random = match &u.random {
                doo_rs::Random::Any { level, class } if sort == ThingSort::RandomItem => format!("any:{level}:{class}"),
                doo_rs::Random::Any { level, .. } => format!("any:{level}"),
                doo_rs::Random::Group { group, position } => format!("group:{group}:{position}"),
                doo_rs::Random::Table(list) => format!("table:{}", list.iter().map(|(id, c)| format!("{id}:{c}")).collect::<Vec<_>>().join(",")),
                doo_rs::Random::None(_) => String::new(),
            };
            out.push(("random", random));
            if sort == ThingSort::RandomUnit {
                // The map's random groups to pick from: a line each, its
                // name and how many columns it has.
                let groups = self.info.as_ref().map_or(Vec::new(), |i| i.unit_tables.iter().map(|t| format!("{}\t{}", self.text(&t.name), t.columns.len())).collect());
                out.push(("random_groups", groups.join("\n")));
                out.push(("drops", drops(&u.item_sets)));
            }
            return Some(out);
        }
        if sort == ThingSort::Hero {
            let slots: Vec<String> = (0..6).map(|s| u.items.iter().find(|(slot, _)| *slot == s).map_or(String::new(), |(_, id)| id.to_string())).collect();
            out.push(("items", slots.join(",")));
        }
        out.push(("abilities", u.abilities.iter().map(|(id, auto, level)| format!("{id}:{level}:{auto}")).collect::<Vec<_>>().join(",")));
        out.push(("drops", drops(&u.item_sets)));
        Some(out)
    }

    /// The things' list `field` ([`thing`](Self::thing)'s texts) set from
    /// `value`, as that text writes it, of those that have it; an undo. Said and
    /// not set when it doesn't read: an id not of four characters, a
    /// level under 1, a set's chances over 100.
    pub fn thing_set_text(&mut self, things: &[(u8, u32)], field: &str, value: &str) -> Vec<ServerMsg> {
        let mut things = things.to_vec();
        things.retain(|&(file, index)| field != "random_groups" && self.thing_texts(file, index).is_some_and(|t| t.iter().any(|(n, _)| *n == field)));
        if things.is_empty() {
            return vec![ServerMsg::State(self.state(format!("This thing has no {field}.")))];
        }
        let id = |t: &str| parser_rs::bin::Rawcode::parse(t.trim()).ok_or(format!("{:?} isn't an id", t.trim()));
        let parsed: Result<ThingList, String> = (|| match field {
            "items" => {
                let slots: Vec<&str> = value.split(',').collect();
                if slots.len() > 6 {
                    return Err("an inventory has 6 slots".to_string());
                }
                let mut items = Vec::new();
                for (slot, t) in slots.iter().enumerate() {
                    if !t.trim().is_empty() {
                        items.push((slot as u32, id(t)?));
                    }
                }
                Ok(ThingList::Items(items))
            }
            "random" => {
                let (how, rest) = value.split_once(':').unwrap_or((value, ""));
                let num = |t: Option<&str>, what: &str| -> Result<i64, String> { t.unwrap_or("").trim().parse().map_err(|_| format!("{what} is a number")) };
                let parts: Vec<&str> = rest.split(':').collect();
                match how.trim() {
                    "any" => {
                        let level = num(parts.first().copied(), "a level")?;
                        let class = if parts.len() > 1 { num(parts.get(1).copied(), "a class")? } else { 0 };
                        if level < -1 || !(0..=7).contains(&class) {
                            return Err("a level from -1 (any), a class 0 to 7".into());
                        }
                        Ok(ThingList::Random(doo_rs::Random::Any { level: level as i32, class: class as u8 }))
                    }
                    "group" => {
                        let (group, position) = (num(parts.first().copied(), "a group")?, num(parts.get(1).copied(), "a column")?);
                        let table = usize::try_from(group).ok().and_then(|g| self.info.as_ref()?.unit_tables.get(g));
                        let Some(table) = table else { return Err(format!("the map has no random group {group}")) };
                        if position < 0 || position as usize >= table.columns.len() {
                            return Err(format!("its group has {} columns, not {}", table.columns.len(), position + 1));
                        }
                        Ok(ThingList::Random(doo_rs::Random::Group { group: group as u32, position: position as u32 }))
                    }
                    "table" => {
                        let mut list = Vec::new();
                        for e in rest.split(',').filter(|e| !e.trim().is_empty()) {
                            let (i, c) = e.split_once(':').unwrap_or((e, "100"));
                            let c: u32 = c.trim().parse().map_err(|_| format!("{e:?}: a chance is a number"))?;
                            list.push((id(i)?, c));
                        }
                        let total: u32 = list.iter().map(|(_, c)| c).sum();
                        if total > 100 {
                            return Err(format!("the table's chances are {total}%, over 100"));
                        }
                        Ok(ThingList::Random(doo_rs::Random::Table(list)))
                    }
                    other => Err(format!("{other:?}: any, group or table")),
                }
            }
            "abilities" => {
                let mut list = Vec::new();
                for a in value.split(',').filter(|a| !a.trim().is_empty()) {
                    let parts: Vec<&str> = a.split(':').collect();
                    let level: u32 = parts.get(1).map_or(Ok(1), |l| l.trim().parse().map_err(|_| format!("{a:?}: a level is a number")))?;
                    let auto: u32 = parts.get(2).map_or(Ok(0), |l| l.trim().parse().map_err(|_| format!("{a:?}: autocast is 0 or 1")))?;
                    if level < 1 || auto > 1 {
                        return Err(format!("{a:?}: a level from 1, autocast 0 or 1"));
                    }
                    list.push((id(parts[0])?, auto, level));
                }
                Ok(ThingList::Abilities(list))
            }
            _ => {
                let mut sets = Vec::new();
                for set in value.split(';').filter(|s| !s.trim().is_empty()) {
                    let mut items = Vec::new();
                    for e in set.split(',').filter(|e| !e.trim().is_empty()) {
                        let (i, c) = e.split_once(':').unwrap_or((e, "100"));
                        let c: u32 = c.trim().parse().map_err(|_| format!("{e:?}: a chance is a number"))?;
                        items.push((id(i)?, c));
                    }
                    let total: u32 = items.iter().map(|(_, c)| c).sum();
                    if total > 100 {
                        return Err(format!("a set's chances are {total}%, over 100"));
                    }
                    sets.push(items);
                }
                Ok(ThingList::Drops(sets))
            }
        })();
        let list = match parsed {
            Ok(l) => l,
            Err(e) => return vec![ServerMsg::State(self.state(format!("Its {field}: {e}.")))],
        };
        let files: Vec<u8> = things.iter().map(|t| t.0).collect();
        self.group_edit(&files, move |files| {
            for (file, index) in things {
                let i = index as usize;
                match list.clone() {
                    ThingList::Drops(sets) if file == 0 => files.doodads.as_mut().unwrap().doodads[i].item_sets = sets,
                    ThingList::Drops(sets) => files.units.as_mut().unwrap().units[i].item_sets = sets,
                    ThingList::Items(items) => files.units.as_mut().unwrap().units[i].items = items,
                    ThingList::Abilities(list) => files.units.as_mut().unwrap().units[i].abilities = list,
                    ThingList::Random(r) => files.units.as_mut().unwrap().units[i].random = r,
                }
            }
            Ok(())
        })
    }

    /// Whether it has one scale for all three ways: a destructable's, of
    /// which the game takes x alone.
    fn one_scale(&self, p: &doo_rs::Placement) -> bool {
        use w3abdhqtu_rs::Kind;
        let id = p.id.to_string();
        self.types.as_ref().is_some_and(|t| t.has(Kind::Destructable, &id) && !t.has(Kind::Doodad, &id))
    }

    fn thing_fields(&self, file: u8, index: u32) -> Option<Vec<(&'static str, f32)>> {
        let i = index as usize;
        let p = if file == 0 { &self.placed.doodads.as_ref()?.doodads.get(i)?.placement } else { &self.placed.units.as_ref()?.units.get(i)?.placement };
        let mut out = vec![("x", p.x), ("y", p.y)];
        if file == 0 {
            // Not fixed: the height it stands at, not its file's.
            let fixed = self.fixed_z(file, index);
            out.push(("z", if fixed { p.z } else { self.terrain_z(p.x, p.y).unwrap_or(p.z) }));
            out.push(("fixed_z", fixed as u8 as f32));
        }
        out.push(("facing", (p.angle.to_degrees() * 100.0).round() / 100.0 % 360.0));
        // A unit's and an item's file has one, but it's their type's.
        if file == 0 {
            if self.one_scale(p) {
                out.push(("scale", p.scale[0]));
            } else {
                out.extend([("scale_x", p.scale[0]), ("scale_y", p.scale[1]), ("scale_z", p.scale[2])]);
            }
        }
        let id = p.id.to_string();
        let types = self.types.as_ref();
        if file == 0 {
            let d = &self.placed.doodads.as_ref()?.doodads[i];
            out.extend([("variation", d.placement.variation as f32), ("state", (d.flags & !crate::placed::FIXED_Z) as f32)]);
            if types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Destructable, &id)) {
                out.extend([("life", d.life as f32), ("item_table", d.item_table as f32)]);
            }
            return Some(out);
        }
        let u = &self.placed.units.as_ref()?.units[i];
        let item = id == "iDNR" || types.is_some_and(|t| t.has(w3abdhqtu_rs::Kind::Item, &id));
        if item {
            return Some(out);
        }
        out.push(("player", u.player as f32));
        if id == crate::placed::START_LOCATION {
            return Some(out);
        }
        out.extend([("hp", u.hp as f32), ("mana", u.mana as f32), ("target_acquisition", u.target_acquisition), ("color", u.color as f32), ("item_table", u.item_table as f32)]);
        if id.starts_with(|c: char| c.is_ascii_uppercase()) {
            out.extend([("level", u.level as f32), ("strength", u.stats[0] as f32), ("agility", u.stats[1] as f32), ("intelligence", u.stats[2] as f32)]);
        }
        let gold_mine = types.and_then(|t| t.get(w3abdhqtu_rs::Kind::Unit, &id, "abilList")).is_some_and(|a| a.split(',').any(|a| a.trim() == "Agld"));
        if gold_mine {
            out.push(("gold", u.gold as f32));
        }
        Some(out)
    }

    /// Things turned to face `angle` (radians), each as its type lets it,
    /// their twins by the symmetry as mirrored; one undo.
    fn face(&mut self, things: &[(u8, u32)], angle: f32) -> Vec<ServerMsg> {
        let angle = angle.rem_euclid(std::f32::consts::TAU);
        let twins = self.twins_mirrored(things).into_iter().map(|(t, f)| (t, crate::symmetry::facing(angle, f)));
        let all: Vec<((u8, u32), f32)> = things.iter().map(|t| (*t, angle)).chain(twins).collect();
        let mut to = Vec::new();
        let mut fixed = 0;
        for ((file, index), wanted) in all {
            let (id, was, at) = match placement(&mut self.placed, file, index) {
                Ok(p) => (p.id.to_string(), p.angle, (p.x, p.y)),
                Err(message) => return vec![ServerMsg::State(self.state(message))],
            };
            let faces = self.thing_facing(file, &id);
            let angle = faces.at(wanted);
            if matches!(faces, crate::pathing::Facing::Fixed(_)) && (angle - wanted).abs() > 1e-3 {
                fixed += 1;
                if (angle - was).abs() < 1e-3 {
                    continue;
                }
            }
            let (x, y) = self.turned_at(file, &id, was, angle, at);
            to.push((file, index, x, y, angle));
        }
        if to.is_empty() {
            return vec![ServerMsg::State(self.state(NOT_TURNED.into()))];
        }
        let files: Vec<u8> = to.iter().map(|t| t.0).collect();
        let mut out = self.group_edit(&files, |f| {
            for (file, index, x, y, angle) in to {
                let p = placement(f, file, index)?;
                if file == 0 {
                    p.scale = crate::placed::turned_scale(p.scale, angle - p.angle);
                }
                (p.x, p.y, p.angle) = (x, y, angle);
            }
            Ok(())
        });
        if fixed > 0 {
            out.push(ServerMsg::State(self.state(format!("{fixed} can't be turned: their types' facing is fixed (fixedRot)."))));
        }
        out
    }

    /// The things' `field` ([`thing`](Self::thing)'s) set to `value`, of
    /// those that have it and for whom it's in its range (said when that's
    /// not all of them); an undo each.
    pub fn thing_set(&mut self, things: &[(u8, u32)], field: &str, value: f32) -> Vec<ServerMsg> {
        if field == "facing" && value.is_finite() {
            return self.face(things, value.to_radians());
        }
        let mut why = String::new();
        let mut fit = Vec::new();
        for &(file, index) in things {
            match self.thing_fits(file, index, field, value) {
                Ok(()) => fit.push((file, index)),
                Err(e) if why.is_empty() => why = e,
                Err(_) => {}
            }
        }
        if fit.is_empty() {
            return vec![ServerMsg::State(self.state(why))];
        }
        let said = (fit.len() < things.len()).then(|| format!("Set on {} of {}. {why}", fit.len(), things.len()));
        // Their twins by the symmetry too: a scale, variation and the like
        // as it is (a place is a move's).
        let twins: Vec<((u8, u32), f32)> = if matches!(field, "x" | "y" | "z") {
            Vec::new()
        } else {
            self.twins_mirrored(&fit).into_iter().map(|(t, _)| (t, value)).collect()
        };
        let files: Vec<u8> = fit.iter().chain(twins.iter().map(|(t, _)| t)).map(|t| t.0).collect();
        if field == "fixed_z" {
            // Fixed where it stands, or put on the ground again.
            let all = fit.iter().copied().chain(twins.iter().map(|(t, _)| *t)).filter(|&(file, index)| self.fixed_z(file, index) != (value == 1.0));
            let to: Vec<(u32, f32)> = all.filter_map(|(_, index)| {
                let p = &self.placed.doodads.as_ref()?.doodads.get(index as usize)?.placement;
                Some((index, self.terrain_z(p.x, p.y).unwrap_or(p.z)))
            }).collect();
            if to.is_empty() {
                return vec![ServerMsg::State(self.state(if value == 1.0 { "Their heights are fixed already." } else { "On the ground already." }.into()))];
            }
            return self.group_edit(&[0], |files| {
                for (index, z) in to {
                    placement(files, 0, index)?.z = z;
                    fix_z(files, index, value == 1.0);
                }
                Ok(())
            });
        }
        let mut out = self.group_edit(&files, |files| {
            fit.iter().try_for_each(|&(file, index)| set_field(files, file, index, field, value))?;
            twins.iter().try_for_each(|&((file, index), v)| set_field(files, file, index, field, v))
        });
        let limits = if field.starts_with("scale") { self.past_scale(&fit) } else { None };
        if let Some(said) = said.or(limits) {
            out.push(ServerMsg::State(self.state(said)));
        }
        out
    }

    /// Said when a doodad of `things` has a scale past its type's: the game
    /// keeps it within them (`placed::scale_limits`), and so it's drawn.
    fn past_scale(&self, things: &[(u8, u32)]) -> Option<String> {
        let types = self.types.as_ref()?;
        things.iter().filter(|t| t.0 == 0).find_map(|&(_, index)| {
            let p = &self.placed.doodads.as_ref()?.doodads.get(index as usize)?.placement;
            let id = p.id.to_string();
            if !types.has(w3abdhqtu_rs::Kind::Doodad, &id) {
                return None;
            }
            let (low, high) = crate::placed::scale_limits(types, &id);
            // (The file's rounding aside.)
            p.scale.iter().any(|s| *s < low - 1e-4 || *s > high + 1e-4).then(|| format!("The game draws {id} no smaller than {low} and no bigger than {high}: its type's Minimum and Maximum Scale, set in the object editor."))
        })
    }

    /// Whether thing `index` of `file` has `field` and may have `value` in
    /// it, else why not.
    fn thing_fits(&self, file: u8, index: u32, field: &str, value: f32) -> Result<(), String> {
        // `scale_xyz`: a doodad's three at once.
        let has = self.thing_fields(file, index).is_some_and(|f| f.iter().any(|(n, _)| *n == if field == "scale_xyz" { "scale_x" } else { field }));
        let variations = (|| {
            let id = self.placed.doodads.as_ref()?.doodads.get(index as usize)?.placement.id.to_string();
            let k = if self.types.as_ref()?.has(w3abdhqtu_rs::Kind::Destructable, &id) { w3abdhqtu_rs::Kind::Destructable } else { w3abdhqtu_rs::Kind::Doodad };
            self.types.as_ref()?.number(k, &id, "numVar")
        })()
        .unwrap_or(1.0)
        .max(1.0);
        let whole = value.fract() == 0.0;
        let fine = value.is_finite()
            && match field {
                "scale" | "scale_xyz" | "scale_x" | "scale_y" | "scale_z" => value > 0.0,
                "variation" => whole && value >= 0.0 && value < variations,
                "fixed_z" => whole && (0.0..=1.0).contains(&value),
                "state" => whole && (0.0..=2.0).contains(&value),
                "life" => whole && (0.0..=100.0).contains(&value),
                "player" => whole && (0.0..=27.0).contains(&value),
                "hp" => whole && (value == -1.0 || (1.0..=100.0).contains(&value)),
                "mana" => whole && value >= -1.0,
                "target_acquisition" => value == -1.0 || value == -2.0 || value >= 0.0,
                "color" => whole && (-1.0..=23.0).contains(&value),
                "item_table" => whole && value >= -1.0 && (value < 0.0 || self.info.as_ref().is_none_or(|i| (value as usize) < i.item_tables.len())),
                "level" => whole && value >= 1.0,
                "strength" | "agility" | "intelligence" | "gold" => whole && value >= 0.0,
                _ => true,
            };
        if !has {
            let what = if file == 0 { "war3map.doo" } else { "war3mapUnits.doo" };
            return Err(format!("Thing {index} of {what} has no {}.", field.replace('_', " ")));
        }
        if !fine {
            return Err(format!("A thing's {} can't be {value}.", field.replace('_', " ")));
        }
        Ok(())
    }

    /// Thing `index` of `file` taken away: the ones after it move up.
    pub fn delete(&mut self, file: u8, index: u32) -> Vec<ServerMsg> {
        // With its twins by the symmetry: all of them, as one.
        if !self.twins(&[(file, index)]).is_empty() {
            return self.group_delete(&[(file, index)]);
        }
        self.things_edit(file, |files| {
            let i = index as usize;
            let len = if file == 0 { files.doodads.as_ref().map_or(0, |d| d.doodads.len()) } else { files.units.as_ref().map_or(0, |u| u.units.len()) };
            if i >= len {
                return Err(format!("no thing {index} to delete"));
            }
            if file == 0 {
                files.doodads.as_mut().unwrap().doodads.remove(i);
            } else {
                files.units.as_mut().unwrap().units.remove(i);
            }
            Ok(())
        })
    }

    /// The region over `(x, y)` (the game's units) drawn last: the one on
    /// top.
    fn region_at(&self, x: f32, y: f32) -> Option<u32> {
        let regions = &self.placed.regions.as_ref()?.regions;
        regions.iter().rposition(|r| x >= r.left && x <= r.right && y >= r.bottom && y <= r.top).map(|i| i as u32)
    }

    /// What a name of the map's script is on the map (`gg_unit_hfoo_0012`,
    /// `gg_item_`, `gg_dest_`: the thing of that type and number;
    /// `gg_rct_`, `gg_cam_`: the region or camera so named, as an
    /// identifier), and where; nothing, said, for a name of none.
    pub fn map_find(&self, name: &str) -> ServerMsg {
        let found = |what: u8, file: u8, index: usize, at: [f32; 3], said: String| ServerMsg::MapFound { name: name.to_string(), what, file, index: index as u32, at, said };
        let none = |said: String| ServerMsg::MapFound { name: name.to_string(), what: 0, file: 0, index: 0, at: [0.0; 3], said };
        let ident = wtg_rs::jass::ident;
        let thing = |rest: &str| -> Option<(parser_rs::bin::Rawcode, i32)> {
            let (id, number) = rest.rsplit_once('_')?;
            Some((parser_rs::bin::Rawcode::parse(id)?, number.parse().ok()?))
        };
        if let Some(rest) = name.strip_prefix("gg_rct_") {
            let regions = self.placed.regions.as_ref().map_or(&[][..], |r| &r.regions[..]);
            return match regions.iter().position(|r| ident(&r.name) == rest) {
                Some(i) => {
                    let r = &regions[i];
                    found(2, 0, i, [(r.left + r.right) / 2.0, (r.bottom + r.top) / 2.0, 0.0], r.name.clone())
                }
                None => none(format!("The map has no region {name}.")),
            };
        }
        if let Some(rest) = name.strip_prefix("gg_cam_") {
            let cameras = self.placed.cameras.as_ref().map_or(&[][..], |c| &c.cameras[..]);
            return match cameras.iter().position(|c| ident(&c.name) == rest) {
                Some(i) => found(3, 0, i, [cameras[i].target_x, cameras[i].target_y, 0.0], cameras[i].name.clone()),
                None => none(format!("The map has no camera {name}.")),
            };
        }
        let (file, rest) = if let Some(r) = name.strip_prefix("gg_dest_") {
            (0, r)
        } else if let Some(r) = name.strip_prefix("gg_unit_").or_else(|| name.strip_prefix("gg_item_")) {
            (1, r)
        } else {
            return none(format!("{name} is no name of what's on the map."));
        };
        let Some((id, number)) = thing(rest) else { return none(format!("{name} is no name of what's on the map.")) };
        let at = if file == 0 {
            self.placed.doodads.as_ref().and_then(|d| d.doodads.iter().position(|d| d.placement.id == id && d.number == number).map(|i| (i, &d.doodads[i].placement)))
        } else {
            self.placed.units.as_ref().and_then(|u| u.units.iter().position(|u| u.placement.id == id && u.number == number).map(|i| (i, &u.units[i].placement)))
        };
        match at {
            Some((i, p)) => {
                let kind = if file == 0 { w3abdhqtu_rs::Kind::Destructable } else if name.starts_with("gg_item_") { w3abdhqtu_rs::Kind::Item } else { w3abdhqtu_rs::Kind::Unit };
                let said = self.names.objects.get(kind, &id.to_string()).map(|n| wc3_server::names::plain(&n.shown())).or_else(|| self.names.random(&id.to_string())).unwrap_or_else(|| id.to_string());
                found(1, file, i, [p.x, p.y, p.z], said)
            }
            None => none(format!("The map has no {name}: nothing of type {id} numbered {number}.")),
        }
    }

    /// The name the map's script gives what's on the map, for a trigger's
    /// parameter of type `kind`: a unit, item or destructable a ray meets
    /// (`gg_unit_hfoo_0012`: its type and number, as World Editor's script
    /// names it), the region over the point it meets (`gg_rct_` and its
    /// name as an identifier), camera `index` (`gg_cam_`). None, said, for
    /// something of another kind or nothing.
    pub fn map_name(&self, kind: &str, index: i32, origin: [f32; 3], dir: [f32; 3], pose: &crate::placed::Pose) -> ServerMsg {
        let answer = |name: String, said: String| ServerMsg::MapName { kind: kind.to_string(), name, said };
        let ident = wtg_rs::jass::ident;
        match kind {
            "camerasetup" => match self.placed.cameras.as_ref().and_then(|c| c.cameras.get(usize::try_from(index).ok()?)) {
                Some(c) => answer(format!("gg_cam_{}", ident(&c.name)), c.name.clone()),
                None => answer(String::new(), "No camera there: click one.".into()),
            },
            "rect" => {
                let point = self.ground_point(origin, dir);
                let region = point.and_then(|[x, y, _]| self.region_at(x, y)).and_then(|i| self.placed.regions.as_ref()?.regions.get(i as usize));
                match region {
                    Some(r) => answer(format!("gg_rct_{}", ident(&r.name)), r.name.clone()),
                    None => answer(String::new(), "No region there: click inside one.".into()),
                }
            }
            "unit" | "item" | "destructable" => {
                // One of the kind wanted, though it's behind another.
                let met = self.objects.as_ref().map(|o| o.hits(origin, dir, pose, true)).unwrap_or_default();
                let wanted = |t: &&&crate::placed::Thing| match t.kind {
                    w3abdhqtu_rs::Kind::Unit => kind == "unit" && t.id.to_string() != crate::placed::START_LOCATION,
                    w3abdhqtu_rs::Kind::Item => kind == "item",
                    w3abdhqtu_rs::Kind::Destructable => kind == "destructable",
                    _ => false,
                };
                let Some(t) = met.iter().find(wanted).or(met.first()) else { return answer(String::new(), format!("No {kind} there: click one.")) };
                let is = match t.kind {
                    w3abdhqtu_rs::Kind::Unit => "unit",
                    w3abdhqtu_rs::Kind::Item => "item",
                    w3abdhqtu_rs::Kind::Destructable => "destructable",
                    _ => "doodad",
                };
                if is != kind || t.id.to_string() == crate::placed::START_LOCATION {
                    return answer(String::new(), format!("That's {} {is}, not {} {kind}.", if is == "item" { "an" } else { "a" }, if kind == "item" { "an" } else { "a" }));
                }
                let number = if is == "destructable" {
                    self.placed.doodads.as_ref().and_then(|d| d.doodads.get(t.index)).map(|d| d.number)
                } else {
                    self.placed.units.as_ref().and_then(|u| u.units.get(t.index)).map(|u| u.number)
                };
                let short = if is == "destructable" { "dest" } else { is };
                let name = self.names.objects.get(t.kind, &t.id.to_string()).map(|n| wc3_server::names::plain(&n.shown())).or_else(|| self.names.random(&t.id.to_string())).unwrap_or_else(|| t.id.to_string());
                match number {
                    Some(n) => answer(format!("gg_{short}_{}_{n:04}", t.id), name),
                    None => answer(String::new(), format!("No {kind} there: click one.")),
                }
            }
            _ => answer(String::new(), format!("Nothing of type {kind} is picked on the map.")),
        }
    }

    /// What a ray from the camera picks, said: the first of
    /// [`hits`](crate::placed::Objects::hits) (with the click `helpers` if
    /// they're shown), or the one after thing `after` (its file, index)
    /// when that's there, the first again after the last. Only of the
    /// `kinds` asked (bits: 1 doodads, 2 destructables, 4 units, 8 items:
    /// the selection's filter).
    pub fn pick(&self, origin: [f32; 3], dir: [f32; 3], pose: &crate::placed::Pose, helpers: bool, after: Option<(u8, u32)>, kinds: u8) -> PickedMsg {
        let ground = self.drawn.as_ref().and_then(|d| crate::overlays::ground_hit(d, origin, dir));
        let file_of = |t: &crate::placed::Thing| !matches!(t.kind, w3abdhqtu_rs::Kind::Doodad | w3abdhqtu_rs::Kind::Destructable) as u8;
        let mut met = self.objects.as_ref().map(|o| o.hits(origin, dir, pose, helpers)).unwrap_or_default();
        met.retain(|t| kinds & kind_bit(t.kind) != 0);
        let nth = after.and_then(|a| met.iter().position(|t| (file_of(t), t.index as u32) == a)).map_or(0, |i| (i + 1) % met.len());
        let Some(t) = met.get(nth) else {
            // The ground: its point in the game's units, its regions.
            let Some(([x, y, z], d)) = ground.zip(self.drawn.as_ref()) else { return PickedMsg::default() };
            let (wx, wy, wz) = (d.offset[0] + x * 128.0, d.offset[1] + y * 128.0, z * 128.0);
            let region = self.region_at(wx, wy);
            return PickedMsg { text: format!("({wx:.0}, {wy:.0}, {wz:.0}){}", self.in_regions(wx, wy)), ground, region, ..Default::default() };
        };
        PickedMsg {
            found: true,
            model: t.model as u32,
            instance: t.instance as u32,
            file: file_of(t),
            index: t.index as u32,
            region: ground.and_then(|_| self.region_at(t.world[0], t.world[1])),
            text: self.said(t),
            ground,
            nth: nth as u32 + 1,
            count: met.len() as u32,
        }
    }

    /// ` · in Region A, Region B`: the regions over a point.
    fn in_regions(&self, x: f32, y: f32) -> String {
        let regions = self.overlays.as_ref().map(|o| o.regions_at(x, y)).unwrap_or_default();
        if regions.is_empty() { String::new() } else { format!(" · in {}", regions.join(", ")) }
    }

    /// A start location as World Editor names it, in the game's language.
    fn start_location(&self) -> String {
        let name = self.names.resolve("WESTRING_STARTLOCATION");
        // No game's files: its key.
        if name.starts_with("WESTRING_") { "Start Location".into() } else { wc3_server::names::plain(&name) }
    }

    /// A thing in words: its name (id), what it is or whose, where, its
    /// number in its file, the regions over it.
    fn said(&self, t: &crate::placed::Thing) -> String {
        let id = t.id.to_string();
        let name = if id == crate::placed::START_LOCATION {
            self.start_location()
        } else {
            // A random object: what it is ("Random Unit, Level 10").
            self.names.objects.get(t.kind, &id).map(|n| wc3_server::names::plain(&n.shown())).or_else(|| self.names.random(&id)).unwrap_or_else(|| id.clone())
        };
        let what = match t.kind {
            w3abdhqtu_rs::Kind::Doodad => "doodad".to_string(),
            w3abdhqtu_rs::Kind::Destructable => "destructable".to_string(),
            w3abdhqtu_rs::Kind::Item => "item".to_string(),
            _ => t.player.map_or("unit".to_string(), |p| format!("Player {}", p + 1)),
        };
        let file = if matches!(t.kind, w3abdhqtu_rs::Kind::Doodad | w3abdhqtu_rs::Kind::Destructable) { "war3map.doo" } else { "war3mapUnits.doo" };
        let [x, y, z] = t.world;
        format!("{name} ({id}) · {what} · ({x:.0}, {y:.0}, {z:.0}) · {file} #{}{}", t.index, self.in_regions(x, y))
    }

    /// What the page is told of the map.
    pub fn map_msg(&self) -> ServerMsg {
        let letter = self.terrain.tileset as char;
        let (name, author) = self.info.as_ref().map_or_else(Default::default, |i| (self.text(&i.name), self.text(&i.author)));
        ServerMsg::Map(MapInfo {
            project: self.root().display().to_string(),
            name,
            author,
            width: self.terrain.width,
            height: self.terrain.height,
            tileset: letter.to_string(),
            tileset_name: self.names.tileset(letter).unwrap_or_default().to_string(),
            notes: self.notes.clone(),
        })
    }
}

/// One of the editor's own files beside `wc3.bni` (`groups.bni` ...)
/// written, taken away with the last of what it keeps.
/// The hash of what's at `to`, just written: of `bytes`, `h`, or of the
/// pathing's text (`Session::disk_hashes`).
fn on_disk(to: &Path, h: u64) -> u64 {
    let paint = wc3_server::text_form::extension(to) == "wpm" && wc3_server::text_form::binary_of(&to.to_string_lossy()).is_some();
    std::fs::read(to).ok().filter(|_| paint).map_or(h, |b| hash(&b))
}

fn write_kept(path: &Path, empty: bool, text: String) -> std::io::Result<()> {
    match empty {
        true if path.exists() => std::fs::remove_file(path),
        true => Ok(()),
        false => std::fs::write(path, text),
    }
}

#[cfg(test)]
#[path = "session.test.rs"]
mod tests;

/// A file maybe to save: changed, its name, its bytes.
type FileToSave<'a> = (bool, &'a str, Result<Vec<u8>, String>);

/// Thing `index`'s placement in `file` (0 `war3map.doo`, 1
/// `war3mapUnits.doo`).
fn placement(files: &mut crate::placed::Files, file: u8, index: u32) -> Result<&mut doo_rs::Placement, String> {
    let i = index as usize;
    let p = if file == 0 {
        files.doodads.as_mut().and_then(|d| d.doodads.get_mut(i)).map(|d| &mut d.placement)
    } else {
        files.units.as_mut().and_then(|u| u.units.get_mut(i)).map(|u| &mut u.placement)
    };
    p.ok_or_else(|| format!("no thing {index} in {}", if file == 0 { "war3map.doo" } else { "war3mapUnits.doo" }))
}

/// The book whose map's file is `name`.
fn book_of(name: &str) -> Option<crate::constants::Book> {
    crate::constants::BOOKS.into_iter().find(|b| b.file() == name)
}

fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// A doodad put at a new place with others ([`Session::heights_together`]):
/// as it was, whether its height is fixed, how far over what it lay on
/// (`lift`), where it goes.
struct Put {
    was: doo_rs::Placement,
    fixed: bool,
    lift: f32,
    x: f32,
    y: f32,
}

/// A thing as it was when a drag or a shift began: its file and index,
/// how it stood, a doodad's [`lift`](Session::lift) and whether its height
/// was fixed.
type Was = (u8, u32, doo_rs::Placement, f32, bool);

/// Doodad `index`'s height fixed or not (`placed::FIXED_Z`).
fn fix_z(files: &mut crate::placed::Files, index: u32, fixed: bool) {
    if let Some(d) = files.doodads.as_mut().and_then(|d| d.doodads.get_mut(index as usize)) {
        d.flags = if fixed { d.flags | crate::placed::FIXED_Z } else { d.flags & !crate::placed::FIXED_Z };
    }
}

/// What a thing is, for its lists ([`Session::thing_texts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThingSort {
    Destructable,
    Unit,
    Hero,
    /// `uDNR`, `bDNR`.
    RandomUnit,
    /// `iDNR`.
    RandomItem,
}

/// Thing `index` of `file`'s `field` set to `value`
/// ([`Session::thing_set`]).
fn set_field(files: &mut crate::placed::Files, file: u8, index: u32, field: &str, value: f32) -> Result<(), String> {
    let i = index as usize;
    let p = placement(files, file, index)?;
    match field {
        "x" => p.x = value,
        "y" => p.y = value,
        "z" => {
            p.z = value;
            // A height given: kept in the game (without the flag it puts
            // a doodad on the ground).
            if file == 0 {
                files.doodads.as_mut().unwrap().doodads[i].flags |= crate::placed::FIXED_Z;
            }
        }
        "scale" | "scale_xyz" => p.scale = [value; 3],
        "scale_x" => p.scale[0] = value,
        "scale_y" => p.scale[1] = value,
        "scale_z" => p.scale[2] = value,
        "variation" => p.variation = value as u32,
        _ if file == 0 => {
            let d = &mut files.doodads.as_mut().unwrap().doodads[i];
            match field {
                // (The height fixed or not kept: its z says it.)
                "state" => d.flags = value as u8 | (d.flags & crate::placed::FIXED_Z),
                "item_table" => d.item_table = value as i32,
                _ => d.life = value as u8,
            }
        }
        _ => {
            let u = &mut files.units.as_mut().unwrap().units[i];
            match field {
                "player" => u.player = value as u32,
                "hp" => u.hp = value as i32,
                "mana" => u.mana = value as i32,
                "target_acquisition" => u.target_acquisition = value,
                "color" => u.color = value as i32,
                "item_table" => u.item_table = value as i32,
                "level" => u.level = value as u32,
                "strength" => u.stats[0] = value as u32,
                "agility" => u.stats[1] = value as u32,
                "intelligence" => u.stats[2] = value as u32,
                _ => u.gold = value as u32,
            }
        }
    }
    Ok(())
}

/// A thing's list as read from its text.
#[derive(Debug, Clone)]
enum ThingList {
    Items(Vec<(u32, parser_rs::bin::Rawcode)>),
    Abilities(Vec<(parser_rs::bin::Rawcode, u32, u32)>),
    Drops(Vec<doo_rs::ItemSet>),
    Random(doo_rs::Random),
}

/// The doodad palette's buttons for a doodad or destructable placed
/// (World Editor's `DP_RandomRotation`, `DP_RandomScaleSym`, `...Z`,
/// `...XY`): facing anywhere by chance, and how it's scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Random {
    pub rotation: bool,
    pub scale: Scale,
}

/// How a doodad placed is scaled: 1 (within its type's bounds), or by
/// chance between its type's `minScale` and `maxScale`: all three ways
/// alike, its height alone, or across alone (x and y alike).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    #[default]
    Fixed,
    Symmetric,
    Z,
    Xy,
}

impl Random {
    /// From its byte: bit 0 rotation, bits 1 and 2 the scale (0 fixed,
    /// 1 symmetric, 2 Z, 3 XY).
    pub fn from_byte(b: u8) -> Random {
        let scale = match (b >> 1) & 3 {
            1 => Scale::Symmetric,
            2 => Scale::Z,
            3 => Scale::Xy,
            _ => Scale::Fixed,
        };
        Random { rotation: b & 1 != 0, scale }
    }

    pub fn to_byte(self) -> u8 {
        self.rotation as u8 | (self.scale as u8) << 1
    }
}

/// A number in [0, 1) by chance (each call another: std's hasher keys).
fn chance() -> f32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
    (h.finish() >> 40) as f32 / (1u64 << 24) as f32
}
