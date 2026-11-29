//! A model's animation, worked out here once and sent as it is: the
//! matrices of its bones at every frame of its `Stand` (20 a second, 120
//! at most), and each vertex's bones and weights, for the page to move
//! the vertices with on the GPU and do nothing else a frame (HiveWE's
//! `skeleton.ixx`, the game's way):
//!
//! - a node's matrix: moved by its translation, turned and scaled about
//!   its pivot (`PIVT`), under its parent's;
//! - a track's value at a frame: between the keys about it in the
//!   sequence (or its global sequence's loop), as the game interpolates
//!   (none, linear, Hermite, Bezier; quaternions between, normalized),
//!   with the game's own way past the last key; none in it, the default;
//! - a vertex: its matrix group's bones (`MTGC`, `MATS`), four at most,
//!   each the same weight.
//!
//! Billboarded nodes face the camera in the game: not here yet.

use std::collections::HashMap;

use mdx_rs::{Key, Model, Node, Track};

/// Frames a second the animation is sampled at, and the most frames.
pub const FPS: f32 = 20.0;
pub const MAX_FRAMES: usize = 120;

/// A model's bones at each frame: `frames` of `bones` matrices, each
/// three rows of four (`x' = row0 · (x, y, z, 1)` ...).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Baked {
    pub bones: u32,
    /// The model's geosets: each a texel a frame after the bones (its
    /// colour and alpha, `geoset_colors`).
    pub geosets: u32,
    /// The model's texture animations: each two texels a frame after the
    /// geosets' (`texture_transforms`).
    pub texanims: u32,
    pub frames: u32,
    pub fps: f32,
    pub matrices: Vec<f32>,
}

