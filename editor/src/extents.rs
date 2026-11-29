//! Each animation's extents measured from its frames (Retera's
//! "recalculate extents" with the animations): the vertices moved by
//! their bones at frames through it ([`SAMPLES`] at most, a frame each
//! [`STEP`] milliseconds at least), the box of those of the geosets shown
//! there (alpha above 0), its radius the furthest of them from the box's
//! middle (as Blizzard's files have it: a sphere about the box's middle,
//! not half its diagonal); each geoset's own box in it (its static one when it isn't
//! shown in it). The model's extent the box of its vertices as they stand
//! and of every animation's.

use std::collections::HashMap;

use mdx_rs::{Chunk, Extent, Model};

use crate::anim::{Mat, Skeleton, Timeline};

/// Frames sampled in an animation at most.
pub const SAMPLES: u32 = 240;
/// Milliseconds between frames sampled at least.
pub const STEP: u32 = 33;

#[derive(Clone, Copy)]
struct Box3 {
    min: [f32; 3],
    max: [f32; 3],
}

/// The box of `points` and the furthest of them from its middle.
fn sphere(points: &[[f32; 3]]) -> Option<Extent> {
    let mut b = None;
    points.iter().for_each(|p| Box3::add(&mut b, *p));
    let b = b?;
    let mid: [f32; 3] = std::array::from_fn(|i| (b.min[i] + b.max[i]) / 2.0);
    let radius = points.iter().map(|p| (0..3).map(|i| (p[i] - mid[i]).powi(2)).sum::<f32>()).fold(0.0f32, f32::max).sqrt();
    Some(Extent { radius, min: b.min, max: b.max })
}

impl Box3 {
    fn add(b: &mut Option<Box3>, p: [f32; 3]) {
        let x = b.get_or_insert(Box3 { min: p, max: p });
        for i in 0..3 {
            x.min[i] = x.min[i].min(p[i]);
            x.max[i] = x.max[i].max(p[i]);
        }
    }
}

fn apply(m: &Mat, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| m[k] * v[0] + m[4 + k] * v[1] + m[8 + k] * v[2] + m[12 + k])
}

/// The animations' extents (of `only`, or every one) measured and set:
/// what was done.
pub fn measure(m: &mut Model, only: Option<usize>) -> Result<String, String> {
    let seqs = m.sequences().to_vec();
    if seqs.is_empty() {
        return Err("the model has no animations".into());
    }
    if let Some(i) = only.filter(|i| *i >= seqs.len()) {
        return Err(format!("no animation {i}: there are {}", seqs.len()));
    }
    let version = m.version();
    let sk = Skeleton::of(m);
    let by_slot: HashMap<usize, u32> = sk.slots.iter().map(|(id, s)| (*s, *id)).collect();
    let geosets = m.geosets();
    // Each vertex's bones (node ids) and weights.
    let skins: Vec<Vec<([u32; 4], [f32; 4])>> = geosets
        .iter()
        .map(|g| {
            crate::anim::skin(g, &sk.slots, version)
                .chunks_exact(8)
                .map(|c| {
                    let ids = std::array::from_fn(|k| by_slot.get(&(c[k] as usize)).copied().unwrap_or(u32::MAX));
                    let w = std::array::from_fn(|k| c[4 + k] as f32 / 255.0);
                    (ids, w)
                })
                .collect()
        })
        .collect();
    let statics: Vec<Option<Extent>> = geosets.iter().map(|g| sphere(&g.vertices)).collect();
    // Every point of the model: as it stands, and in each animation measured.
    let mut everything: Vec<[f32; 3]> = geosets.iter().flat_map(|g| g.vertices.iter().copied()).collect();
    let mut per_seq: Vec<(usize, Option<Extent>, Vec<Option<Extent>>)> = Vec::new();
    for (si, s) in seqs.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
        let length = s.end.saturating_sub(s.start);
        let step = (length / SAMPLES).max(STEP).max(1);
        let mut each: Vec<Vec<[f32; 3]>> = vec![Vec::new(); geosets.len()];
        let mut since = 0;
        loop {
            let tl = Timeline { start: s.start, end: s.end, frames: 1, step: 0.0, offset: since };
            let world = sk.world(m, &tl, 0);
            let colors = crate::anim::geoset_colors(m, &tl, 0);
            for (gi, g) in geosets.iter().enumerate() {
                if colors.get(gi * 4 + 3).is_some_and(|a| *a <= 0.0) {
                    continue;
                }
                for (vi, v) in g.vertices.iter().enumerate() {
                    let p = match skins[gi].get(vi) {
                        Some((ids, w)) if w.iter().sum::<f32>() > 0.0 => {
                            let total: f32 = w.iter().sum();
                            let mut p = [0.0f32; 3];
                            for k in 0..4 {
                                if w[k] > 0.0 {
                                    let q = world.get(&ids[k]).map_or(*v, |mat| apply(mat, *v));
                                    (0..3).for_each(|i| p[i] += q[i] * w[k] / total);
                                }
                            }
                            p
                        }
                        _ => *v,
                    };
                    each[gi].push(p);
                }
            }
            if since >= length {
                break;
            }
            since = (since + step).min(length);
        }
        let all: Vec<[f32; 3]> = each.iter().flatten().copied().collect();
        let whole = sphere(&all);
        everything.extend(all);
        per_seq.push((si, whole, each.iter().map(|p| sphere(p)).collect()));
    }
    let model = sphere(&everything);
    let mut said = Vec::new();
    for c in &mut m.chunks {
        match c {
            Chunk::Sequences(v) => {
                for (si, b, _) in &per_seq {
                    if let (Some(s), Some(b)) = (v.get_mut(*si), b) {
                        s.extent = *b;
                        said.push(format!("{:?}: radius {:.1}", s.name.text(), s.extent.radius));
                    }
                }
            }
            Chunk::Geosets(v) => {
                for (gi, g) in v.iter_mut().enumerate() {
                    g.sequence_extents.resize(seqs.len(), g.extent);
                    for (si, _, each) in &per_seq {
                        if let Some(b) = each[gi].or(statics[gi]) {
                            g.sequence_extents[*si] = b;
                        }
                    }
                }
            }
            Chunk::Info(i) => {
                if let Some(b) = model {
                    i.extent = b;
                }
            }
            _ => {}
        }
    }
    Ok(format!("extents measured from the frames: {}", said.join(", ")))
}

#[cfg(test)]
#[path = "extents.test.rs"]
mod tests;
