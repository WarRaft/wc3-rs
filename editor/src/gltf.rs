//! A model as glTF 2.0 (`.glb`, one file), as WhiteoutFlakes' viewer
//! exports one: what other tools (Blender, three.js, any glTF viewer)
//! read.
//!
//! - Its geosets: one mesh of a primitive each (the further levels of
//!   detail left out, and those hidden at the start of `Stand` unless
//!   asked for), their positions, normals, first texture
//!   coordinates; each primitive its material's.
//! - Its materials: each its layer with a texture of its own (team
//!   colour and glow, the game's, left under it), that texture its base
//!   colour (a PNG in the file, read through the game's files), its filter
//!   mode the alpha's (none: opaque, transparent: a mask at 0.75, the
//!   others blended), two-sided as the layer, unshaded as
//!   `KHR_materials_unlit`.
//! - Its skeleton: a node of each bone and helper (under its parent, at
//!   its pivot), and of each attachment (named as the model has it); the
//!   vertices skinned to them (classic: a vertex's matrix group, the same
//!   weight each; Reforged: its skin's bones and weights).
//! - Its animations: one of each sequence, each node's translation,
//!   rotation and scaling sampled [`FPS`] times a second as the game
//!   works them out (`anim::value_at`: Hermite and Bezier too), stepped
//!   where the track isn't interpolated.
//! - Warcraft's Z up is glTF's Y up: the root node turned.
//!
//! What glTF has no way to say is left out and said: geosets' visibility
//! and colour, particles, ribbons, lights, texture animations.

use std::collections::HashMap;

use serde_json::{Value, json};
use wc3_server::game::Game;

/// Samples a second of the animations.
pub const FPS: f32 = 30.0;