/// A value tracks key, in a way interpolation can use.
pub trait Lerp: Copy {
    fn lerp(a: Self, b: Self, t: f32) -> Self;
    fn hermite(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self;
    fn bezier(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        a + (b - a) * t
    }
    fn hermite(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self {
        <[f32; 3]>::hermite([a; 3], [out; 3], [inn; 3], [b; 3], t)[0]
    }
    fn bezier(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self {
        <[f32; 3]>::bezier([a; 3], [out; 3], [inn; 3], [b; 3], t)[0]
    }
}

/// A track's value at `frame` of the sequence `start..=end`.
#[allow(clippy::too_many_arguments)]
pub fn value_at<T: Lerp + mdx_rs::Value>(track: Option<&Track<T>>, default: T, frame: u32, start: u32, end: u32, since: u32, globals: &[u32]) -> T {
    value(track, default, frame, start, end, since, globals)
}

/// A colour at a frame as red, green, blue: a static colour is red, green,
/// blue in the file, a track's keys blue, green, red (as the game reads
/// them: Waric's `MDLX_GetAnimatedColor`).
pub fn color_at(track: Option<&Track<[f32; 3]>>, rgb: [f32; 3], frame: u32, start: u32, end: u32, since: u32, globals: &[u32]) -> [f32; 3] {
    let flip = |c: [f32; 3]| [c[2], c[1], c[0]];
    flip(value(track, flip(rgb), frame, start, end, since, globals))
}

fn value_f32(track: Option<&Track<f32>>, default: f32, frame: u32, start: u32, end: u32, since: u32, globals: &[u32]) -> f32 {
    value(track, default, frame, start, end, since, globals)
}

impl Lerp for [f32; 3] {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
    }
    fn hermite(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self {
        let t2 = t * t;
        let f1 = t2 * (2.0 * t - 3.0) + 1.0;
        let f2 = t2 * (t - 2.0) + t;
        let f3 = t2 * (t - 1.0);
        let f4 = t2 * (3.0 - 2.0 * t);
        [0, 1, 2].map(|k| a[k] * f1 + out[k] * f2 + inn[k] * f3 + b[k] * f4)
    }
    fn bezier(a: Self, out: Self, inn: Self, b: Self, t: f32) -> Self {
        let it = 1.0 - t;
        let (f1, f2, f3, f4) = (it * it * it, 3.0 * t * it * it, 3.0 * t * t * it, t * t * t);
        [0, 1, 2].map(|k| a[k] * f1 + out[k] * f2 + inn[k] * f3 + b[k] * f4)
    }
}

impl Lerp for [f32; 4] {
    fn lerp(a: Self, b: Self, t: f32) -> Self {
        // The shorter way round, normalized.
        let dot: f32 = (0..4).map(|k| a[k] * b[k]).sum();
        let b = if dot < 0.0 { b.map(|v| -v) } else { b };
        let q = [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * t);
        let len = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        q.map(|v| v / len)
    }
    fn hermite(a: Self, _: Self, _: Self, b: Self, t: f32) -> Self {
        Self::lerp(a, b, t)
    }
    fn bezier(a: Self, _: Self, _: Self, b: Self, t: f32) -> Self {
        Self::lerp(a, b, t)
    }
}

/// `track`'s value at `frame` of the sequence `start..=end` (a global
/// sequence's track at `since` the sequence started, its own loop).
fn value<T: Lerp + mdx_rs::Value>(track: Option<&Track<T>>, default: T, frame: u32, start: u32, end: u32, since: u32, globals: &[u32]) -> T {
    let Some(track) = track else { return default };
    let (now, start, end) = match usize::try_from(track.global_sequence).ok().and_then(|g| globals.get(g)) {
        Some(&len) if len > 0 => ((since % len) as i64, 0i64, len as i64),
        // A global sequence of no length: the track doesn't move, its
        // first key (the day and night models' sun's turn is one).
        Some(_) => return track.keys.first().map_or(default, |k| k.value),
        None => (frame as i64, start as i64, end as i64),
    };
    let keys: Vec<&Key<T>> = track.keys.iter().filter(|k| (start..=end).contains(&(k.frame as i64))).collect();
    match keys.len() {
        0 => return default,
        1 => return keys[0].value,
        _ => {}
    }
    // The key at or before now, and the one after (past the last, the
    // first: the loop round).
    let left = keys.iter().rposition(|k| k.frame as i64 <= now).unwrap_or(keys.len() - 1);
    let right = if left + 1 < keys.len() && keys[0].frame as i64 <= now { left + 1 } else { 0 };
    let (l, r) = (keys[left], keys[right]);
    // The game's (and World Editor's) way of the time between them.
    let mut floor = l.frame as i64;
    let mut between = r.frame as i64 - floor;
    if between < 0 {
        between += end - start;
        if now < floor {
            floor = r.frame as i64;
        }
    }
    let t = if between == 0 { 0.0 } else { ((now - floor) as f32 / between as f32).clamp(0.0, 1.0) };
    let tan = |k: &Key<T>, out: bool| k.tangents.map_or(k.value, |(i, o)| if out { o } else { i });
    match track.interpolation {
        0 => l.value,
        1 => T::lerp(l.value, r.value, t),
        2 => T::hermite(l.value, tan(l, true), tan(r, false), r.value, t),
        _ => T::bezier(l.value, tan(l, true), tan(r, false), r.value, t),
    }
}

/// A 4 by 4 matrix, column by column.
pub type Mat = [f32; 16];

pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

/// Moved by `v`, turned by `q` and scaled by `s` about `pivot`.
fn local(q: [f32; 4], v: [f32; 3], s: [f32; 3], pivot: [f32; 3]) -> Mat {
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz, yy, yz, zz) = (x * x2, x * y2, x * z2, y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    let r = [
        [(1.0 - (yy + zz)) * s[0], (xy + wz) * s[0], (xz - wy) * s[0]],
        [(xy - wz) * s[1], (1.0 - (xx + zz)) * s[1], (yz + wx) * s[1]],
        [(xz + wy) * s[2], (yz - wx) * s[2], (1.0 - (xx + yy)) * s[2]],
    ];
    let mut m = [0.0; 16];
    for c in 0..3 {
        m[c * 4..c * 4 + 3].copy_from_slice(&r[c]);
    }
    // Translation: v + pivot - R·S·pivot.
    for k in 0..3 {
        m[12 + k] = v[k] + pivot[k] - (r[0][k] * pivot[0] + r[1][k] * pivot[1] + r[2][k] * pivot[2]);
    }
    m[15] = 1.0;
    m
}

/// The model's skeleton: its nodes (bones and helpers), parents first,
/// and the slot each node bound to a vertex has among the bones baked.
pub struct Skeleton<'a> {
    nodes: Vec<&'a Node>,
    pub slots: HashMap<u32, usize>,
}

impl<'a> Skeleton<'a> {
    pub fn of(m: &'a Model) -> Skeleton<'a> {
        let all: HashMap<u32, &Node> =
            m.bones().iter().map(|b| &b.node).chain(m.helpers()).chain(m.emitters2().iter().map(|e| &e.node)).chain(m.lights().iter().map(|l| &l.node)).chain(m.ribbons().iter().map(|r| &r.node)).map(|n| (n.object_id, n)).collect();
        // Parents first.
        let mut order: Vec<&Node> = Vec::new();
        let mut placed = std::collections::HashSet::new();
        fn visit<'b>(id: u32, all: &HashMap<u32, &'b Node>, placed: &mut std::collections::HashSet<u32>, order: &mut Vec<&'b Node>, depth: u32) {
            if placed.contains(&id) || depth > 64 {
                return;
            }
            let Some(n) = all.get(&id) else { return };
            if let Some(p) = n.parent() {
                visit(p, all, placed, order, depth + 1);
            }
            if placed.insert(id) {
                order.push(n);
            }
        }
        let mut ids: Vec<u32> = all.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            visit(id, &all, &mut placed, &mut order, 0);
        }
        let mut slots = HashMap::new();
        let version = m.version();
        for g in m.geosets() {
            // The bones a vertex has: its matrix group's, or (Reforged's)
            // its skin's, each with some weight.
            let skin: Vec<u32> = g.skin_of(version).into_iter().flatten().flat_map(|e| (0..4).filter(move |k| e[4 + k] > 0).map(move |k| e[k] as u32)).collect();
            for id in g.matrix_indices.iter().chain(&skin) {
                let next = slots.len();
                slots.entry(*id).or_insert(next);
            }
        }
        Skeleton { nodes: order, slots }
    }
}

/// The frames a model's `Stand` (or first sequence) is sampled at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timeline {
    pub start: u32,
    pub end: u32,
    pub frames: usize,
    /// Milliseconds a frame.
    pub step: f32,
    /// Milliseconds since the sequence's start of its first frame (0; a
    /// still frame's, [`Rate::At`]).
    pub offset: u32,
}

