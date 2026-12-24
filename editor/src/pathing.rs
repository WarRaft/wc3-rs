//! The pathing map (`war3map.wpm`) as World Editor makes it every time it
//! saves a map, whatever the map had (worldedit.exe 0x5DE990, each flag of
//! a cell by 0x5DD2A0): four cells a terrain cell, each one's flags from
//! the terrain under it and what stands on it. In this order, each
//! settling it:
//!
//! - blight: the nearest point's, whatever the rest;
//! - a boundary or the map's edge: nothing allowed, no water, 0x80;
//! - water over the nearest point ([`Tileset::deep`] and more is deep): no
//!   building, and no walking when deep; where the tileset's water is
//!   `impassable` (`Water.slk`: Outland's), any is as a cliff;
//! - a cliff (its corners' layers differ; or it has a corner in the middle
//!   of a ramp, and not two, [`Ramps`]): no walking, no building;
//! - the ground texture of the nearest point: `TerrainArt\Terrain.slk`'s
//!   `walkable`, `flyable`, `buildable` (0: forbidden);
//! - no water, unless deep at the nearest point or water over each corner
//!   of the terrain cell; 0x80 on a cliff then.
//!
//! Over it, the pathing textures (`pathTex`, a TGA: red no walking, no
//! water and 0x80, green no flying, blue no building), turned to the
//! nearest quarter of the thing's angle, centred on it: a solid doodad's,
//! added; a walkable destructable's (a bridge) takes the terrain's flags
//! off each of its cells that isn't black, its own not written. Other
//! destructables' pathing isn't in the file: the game lays it when they
//! stand.
//!
//! Special doodads (`war3map.doo`'s second list: a cliff's cave, a
//! waterfall) are left out: World Editor asks their textures only while the
//! map they were put on stays open, and a map opened and saved loses it
//! (0x5E99B0; Blizzard's files are of both kinds). Once one is put or goes
//! all are asked ([`Files::specials_laid`]): in a cell under one its
//! texture's pixel alone says (red walking, water and land, green flying,
//! blue building: 255 forbids), after the edge and the water.
//!
//! What a pathing brush changed is kept over it: [`Manual`], the cells'
//! flags set and cleared against what the map's files make.

use w3e_rs::Terrain;
use w3e_rs::ramps::Ramps;
use wc3_server::game::Game;
use wpm_rs::{BLIGHT, NO_BUILD, NO_FLY, NO_WALK, NO_WATER, Pathing};

use crate::placed::Files;
use crate::tileset::Tileset;
use crate::types::Types;

/// The pathing the map's files make: the terrain `t` 
/// what `files` place on it.
pub fn compute(game: &Game, t: &Terrain, tileset: &Tileset, types: &Types, files: &Files) -> Pathing {
    compute_with(game, t, tileset, types, files, None)
}

