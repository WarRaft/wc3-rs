//! The map's shadows (`war3map.shd`) as World Editor makes them
//! (worldedit.exe 1.26a's "Calculate Shadows and Save Map", 0x5A4280):
//! four cells a terrain cell, each in shadow or not, by the sun of
//! `UI\MiscData.txt` (`[Light]` `Direction`):
//!
//! - **A cell's height** (0x5A37C0) is what stands at its middle: under a
//!   cliff, a ramp's side or a special doodad the top of their mesh, else
//!   the lowest of the ground and its chunk's meshes.
//! - **The terrain's** (0x5A3B20): from each cell away from the sun, cell by
//!   cell along the longer side, all lower than the light over it are in
//!   shadow, till the first that isn't.
//! - **The doodads'** (0x5A3660): those with `shadow` ("Has a Shadow") in
//!   their type, near enough toward the sun, whose mesh as it stands (its
//!   `Stand`'s first frame, its billboards facing the camera a map opens
//!   with) the line from the cell to the sun meets. No
//!   destructables, units or items: they've their own in the game.

use std::collections::HashMap;
use std::sync::Mutex;

use shd_rs::{SHADOW, Shadows};
use w3abdhqtu_rs::Kind;
use w3e_rs::Terrain;
use wc3_server::game::Game;

use crate::cliffs::Cliffs;
use crate::placed::{Files, doodad_scale, facing, model_of, read_model, terrain_at, turn};
use crate::specials::Drawn;
use crate::terrain::{Draw, tile};
use crate::types::Types;

/// Tiles across a chunk of World Editor's terrain, and cells.
const CHUNK: usize = 4;
const CELLS: usize = CHUNK * 4;
/// A cell's side, the game's units.
const CELL: f32 = 32.0;
/// A line's direction and a triangle's plane nearer than this are along
/// each other.
const FLAT: f32 = 2.384_185_8e-7;

/// `a·x + b·y + c·z`. World Editor's numbers are kept as `f32` and worked
/// out by the x87 in 53 bits: a line from a cell's middle often meets two
/// triangles' common edge, where the last bit says which it hits, or
/// neither; so the order of what's done, and what's rounded, is its own.
fn sum3([a, x, b, y, c, z]: [f32; 6]) -> f64 {
    a as f64 * x as f64 + b as f64 * y as f64 + c as f64 * z as f64
}

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `v` one long (0x47B500).
fn unit([x, y, z]: V3) -> V3 {
    let inv = (1.0 / ((sum3([x, x, y, y, z, z]) as f32 as f64).sqrt() as f32) as f64) as f32;
    [x * inv, y * inv, z * inv]
}

/// Three axes and a place, as World Editor keeps a matrix.
type Matrix = [f32; 12];

/// `v` by `m` (0x6D3DC0).
fn by(m: &Matrix, [x, y, z]: V3) -> V3 {
    let to = |k: usize| (sum3([x, m[k], y, m[k + 3], z, m[k + 6]]) + m[k + 9] as f64) as f32;
    [to(0), to(1), to(2)]
}

/// Where the line from `o` along `d` meets the triangle, before `o` too
/// (less than 0): 0x47A940.
fn meets(o: V3, d: V3, [a, b, c]: &[V3; 3]) -> Option<f32> {
    let (e1, e2) = (sub(*b, *a), sub(*c, *a));
    let less = |a: f32, x: f32, b: f32, y: f32| (a as f64 * x as f64 - b as f64 * y as f64) as f32;
    let p = [less(e2[2], d[1], e2[1], d[2]), less(e2[0], d[2], d[0], e2[2]), less(d[0], e2[1], e2[0], d[1])];
    let det = sum3([e1[1], p[1], e1[0], p[0], e1[2], p[2]]) as f32;
    if det.abs() < FLAT {
        return None;
    }
    let inv = 1.0 / det;
    let t = sub(o, *a);
    let q = [less(t[1], e1[2], t[2], e1[1]), less(t[2], e1[0], t[0], e1[2]), less(t[0], e1[1], t[1], e1[0])];
    let u = inv * sum3([t[1], p[1], t[0], p[0], t[2], p[2]]) as f32;
    let v = inv * sum3([d[0], q[0], d[1], q[1], d[2], q[2]]) as f32;
    // Their sum isn't stored: compared in the x87's own precision.
    let one = u as f64 + v as f64;
    (u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 && one <= 1.0).then(|| inv * sum3([e2[1], q[1], e2[0], q[0], e2[2], q[2]]) as f32)
}