/// How a sequence is sampled: played (`fps` frames a second, `max` frames
/// at most), or one frame at the sequence's frame `at` exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rate {
    Play(f32, usize),
    At(u32),
}

/// The World Editor's: [`FPS`], [`MAX_FRAMES`].
pub const WORLD_EDITOR: Rate = Rate::Play(FPS, MAX_FRAMES);

impl Timeline {
    pub fn of(m: &Model) -> Timeline {
        Timeline::of_rate(m, WORLD_EDITOR)
    }

    /// As [`of`](Self::of), sampled as `rate` says.
    pub fn of_rate(m: &Model, rate: Rate) -> Timeline {
        let seqs = m.sequences();
        let seq = seqs.iter().find(|s| s.name.text().to_ascii_lowercase().starts_with("stand")).or(seqs.first());
        let (start, end) = seq.map_or((0, 0), |s| (s.start, s.end.max(s.start)));
        match rate {
            Rate::At(at) => Timeline { start, end, frames: 1, step: 0.0, offset: at.clamp(start, end) - start },
            Rate::Play(fps, max) => {
                let length = (end - start) as f32;
                let frames = ((length / 1000.0 * fps).ceil() as usize).clamp(1, max);
                let step = if frames > 1 { length / frames as f32 } else { 0.0 };
                Timeline { start, end, frames, step, offset: 0 }
            }
        }
    }