/// [`compute`] with ground tile `index`'s pathing `forbids` (the tile
/// pather's) in place of its table's.
pub fn compute_with(game: &Game, t: &Terrain, tileset: &Tileset, types: &Types, files: &Files, tile: Option<(usize, u8)>) -> Pathing {
    let (w, h) = (t.width as usize, t.height as usize);
    let (pw, ph) = ((w.saturating_sub(1)) * 4, (h.saturating_sub(1)) * 4);
    let v = t.flags_version();
    let mut cells = vec![0u8; pw * ph];
    // Each ground texture's flags, by its index in the terrain's list.
    let ground: Vec<u8> = t
        .ground
        .iter()
        .enumerate()
        .map(|(i, g)| {
            if let Some((_, forbids)) = tile.filter(|(n, _)| *n == i) {
                return forbids;
            }
            let id = g.to_string();
            let allowed = |k: &str| tileset.terrain.as_ref().and_then(|s| s.number(&id, k)).is_none_or(|n| n != 0.0);
            (if allowed("walkable") { 0 } else { NO_WALK }) | (if allowed("flyable") { 0 } else { NO_FLY }) | (if allowed("buildable") { 0 } else { NO_BUILD })
        })
        .collect();
    let at = |x: usize, y: usize| &t.points[y.min(h - 1) * w + x.min(w - 1)];
    let ramps = Ramps::new(t);
    // The water's depth over a point in the game's units, none without.
    let impassable = tileset.water.as_ref().is_some_and(|w| w.impassable);
    let level = tileset.water.as_ref().map_or(0.0, |w| w.height) * 128.0;
    let depth = |x: usize, y: usize| {
        let p = at(x, y);
        p.has_water(v).then(|| {
            let ground = (p.height as f32 - 8192.0) / 4.0 + (p.layer_height() as f32 - 2.0) * 128.0 + ramps.raise(x, y);
            (p.water_height() as f32 - 8192.0) / 4.0 + level - ground
        })
    };
    for cy in 0..h.saturating_sub(1) {
        for cx in 0..w - 1 {
            let corners: [(usize, usize); 4] = [(cx, cy), (cx + 1, cy), (cx, cy + 1), (cx + 1, cy + 1)];
            let bl = at(cx, cy);
            let edge = bl.edge() || bl.boundary(v);
            let whole = corners.iter().all(|&(x, y)| depth(x, y).is_some_and(|d| d > 0.0));
            let middles: u32 = corners.iter().map(|&(x, y)| ramps.at(x, y).middle()).sum();
            let cliff = match middles {
                0 => corners.iter().any(|&(x, y)| at(x, y).layer_height() != bl.layer_height()),
                n => n < 2,
            };
            for j in cy * 4..cy * 4 + 4 {
                for i in cx * 4..cx * 4 + 4 {
                    let (nx, ny) = ((i + 2) / 4, (j + 2) / 4);
                    let near = at(nx, ny);
                    let mut f = if near.blight(v) { BLIGHT } else { 0 };
                    let deep = depth(nx, ny).is_some_and(|d| d >= tileset.deep);
                    if edge {
                        f |= NO_BUILD | NO_FLY | NO_WALK | NO_WATER | UNWALKED;
                    } else {
                        let water = depth(nx, ny).is_some_and(|d| d >= 0.0);
                        f |= ground.get(near.texture(v) as usize).copied().unwrap_or(0);
                        if water {
                            f |= NO_BUILD;
                        }
                        if deep {
                            f |= NO_WALK;
                        }
                        if water && impassable {
                            f |= NO_WALK | NO_WATER | UNWALKED;
                        }
                        if cliff {
                            f |= NO_BUILD | NO_WALK;
                        }
                        if !deep && !whole {
                            f |= NO_WATER | if cliff { UNWALKED } else { 0 };
                        }
                    }
                    cells[j * pw + i] = f;
                }
            }
        }
    }
    if files.specials_laid {
        let mut shapes = crate::specials::Shapes::default();
        for s in files.doodads.iter().flat_map(|d| &d.specials) {
            let Some(shape) = shapes.of(game, types, &s.id.to_string()) else { continue };
            for j in 0..shape.h {
                for i in 0..shape.w {
                    let (x, y) = (s.x as usize * 4 + i, s.y as usize * 4 + j);
                    let cell = at(x / 4, y / 4);
                    if x >= pw || y >= ph || cell.edge() || cell.boundary(v) {
                        continue;
                    }
                    let d = depth((x + 2) / 4, (y + 2) / 4);
                    let (water, deep) = (d.is_some_and(|d| d >= 0.0), d.is_some_and(|d| d >= tileset.deep));
                    let c = &mut cells[y * pw + x];
                    *c &= BLIGHT;
                    if water && impassable {
                        *c |= NO_BUILD | NO_WALK | NO_WATER | UNWALKED;
                        continue;
                    }
                    *c |= if water { NO_BUILD } else { 0 } | if deep { NO_WALK } else { 0 };
                    let px = shape.pixel(i, j);
                    *c |= if px[0] == 255 { NO_WALK | NO_WATER | UNWALKED } else { 0 } | if px[1] == 255 { NO_FLY } else { 0 } | if px[2] == 255 { NO_BUILD } else { 0 };
                }
            }
        }
    }
    // What stands on it: what the doodads add, and where a walkable
    // destructable has no terrain under it.
    let mut textures: Textures = Default::default();
    let mut added = vec![0u8; pw * ph];
    let mut facings = Facings::default();
    for d in files.doodads.iter().flat_map(|d| &d.doodads) {
        let p = &d.placement;
        let id = p.id.to_string();
        let doodad = types.has(w3abdhqtu_rs::Kind::Doodad, &id);
        let kind = if doodad { w3abdhqtu_rs::Kind::Doodad } else { w3abdhqtu_rs::Kind::Destructable };
        // Solid doodads (flags 2), any walkable destructable (a bridge's
        // are 4).
        if if doodad { d.flags & 2 == 0 } else { types.number(kind, &id, "walkable").is_none_or(|w| w == 0.0) } {
            continue;
        }
        let key = if !doodad && d.life == 0 { "pathTexDeath" } else { "pathTex" };
        let Some(path) = texture_of(types, kind, &id, key) else { continue };
        let Some((tw, th, rgba)) = read(game, &mut textures, &path) else { continue };
        let rotation = quarter(if doodad { p.angle } else { facings.at(game, types, &id, p.angle) });
        let at = ((p.x - t.offset_x) / 32.0, (p.y - t.offset_y) / 32.0);
        if doodad {
            lay(&mut added, pw, ph, at, rotation, (*tw, *th, rgba), |px| {
                let on = |c: usize, bits: u8| if px[c] != 0 { bits } else { 0 };
                on(0, NO_WALK | NO_WATER | UNWALKED) | on(1, NO_FLY) | on(2, NO_BUILD)
            });
        } else {
            lay(&mut added, pw, ph, at, rotation, (*tw, *th, rgba), |px| if px[..3] == [0, 0, 0] { 0 } else { NO_TERRAIN });
        }
    }
    for (c, a) in cells.iter_mut().zip(added) {
        *c = if a & NO_TERRAIN != 0 { a & !NO_TERRAIN } else { *c | a };
    }
    Pathing { version: wpm_rs::VERSION, width: pw as u32, height: ph as u32, cells }
}

