//! Where a terrain's cliffs and ramps stand, and their meshes, as HiveWE's
//! `terrain.ixx` places them (`update_cliff_meshes`).
//!
//! - **A ramp** (`Doodads\Terrain\<rampModelDir>\<rampModelDir><ABCD>0.mdx`,
//!   `CliffTrans`): over two tiles, up or across, whose corners' ramp
//!   flags and layers make one; each corner a letter (top left, top
//!   right, bottom right, bottom left), `A` plus its layer over the lowest
//!   on a plain corner, `L` less four a layer on a ramp's. Its tiles have
//!   no ground of their own ([`tile::ROMP`]).
//! - **A cliff** (`Doodads\Terrain\<cliffModelDir>\<cliffModelDir><ABCD><n>.mdx`,
//!   `Cliffs`): a cliff tile (its corners' layers differ) that isn't a
//!   ramp's foot or under a ramp; each corner `A` plus its layer over the
//!   lowest; `n` the bottom left corner's cliff variation, or the highest
//!   lower one whose model the game has (which ones it has is read from
//!   its files, not a table).
//!
//! The model's folder is its cliff type's (`TerrainArt\CliffTypes.slk`,
//! by the bottom left corner's cliff texture), and so is its texture
//! (`texDir\texFile`). A cliff stands at its tile, its layer the lowest
//! corner's; the page lifts each vertex by the ground under it.

use std::collections::HashMap;

use w3e_rs::Terrain;
use wc3_server::game::Game;

use crate::terrain::{self, tile};
use crate::tileset::Tileset;

/// A cliff or ramp placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Its model, by its index in [`Cliffs::models`].
    pub model: usize,
    pub x: u32,
    pub y: u32,
    /// Its layer, as the terrain's heights count them (`layer - 2`).
    pub base: f32,
    /// Its texture: an index into the terrain's cliff textures.
    pub texture: u32,
}

/// A terrain's cliffs and ramps.
#[derive(Debug, Clone, Default)]
pub struct Cliffs {
    /// The models used, by path, and their files' bytes.
    pub models: Vec<(String, Vec<u8>)>,
    pub placed: Vec<Placed>,
    /// [`terrain::tile_flags`] with [`tile::ROMP`] under the ramps.
    pub tile_flags: Vec<u8>,
    /// Models the game hasn't, each once.
    pub notes: Vec<String>,
}

impl Cliffs {
    pub fn of(game: &Game, t: &Terrain, tileset: &Tileset) -> Cliffs {
        Self::with(&mut |path: &str| game.read(path).map(|(b, _)| b), t, tileset)
    }

