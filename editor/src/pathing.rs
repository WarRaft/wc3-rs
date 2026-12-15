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
//! (0x5E99B0; Blizzard's files are of both kinds).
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
    // What stands on it: what the doodads add, and where a walkable
    // destructable has no terrain under it.
    let mut textures: Textures = Default::default();
    let mut added = vec![0u8; pw * ph];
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
        let rotation = quarter(p.angle);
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
fn quarter(angle: f32) -> i64 {
    (((angle.to_degrees() + 90.0) / 90.0).round() as i64).rem_euclid(4) * 90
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
fn lay(cells: &mut [u8], pw: usize, ph: usize, at: (f32, f32), rotation: i64, (tw, th, rgba): (u32, u32, &Vec<u8>), flags: impl Fn(&[u8]) -> u8) {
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
            cells[yy as usize * pw + xx as usize] |= flags(&rgba[px..px + 4]);
        }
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
        let rotation = quarter(p.angle);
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