/// 0x80: where nothing walks on land.
const UNWALKED: u8 = 0x80;

/// In what stands on a map ([`compute_with`]): a cell whose terrain isn't
/// asked (a bit no flag of a cell has).
const NO_TERRAIN: u8 = 0x01;

/// The pathing textures read, by their lowercase path.
type Textures = std::collections::HashMap<String, Option<(u32, u32, Vec<u8>)>>;

/// The path of a thing's pathing texture, when it has one.
fn texture_of(types: &Types, kind: w3abdhqtu_rs::Kind, id: &str, key: &str) -> Option<String> {
    types.get(kind, id, key).filter(|p| !p.eq_ignore_ascii_case("none") && !p.is_empty() && *p != "_").map(str::to_string)
}

/// The texture at `path`, read once.
fn read<'a>(game: &Game, textures: &'a mut Textures, path: &str) -> Option<&'a (u32, u32, Vec<u8>)> {
    textures.entry(path.to_ascii_lowercase()).or_insert_with(|| crate::textures::capped(game, path, 1 << 16).ok()).as_ref()
}

/// The nearest quarter turn of a thing's angle (radians), its pathing
/// texture a quarter on.
pub(crate) fn quarter(angle: f32) -> i64 {
    (((angle.to_degrees() + 90.0) / 90.0).round() as i64).rem_euclid(4) * 90
}