/// The first of `triangles` the line meets.
fn nearest(o: V3, d: V3, triangles: &[[V3; 3]]) -> Option<f32> {
    triangles.iter().filter_map(|t| meets(o, d, t)).min_by(f32::total_cmp)
}

/// The sun over the terrain: which way it is, and how far (chunks) a doodad
/// may shade a cell from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    toward: V3,
    chunks: [i64; 2],
}

impl Sun {
    pub fn of(game: &Game) -> Sun {
        let text = game.read("UI\\MiscData.txt").map(|(b, _)| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        Sun::read(&text)
    }

    /// Of `UI\MiscData.txt`'s text (0x5A2EE0).
    fn read(text: &str) -> Sun {
        let bni = bni_rs::parse(text);
        let numbers = |section: &str, key: &str| -> Vec<f32> {
            let item = bni.section(section).and_then(|s| s.items.iter().find(|i| i.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case(key))));
            item.map(|i| i.fields.iter().filter_map(|f| f.text().trim().parse().ok()).collect()).unwrap_or_default()
        };
        let along = match numbers("Light", "Direction")[..] {
            [x, y, z, ..] => [x, y, z],
            _ => [0.3, 0.3, -0.25],
        };
        let toward = unit(along).map(|v| -v);
        let one = |key: &str, default: f32| numbers("Terrain", key).first().copied().unwrap_or(default);
        // The highest a thing's shadow falls from: the terrain's whole
        // height, and three layers.
        let high = one("MaxHeight", 1536.0) - one("MinHeight", -128.0) + 384.0;
        let chunks = [toward[0], toward[1]].map(|v| {
            let reach = high * v / toward[2];
            (reach / (CHUNK as f32 * 128.0)) as i64 + (reach > 0.0) as i64
        });
        Sun { toward, chunks }
    }
}

/// A cliff, a ramp's side or a special doodad: its mesh where the model has
/// it, and where it stands.
struct Piece {
    /// The tile it's put for: its chunk's, that one alone, so the half of a
    /// ramp's side in the next chunk isn't there (World Editor's slip).
    cell: [usize; 2],
    /// Its tiles, the last too.
    from: [usize; 2],
    to: [usize; 2],
    /// The corner it stands at, its lowest layer's height.
    corner: [usize; 2],
    base: f32,
    points: Vec<V3>,
    faces: Vec<u32>,
}

impl Piece {
    /// Its mesh's points where they stand: turned a quarter round, and
    /// lifted by the ground's own height under each (0x57B190, 0x57B380).
    fn triangles(&self, draw: &Draw) -> Vec<[V3; 3]> {
        let (w, h) = (draw.width as usize, draw.height as usize);
        let [ox, oy] = draw.offset;
        let (sin, cos) = ((-90.0 * 0.017_453_292_f32) as f64).sin_cos();
        let (sin, cos) = (sin as f32, cos as f32);
        let at = [self.corner[0] as f32 * 128.0 + ox, self.corner[1] as f32 * 128.0 + oy, self.base];
        let m = [cos, sin, 0.0, -sin, cos, 0.0, 0.0, 0.0, 1.0, at[0], at[1], at[2]];
        let ground = |x: f32, y: f32| -> [f32; 4] {
            let g = |i: usize, j: usize| draw.ground[j.min(h - 1) * w + i.min(w - 1)] * 128.0;
            let (i, j) = (x as usize, y as usize);
            [g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1)]
        };
        let points: Vec<V3> = self
            .points
            .iter()
            .map(|p| {
                let [x, y, z] = by(&m, *p);
                let (cx, cy) = ((x - ox) / 128.0, (y - oy) / 128.0);
                let four = ground(cx, cy);
                let low = four.into_iter().fold(f32::MAX, f32::min);
                let (u, v) = (x - (cx as usize as f32 * 128.0 + ox), y - (cy as usize as f32 * 128.0 + oy));
                let (u, v) = (u / 128.0, v / 128.0);
                let (u, v) = (u as f64, v as f64);
                let over = four.map(|g| g as f64 - low as f64);
                let ground = over[2] * v * (1.0 - u) + over[1] * (1.0 - v) * u + over[0] * (1.0 - v) * (1.0 - u) + low as f64 + u * v * over[3];
                [x, y, (ground + z as f64) as f32]
            })
            .collect();
        self.faces.chunks_exact(3).filter_map(|f| Some([*points.get(f[0] as usize)?, *points.get(f[1] as usize)?, *points.get(f[2] as usize)?])).collect()
    }
}