    /// [`of`](Self::of), each model's file through `read` (a cache).
    pub fn with(read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, t: &Terrain, tileset: &Tileset) -> Cliffs {
        let (w, h) = (t.width as usize, t.height as usize);
        let v = t.flags_version();
        let mut tile_flags = terrain::tile_flags(t);
        let mut out = Cliffs::default();
        if w < 2 || h < 2 {
            out.tile_flags = tile_flags;
            return out;
        }
        let at = |x: usize, y: usize| &t.points[y * w + x];
        let layer = |x: usize, y: usize| at(x, y).layer_height() as i32;
        let ramp = |x: usize, y: usize| at(x, y).ramp(v);
        // A corner's cliff type: its texture's, the last when past them.
        let kind = |x: usize, y: usize| -> u32 {
            terrain::cliff_texture_at(t, x, y).min(t.cliffs.len().saturating_sub(1)) as u32
        };
        let dir = |k: u32, column: &str, default: &str| -> String {
            let id = t.cliffs.get(k as usize).map(|c| c.to_string()).unwrap_or_default();
            tileset.cliffs.as_ref().and_then(|s| s.get(&id, column)).unwrap_or(default).to_string()
        };

        let mut files: HashMap<String, Option<usize>> = HashMap::new();
        let mut model = |path: String, out: &mut Cliffs| -> Option<usize> {
            if let Some(found) = files.get(&path.to_ascii_lowercase()) {
                return *found;
            }
            let found = read(&path).map(|bytes| {
                out.models.push((path.clone(), bytes));
                out.models.len() - 1
            });
            files.insert(path.to_ascii_lowercase(), found);
            found
        };
        let mut romp = vec![false; w * h];
        let letter = |x: usize, y: usize, base: i32| -> char {
            let (start, step) = if ramp(x, y) { (b'L' as i32, -4) } else { (b'A' as i32, 1) };
            (start + (layer(x, y) - base) * step) as u8 as char
        };
        let lowest = |quad: [(usize, usize); 4]| quad.iter().map(|&(x, y)| layer(x, y)).min().unwrap();

        // Column by column, as HiveWE goes: a ramp marks the tiles it
        // covers before the next ones are looked at.
        for x in 0..w - 1 {
            for y in 0..h - 1 {
                let (bl, br, tl, tr) = ((x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1));
                let quad = [bl, br, tl, tr];
                let k = kind(x, y);
                let place = |m: usize, out: &mut Cliffs| {
                    out.placed.push(Placed { model: m, x: x as u32, y: y as u32, base: lowest(quad) as f32 - 2.0, texture: k })
                };

                // A ramp up: this tile and the one above.
                if y + 2 < h {
                    let (ttl, ttr) = ((x, y + 2), (x + 1, y + 2));
                    let ae = layer(bl.0, bl.1).min(layer(ttl.0, ttl.1));
                    let cf = layer(br.0, br.1).min(layer(ttr.0, ttr.1));
                    if layer(tl.0, tl.1) == ae
                        && layer(tr.0, tr.1) == cf
                        && ramp(bl.0, bl.1) == ramp(tl.0, tl.1)
                        && ramp(bl.0, bl.1) == ramp(ttl.0, ttl.1)
                        && ramp(br.0, br.1) == ramp(tr.0, tr.1)
                        && ramp(br.0, br.1) == ramp(ttr.0, ttr.1)
                        && ramp(bl.0, bl.1) != ramp(br.0, br.1)
                    {
                        let base = ae.min(cf);
                        let name: String = [ttl, ttr, br, bl].iter().map(|&(cx, cy)| letter(cx, cy, base)).collect();
                        let d = dir(k, "rampModelDir", "CliffTrans");
                        if let Some(m) = model(format!("Doodads\\Terrain\\{d}\\{d}{name}0.mdx"), &mut out) {
                            place(m, &mut out);
                            romp[y * w + x] = true;
                            romp[(y + 1) * w + x] = true;
                            continue;
                        }
                    }
                }
                // A ramp across: this tile and the one to the right.
                if x + 2 < w {
                    let (brr, trr) = ((x + 2, y), (x + 2, y + 1));
                    let ae = layer(bl.0, bl.1).min(layer(brr.0, brr.1));
                    let bf = layer(tl.0, tl.1).min(layer(trr.0, trr.1));
                    if layer(br.0, br.1) == ae
                        && layer(tr.0, tr.1) == bf
                        && ramp(bl.0, bl.1) == ramp(br.0, br.1)
                        && ramp(bl.0, bl.1) == ramp(brr.0, brr.1)
                        && ramp(tl.0, tl.1) == ramp(tr.0, tr.1)
                        && ramp(tl.0, tl.1) == ramp(trr.0, trr.1)
                        && ramp(bl.0, bl.1) != ramp(tl.0, tl.1)
                    {
                        let base = ae.min(bf);
                        let name: String = [tl, trr, brr, bl].iter().map(|&(cx, cy)| letter(cx, cy, base)).collect();
                        let d = dir(k, "rampModelDir", "CliffTrans");
                        if let Some(m) = model(format!("Doodads\\Terrain\\{d}\\{d}{name}0.mdx"), &mut out) {
                            place(m, &mut out);
                            romp[y * w + x] = true;
                            romp[y * w + x + 1] = true;
                            continue;
                        }
                    }
                }

                let flags = tile_flags[y * (w - 1) + x];
                if flags & tile::CLIFF == 0 || romp[y * w + x] || flags & tile::RAMP_ENTRANCE != 0 {
                    continue;
                }
                let base = lowest(quad);
                let name: String = [tl, tr, br, bl].iter().map(|&(cx, cy)| (b'A' + (layer(cx, cy) - base) as u8) as char).collect();
                if name == "AAAA" {
                    continue;
                }
                let d = dir(k, "cliffModelDir", "Cliffs");
                let found = (0..=at(x, y).cliff_variation()).rev().find_map(|n| model(format!("Doodads\\Terrain\\{d}\\{d}{name}{n}.mdx"), &mut out));
                match found {
                    Some(m) => place(m, &mut out),
                    None => {
                        let note = format!("No cliff model Doodads\\Terrain\\{d}\\{d}{name}0.mdx in the game's files or the roots.");
                        if !out.notes.contains(&note) {
                            out.notes.push(note);
                        }
                    }
                }
            }
        }
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                if romp[y * w + x] {
                    tile_flags[y * (w - 1) + x] |= tile::ROMP;
                }
            }
        }
        out.tile_flags = tile_flags;
        out
    }
}