/// How a doodad's or destructable's type lets it face (worldedit.exe
/// 0x5395F0). The game holds destructables to it whatever their file says
/// (tried in it), doodads not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Facing {
    /// Its `fixedRot`, radians.
    Fixed(f32),
    /// By quarters: its pathing texture isn't square, or not one colour.
    Quarters,
    Any,
}

impl Facing {
    pub fn of(game: &Game, types: &Types, kind: w3abdhqtu_rs::Kind, id: &str) -> Facing {
        if let Some(fixed) = types.number(kind, id, "fixedRot").filter(|r| *r >= 0.0) {
            return Facing::Fixed(fixed.to_radians());
        }
        let quarters = texture_of(types, kind, id, "pathTex").and_then(|p| crate::textures::capped(game, &p, 1 << 16).ok()).is_some_and(|(w, h, rgba)| {
            let first = rgba.get(..4).unwrap_or(&[]);
            w != h || rgba.chunks(4).any(|px| px != first)
        });
        if quarters { Facing::Quarters } else { Facing::Any }
    }

    /// The facing it takes, `wanted` (radians) asked for.
    pub fn at(self, wanted: f32) -> f32 {
        let quarter = std::f32::consts::FRAC_PI_2;
        match self {
            Facing::Fixed(angle) => angle,
            Facing::Quarters => (((wanted + quarter / 2.0) / quarter).floor().rem_euclid(4.0)) * quarter,
            Facing::Any => wanted,
        }
    }
}

/// The destructables' facings by their types, each asked once.
#[derive(Default)]
pub struct Facings(std::collections::HashMap<String, Facing>);

impl Facings {
    /// The facing the game gives destructable `id`, `angle` in its file.
    pub fn at(&mut self, game: &Game, types: &Types, id: &str, angle: f32) -> f32 {
        if let Some(f) = self.0.get(id) {
            return f.at(angle);
        }
        let f = Facing::of(game, types, w3abdhqtu_rs::Kind::Destructable, id);
        self.0.insert(id.to_string(), f);
        f.at(angle)
    }
}

/// A destructable's pathing texture (rows top to bottom) onto `cells`
/// (rows from the bottom), centred on `at` (cells), turned `rotation`
/// degrees.
fn blit(cells: &mut [u8], pw: usize, ph: usize, at: (f32, f32), rotation: i64, texture: (u32, u32, &Vec<u8>)) {
    lay(cells, pw, ph, at, rotation, texture, |px| {
        let on = |c: usize, bit: u8| if px[c] > 250 { bit } else { 0 };
        on(0, NO_WALK) | on(1, NO_FLY) | on(2, NO_BUILD)
    });
}

/// Each pixel of a pathing texture laid as [`blit`] lays it: `flags` of
/// its RGBA or'd onto its cell.
fn lay(cells: &mut [u8], pw: usize, ph: usize, at: (f32, f32), rotation: i64, texture: (u32, u32, &Vec<u8>), flags: impl Fn(&[u8]) -> u8) {
    covered(pw, ph, at, rotation, texture, |cell, px| cells[cell] |= flags(px));
}

/// Each pixel of a pathing texture laid as [`blit`] lays it: its cell and
/// its RGBA; those off the map left out.
fn covered(pw: usize, ph: usize, at: (f32, f32), rotation: i64, (tw, th, rgba): (u32, u32, &Vec<u8>), mut each: impl FnMut(usize, &[u8])) {
    let (tw, th) = (tw as i64, th as i64);
    let (dw, dh) = if rotation % 180 != 0 { (th, tw) } else { (tw, th) };
    // The first cell, as World Editor's (0x532AB0): an odd side half a cell
    // off a thing on the grid's line goes down.
    let first = |at: f32, d: i64| (at - d as f32 / 2.0 + if d % 2 == 0 { 0.5 } else { 0.0 }).floor() as i64;
    let (x0, y0) = (first(at.0, dw), first(at.1, dh));
    for j in 0..th {
        for i in 0..tw {
            let (x, y) = match rotation {
                90 => (th - 1 - j, i),
                180 => (tw - 1 - i, th - 1 - j),
                270 => (j, tw - 1 - i),
                _ => (i, j),
            };
            let (xx, yy) = (x0 + x, y0 + y);
            if xx < 0 || yy < 0 || xx >= pw as i64 || yy >= ph as i64 {
                continue;
            }
            let px = (((th - 1 - j) * tw + i) * 4) as usize;
            each(yy as usize * pw + xx as usize, &rgba[px..px + 4]);
        }
    }
}