    pub fn fps(&self) -> f32 {
        if self.step > 0.0 { 1000.0 / self.step } else { FPS }
    }

    /// Frame `f`'s time in the model, and since the sequence started.
    pub fn at(&self, f: usize) -> (u32, u32) {
        let since = self.offset + (f as f32 * self.step) as u32;
        (self.start + since, since)
    }
}

/// An animation played over the one shown (WhiteoutFlakes' tracks): its
/// frames `start..=end`, how much of it (`weight`, 0 to 1), on the nodes
/// under `root` (itself and what's under it; all without), round and
/// round or held at its end. Its time the one shown's since it started.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub start: u32,
    pub end: u32,
    pub weight: f32,
    pub root: Option<u32>,
    pub looping: bool,
}

impl Layer {
    /// Its frame `since` the animation shown started.
    fn frame(&self, since: u32) -> (u32, u32) {
        let length = self.end.saturating_sub(self.start);
        let at = if length == 0 { 0 } else if self.looping { since % (length + 1) } else { since.min(length) };
        (self.start + at, at)
    }
}

/// `a` and `b` mixed by `t`: a quaternion by the nearer way round, normalized.
fn nlerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let dot: f32 = (0..4).map(|k| a[k] * b[k]).sum();
    let b = if dot < 0.0 { b.map(|x| -x) } else { b };
    let q: [f32; 4] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l > 0.0 { q.map(|x| x / l) } else { a }
}

impl Skeleton<'_> {
    /// Every node's matrix at frame `f` of `tl`, by its id.
    pub fn world(&self, m: &Model, tl: &Timeline, f: usize) -> HashMap<u32, Mat> {
        self.world_with(m, tl, f, &[])
    }

    /// As [`world`](Self::world), `layers` played over it.
    pub fn world_with(&self, m: &Model, tl: &Timeline, f: usize, layers: &[Layer]) -> HashMap<u32, Mat> {
        let (frame, since) = tl.at(f);
        self.world_at_with(m, tl, frame, since, layers)
    }

    /// Every node's matrix at `frame` (`since` the sequence started).
    pub fn world_at(&self, m: &Model, tl: &Timeline, frame: u32, since: u32) -> HashMap<u32, Mat> {
        self.world_at_with(m, tl, frame, since, &[])
    }

    /// Is node `id` under `root` (or it)?
    fn under(&self, id: u32, root: u32) -> bool {
        let mut at = Some(id);
        for _ in 0..64 {
            let Some(i) = at else { return false };
            if i == root {
                return true;
            }
            at = self.node(i).and_then(|n| n.parent());
        }
        false
    }

    /// As [`world_at`](Self::world_at), `layers` played over it: each
    /// node's translation, rotation and scaling mixed toward each layer's
    /// (in order) by its weight, where the layer is on it.
    pub fn world_at_with(&self, m: &Model, tl: &Timeline, frame: u32, since: u32, layers: &[Layer]) -> HashMap<u32, Mat> {
        let (pivots, globals) = (m.pivots(), m.global_sequences());
        let mut world: HashMap<u32, Mat> = HashMap::new();
        for n in &self.nodes {
            let mut t = value(n.translation(), [0.0; 3], frame, tl.start, tl.end, since, globals);
            let mut r = value(n.rotation(), [0.0, 0.0, 0.0, 1.0], frame, tl.start, tl.end, since, globals);
            let mut s = value(n.scaling(), [1.0; 3], frame, tl.start, tl.end, since, globals);
            for l in layers.iter().filter(|l| l.weight > 0.0 && l.root.is_none_or(|root| self.under(n.object_id, root))) {
                let (lf, ls) = l.frame(since);
                let w = l.weight.min(1.0);
                let t2 = value(n.translation(), [0.0; 3], lf, l.start, l.end, ls, globals);
                let r2 = value(n.rotation(), [0.0, 0.0, 0.0, 1.0], lf, l.start, l.end, ls, globals);
                let s2 = value(n.scaling(), [1.0; 3], lf, l.start, l.end, ls, globals);
                t = std::array::from_fn(|k| t[k] + (t2[k] - t[k]) * w);
                s = std::array::from_fn(|k| s[k] + (s2[k] - s[k]) * w);
                r = nlerp(r, r2, w);
            }
            let pivot = pivots.get(n.object_id as usize).copied().unwrap_or_default();
            let mut local = local(r, t, s, pivot);
            if let Some(parent) = n.parent().and_then(|p| world.get(&p)) {
                local = mul(parent, &local);
            }
            world.insert(n.object_id, local);
        }
        world
    }

    /// Node `id`.
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.object_id == id).copied()
    }

    /// Does anything move: a node with a track?
    pub fn moves(&self) -> bool {
        self.nodes.iter().any(|n| !n.tracks.is_empty())
    }
}

