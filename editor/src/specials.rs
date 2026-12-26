//! Special doodads (`war3map.doo`'s second list): the doodads of category
//! C (`Doodads.slk`: a cliff's caves, its collapses and slides, ruined
//! floors), pieces of the terrain rather than things on it. As World
//! Editor 1.26a has them (worldedit.exe's CTerrainCliffDoodads.cpp,
//! 0x5E9170-0x5EAE00):
//!
//! - One is a type, a variation and the cell of its bottom left corner.
//!   Its pathing texture is its shape: four pixels a cell, and the alpha at
//!   a corner the layer it needs there (0-10: 0, 120-130: 1, 250 up: 2;
//!   else any), over its lowest.
//! - Put (0x5EA710), it shapes the ground: every corner of it to its layer,
//!   0 being the layer of the corner in its middle, no ramps; those it
//!   covers go. Off the map, or past the highest layer, it isn't put.
//! - It stays as long as the ground has its shape: a corner's layer changed,
//!   it's gone (0x5EA2D0). Nothing else takes it away: it isn't picked.
//! - Under it no ground and no cliff is drawn: its model is, as a cliff's
//!   (each vertex lifted by the ground), in the cliff texture of its bottom
//!   left corner, which the ground around it takes too.

use std::collections::HashMap;
use std::sync::Arc;

use w3abdhqtu_rs::Kind;
use w3e_rs::Terrain;
use wc3_server::game::Game;

use crate::terrain::Draw;
use crate::types::Types;

/// The highest layer of a corner.
const TOP: i32 = 15;

/// Whether doodads of type `id` are special.
pub fn is(types: &Types, id: &str) -> bool {
    types.has(Kind::Doodad, id) && types.get(Kind::Doodad, id, "category").is_some_and(|c| c.eq_ignore_ascii_case("C"))
}

/// A type's shape: its pathing texture, the first row the north.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Shape {
    /// Cells across and up.
    pub fn cells(&self) -> (usize, usize) {
        (self.w / 4, self.h / 4)
    }

    /// The layer corner `(i, j)` (from the bottom left) needs; any: `None`.
    pub fn layer(&self, i: usize, j: usize) -> Option<i32> {
        let at = |n: usize| (n * 4).saturating_sub(1);
        match self.rgba[((self.h - 1 - at(j)) * self.w + at(i)) * 4 + 3] {
            0..=10 => Some(0),
            120..=130 => Some(1),
            250.. => Some(2),
            _ => None,
        }
    }

    /// The pixel over the pathing cell `(i, j)` from the bottom left.
    pub fn pixel(&self, i: usize, j: usize) -> &[u8] {
        let at = ((self.h - 1 - j) * self.w + i) * 4;
        &self.rgba[at..at + 4]
    }

    /// Its corners, from the bottom left one.
    fn corners(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (nx, ny) = self.cells();
        (0..=ny).flat_map(move |j| (0..=nx).map(move |i| (i, j)))
    }

    /// The cell of its bottom left with its middle at `(x, y)` (cells).
    pub fn origin(&self, x: f32, y: f32) -> (i64, i64) {
        let along = |v: f32, n: usize| if n % 2 == 0 { (v + 0.5).floor() as i64 } else { v.floor() as i64 } - (n / 2) as i64;
        let (nx, ny) = self.cells();
        (along(x, nx), along(y, ny))
    }

    /// Whether the ground has its shape at cell `(x, y)`.
    pub fn matches(&self, t: &Terrain, x: u32, y: u32) -> bool {
        let layer = |i: usize, j: usize| t.points.get((y as usize + j) * t.width as usize + x as usize + i).map(|p| p.layer_height() as i32);
        if !self.on_map(t, x as i64, y as i64) {
            return false;
        }
        let mut base = None;
        self.corners().all(|(i, j)| {
            let Some(needs) = self.layer(i, j) else { return true };
            layer(i, j).is_some_and(|l| *base.get_or_insert(l - needs) == l - needs)
        })
    }

    fn on_map(&self, t: &Terrain, x: i64, y: i64) -> bool {
        let (nx, ny) = self.cells();
        x >= 0 && y >= 0 && x + (nx as i64) < t.width as i64 && y + (ny as i64) < t.height as i64
    }

    /// The ground shaped to it at cell `(x, y)`; why not, when it can't be.
    pub fn lay(&self, t: &mut Terrain, x: i64, y: i64) -> Result<(), &'static str> {
        if !self.on_map(t, x, y) {
            return Err("It doesn't fit on the map there.");
        }
        let (w, v) = (t.width as usize, t.flags_version());
        let (x, y) = (x as usize, y as usize);
        let at = |i: usize, j: usize| (y + j) * w + x + i;
        let (nx, ny) = self.cells();
        let base = t.points[at(nx / 2, ny / 2)].layer_height() as i32;
        if self.corners().any(|(i, j)| self.layer(i, j).is_some_and(|l| base + l > TOP)) {
            return Err("The cliff would be too high there.");
        }
        for (i, j) in self.corners() {
            let p = &mut t.points[at(i, j)];
            p.set_ramp(v, false);
            if let Some(l) = self.layer(i, j) {
                p.set_layer_height((base + l) as u8);
            }
        }
        // Those around within two layers of it: a higher step has no cliff
        // (a hole, in the game too).
        let seeds: Vec<(i64, i64)> = self.corners().map(|(i, j)| ((x + i) as i64, (y + j) as i64)).collect();
        let cliff = Some(t.points[at(0, 0)].cliff_texture()).filter(|c| *c != 15);
        crate::edit::pull_nearby(t, &seeds, cliff, true);
        Ok(())
    }
}