/// The mesh of a model: its geosets' (a cliff has one).
fn mesh(m: &mdx_rs::Model) -> (Vec<V3>, Vec<u32>) {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for g in m.geosets() {
        faces.extend(g.faces.iter().map(|f| *f as u32 + points.len() as u32));
        points.extend_from_slice(&g.vertices);
    }
    (points, faces)
}

/// A piece where it stands: its tiles, the last too, and its triangles.
type Standing = ([usize; 2], [usize; 2], Vec<[V3; 3]>);

/// The pieces of each chunk (`across` of them in a row), in the order
/// they're put.
fn chunks(pieces: Vec<Piece>, draw: &Draw, across: usize, count: usize) -> Vec<Vec<Standing>> {
    let mut out: Vec<Vec<Standing>> = (0..count).map(|_| Vec::new()).collect();
    for p in pieces {
        out[p.cell[1] / CHUNK * across + p.cell[0] / CHUNK].push((p.from, p.to, p.triangles(draw)));
    }
    out
}

/// What the terrain's shadows are made of.
pub struct Ground<'a> {
    pub terrain: &'a Terrain,
    /// Its heights, its tiles' flags (with [`tile::SPECIAL`]).
    pub draw: &'a Draw,
    pub cliffs: &'a Cliffs,
    pub specials: &'a [Drawn],
}