/// Three rows of four of a matrix, into `out`.
pub fn rows(m: &Mat, out: &mut [f32]) {
    for row in 0..3 {
        for c in 0..4 {
            out[row * 4 + c] = m[c * 4 + row];
        }
    }
}

/// A float track's value at frame `f` of `tl` (`default` without it).
pub fn track_at(m: &Model, tl: &Timeline, f: usize, track: Option<&Track<f32>>, default: f32) -> f32 {
    let (frame, since) = tl.at(f);
    value_f32(track, default, frame, tl.start, tl.end, since, m.global_sequences())
}

/// Floats a bone has a frame: its matrix's three rows of four, then its
/// billboard ([`billboard`]: 0 none) and where it's anchored.
pub const BONE: usize = 16;

/// A node's billboard by its flags: 1 facing the camera (0x8), 2, 3, 4
/// turning about its x, y, z alone (0x10, 0x20, 0x40); 0 none.
pub fn billboard(flags: u32) -> u32 {
    if flags & 0x8 != 0 {
        1
    } else if flags & 0x10 != 0 {
        2
    } else if flags & 0x20 != 0 {
        3
    } else if flags & 0x40 != 0 {
        4
    } else {
        0
    }
}

/// The model's `Stand` (or first sequence) baked; `None` when nothing
/// moves (no node has a track in it), nothing faces the camera and no
/// geoset is animated, or it has too many bones.
///
/// A frame's row: each bone's [`BONE`] floats, then each geoset's
/// colour and alpha (RGBA; white and 1 with no animation of it), then
/// each texture animation's two texels ([`texture_transforms`]).
///
/// A bone under a billboarded node (or one itself) is the node's
/// business: the shader turns the node to the camera, as the game does
/// (its parents' turn and its own left out, its place and size kept).
/// Its matrix is then the bone's within the node, scaled by the node's
/// size, about the node's pivot (`S·(N⁻¹·B·v - pivot)`); the fourth
/// texel the billboard and where the node's pivot is (`N·pivot`).
pub fn bake(m: &Model) -> Option<Baked> {
    bake_rate(m, WORLD_EDITOR)
}

/// As [`bake`], sampled as `rate` says.
pub fn bake_rate(m: &Model, rate: Rate) -> Option<Baked> {
    bake_layered(m, rate, &[])
}