/// How a thing stands on World Editor's grid: any destructable, a doodad
/// with a pathing texture, a building and a start location do. Its middle is
/// on a line of the 64 grid, between two where half its texture's side is
/// odd (worldedit.exe 0x53FED0, 0x5395F0; so are all but a few of the things
/// on Blizzard's 501 maps); a cliff's grid is 128.
#[derive(Debug, Clone, Default)]
pub struct Footprint {
    /// The pathing texture: width, height, RGBA; none: only the grid.
    texture: Option<(u32, u32, Vec<u8>)>,
    rotation: i64,
    pub building: bool,
    /// Of the doodads' category C (Cliff/Terrain).
    cliff: bool,
    /// The ground's flags it can't stand on (0x53F830): a building's
    /// `preventPlace`, and always no flying (the map's edge).
    prevented: u8,
}

impl Footprint {
    /// Type `id` of `kind`'s, turned by `angle` (radians): none for what
    /// stands anywhere. A building's isn't turned: World Editor has them
    /// all at 270 degrees. `dead`: a destructable's `pathTexDeath`.
    pub fn of(game: &Game, types: &Types, kind: w3abdhqtu_rs::Kind, id: &str, angle: f32, dead: bool) -> Option<Footprint> {
        let unit = kind == w3abdhqtu_rs::Kind::Unit;
        let building = unit && types.number(kind, id, "isbldg").is_some_and(|v| v != 0.0);
        if unit && !building {
            return (id == crate::placed::START_LOCATION).then(Footprint::default);
        }
        let texture = texture_of(types, kind, id, if dead { "pathTexDeath" } else { "pathTex" }).and_then(|p| crate::textures::capped(game, &p, 1 << 16).ok());
        if texture.is_none() && !building && kind != w3abdhqtu_rs::Kind::Destructable {
            return None;
        }
        let prevents = |what: &str| types.get(kind, id, "preventPlace").is_some_and(|p| p.split(',').any(|w| w.trim().eq_ignore_ascii_case(what)));
        let prevented = if building { NO_FLY | if prevents("unbuildable") { NO_BUILD } else { 0 } | if prevents("unwalkable") { NO_WALK } else { 0 } } else { 0 };
        // World Editor asks the doodads' table of a destructable's id too:
        // what isn't in it, or has no category, has the id's third letter.
        let cliff = !unit && {
            let category = if kind == w3abdhqtu_rs::Kind::Doodad { types.get(kind, id, "category").and_then(|c| c.bytes().next()).filter(|&c| c != b'_') } else { None };
            category.or(id.as_bytes().get(2).copied()) == Some(b'C')
        };
        Some(Footprint { texture, rotation: if building { 0 } else { quarter(angle) }, building, cliff, prevented })
    }

    /// `(x, y)` (the game's units) put on the grid of terrain `t`.
    pub fn snap(&self, t: &Terrain, x: f32, y: f32) -> (f32, f32) {
        let (w, h) = self.texture.as_ref().map_or((0, 0), |t| (t.0, t.1));
        let (w, h) = if self.rotation % 180 != 0 { (h, w) } else { (w, h) };
        let cells = if self.cliff { 4 } else { 2 };
        let step = 32.0 * cells as f32;
        let on = |v: f32, from: f32, side: u32| {
            let odd = if side / cells % 2 == 1 { 0.5 } else { 0.0 };
            (((v - from) / step + 0.5 - odd).floor() + odd) * step + from
        };
        (on(x, t.offset_x, w), on(y, t.offset_y, h))
    }