/// The height of each cell's middle.
fn heights(game: &Game, types: &Types, g: &Ground) -> Vec<f32> {
    let draw = g.draw;
    let (w, h) = (draw.width as usize - 1, draw.height as usize - 1);
    let mut pieces = Vec::new();
    let models: Vec<_> = g.cliffs.models.iter().map(|(_, b)| mdx_rs::parse(b).ok().map(|m| mesh(&m))).collect();
    let ramps = w3e_rs::ramps::Ramps::new(g.terrain);
    for p in &g.cliffs.placed {
        let Some((points, faces)) = &models[p.model] else { continue };
        let cell = [p.cell.0 as usize, p.cell.1 as usize];
        let (mut from, mut to) = (cell, cell);
        // A ramp's side covers the tile it's put for and the one beside.
        if let w3e_rs::ramps::Cell::Model { other, .. } = ramps.cell(cell[0], cell[1]) {
            let beside = [(cell[0] as i64 + other.0) as usize, (cell[1] as i64 + other.1) as usize];
            from = [cell[0].min(beside[0]), cell[1].min(beside[1])];
            to = [cell[0].max(beside[0]), cell[1].max(beside[1])];
        }
        pieces.push(Piece { cell, from, to, corner: [p.x as usize, p.y as usize], base: p.base * 128.0, points: points.clone(), faces: faces.clone() });
    }
    let mut special_of: HashMap<usize, [usize; 2]> = HashMap::new();
    for s in g.specials {
        let paths = model_of(types, s.id, s.variation, false).and_then(|m| m.paths).unwrap_or_default();
        let Some(m) = paths.iter().find_map(|p| read_model(game, p)).and_then(|(_, b)| mdx_rs::parse_file(&b).ok()) else { continue };
        let (from, to) = (s.cell, [s.cell[0] + s.size[0] - 1, s.cell[1] + s.size[1] - 1]);
        for y in from[1]..=to[1] {
            for x in from[0]..=to[0] {
                special_of.insert(y * w + x, from);
            }
        }
        let (mut points, faces) = mesh(&m);
        for p in &mut points {
            p[0] -= s.size[1] as f32 * 64.0;
            p[1] += s.size[0] as f32 * 64.0;
        }
        pieces.push(Piece { cell: from, from, to, corner: from, base: s.base * 128.0, points, faces });
    }
    let across = w.div_ceil(CHUNK);
    let chunks = chunks(pieces, draw, across, across * h.div_ceil(CHUNK));
    let [ox, oy] = draw.offset;
    let corner = |x: usize, y: usize| [x as f32 * 128.0 + ox, y as f32 * 128.0 + oy, draw.heights[y * (w + 1) + x] * 128.0];
    let mut out = vec![0f32; w * h * 16];
    in_parallel(&mut out, w * 4, |j, row| {
        for (i, z) in row.iter_mut().enumerate() {
            let (tx, ty) = (i / 4, j / 4);
            let [x, y] = middle(draw, i, j);
            let of_chunk = |[x, y]: [usize; 2]| &chunks[y / CHUNK * across + x / CHUNK];
            let height = if tile::has_ground(draw.tile_flags[ty * w + tx]) {
                const FROM: f32 = -1280.0;
                let (o, up) = ([x, y, FROM], [0.0, 0.0, 1.0]);
                let [a, b, c, d] = [corner(tx, ty), corner(tx + 1, ty), corner(tx, ty + 1), corner(tx + 1, ty + 1)];
                let ground = nearest(o, up, &[[a, b, c], [c, b, d]]);
                let meshes = of_chunk([tx, ty]).iter().filter_map(|(_, _, t)| nearest(o, up, t));
                ground.into_iter().chain(meshes).min_by(f32::total_cmp).map_or(0.0, |t| FROM as f64 + t as f64)
            } else {
                const FROM: f32 = 2560.0;
                let cell = special_of.get(&(ty * w + tx)).copied().unwrap_or([tx, ty]);
                let piece = of_chunk(cell).iter().find(|(from, to, _)| (0..2).all(|k| (from[k]..=to[k]).contains(&cell[k])));
                piece.map_or(0.0, |(.., t)| match nearest([x, y, FROM], [0.0, 0.0, -1.0], t) {
                    Some(t) => FROM as f64 - t as f64,
                    // Not on it: the nearest corner's.
                    None => corner((i + 2) / 4, (j + 2) / 4)[2] as f64,
                })
            };
            *z = (height + 0.100_000_001_490_116_12) as f32;
        }
    });
    out
}

/// The middle of cell `(i, j)`.
fn middle(draw: &Draw, i: usize, j: usize) -> [f32; 2] {
    [(i as f32 + 0.5) * CELL + draw.offset[0], (j as f32 + 0.5) * CELL + draw.offset[1]]
}

/// `f` for each row (`width` long) of `cells`, by all the processors.
fn in_parallel<T: Send>(cells: &mut [T], width: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if width == 0 {
        return;
    }
    let rows = Mutex::new(cells.chunks_mut(width).enumerate());
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                loop {
                    let next = rows.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some((j, row)) = next else { return };
                    f(j, row);
                }
            });
        }
    });
}

/// The terrain's shadows on itself, into `cells`.
fn terrain_shadows(sun: &Sun, heights: &[f32], (w, h): (usize, usize), cells: &mut [u8]) {
    let (dx, dy) = (-sun.toward[0], -sun.toward[1]);
    let ratio = dy / dx;
    // The longer side: along x, or y.
    let by_y = ratio >= 1.0 || ratio <= -1.0;
    let main = if by_y { dy } else { dx };
    let sign: i64 = if main > 0.0 { 1 } else { -1 };
    let slope = if by_y { 1.0 / ratio } else { ratio } * sign as f32;
    let fall = -sun.toward[2] / main * CELL;
    for j in 0..h {
        for i in 0..w {
            let mut z = heights[j * w + i] + fall;
            let (mut long, mut short) = if by_y { (j as i64, i as f32 + slope) } else { (i as i64, j as f32 + slope) };
            loop {
                long += sign;
                let (x, y) = if by_y { (short as i64, long) } else { (long, short as i64) };
                if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                    break;
                }
                let at = y as usize * w + x as usize;
                if z <= heights[at] {
                    break;
                }
                cells[at] = SHADOW;
                short += slope;
                z += fall;
            }
        }
    }
}