/// The shapes read, by their textures' paths.
#[derive(Debug, Clone, Default)]
pub struct Shapes(HashMap<String, Option<Arc<Shape>>>);

impl Shapes {
    /// Type `id`'s; none without a texture of whole cells.
    pub fn of(&mut self, game: &Game, types: &Types, id: &str) -> Option<Arc<Shape>> {
        let path = types.get(Kind::Doodad, id, "pathTex")?;
        if let Some(known) = self.0.get(path) {
            return known.clone();
        }
        let found = crate::textures::capped(game, path, 1 << 16)
            .ok()
            .map(|(w, h, rgba)| Shape { w: w as usize, h: h as usize, rgba })
            .filter(|s| s.w >= 4 && s.h >= 4 && s.w % 4 == 0 && s.h % 4 == 0)
            .map(Arc::new);
        self.0.insert(path.to_string(), found.clone());
        found
    }
}

/// One as it's drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub id: parser_rs::bin::Rawcode,
    pub variation: u32,
    /// Its bottom left cell, and its cells across and up.
    pub cell: [usize; 2],
    pub size: [usize; 2],
    /// Its middle, in cells, and its lowest corner's layer as the terrain's
    /// heights count them (`layer - 2`).
    pub at: [f32; 2],
    pub base: f32,
    /// Its cliff's texture, by path.
    pub texture: Option<String>,
}

/// The cells (`(width - 1) * (height - 1)`) under `specials`, and each as
/// it's drawn; `cliffs`: the paths of the terrain's cliff textures.
pub fn drawn(game: &Game, types: &Types, shapes: &mut Shapes, t: &Terrain, specials: &[doo_rs::Special], cliffs: &[String]) -> (Vec<bool>, Vec<Drawn>) {
    let (w, h) = (t.width as usize, t.height as usize);
    let mut under = vec![false; w.saturating_sub(1) * h.saturating_sub(1)];
    let mut out = Vec::new();
    for s in specials {
        let Some(shape) = shapes.of(game, types, &s.id.to_string()) else { continue };
        let (nx, ny) = shape.cells();
        let (x, y) = (s.x as usize, s.y as usize);
        if !shape.on_map(t, s.x as i64, s.y as i64) {
            continue;
        }
        for j in y..y + ny {
            under[j * (w - 1) + x..j * (w - 1) + x + nx].fill(true);
        }
        let base = shape.corners().map(|(i, j)| t.points[(y + j) * w + x + i].layer_height()).min().unwrap_or(2);
        let k = match t.points[y * w + x].cliff_texture() as usize {
            15 => 0,
            k => k,
        };
        out.push(Drawn {
            id: s.id,
            variation: s.variation,
            cell: [x, y],
            size: [nx, ny],
            at: [x as f32 + nx as f32 / 2.0, y as f32 + ny as f32 / 2.0],
            base: base as f32 - 2.0,
            texture: cliffs.get(k).cloned(),
        });
    }
    (under, out)
}

/// `model` (centred, its side along x the map's y) with each vertex lifted
/// by the ground under it, standing with its middle at `at` (cells).
pub fn lift(model: &mut crate::placed::Model, draw: &Draw, at: [f32; 2]) {
    let (w, h) = (draw.width as usize, draw.height as usize);
    let ground = |x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, w as f32 - 1.001), y.clamp(0.0, h as f32 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |i: usize, j: usize| draw.ground[j * w + i];
        (g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy
    };
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for p in model.geosets.iter_mut().flat_map(|g| g.positions.chunks_exact_mut(3)) {
        p[2] += ground(at[0] + p[1] / 128.0, at[1] - p[0] / 128.0) * 128.0;
        (low, high) = (low.min(p[2]), high.max(p[2]));
    }
    if low <= high {
        (model.min[2], model.max[2]) = (low, high);
    }
}

#[cfg(test)]
#[path = "specials.test.rs"]
mod tests;