    /// Where it goes when turned in its place, from `(x, y)`: on the grid as
    /// it's turned, a step back where one side alone is between the lines,
    /// so that turning it on and on leaves it there (0x5395F0's `swap`).
    pub fn turned(&self, t: &Terrain, x: f32, y: f32) -> (f32, f32) {
        let (sx, sy) = self.snap(t, x, y);
        let (w, h) = self.texture.as_ref().map_or((0, 0), |t| (t.0, t.1));
        let (w, h) = if self.rotation % 180 != 0 { (h, w) } else { (w, h) };
        let cells = if self.cliff { 4 } else { 2 };
        let step = 32.0 * cells as f32;
        match (w / cells % 2 == 1, h / cells % 2 == 1) {
            (true, false) => (sx - step, sy),
            (false, true) => (sx, sy - step),
            _ => (sx, sy),
        }
    }

    /// Whether it has a pathing texture (a building may have none, too).
    pub fn covers(&self) -> bool {
        self.texture.is_some()
    }

    /// The cells it covers at `(x, y)` as a picture: its left and bottom
    /// cell, width, height, 1 where it does; none covering nothing.
    pub fn picture(&self, t: &Terrain, x: f32, y: f32) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
        let w = size(t).0.max(1);
        let cells: Vec<(usize, usize)> = self.cells(t, x, y).into_iter().map(|c| (c % w, c / w)).collect();
        let (l, r) = (cells.iter().map(|c| c.0).min()?, cells.iter().map(|c| c.0).max()?);
        let (b, top) = (cells.iter().map(|c| c.1).min()?, cells.iter().map(|c| c.1).max()?);
        let (pw, ph) = (r - l + 1, top - b + 1);
        let mut out = vec![0; pw * ph];
        for (x, y) in cells {
            out[(y - b) * pw + x - l] = 1;
        }
        Some((l as u32, b as u32, pw as u32, ph as u32, out))
    }

    /// The pathing cells of `t` it covers at `(x, y)`: those of any colour,
    /// as World Editor asks when two meet (0x5337A0).
    fn cells(&self, t: &Terrain, x: f32, y: f32) -> Vec<usize> {
        let mut out = Vec::new();
        if let Some((w, h, rgba)) = &self.texture {
            let (pw, ph) = size(t);
            covered(pw, ph, ((x - t.offset_x) / 32.0, (y - t.offset_y) / 32.0), self.rotation, (*w, *h, rgba), |cell, px| {
                if px[..3] != [0, 0, 0] {
                    out.push(cell);
                }
            });
        }
        out
    }
}

/// The pathing map's size over terrain `t`.
fn size(t: &Terrain) -> (usize, usize) {
    ((t.width as usize).saturating_sub(1) * 4, (t.height as usize).saturating_sub(1) * 4)
}

/// Where a building can stand on a map: its ground, and what the footprints
/// there cover.
#[derive(Debug, Clone)]
pub struct Room {
    ground: Vec<u8>,
    /// By a building ([`BUILDING`]), by a doodad or a destructable
    /// ([`DOODAD`]).
    taken: Vec<u8>,
    /// Where the doodads and destructables with a footprint stand.
    centres: Vec<(f32, f32)>,
}

/// What a cell is taken by ([`Room`], [`Room::footprints`]).
pub const BUILDING: u8 = 0x10;
pub const DOODAD: u8 = 0x20;

/// How what's placed or moved meets what stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Meet {
    /// As in World Editor: nothing with a footprint on another's.
    #[default]
    Blocked,
    /// With Shift held, World Editor's too: a doodad or a destructable on
    /// others of them, only not right on one ([`CLOSE`]).
    Close,
    /// Not asked (the editor's Collisions off): anywhere, a building on
    /// ground its type isn't for too. Still on the grid.
    Ignored,
}