impl Cliffs {
    /// None on the cells `under` special doodads (`crate::specials`), nor
    /// ground.
    pub fn without(&mut self, under: &[bool], width: usize) {
        self.placed.retain(|p| !under.get(p.y as usize * (width - 1) + p.x as usize).copied().unwrap_or(false));
        for (f, u) in self.tile_flags.iter_mut().zip(under) {
            if *u {
                *f |= tile::SPECIAL;
            }
        }
    }
}

/// A model's first geoset as the page draws it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    pub path: String,
    pub positions: Vec<f32>,
    pub uvs: Vec<f32>,
    pub normals: Vec<f32>,
    pub indices: Vec<u16>,
    /// Each one placed: x, y, layer, texture.
    pub instances: Vec<f32>,
    /// Why it has nothing to draw; empty when it has.
    pub error: String,
}

/// `path`'s mesh from its `bytes`, placed nowhere.
fn mesh_of(path: &str, bytes: &[u8]) -> Mesh {
    let mut mesh = Mesh { path: path.to_string(), ..Default::default() };
    match mdx_rs::parse(bytes) {
        Err(e) => mesh.error = format!("{path}: {e}"),
        Ok(m) => match m.geosets().first() {
            None => mesh.error = format!("{path}: no geoset"),
            Some(g) => {
                mesh.positions = g.vertices.iter().flatten().copied().collect();
                mesh.normals = g.normals.iter().flatten().copied().collect();
                mesh.uvs = g.uv_sets.first().map(|s| s.iter().flatten().copied().collect()).unwrap_or_default();
                mesh.indices = g.faces.clone();
                if mesh.uvs.len() / 2 != g.vertices.len() || mesh.normals.len() != mesh.positions.len() {
                    mesh.error = format!("{path}: its normals or texture coordinates don't match its vertices");
                }
            }
        },
    }
    mesh
}

/// The shapes of a piece a variation's picture is looked for in: the
/// walls first, then the corners.
const SHOWN: [&str; 12] = ["BBAA", "AABB", "ABBA", "BAAB", "BAAA", "ABAA", "AABA", "AAAB", "BBAB", "BBBA", "ABBB", "BABB"];

/// A cliff type's 8 variations, a picture each (`size` pixels a side): the
/// first of [`SHOWN`] the game has with that number, else the highest
/// number below it, as the terrain draws it. `dir` is its models' folder,
/// layer `n` of `textures` its texture; empty where nothing is read.
pub fn pictures(read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, dir: &str, textures: &crate::textures::Layers, n: u32, size: u32) -> Vec<crate::textures::Icon> {
    let mut out: Vec<crate::textures::Icon> = Vec::new();
    for v in 0..8 {
        let own = SHOWN.iter().find_map(|name| {
            let path = format!("Doodads\\Terrain\\{dir}\\{dir}{name}{v}.mdx");
            let mesh = mesh_of(&path, &read(&path)?);
            mesh.error.is_empty().then(|| picture(&mesh, low_side(name), textures, n, size))
        });
        let shown = own.or_else(|| out.last().cloned()).unwrap_or_default();
        out.push(shown);
    }
    out
}