/// World Editor's camera as a map opens (its angle of attack 304, its
/// rotation 90), what a billboard faces: the one Blizzard's maps were saved
/// with.
const TOWARD: V3 = [0.0, -0.559_192_9, 0.829_037_6];
const RIGHT: V3 = [1.0, 0.0, 0.0];
const UP: V3 = [0.0, 0.829_037_6, 0.559_192_9];

/// A triangle that faces the camera: how (`anim::billboard`), about what
/// point, and its corners from it.
struct Facing {
    kind: usize,
    about: V3,
    corners: [V3; 3],
}

/// A doodad's model as it stands: its triangles, and the ball about it.
struct Model {
    triangles: Vec<[V3; 3]>,
    /// Those that face the camera.
    facing: Vec<Facing>,
    middle: V3,
    radius: f32,
}

impl Model {
    fn of(m: &mdx_rs::Model) -> Model {
        use mdx_rs::view::anim::{Rate, Skeleton, Timeline, billboard};
        let tl = Timeline::of_rate(m, Rate::At(0));
        let sk = Skeleton::of(m);
        let world = sk.world(m, &tl, 0);
        let pivots = m.pivots();
        let moved = |by: &[f32; 16], p: V3| [0, 1, 2].map(|k| by[k] * p[0] + by[4 + k] * p[1] + by[8 + k] * p[2] + by[12 + k]);
        // The billboard a node is, or is under: how it turns, about where.
        let anchor = |id: u32| {
            let mut at = sk.node(id);
            for _ in 0..64 {
                let n = at?;
                let kind = billboard(n.flags) as usize;
                if kind != 0 {
                    let pivot = pivots.get(n.object_id as usize).copied().unwrap_or_default();
                    return Some((kind, world.get(&n.object_id).map_or(pivot, |by| moved(by, pivot))));
                }
                at = n.parent().and_then(|p| sk.node(p));
            }
            None
        };
        let (mut triangles, mut facing) = (Vec::new(), Vec::new());
        for (n, g) in m.geosets().iter().enumerate() {
            let alpha = m.geoset_animations().iter().find(|a| a.geoset_id as usize == n).map_or(1.0, |a| a.alpha_at(tl.start, tl.start, tl.end));
            // Not seen, or not to be picked (4).
            if (alpha.clamp(0.0, 1.0) * 255.0) as u8 == 0 || g.selection_flags & 4 != 0 {
                continue;
            }
            let mut groups = Vec::new();
            let mut rest = &g.matrix_indices[..];
            for n in &g.matrix_groups {
                let (own, after) = rest.split_at((*n as usize).min(rest.len()));
                groups.push(own);
                rest = after;
            }
            let bones = |i: usize| g.vertex_groups.get(i).and_then(|k| groups.get(*k as usize)).copied().unwrap_or_default();
            let points: Vec<V3> = g
                .vertices
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let by: Vec<V3> = bones(i).iter().filter_map(|b| Some(moved(world.get(b)?, *p))).collect();
                    if by.is_empty() { *p } else { [0, 1, 2].map(|k| by.iter().map(|p| p[k]).sum::<f32>() / by.len() as f32) }
                })
                .collect();
            for f in g.faces.chunks_exact(3) {
                let at = |k: usize| points.get(f[k] as usize).copied();
                let (Some(a), Some(b), Some(c)) = (at(0), at(1), at(2)) else { continue };
                match bones(f[0] as usize).first().and_then(|b| anchor(*b)) {
                    Some((kind, about)) => facing.push(Facing { kind, about, corners: [a, b, c].map(|v| sub(v, about)) }),
                    None => triangles.push([a, b, c]),
                }
            }
        }
        // The ball about it (0x710D50, 0x705C70): one that moves, of two
        // animations at least, has its animation's; else the model's own, or
        // the first animation's when it has none.
        let moves = m.bones().iter().map(|b| &b.node).chain(m.helpers()).any(|n| !n.tracks.is_empty() || n.flags & 0x7F != 0);
        let fades = m.geoset_animations().iter().any(|a| a.alpha_track().is_some());
        let all = m.sequences();
        let extent = if all.len() > 1 && (moves || fades) {
            all.iter().find(|s| (s.start, s.end) == (tl.start, tl.end)).map(|s| s.extent.clone())
        } else {
            m.info().map(|i| i.extent.clone()).filter(|e| e.radius.abs() >= FLAT || all.is_empty()).or_else(|| all.first().map(|s| s.extent.clone()))
        };
        let (middle, radius) = extent.map_or(([0.0; 3], 0.0), |e| ([0, 1, 2].map(|k| (e.min[k] + e.max[k]) * 0.5), e.radius));
        Model { triangles, facing, middle, radius }
    }
}