impl Meet {
    pub fn from_byte(b: u8) -> Meet {
        match b {
            1 => Meet::Close,
            2 => Meet::Ignored,
            _ => Meet::Blocked,
        }
    }
}

/// With Shift held World Editor lets a doodad with a footprint onto
/// others, but not this near to one's middle (worldedit.exe 0x534880).
const CLOSE: f32 = 25.6;

impl Room {
    /// The room on `ground` (the terrain's own pathing, nothing on it)
    /// among what `files` place, but for the things `without` (file,
    /// index): those moved.
    pub fn new(game: &Game, t: &Terrain, types: &Types, files: &Files, ground: Vec<u8>, without: &[(u8, u32)]) -> Room {
        use w3abdhqtu_rs::Kind;
        let mut taken = vec![0; ground.len()];
        let mut centres = Vec::new();
        let mut known: std::collections::HashMap<(String, i64, bool), Option<Footprint>> = Default::default();
        let mut take = |kind: Kind, p: &doo_rs::Placement, dead: bool| {
            let id = p.id.to_string();
            let print = known.entry((id.clone(), quarter(p.angle), dead)).or_insert_with(|| Footprint::of(game, types, kind, &id, p.angle, dead));
            if let Some(f) = print {
                mark(&mut taken, &mut centres, t, f, p.x, p.y);
            }
        };
        let without: std::collections::HashSet<_> = without.iter().copied().collect();
        for (i, d) in files.doodads.iter().flat_map(|d| &d.doodads).enumerate() {
            // Solid ones (flags 2).
            if d.flags & 2 != 0 && !without.contains(&(0, i as u32)) {
                let doodad = types.has(Kind::Doodad, &d.placement.id.to_string());
                take(if doodad { Kind::Doodad } else { Kind::Destructable }, &d.placement, !doodad && d.life == 0);
            }
        }
        for (i, u) in files.units.iter().flat_map(|u| &u.units).enumerate() {
            if !without.contains(&(1, i as u32)) {
                take(Kind::Unit, &u.placement, false);
            }
        }
        Room { ground, taken, centres }
    }

    /// Room on `t` with nothing in the way.
    pub fn empty(t: &Terrain) -> Room {
        let (w, h) = size(t);
        Room { ground: vec![0; w * h], taken: vec![0; w * h], centres: Vec::new() }
    }

    /// `f` put at `(x, y)`: what's there is taken.
    pub fn take(&mut self, t: &Terrain, f: &Footprint, x: f32, y: f32) {
        mark(&mut self.taken, &mut self.centres, t, f, x, y);
    }

    /// The cells the footprints cover: [`BUILDING`], [`DOODAD`].
    pub fn footprints(&self) -> &[u8] {
        &self.taken
    }

    /// Why `f` can't stand at `(x, y)`; none when it can. Nothing with a
    /// footprint stands on another's, as in World Editor: but a doodad or a
    /// destructable on one of those with Shift held, when their
    /// middles aren't on each other; `meet` says how it's asked.
    pub fn blocked(&self, t: &Terrain, f: &Footprint, x: f32, y: f32, meet: Meet) -> Option<&'static str> {
        if meet == Meet::Ignored {
            return None;
        }
        let close = meet == Meet::Close;
        let cells = f.cells(t, x, y);
        let on = |bits: u8| cells.iter().any(|&c| self.taken.get(c).is_some_and(|v| v & bits != 0));
        if on(BUILDING) {
            return Some("Can't stand here: a building is in the way (with Collisions off, J, it can).");
        }
        if f.building && on(DOODAD) {
            return Some("The building can't stand here: a doodad or a destructable is in the way (with Collisions off, J, it can).");
        }
        if !f.building && f.texture.is_some() {
            if close && self.centres.iter().any(|c| (c.0 - x).hypot(c.1 - y) < CLOSE) {
                return Some("Can't stand here: another one is right there (with Collisions off, J, it can).");
            }
            if !close && on(DOODAD) {
                return Some("Can't stand here: a doodad or a destructable is in the way (with Shift held, or Collisions off, J, it can).");
            }
        }
        cells.iter().any(|&c| self.ground.get(c).is_some_and(|v| v & f.prevented != 0)).then_some("The building can't stand here: the ground doesn't allow it (with Collisions off, J, it can).")
    }
}

