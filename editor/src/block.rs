//! A block of the ground copied: the cells between four corners of the
//! grid, put elsewhere (a stamp) as it was: its heights, its cliffs with
//! their layers and ramps, its ground textures, its water, what a brush
//! painted of its pathing, each part or not ([`part`]). Turned by quarters
//! and mirrored; the grid has no angles between.
//!
//! A corner has its height, layer, ramp, texture, blight and water; the
//! cell it's the bottom left of has its ground's and cliff's variation, the
//! cliff's texture and the boundary: the block's right and top corners say
//! nothing of those, their cells are outside it.
//!
//! Heights and layers are the map's own, not over what's there: a block of
//! a hill is as high wherever it's put. The corners around are pulled to
//! within two layers of it and its ramps cut in half are none, as the cliff
//! brush does both.

use parser_rs::bin::Rawcode;
use w3e_rs::{Point, Terrain, ramps::Ramps};

use crate::pathing::Manual;

/// What of the ground is copied, a bit each.
pub mod part {
    pub const HEIGHT: u8 = 1;
    /// The layers, the ramps, the cliffs' textures and variations.
    pub const CLIFFS: u8 = 2;
    /// The ground's texture, its variation, the blight.
    pub const TEXTURE: u8 = 4;
    pub const WATER: u8 = 8;
    /// What was painted over the pathing the map makes, and the boundary.
    pub const PATHING: u8 = 16;
    pub const ALL: u8 = 31;
    /// By name, in the bits' order (`editor_do`'s).
    pub const NAMES: [&str; 5] = ["height", "cliffs", "texture", "water", "pathing"];
}

/// The cells between corners of the grid: left, bottom, right, top; which
/// parts of them ([`part`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub cells: [i32; 4],
    pub parts: u8,
}

/// Pathing cells a cell is across.
const FINE: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Its size, in cells.
    pub width: usize,
    pub height: usize,
    pub parts: u8,
    /// `width + 1` by `height + 1`, from the bottom left.
    corners: Vec<Point>,
    /// The bottom left corner of each cell, for what's the cell's.
    cells: Vec<Point>,
    /// The terrain's lists the points' indexes are into.
    ground: Vec<Rawcode>,
    cliffs: Vec<Rawcode>,
    /// The pathing painted: the flags set and cleared, `FINE` cells a cell.
    painted: Vec<(u8, u8)>,
}

/// `items`, `w` wide, turned a quarter counter-clockwise.
fn quarter<T: Copy>(items: &[T], w: usize) -> Vec<T> {
    let h = items.len() / w;
    (0..w).flat_map(|y| (0..h).map(move |x| (x, y))).map(|(x, y)| items[(h - 1 - x) * w + y]).collect()
}

/// `items`, `w` wide, mirrored left to right (`x`), bottom to top (`y`).
fn mirror<T: Copy>(items: &[T], w: usize, (x, y): (bool, bool)) -> Vec<T> {
    let h = items.len() / w;
    let of = |on: bool, i: usize, n: usize| if on { n - 1 - i } else { i };
    (0..h).flat_map(|j| (0..w).map(move |i| (i, j))).map(|(i, j)| items[of(y, j, h) * w + of(x, i, w)]).collect()
}