/// The binary buffer, its views and accessors as they're added.
#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let mut v = json!({"buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.data.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    /// Floats `n` a value (`kind`: SCALAR, VEC2 ...), their bounds when asked.
    fn floats(&mut self, values: &[f32], n: usize, kind: &str, bounds: bool, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let mut a = json!({"bufferView": view, "componentType": 5126, "count": values.len() / n, "type": kind});
        if bounds && !values.is_empty() {
            let min: Vec<f32> = (0..n).map(|k| values.iter().skip(k).step_by(n).fold(f32::INFINITY, |a, b| a.min(*b))).collect();
            let max: Vec<f32> = (0..n).map(|k| values.iter().skip(k).step_by(n).fold(f32::NEG_INFINITY, |a, b| a.max(*b))).collect();
            a["min"] = json!(min);
            a["max"] = json!(max);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn accessor(&mut self, bytes: &[u8], component: u32, count: usize, kind: &str, normalized: bool, target: Option<u32>) -> usize {
        let view = self.view(bytes, target);
        let mut a = json!({"bufferView": view, "componentType": component, "count": count, "type": kind});
        if normalized {
            a["normalized"] = json!(true);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }
}

/// A node of the skeleton: its id, name, parent id, pivot, tracks.
struct Joint<'a> {
    node: &'a mdx_rs::Node,
}

/// `m` as a `.glb`, its textures read through `game`; and what was left
/// out.
pub fn export(m: &mdx_rs::Model, game: &Game) -> Result<(Vec<u8>, Vec<String>), String> {
    export_with(m, game, false)
}

/// As [`export`]; the geosets hidden at the start of `Stand` (a corpse's,
/// a decay's: glTF can't hide them) left out unless `all_geosets`.
pub fn export_with(m: &mdx_rs::Model, game: &Game, all_geosets: bool) -> Result<(Vec<u8>, Vec<String>), String> {
    let version = m.version();
    let mut notes = Vec::new();
    let mut bin = Bin::default();
    let pivots = m.pivots();
    let pivot = |id: u32| pivots.get(id as usize).copied().unwrap_or_default();
    // The joints: bones, helpers, attachments.
    let extras = m.extras();
    let mut joints: Vec<Joint> = m.bones().iter().map(|b| Joint { node: &b.node }).chain(m.helpers().iter().map(|n| Joint { node: n })).collect();
    joints.extend(extras.iter().filter(|e| matches!(e.kind, mdx_rs::ExtraKind::Attachment { .. })).map(|e| Joint { node: &e.node }));
    let index_of: HashMap<u32, usize> = joints.iter().enumerate().map(|(i, j)| (j.node.object_id, i)).collect();
    // Node 0 the root (turned Z up to Y up), 1 the mesh, 2.. the joints.
    const FIRST: usize = 2;
    let mut nodes: Vec<Value> = vec![
        json!({"name": m.info().map(|i| i.name.text()).unwrap_or_else(|| "Model".into()), "rotation": [-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2], "children": []}),
        json!({"name": "Mesh", "mesh": 0}),
    ];
    let parent_of = |j: &Joint| (j.node.parent_id != u32::MAX).then(|| index_of.get(&j.node.parent_id).copied()).flatten();
    let mut roots = vec![1];
    for j in &joints {
        let p = pivot(j.node.object_id);
        let base = parent_of(j).map_or([0.0; 3], |pi| pivot(joints[pi].node.object_id));
        nodes.push(json!({"name": j.node.name.text(), "translation": [p[0] - base[0], p[1] - base[1], p[2] - base[2]]}));
    }
    // Then each under its parent (which may come after it).
    for (i, j) in joints.iter().enumerate() {
        match parent_of(j) {
            Some(pi) => {
                let children = nodes[FIRST + pi].as_object_mut().expect("node").entry("children").or_insert(json!([]));
                children.as_array_mut().expect("list").push(json!(FIRST + i));
            }
            None => roots.push(FIRST + i),
        }
    }
    nodes[0]["children"] = json!(roots);

    // Textures: each file once, a PNG.
    let mut images: Vec<Value> = Vec::new();
    let mut textures_json: Vec<Value> = Vec::new();
    let mut texture_of: HashMap<u32, Option<usize>> = HashMap::new();
    let mut texture = |bin: &mut Bin, id: u32| -> Option<usize> {
        if let Some(t) = texture_of.get(&id) {
            return *t;
        }
        let t = m.textures().get(id as usize).and_then(|t| {
            if t.replaceable_id != 0 {
                return None;
            }
            let path = t.path.text();
            match crate::textures::capped(game, &path, 4096) {
                Ok((w, h, rgba)) => {
                    let png = crate::png::encode(w, h, &rgba);
                    let view = bin.view(&png, None);
                    images.push(json!({"name": path, "bufferView": view, "mimeType": "image/png"}));
                    textures_json.push(json!({"source": images.len() - 1, "sampler": textures_json.len(), "name": path}));
                    Some(textures_json.len() - 1)
                }
                Err(e) => {
                    notes.push(format!("{path}: {e}"));
                    None
                }
            }
        });
        texture_of.insert(id, t);
        t
    };
    // Each texture its sampler: its wraps (classic's flags).
    let mut samplers: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut unlit = false;
    for (mi, mat) in m.materials().iter().enumerate() {
        // The layer of a texture of its own: the top one, team colour under it.
        let layer = mat.layers.iter().rev().find(|l| m.textures().get(l.diffuse(version) as usize).is_some_and(|t| t.replaceable_id == 0)).or(mat.layers.first());
        let Some(l) = layer else {
            materials.push(json!({"name": format!("Material {mi}")}));
            continue;
        };
        let tid = l.diffuse(version);
        let mut pbr = json!({"metallicFactor": 0.0, "roughnessFactor": 1.0});
        if let Some(t) = texture(&mut bin, tid) {
            let flags = m.textures().get(tid as usize).map_or(0, |t| t.flags);
            while samplers.len() <= t {
                samplers.push(json!({}));
            }
            samplers[t] = json!({"wrapS": if flags & 1 != 0 { 10497 } else { 33071 }, "wrapT": if flags & 2 != 0 { 10497 } else { 33071 }, "magFilter": 9729, "minFilter": 9987});
            pbr["baseColorTexture"] = json!({"index": t});
        } else if m.textures().get(tid as usize).is_some_and(|t| t.replaceable_id == 1) {
            // Team colour alone: red's.
            pbr["baseColorFactor"] = json!([1.0, 0.012, 0.012, 1.0]);
        }
        let mut out = json!({"name": format!("Material {mi}"), "pbrMetallicRoughness": pbr, "doubleSided": l.shading & 16 != 0});
        match l.filter_mode {
            0 => {}
            1 => {
                out["alphaMode"] = json!("MASK");
                out["alphaCutoff"] = json!(0.75);
            }
            _ => out["alphaMode"] = json!("BLEND"),
        }
        if l.shading & 1 != 0 {
            out["extensions"] = json!({"KHR_materials_unlit": {}});
            unlit = true;
        }
        materials.push(out);
    }

    // The mesh: a primitive of each geoset.
    let skinned = !joints.is_empty();
    let mut primitives = Vec::new();
    let (mut far, mut hidden) = (0, 0);
    for (gi, g) in m.geosets().iter().enumerate() {
        if g.lod.as_ref().is_some_and(|(l, _)| *l != 0) {
            far += 1;
            continue;
        }
        if !all_geosets && !m.shown(gi, "Stand") {
            hidden += 1;
            continue;
        }
        let n = g.vertices.len();
        if g.faces.is_empty() || n == 0 {
            continue;
        }
        let positions: Vec<f32> = g.vertices.iter().flatten().copied().collect();
        let normals: Vec<f32> = (0..n)
            .flat_map(|i| {
                let v = g.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
                let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                if l > 0.0 { v.map(|c| c / l) } else { [0.0, 0.0, 1.0] }
            })
            .collect();
        let uvs: Vec<f32> = (0..n).flat_map(|i| g.uv_sets.first().and_then(|s| s.get(i)).copied().unwrap_or([0.0; 2])).collect();
        let mut attributes = json!({
            "POSITION": bin.floats(&positions, 3, "VEC3", true, Some(34962)),
            "NORMAL": bin.floats(&normals, 3, "VEC3", false, Some(34962)),
            "TEXCOORD_0": bin.floats(&uvs, 2, "VEC2", false, Some(34962)),
        });
        if skinned {
            let mut js: Vec<u8> = Vec::with_capacity(n * 8);
            let mut ws: Vec<u8> = Vec::with_capacity(n * 4);
            let skin = g.skin_of(version).filter(|s| s.len() == n);
            let groups: Vec<Vec<u32>> = {
                let mut at = 0;
                g.matrix_groups
                    .iter()
                    .map(|size| {
                        let end = (at + *size as usize).min(g.matrix_indices.len());
                        let x = g.matrix_indices[at..end].to_vec();
                        at = end;
                        x
                    })
                    .collect()
            };
            for v in 0..n {
                let (ids, weights): (Vec<u32>, Vec<u8>) = match &skin {
                    Some(s) => (0..4).filter(|k| s[v][4 + k] > 0).map(|k| (s[v][k] as u32, s[v][4 + k].min(255) as u8)).unzip(),
                    None => {
                        let gr = groups.get(g.vertex_groups.get(v).copied().unwrap_or(0) as usize).cloned().unwrap_or_default();
                        let gr: Vec<u32> = gr.into_iter().take(4).collect();
                        let each = if gr.is_empty() { 0 } else { 255 / gr.len() as u8 };
                        let w: Vec<u8> = gr.iter().enumerate().map(|(k, _)| if k == 0 { 255 - each * (gr.len() as u8 - 1) } else { each }).collect();
                        (gr, w)
                    }
                };
                let mut j = [0u16; 4];
                let mut w = [0u8; 4];
                for (k, (id, wt)) in ids.iter().zip(&weights).take(4).enumerate() {
                    j[k] = index_of.get(id).copied().unwrap_or(0) as u16;
                    w[k] = *wt;
                }
                if w.iter().all(|x| *x == 0) {
                    w[0] = 255;
                }
                // The weights sum to one exactly.
                let sum: u16 = w.iter().map(|x| *x as u16).sum();
                if sum != 255 {
                    let k = (0..4).max_by_key(|k| w[*k]).expect("4");
                    w[k] = (w[k] as i32 + 255 - sum as i32).clamp(0, 255) as u8;
                }
                js.extend(j.iter().flat_map(|x| x.to_le_bytes()));
                ws.extend(w);
            }
            attributes["JOINTS_0"] = json!(bin.accessor(&js, 5123, n, "VEC4", false, Some(34962)));
            attributes["WEIGHTS_0"] = json!(bin.accessor(&ws, 5121, n, "VEC4", true, Some(34962)));
        }
        let indices: Vec<u8> = g.faces.iter().flat_map(|i| i.to_le_bytes()).collect();
        let idx = bin.accessor(&indices, 5123, g.faces.len(), "SCALAR", false, Some(34963));
        let mut prim = json!({"attributes": attributes, "indices": idx, "mode": 4, "extras": {"geoset": gi}});
        if (g.material_id as usize) < materials.len() {
            prim["material"] = json!(g.material_id);
        }
        primitives.push(prim);
    }
    if far > 0 {
        notes.push(format!("{far} geoset(s) of further levels of detail left out"));
    }
    if hidden > 0 {
        notes.push(format!("{hidden} geoset(s) hidden at the start of Stand (a corpse's, a decay's ...) left out: glTF can't hide them"));
    }

    // The skin: each joint's inverse bind matrix, its pivot taken back.
    let mut skins = Vec::new();
    if skinned {
        let ibm: Vec<f32> = joints
            .iter()
            .flat_map(|j| {
                let p = pivot(j.node.object_id);
                [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -p[0], -p[1], -p[2], 1.0]
            })
            .collect();
        let acc = bin.floats(&ibm, 16, "MAT4", false, None);
        skins.push(json!({"joints": (0..joints.len()).map(|i| FIRST + i).collect::<Vec<_>>(), "inverseBindMatrices": acc, "skeleton": 0}));
        nodes[1]["skin"] = json!(0);
    }

    // The animations.
    let globals = m.global_sequences();
    let mut animations = Vec::new();
    for s in m.sequences() {
        let (start, end) = (s.start, s.end.max(s.start));
        let length = (end - start) as f32;
        let count = ((length / 1000.0 * FPS).ceil() as usize).max(1) + 1;
        let frames: Vec<u32> = (0..count).map(|k| (start as f32 + (k as f32 * length / (count - 1).max(1) as f32)).round() as u32).collect();
        let times: Vec<f32> = frames.iter().map(|f| (f - start) as f32 / 1000.0).collect();
        let time_acc = bin.floats(&times, 1, "SCALAR", true, None);
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for (i, j) in joints.iter().enumerate() {
            let p = pivot(j.node.object_id);
            let base = parent_of(j).map_or([0.0; 3], |pi| pivot(joints[pi].node.object_id));
            let step = |interp: u32| if interp == 0 { "STEP" } else { "LINEAR" };
            if let Some(t) = j.node.translation() {
                let v: Vec<f32> = frames.iter().flat_map(|f| crate::anim::value_at(Some(t), [0.0; 3], *f, start, end, f - start, globals)).collect();
                let v: Vec<f32> = v.chunks(3).flat_map(|c| [c[0] + p[0] - base[0], c[1] + p[1] - base[1], c[2] + p[2] - base[2]]).collect();
                samplers.push(json!({"input": time_acc, "output": bin.floats(&v, 3, "VEC3", false, None), "interpolation": step(t.interpolation)}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": FIRST + i, "path": "translation"}}));
            }
            if let Some(t) = j.node.rotation() {
                let v: Vec<f32> = frames
                    .iter()
                    .flat_map(|f| {
                        let q = crate::anim::value_at(Some(t), [0.0, 0.0, 0.0, 1.0], *f, start, end, f - start, globals);
                        let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
                        if l > 0.0 { q.map(|x| x / l) } else { [0.0, 0.0, 0.0, 1.0] }
                    })
                    .collect();
                samplers.push(json!({"input": time_acc, "output": bin.floats(&v, 4, "VEC4", false, None), "interpolation": step(t.interpolation)}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": FIRST + i, "path": "rotation"}}));
            }
            if let Some(t) = j.node.scaling() {
                let v: Vec<f32> = frames.iter().flat_map(|f| crate::anim::value_at(Some(t), [1.0; 3], *f, start, end, f - start, globals)).collect();
                samplers.push(json!({"input": time_acc, "output": bin.floats(&v, 3, "VEC3", false, None), "interpolation": step(t.interpolation)}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": FIRST + i, "path": "scale"}}));
            }
        }
        if !channels.is_empty() {
            animations.push(json!({"name": s.name.text(), "samplers": samplers, "channels": channels}));
        }
    }

    let left: Vec<&str> = [
        (!m.geoset_animations().is_empty(), "geosets' visibility and colour"),
        (!m.emitters2().is_empty() || m.chunks.iter().any(|c| matches!(c, mdx_rs::Chunk::Other { tag, .. } if tag == b"PREM" || tag == b"CORN")), "particles"),
        (!m.ribbons().is_empty(), "ribbons"),
        (!m.lights().is_empty(), "lights"),
        (m.chunks.iter().any(|c| matches!(c, mdx_rs::Chunk::Other { tag, .. } if tag == b"TXAN")), "texture animations"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, w)| w)
    .collect();
    if !left.is_empty() {
        notes.push(format!("left out (glTF can't say them): {}", left.join(", ")));
    }

    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "wc3-rs (mdx-rs)"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "meshes": [{"name": "Geosets", "primitives": primitives}],
        "materials": materials,
        "buffers": [{"byteLength": 0}],
        "bufferViews": bin.views,
        "accessors": bin.accessors,
    });
    if primitives_empty(&doc) {
        doc.as_object_mut().expect("doc").remove("meshes");
        doc["nodes"][1].as_object_mut().expect("node").remove("mesh");
    }
    if !images.is_empty() {
        doc["images"] = json!(images);
        while samplers.len() < textures_json.len() {
            samplers.push(json!({}));
        }
        doc["samplers"] = json!(samplers);
        doc["textures"] = json!(textures_json);
    }
    if !skins.is_empty() {
        doc["skins"] = json!(skins);
    }
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    if unlit {
        doc["extensionsUsed"] = json!(["KHR_materials_unlit"]);
    }
    while !bin.data.len().is_multiple_of(4) {
        bin.data.push(0);
    }
    doc["buffers"][0]["byteLength"] = json!(bin.data.len());
    Ok((glb(&doc, &bin.data), notes))
}

fn primitives_empty(doc: &Value) -> bool {
    doc["meshes"][0]["primitives"].as_array().is_none_or(|p| p.is_empty())
}

/// The binary glTF: its header, the JSON (padded with spaces), the buffer.
fn glb(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut text = doc.to_string().into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(0x4654_6C67u32.to_le_bytes());
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(0x4E4F_534Au32.to_le_bytes());
    out.extend(text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E_4942u32.to_le_bytes());
    out.extend(bin);
    out
}

#[cfg(test)]
#[path = "gltf.test.rs"]
mod tests;