fn mark(taken: &mut [u8], centres: &mut Vec<(f32, f32)>, t: &Terrain, f: &Footprint, x: f32, y: f32) {
    for c in f.cells(t, x, y) {
        if let Some(cell) = taken.get_mut(c) {
            *cell |= if f.building { BUILDING } else { DOODAD };
        }
    }
    if !f.building && f.texture.is_some() {
        centres.push((x, y));
    }
}

/// A walkable destructable's deck in [`destructables`]: a cell of its
/// pathing texture without red, walked on over what's under it.
pub const DECK: u8 = 0x01;

/// The pathing the destructables lay when they stand, as the game does
/// (none of it is in `war3map.wpm`): each solid one's (flags 2) pathing
/// texture (`pathTex`; a dead one's, life 0, `pathTexDeath`), turned to
/// the nearest quarter of its angle; a walkable one's (a bridge) cells
/// without red its [`DECK`].
pub fn destructables(game: &Game, t: &Terrain, types: &Types, files: &Files) -> Vec<u8> {
    let (pw, ph) = ((t.width as usize).saturating_sub(1) * 4, (t.height as usize).saturating_sub(1) * 4);
    let mut cells = vec![0u8; pw * ph];
    let mut textures: Textures = Default::default();
    let mut facings = Facings::default();
    let kind = w3abdhqtu_rs::Kind::Destructable;
    for d in files.doodads.iter().flat_map(|d| &d.doodads) {
        let p = &d.placement;
        let id = p.id.to_string();
        if !types.has(kind, &id) || types.has(w3abdhqtu_rs::Kind::Doodad, &id) || d.flags & 2 == 0 {
            continue;
        }
        let key = if d.life == 0 { "pathTexDeath" } else { "pathTex" };
        let Some(path) = texture_of(types, kind, &id, key) else { continue };
        let Some((tw, th, rgba)) = read(game, &mut textures, &path) else { continue };
        let rotation = quarter(facings.at(game, types, &id, p.angle));
        let at = ((p.x - t.offset_x) / 32.0, (p.y - t.offset_y) / 32.0);
        blit(&mut cells, pw, ph, at, rotation, (*tw, *th, rgba));
        if types.number(kind, &id, "walkable").is_some_and(|w| w != 0.0) && d.life != 0 {
            lay(&mut cells, pw, ph, at, rotation, (*tw, *th, rgba), |px| if px[0] > 250 { 0 } else { DECK });
        }
    }
    cells
}

/// What a pathing brush changed, against what the files make: the flags
/// set and cleared on each cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manual {
    pub set: Vec<u8>,
    pub clear: Vec<u8>,
}

impl Manual {
    /// The difference of `painted` (the pathing as it is) from `made`
    /// (what the files make); none when their sizes differ.
    pub fn of(made: &Pathing, painted: &Pathing) -> Manual {
        if made.cells.len() != painted.cells.len() {
            return Manual::default();
        }
        let set = made.cells.iter().zip(&painted.cells).map(|(m, p)| p & !m).collect();
        let clear = made.cells.iter().zip(&painted.cells).map(|(m, p)| m & !p).collect();
        Manual { set, clear }
    }

    /// `made` with these changes over it.
    pub fn apply(&self, made: &mut Pathing) {
        if self.set.len() != made.cells.len() {
            return;
        }
        for ((c, s), k) in made.cells.iter_mut().zip(&self.set).zip(&self.clear) {
            *c = (*c | s) & !k;
        }
    }
}

#[cfg(test)]
#[path = "pathing.test.rs"]
mod tests;