/// As [`bake_rate`], `layers` played over the animation.
pub fn bake_layered(m: &Model, rate: Rate, layers: &[Layer]) -> Option<Baked> {
    let sk = Skeleton::of(m);
    if sk.slots.len() > 255 {
        return None;
    }
    // Each slot's billboarded node: itself or its nearest above.
    let anchor = |id: u32| -> Option<(u32, u32)> {
        let mut at = Some(id);
        for _ in 0..64 {
            let n = sk.node(at?)?;
            let kind = billboard(n.flags);
            if kind != 0 {
                return Some((n.object_id, kind));
            }
            at = n.parent();
        }
        None
    };
    let anchors: HashMap<u32, (u32, u32)> = sk.slots.keys().filter_map(|id| Some((*id, anchor(*id)?))).collect();
    let animations = m.geoset_animations();
    let geosets_animated = animations.iter().any(|a| a.alpha_track().is_some() || a.color_track().is_some() || a.alpha < 1.0 || a.flags & 2 != 0);
    let texanims = m.texture_animations();
    let texanims_move = texanims.iter().any(|t| t.translation.is_some() || t.rotation.is_some() || t.scaling.is_some());
    let tracks_move = animations.iter().any(|a| a.alpha_track().is_some() || a.color_track().is_some()) || texanims_move;
    if !sk.moves() && anchors.is_empty() && !geosets_animated && !texanims_move {
        return None;
    }
    let tl = Timeline::of_rate(m, rate);
    let frames = if sk.moves() || tracks_move { tl.frames } else { 1 };
    let pivots = m.pivots();
    let geosets = m.geosets().len();
    let row = sk.slots.len() * BONE + geosets * 4 + texanims.len() * 8;
    let mut matrices = vec![0.0f32; frames * row];
    for f in 0..frames {
        let world = sk.world_with(m, &tl, f, layers);
        let colors = geoset_colors(m, &tl, f);
        matrices[f * row + sk.slots.len() * BONE..][..geosets * 4].copy_from_slice(&colors);
        let uv = texture_transforms(&texanims, m.global_sequences(), &tl, f);
        matrices[f * row + sk.slots.len() * BONE + geosets * 4..][..texanims.len() * 8].copy_from_slice(&uv);
        for (id, slot) in &sk.slots {
            let at = f * row + slot * BONE;
            let bone = world.get(id).copied().unwrap_or_else(identity);
            let out = &mut matrices[at..at + BONE];
            match anchors.get(id) {
                None => rows(&bone, &mut out[..12]),
                Some((node, kind)) => {
                    let n = world.get(node).copied().unwrap_or_else(identity);
                    let pivot = pivots.get(*node as usize).copied().unwrap_or_default();
                    let size: Vec<f32> = (0..3).map(|c| (n[c * 4] * n[c * 4] + n[c * 4 + 1] * n[c * 4 + 1] + n[c * 4 + 2] * n[c * 4 + 2]).sqrt()).collect();
                    let within = mul(&inverse(&n), &bone);
                    // S·T(-pivot)·within.
                    let mut moved = identity();
                    for k in 0..3 {
                        moved[k * 5] = size[k];
                        moved[12 + k] = -pivot[k] * size[k];
                    }
                    rows(&mul(&moved, &within), &mut out[..12]);
                    out[12] = *kind as f32;
                    for k in 0..3 {
                        out[13 + k] = n[k] * pivot[0] + n[4 + k] * pivot[1] + n[8 + k] * pivot[2] + n[12 + k];
                    }
                }
            }
        }
    }
    Some(Baked { bones: sk.slots.len() as u32, geosets: geosets as u32, texanims: texanims.len() as u32, frames: frames as u32, fps: tl.fps(), matrices })
}

/// Each geoset's colour and alpha at frame `f` of `tl` (RGBA): its
/// animation's (`KGAO`, and `KGAC` when its flags say the colour
/// applies: [`color_at`]), else white and 1.
pub fn geoset_colors(m: &Model, tl: &Timeline, f: usize) -> Vec<f32> {
    let (frame, since) = tl.at(f);
    let globals = m.global_sequences();
    let mut out = vec![1.0f32; m.geosets().len() * 4];
    for a in m.geoset_animations() {
        let Some(px) = out.get_mut(a.geoset_id as usize * 4..a.geoset_id as usize * 4 + 4) else { continue };
        px[3] = value(a.alpha_track().as_ref(), a.alpha, frame, tl.start, tl.end, since, globals);
        if a.flags & 2 != 0 {
            px[..3].copy_from_slice(&color_at(a.color_track().as_ref(), a.color, frame, tl.start, tl.end, since, globals));
        }
    }
    out
}