impl Block {
    /// `area` of `t`, with what was painted of its pathing (`painted`, of
    /// the whole map). The error: nothing of the map is in it.
    pub fn of(t: &Terrain, painted: Option<&Manual>, area: Area) -> Result<Block, String> {
        let (tw, th) = (t.width as usize, t.height as usize);
        let [l, b, r, u] = area.cells;
        let at = |v: i32, most: usize| v.clamp(0, most as i32 - 1) as usize;
        let (l, b, r, u) = (at(l.min(r), tw), at(b.min(u), th), at(l.max(r), tw), at(b.max(u), th));
        if r == l || u == b {
            return Err("No cell of the ground is in the area.".into());
        }
        if area.parts & part::ALL == 0 {
            return Err("Nothing of the ground is to be copied: pick its height, cliffs, texture, water or pathing.".into());
        }
        let rows = |r: usize, u: usize| (b..u).flat_map(|y| t.points[y * tw + l..y * tw + r].iter().copied()).collect::<Vec<_>>();
        let (width, height) = (r - l, u - b);
        let wide = (tw - 1) * FINE;
        let painted = painted
            .filter(|m| m.set.len() == wide * (th - 1) * FINE)
            .map(|m| {
                (b * FINE..u * FINE)
                    .flat_map(|y| (l * FINE..r * FINE).map(move |x| y * wide + x))
                    .map(|i| (m.set[i], m.clear[i]))
                    .collect()
            })
            .unwrap_or_else(|| vec![(0, 0); width * height * FINE * FINE]);
        Ok(Block { width, height, parts: area.parts & part::ALL, corners: rows(r + 1, u + 1), cells: rows(r, u), ground: t.ground.clone(), cliffs: t.cliffs.clone(), painted })
    }

    /// Turned `quarters` counter-clockwise.
    pub fn turned(&self, quarters: i32) -> Block {
        let mut out = self.clone();
        for _ in 0..quarters.rem_euclid(4) {
            out = Block {
                width: out.height,
                height: out.width,
                corners: quarter(&out.corners, out.width + 1),
                cells: quarter(&out.cells, out.width),
                painted: quarter(&out.painted, out.width * FINE),
                ..out
            };
        }
        out
    }

    /// In a mirror (`symmetry::Flip`).
    pub fn mirrored(&self, flip: crate::symmetry::Flip) -> Block {
        Block {
            corners: mirror(&self.corners, self.width + 1, flip),
            cells: mirror(&self.cells, self.width, flip),
            painted: mirror(&self.painted, self.width * FINE, flip),
            ..self.clone()
        }
    }

    /// Its bottom left corner with its middle at `(x, y)` (cells).
    pub fn corner(&self, x: f32, y: f32) -> (i32, i32) {
        ((x - self.width as f32 / 2.0).round() as i32, (y - self.height as f32 / 2.0).round() as i32)
    }