/// How World Editor turns a doodad: about z, then y, then x (0x52F520). One
/// with a `maxPitch` or a `maxRoll` lies on the plane of three points of the
/// ground `visRadius` from it, behind it and ahead to its right and left. Its
/// limits are taken as radians (0x4BDE30), so the tables' 10 "degrees" limit
/// nothing; a value below 0 is a fixed turn, as in the game.
fn lean(draw: &Draw, [x, y]: [f32; 2], angle: f32, max_pitch: f32, max_roll: f32, radius: f32) -> [f32; 3] {
    if max_pitch.abs() < FLAT && max_roll.abs() < FLAT {
        return [angle, 0.0, 0.0];
    }
    let radius = if radius.abs() < FLAT { 50.0 } else { radius };
    let at = |angle: f32, by: f32| {
        let (sin, cos) = angle.sin_cos();
        let (x, y) = (x + cos * by, y + sin * by);
        [x, y, terrain_at(draw, (x - draw.offset[0]) / 128.0, (y - draw.offset[1]) / 128.0) * 128.0]
    };
    let quarter = std::f32::consts::FRAC_PI_4;
    let (behind, right, left) = (at(angle, -radius), at(angle - quarter, radius), at(angle + quarter, radius));
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let up = unit(cross(sub(right, behind), sub(left, behind)));
    let (sin, cos) = angle.sin_cos();
    let side = unit(cross(up, [cos, sin, 0.0]));
    let ahead = cross(side, up);
    let within = |v: f32, max: f32| {
        if v < -max {
            -max
        } else if v > max {
            max
        } else {
            v
        }
    };
    [ahead[1].atan2(ahead[0]), within((-ahead[2]).clamp(-1.0, 1.0).asin(), max_pitch), within(side[2].atan2(up[2]), max_roll)]
}

/// A doodad with a shadow, where it stands.
struct Caster {
    at: [f32; 2],
    triangles: Vec<[V3; 3]>,
    middle: V3,
    radius: f32,
}

/// The doodads that cast shadows.
fn casters(game: &Game, types: &Types, files: &Files, draw: &Draw, billboards: bool) -> Vec<Caster> {
    let mut models: HashMap<String, Option<Model>> = HashMap::new();
    let mut out = Vec::new();
    for d in files.doodads.iter().flat_map(|d| &d.doodads) {
        let p = &d.placement;
        let id = p.id.to_string();
        if !types.has(Kind::Doodad, &id) || types.number(Kind::Doodad, &id, "shadow").is_none_or(|v| v == 0.0) {
            continue;
        }
        let Some(paths) = model_of(types, p.id, p.variation, false).and_then(|m| m.paths) else { continue };
        let model = models.entry(paths[0].to_ascii_lowercase()).or_insert_with(|| {
            let (_, bytes) = paths.iter().find_map(|p| read_model(game, p))?;
            mdx_rs::parse_file(&bytes).ok().map(|m| Model::of(&m))
        });
        let Some(model) = model else { continue };
        let scale = doodad_scale(types, &id, p.scale);
        let number = |field: &str| types.number(Kind::Doodad, &id, field).unwrap_or(0.0);
        let [about_z, about_y, about_x] = lean(draw, [p.x, p.y], p.angle, number("maxPitch"), number("maxRoll"), number("visRadius"));
        let t = turn(about_z, about_y, about_x);
        // Its height as the file has it: World Editor doesn't put it on the
        // ground.
        let m: Matrix = std::array::from_fn(|n| if n < 9 { t[n % 3][n / 3] * scale[n % 3] } else { [p.x, p.y, p.z][n - 9] });
        let mut triangles: Vec<_> = model.triangles.iter().map(|t| t.map(|v| by(&m, v))).collect();
        if billboards && !model.facing.is_empty() {
            // The camera in the thing's own space.
            let local = |v: V3| [0, 1, 2].map(|c| (0..3).map(|r| t[r][c] * v[r]).sum::<f32>());
            let turned: Vec<_> = (0..5).map(|k| facing(k, local(TOWARD), local(RIGHT), local(UP))).collect();
            triangles.extend(model.facing.iter().map(|f| {
                let axes = turned[f.kind];
                f.corners.map(|v| by(&m, [0, 1, 2].map(|k| f.about[k] + axes[0][k] * v[0] + axes[1][k] * v[1] + axes[2][k] * v[2])))
            }));
        }
        out.push(Caster {
            at: [p.x, p.y],
            triangles,
            middle: by(&m, model.middle),
            radius: model.radius * scale[0].max(scale[1]).max(scale[2]),
        });
    }
    out
}