/// Which way the piece `name` (its corners' letters: top left, top right,
/// bottom right, bottom left) goes down, a unit vector.
fn low_side(name: &str) -> [f32; 2] {
    let mut to = [0f32; 2];
    for (letter, at) in name.bytes().zip([[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]) {
        (0..2).for_each(|k| to[k] -= (letter - b'A') as f32 * at[k]);
    }
    let long = to[0].hypot(to[1]);
    if long > 0.0 { [to[0] / long, to[1] / long] } else { [0.0, -1.0] }
}

/// `mesh` seen from its low side `low`, 30 degrees down, over the whole of
/// a square of `size` pixels, layer `n` of `textures` on it.
fn picture(mesh: &Mesh, low: [f32; 2], textures: &crate::textures::Layers, n: u32, size: u32) -> crate::textures::Icon {
    /// Samples a pixel, each way.
    const FINE: usize = 3;
    let side = textures.size as usize;
    let bytes = side * side * 4;
    let Some(texture) = textures.rgba.get(n as usize * bytes..(n as usize + 1) * bytes).filter(|_| side > 0) else { return Default::default() };
    let (sin, cos) = 30f32.to_radians().sin_cos();
    // The models lie a quarter turn round; then turned, the low side to the
    // viewer: right, away, up.
    let turned = |p: &[f32]| {
        let (x, y) = (p[1], -p[0]);
        (-x * low[1] + y * low[0], -x * low[0] - y * low[1], p[2])
    };
    // Right, down, away.
    let points: Vec<[f32; 3]> = mesh.positions.chunks_exact(3).map(turned).map(|(x, y, z)| [x, -(z * cos + y * sin), y * cos - z * sin]).collect();
    let bound = |k: usize| points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k]), b.max(p[k])));
    let ((x0, x1), (y0, y1)) = (bound(0), bound(1));
    let extent = (x1 - x0).max(y1 - y0);
    if !(extent > 0.0 && extent.is_finite()) {
        return Default::default();
    }
    let wide = size as usize * FINE;
    let scale = wide as f32 / extent;
    let (left, top) = ((x0 + x1 - extent) / 2.0, (y0 + y1 - extent) / 2.0);
    let points: Vec<[f32; 3]> = points.iter().map(|p| [(p[0] - left) * scale, (p[1] - top) * scale, p[2]]).collect();
    let light: Vec<f32> = mesh.normals.chunks_exact(3).map(turned).map(|(x, y, z)| 0.55 + 0.6 * (x * -0.4 + y * -0.6 + z * 0.7).max(0.0)).collect();
    let mut deep = vec![f32::MAX; wide * wide];
    let mut fine = vec![[0f32; 4]; wide * wide];
    for tri in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let (Some(pa), Some(pb), Some(pc)) = (points.get(a), points.get(b), points.get(c)) else { continue };
        let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let from = |k: usize| pa[k].min(pb[k]).min(pc[k]).max(0.0) as usize;
        let to = |k: usize| (pa[k].max(pb[k]).max(pc[k]).ceil().max(0.0) as usize).min(wide);
        for y in from(1)..to(1) {
            for x in from(0)..to(0) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let wb = ((px - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (py - pa[1])) / area;
                let wc = ((pb[0] - pa[0]) * (py - pa[1]) - (px - pa[0]) * (pb[1] - pa[1])) / area;
                let wa = 1.0 - wb - wc;
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let mix = |f: &dyn Fn(usize) -> f32| wa * f(a) + wb * f(b) + wc * f(c);
                let depth = mix(&|i| points[i][2]);
                let at = y * wide + x;
                if depth >= deep[at] {
                    continue;
                }
                deep[at] = depth;
                let texel = |k: usize| ((mix(&|i| mesh.uvs[i * 2 + k]).rem_euclid(1.0) * side as f32) as usize).min(side - 1);
                let t = (texel(1) * side + texel(0)) * 4;
                let lit = mix(&|i| light[i]);
                fine[at] = [texture[t] as f32 * lit, texture[t + 1] as f32 * lit, texture[t + 2] as f32 * lit, 255.0];
            }
        }
    }
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size as usize {
        for x in 0..size as usize {
            let mut sum = [0f32; 4];
            for s in 0..FINE * FINE {
                let px = fine[(y * FINE + s / FINE) * wide + x * FINE + s % FINE];
                (0..4).for_each(|k| sum[k] += px[k]);
            }
            // The colour of the samples covered, the alpha how many are.
            let covered = (sum[3] / 255.0).max(1.0);
            rgba.extend([sum[0] / covered, sum[1] / covered, sum[2] / covered, sum[3] / (FINE * FINE) as f32].map(|v| v.min(255.0) as u8));
        }
    }
    crate::textures::Icon { width: size, height: size, rgba }
}

/// The meshes of `cliffs`' models, each with where it stands.
pub fn meshes(cliffs: &Cliffs) -> Vec<Mesh> {
    let mut out: Vec<Mesh> = cliffs
        .models
        .iter()
        .map(|(path, bytes)| mesh_of(path, bytes))
        .collect();
    for p in &cliffs.placed {
        out[p.model].instances.extend([p.x as f32, p.y as f32, p.base, p.texture as f32]);
    }
    out
}

#[cfg(test)]
#[path = "cliffs.test.rs"]
mod tests;