    /// Put on `t` with its bottom left corner at `(x, y)`; what's off the map
    /// left out. The error (nothing changed): all of it is, or the terrain's
    /// list has no room for its textures.
    pub fn lay(&self, t: &mut Terrain, (x, y): (i32, i32)) -> Result<(), String> {
        let (tw, th) = (t.width as i32, t.height as i32);
        if x + self.width as i32 <= 0 || y + self.height as i32 <= 0 || x >= tw - 1 || y >= th - 1 {
            return Err("The ground copied would be off the map.".into());
        }
        let has = |p: u8| self.parts & p != 0;
        let v = t.flags_version();
        let mut ground = t.ground.clone();
        let mut textures = vec![0u16; self.ground.len()];
        if has(part::TEXTURE) {
            for i in self.corners.iter().map(|p| p.texture(v) as usize).collect::<std::collections::BTreeSet<_>>() {
                let Some(id) = self.ground.get(i) else { continue };
                textures[i] = match ground.iter().position(|g| g == id) {
                    Some(n) => n,
                    None if ground.len() < v.textures() => {
                        ground.push(*id);
                        ground.len() - 1
                    }
                    None => return Err(format!("The terrain has {} ground textures, as many as it can: {id} can't be added.", ground.len())),
                } as u16;
            }
        }
        t.ground = ground;
        let broken = has(part::CLIFFS).then(|| self.broken(t, (x, y)));
        // Those of its `w` by `h` items that are on the map: the item, the point.
        let on = |w: usize, h: usize| {
            (0..h as i32).flat_map(move |j| (0..w as i32).map(move |i| (i, j))).filter_map(move |(i, j)| {
                let (px, py) = (x + i, y + j);
                (px >= 0 && py >= 0 && px < tw && py < th).then_some(((j * w as i32 + i) as usize, (px, py)))
            })
        };
        let index = |(px, py): (i32, i32)| (py * tw + px) as usize;
        let mut laid = Vec::new();
        for (i, at) in on(self.width + 1, self.height + 1) {
            let (from, p) = (self.corners[i], &mut t.points[index(at)]);
            if has(part::HEIGHT) {
                p.height = from.height;
            }
            if has(part::CLIFFS) {
                p.set_layer_height(from.layer_height());
                p.set_ramp(v, from.ramp(v));
                laid.push((at.0 as i64, at.1 as i64));
            }
            if has(part::TEXTURE) {
                if let Some(n) = textures.get(from.texture(v) as usize) {
                    p.set_texture(v, *n);
                }
                p.set_blight(v, from.blight(v));
            }
            if has(part::WATER) {
                p.set_has_water(v, from.has_water(v));
                p.set_water_height(from.water_height());
            } else if has(part::CLIFFS) {
                crate::edit::dry_under(p, v);
            }
        }
        for (i, at) in on(self.width, self.height).filter(|(_, (px, py))| *px < tw - 1 && *py < th - 1) {
            let (from, p) = (self.cells[i], &mut t.points[index(at)]);
            if has(part::CLIFFS) {
                p.set_cliff_variation(from.cliff_variation());
                let texture = match self.cliffs.get(from.cliff_texture() as usize) {
                    Some(id) => t.cliffs.iter().position(|c| c == id).map(|n| n as u8),
                    None => Some(from.cliff_texture()),
                };
                if let Some(n) = texture {
                    p.set_cliff_texture(n);
                }
            }
            if has(part::TEXTURE) {
                p.set_ground_variation(from.ground_variation());
            }
            if has(part::PATHING) {
                p.set_boundary(v, from.boundary(v));
            }
        }
        if let Some(before) = broken {
            crate::edit::pull_nearby(t, &laid, None, true);
            // A ramp's half without its other one, a hole: no ramp.
            for _ in 0..8 {
                let mut any = false;
                for (cx, cy) in self.broken(t, (x, y)).into_iter().filter(|c| !before.contains(c)) {
                    for i in [cy * tw + cx, cy * tw + cx + 1, (cy + 1) * tw + cx, (cy + 1) * tw + cx + 1] {
                        any |= t.points[i as usize].ramp(v);
                        t.points[i as usize].set_ramp(v, false);
                    }
                }
                if !any {
                    break;
                }
            }
            crate::edit::clean_cliffs(t);
        }
        Ok(())
    }

    /// The cells in it at `(x, y)` and around with a ramp the game has no model for.
    fn broken(&self, t: &Terrain, (x, y): (i32, i32)) -> std::collections::HashSet<(i32, i32)> {
        const AROUND: i32 = 6;
        let ramps = Ramps::new(t);
        let cells = |from: i32, n: usize, most: u32| (from - AROUND).max(0)..(from + n as i32 + AROUND).min(most as i32 - 1);
        cells(y, self.height, t.height)
            .flat_map(|cy| cells(x, self.width, t.width).map(move |cx| (cx, cy)))
            .filter(|&(cx, cy)| ramps.broken(cx as usize, cy as usize))
            .collect()
    }

    /// Each pathing cell it has at `(x, y)` on a map `wide` by `high` pathing
    /// cells, with the flags painted set and cleared there.
    pub fn painted(&self, (x, y): (i32, i32), wide: usize, high: usize) -> Vec<(usize, u8, u8)> {
        let fine = FINE as i32;
        let w = self.width as i32 * fine;
        self.painted
            .iter()
            .enumerate()
            .filter_map(|(i, &(set, clear))| {
                let (px, py) = (x * fine + i as i32 % w, y * fine + i as i32 / w);
                (px >= 0 && py >= 0 && px < wide as i32 && py < high as i32).then(|| (py as usize * wide + px as usize, set, clear))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "block.test.rs"]
mod tests;