impl Caster {
    /// Is it between `o` and the sun (0x5347C0)?
    fn shades(&self, o: V3, toward: V3) -> bool {
        const FAR: f32 = 1_280_000.0;
        let along = sub([0, 1, 2].map(|k| o[k] + toward[k] * FAR), o);
        // The ball first: how far the line passes from its middle.
        let to = sub(self.middle, o);
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let t = dot(along, to);
        let off = if t < 0.0 {
            to
        } else {
            let t = (t / dot(along, along)).min(1.0);
            [0, 1, 2].map(|k| to[k] - t * along[k])
        };
        if dot(off, off) > self.radius * self.radius {
            return false;
        }
        // The first it meets, one behind the cell too: World Editor's.
        nearest(o, unit(along), &self.triangles).is_some_and(|t| t > 0.0)
    }
}

/// The map's shadows, made anew: those of its terrain and of its doodads
/// (`files`).
pub fn compute(game: &Game, types: &Types, ground: &Ground, files: &Files, billboards: bool) -> Shadows {
    let (w, h) = shd_rs::size_for_terrain(ground.terrain.width, ground.terrain.height);
    let mut cells = vec![0u8; w as usize * h as usize];
    if cells.is_empty() {
        return Shadows { width: w, height: h, cells };
    }
    let sun = Sun::of(game);
    let heights = heights(game, types, ground);
    let size = [w as usize, h as usize];
    terrain_shadows(&sun, &heights, (size[0], size[1]), &mut cells);
    let casters = casters(game, types, files, ground.draw, billboards);
    // The chunks a doodad is looked for in, and a tile about them: from the
    // cell's own as far as the sun reaches.
    let side = CHUNK as f32 * 128.0;
    let span = |own: i64, to: i64, k: usize| {
        let last = size[k].div_ceil(CELLS) as i64 - 1;
        let (from, to) = (own.min(to).clamp(0, last), own.max(to).clamp(0, last));
        [from as f32 * side - 128.0 + ground.draw.offset[k], (to + 1) as f32 * side + 128.0 + ground.draw.offset[k]]
    };
    in_parallel(&mut cells, size[0], |j, row| {
        let cy = (j / CELLS) as i64;
        for (cx, chunk) in row.chunks_mut(CELLS).enumerate() {
            // Up the map from the chunk's number *across* it, World Editor's
            // slip (0x5A3698): away from the diagonal some are missed.
            let reach = [span(cx as i64, cx as i64 + sun.chunks[0], 0), span(cy, cx as i64 + sun.chunks[1], 1)];
            let near: Vec<&Caster> = casters.iter().filter(|c| (0..2).all(|k| (reach[k][0]..=reach[k][1]).contains(&c.at[k]))).collect();
            for (i, cell) in chunk.iter_mut().enumerate().filter(|(_, c)| **c == 0) {
                let i = cx * CELLS + i;
                let [x, y] = middle(ground.draw, i, j);
                let o = [x, y, heights[j * size[0] + i]];
                if near.iter().any(|c| c.shades(o, sun.toward)) {
                    *cell = SHADOW;
                }
            }
        }
    });
    Shadows { width: w, height: h, cells }
}

#[cfg(test)]
#[path = "shadows.test.rs"]
mod tests;