/// Each texture animation's at frame `f` of `tl`: what a layer's texture
/// coordinates become (`uv' = R·(S·uv) + T`, as the game's): its
/// translation (u, v), its turn about Z (an angle, from `KTAR`'s
/// quaternion), its scaling (u, v); two texels: `tu, tv, angle, 0`,
/// `su, sv, 0, 0`.
pub fn texture_transforms(anims: &[mdx_rs::TextureAnimation], globals: &[u32], tl: &Timeline, f: usize) -> Vec<f32> {
    let (frame, since) = tl.at(f);
    let mut out = Vec::with_capacity(anims.len() * 8);
    for a in anims {
        let t = value(a.translation.as_ref(), [0.0; 3], frame, tl.start, tl.end, since, globals);
        let q = value(a.rotation.as_ref(), [0.0, 0.0, 0.0, 1.0], frame, tl.start, tl.end, since, globals);
        let s = value(a.scaling.as_ref(), [1.0; 3], frame, tl.start, tl.end, since, globals);
        // About Z: the quaternion's (x, y left out, as the game's UVs are flat).
        let angle = 2.0 * q[2].atan2(q[3]);
        out.extend_from_slice(&[t[0], t[1], angle, 0.0, s[0], s[1], 0.0, 0.0]);
    }
    out
}

/// An affine matrix's inverse (its last row 0, 0, 0, 1); identity when
/// it has none.
pub fn inverse(m: &Mat) -> Mat {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 {
        return identity();
    }
    let inv = |r: usize, c: usize| {
        // The cofactor of (c, r), over the determinant.
        let (r1, r2) = ((c + 1) % 3, (c + 2) % 3);
        let (c1, c2) = ((r + 1) % 3, (r + 2) % 3);
        (a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)) / det
    };
    let mut out = identity();
    for r in 0..3 {
        for c in 0..3 {
            out[c * 4 + r] = inv(r, c);
        }
    }
    for r in 0..3 {
        out[12 + r] = -(0..3).map(|c| out[c * 4 + r] * m[12 + c]).sum::<f32>();
    }
    out
}

pub fn identity() -> Mat {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

/// A geoset's vertices' bones (slots) and weights, eight bytes each: four
/// slots, four weights out of 255: Reforged's skin's (`SKIN`, a model of
/// `version`), else its matrix groups' (the same weight each).
pub fn skin(g: &mdx_rs::Geoset, slots: &HashMap<u32, usize>, version: u32) -> Vec<u8> {
    if let Some(entries) = g.skin_of(version).filter(|e| e.len() == g.vertices.len()) {
        let mut out = Vec::with_capacity(entries.len() * 8);
        for e in entries {
            for k in 0..4 {
                out.push(if e[4 + k] > 0 { slots.get(&(e[k] as u32)).copied().unwrap_or(0) as u8 } else { 0 });
            }
            for k in 0..4 {
                out.push(e[4 + k].min(255) as u8);
            }
        }
        return out;
    }
    let mut starts = Vec::with_capacity(g.matrix_groups.len());
    let mut at = 0usize;
    for size in &g.matrix_groups {
        starts.push((at, *size as usize));
        at += *size as usize;
    }
    let mut out = Vec::with_capacity(g.vertices.len() * 8);
    for v in 0..g.vertices.len() {
        let group = g.vertex_groups.get(v).copied().unwrap_or(0) as usize;
        let (from, size) = starts.get(group).copied().unwrap_or((0, 0));
        let bones: Vec<u8> = g.matrix_indices.get(from..from + size).unwrap_or(&[]).iter().take(4).filter_map(|id| slots.get(id)).map(|s| *s as u8).collect();
        let n = bones.len();
        for k in 0..4 {
            out.push(bones.get(k).copied().unwrap_or(0));
        }
        for k in 0..4 {
            out.push(if k < n { (255.0 / n as f32).round() as u8 } else { 0 });
        }
    }
    out
}

#[cfg(test)]
#[path = "anim.test.rs"]
mod tests;
