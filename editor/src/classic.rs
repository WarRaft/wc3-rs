//! A Reforged model saved for the classic game with its textures, as
//! WhiteoutFlakes' Save As does with "export textures": the model as
//! version 800 (`mdx_rs::convert::to_classic`), and each texture its
//! layers and particles use, which the classic game hasn't (Reforged's,
//! read through the game's files: `.dds`, `.tif` named), as a BLP of its
//! own (JPEG, its mipmaps; [`CAP`] pixels a side at most), its path in
//! the model made where it's written: beside the model, the path from the
//! map's root folder when the model is written inside one (a project's
//! `[map] root=` folder), else its name alone (the model at the map's
//! root, it beside). The textures nothing uses any longer (an HD layer's
//! normal, ORM, emissive, reflections) taken out of the model.
//!
//! Team colour: an HD layer puts it where its ORM texture's alpha says
//! (tinting the diffuse there); classic has it as a layer of its own
//! under a texture whose alpha lets it through (Retera's
//! `TeamColorAddAction`). So a layer whose ORM marks some: its texture
//! the diffuse with that alpha taken back (`_TC.blp`), blended, over a
//! team colour layer (replaceable 1) of its own.

use std::collections::HashMap;
use std::path::Path;

use wc3_server::game::Game;

/// The largest texture side written (the classic game's textures are
/// 512 at most mostly; Reforged's 2048, 4096).
pub const CAP: u32 = 1024;

/// What's written: the model's bytes, each texture's path in the model
/// (backslashes) and its BLP, what was left out or done.
pub struct Classic {
    pub model: Vec<u8>,
    pub textures: Vec<(String, Vec<u8>)>,
    pub notes: Vec<String>,
}

/// The folder of the map `to` is in (a project root's: its path from
/// there, backslashes, with one at its end), or none.
pub fn folder_in_map(to: &Path) -> String {
    let Some(manifest) = wc3_server::project::find_manifest(to) else { return String::new() };
    let Ok(src) = std::fs::read_to_string(&manifest) else { return String::new() };
    let root = manifest.parent().map(Path::to_path_buf).unwrap_or_default();
    let (project, _) = wc3_server::project::load(&root, &src);
    let to = wc3_server::project::normalize(to);
    for r in project.roots.iter().filter(|r| r.is_dir()) {
        if let Ok(rel) = to.parent().unwrap_or(&to).strip_prefix(wc3_server::project::normalize(r)) {
            let s = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("\\");
            return if s.is_empty() { s } else { format!("{s}\\") };
        }
    }
    String::new()
}

/// `m` as a classic model with its textures (their paths in the model
/// under `folder`: `war3mapImported\\`, or empty), read through `game`.
pub fn export(m: &mdx_rs::Model, game: &Game, folder: &str) -> Result<Classic, String> {
    let version = m.version();
    // Each HD layer's diffuse and ORM textures, by material and layer.
    let mut orm: Vec<(usize, usize, String, String)> = Vec::new();
    for (mi, mat) in m.materials().iter().enumerate() {
        for (li, l) in mat.layers.iter().enumerate() {
            let Some(slots) = l.textures(version) else { continue };
            let path = |slot: u32| slots.iter().find(|t| t.slot == slot).and_then(|t| m.textures().get(t.texture_id as usize)).filter(|t| t.replaceable_id == 0).map(|t| t.path.text());
            if let (Some(d), Some(o)) = (path(0), path(2)) {
                orm.push((mi, li, d, o));
            }
        }
    }
    let (mut c, mut notes) = mdx_rs::convert::to_classic(m)?;
    // Team colour where the ORM's alpha marks it: the diffuse with that
    // alpha taken back, blended over a team colour layer.
    let mut made: HashMap<u32, crate::textures::Picture> = HashMap::new();
    let mut team = 0;
    for (mi, li, diffuse, orm_path) in &orm {
        let (Ok((w, h, mut rgba)), Ok((ow, oh, o))) = (crate::textures::capped(game, diffuse, CAP), crate::textures::capped(game, orm_path, CAP)) else { continue };
        let mask = |x: u32, y: u32| o[((y * oh / h.max(1)).min(oh - 1) * ow + (x * ow / w.max(1)).min(ow - 1)) as usize * 4 + 3];
        // No team colour, or an ORM without alpha (read as 255 all over).
        let marked = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| mask(*x, *y) >= 16).count() as u64;
        if marked == 0 || marked * 100 >= w as u64 * h as u64 * 98 {
            continue;
        }
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize * 4 + 3;
                rgba[i] = 255 - mask(x, y);
            }
        }
        let stem = diffuse.rsplit(['\\', '/']).next().unwrap_or(diffuse).rsplit_once('.').map_or(diffuse.as_str(), |(s, _)| s).to_string();
        let index = c.textures().len() as u32;
        apply_texture(&mut c, &format!("{stem}_TC.tga"));
        made.insert(index, (w, h, rgba));
        let tc = match c.textures().iter().position(|t| t.replaceable_id == 1) {
            Some(i) => i as u32,
            None => {
                mdx_rs::edit::apply(&mut c, &mdx_rs::edit::Op::AddTexture { path: String::new(), replaceable_id: 1 })?;
                c.textures().len() as u32 - 1
            }
        };
        for ch in &mut c.chunks {
            if let mdx_rs::Chunk::Materials(mats) = ch
                && let Some(mat) = mats.get_mut(*mi)
                && *li < mat.layers.len()
            {
                let l = &mut mat.layers[*li];
                l.texture_id = index;
                if l.filter_mode < 2 {
                    l.filter_mode = 2;
                }
                let under = mdx_rs::Layer { filter_mode: 0, shading: 1 | (l.shading & 16), texture_id: tc, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: Vec::new() };
                mat.layers.insert(*li, under);
            }
        }
        team += 1;
    }
    if team > 0 {
        notes.push(format!("{team} layer(s)' team colour (their ORM's alpha) made a team colour layer under the diffuse"));
    }
    // The textures in use: the layers', the particles'.
    let mut used: Vec<u32> = c.materials().iter().flat_map(|mat| mat.layers.iter().map(|l| l.texture_id)).chain(c.emitters2().iter().map(|e| e.texture_id)).collect();
    used.sort_unstable();
    used.dedup();
    let animated = c.materials().iter().flat_map(|m| &m.layers).any(|l| l.rest.windows(4).any(|w| w == b"KMTF"));
    let count = c.textures().len();
    // Taken out unless a track animates a layer's texture (its ids in it).
    let keep: Vec<u32> = if animated { (0..count as u32).collect() } else { used.iter().copied().filter(|t| (*t as usize) < count).collect() };
    let renumber: HashMap<u32, u32> = keep.iter().enumerate().map(|(new, old)| (*old, new as u32)).collect();
    let dropped = count - keep.len();
    let mut written: Vec<(String, Vec<u8>)> = Vec::new();
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut failed = Vec::new();
    for ch in &mut c.chunks {
        match ch {
            mdx_rs::Chunk::Textures(v) => {
                let old = std::mem::take(v);
                for (i, mut t) in old.into_iter().enumerate() {
                    if !renumber.contains_key(&(i as u32)) {
                        continue;
                    }
                    if t.replaceable_id == 0 && !t.path.text().is_empty() {
                        let path = t.path.text();
                        let picture = match made.remove(&(i as u32)) {
                            Some(p) => Ok(p),
                            None => crate::textures::capped(game, &path, CAP),
                        };
                        match picture {
                            Ok((w, h, rgba)) => {
                                let blp = blp_of(w, h, &rgba)?;
                                // Its file's name, once each.
                                let stem = path.rsplit(['\\', '/']).next().unwrap_or(&path).rsplit_once('.').map_or(path.as_str(), |(s, _)| s).to_string();
                                let n = names.entry(stem.to_ascii_lowercase()).or_insert(0);
                                *n += 1;
                                let name = if *n == 1 { format!("{stem}.blp") } else { format!("{stem}{n}.blp") };
                                let inside = format!("{folder}{name}");
                                t.path = mdx_rs::Fixed::new(&inside, 260);
                                written.push((inside, blp));
                            }
                            Err(e) => failed.push(format!("{path}: {e}")),
                        }
                    }
                    v.push(t);
                }
            }
            mdx_rs::Chunk::Materials(mats) => {
                for l in mats.iter_mut().flat_map(|m| m.layers.iter_mut()) {
                    l.texture_id = renumber.get(&l.texture_id).copied().unwrap_or(0);
                }
            }
            mdx_rs::Chunk::Emitters2(es) => {
                for e in es {
                    e.texture_id = renumber.get(&e.texture_id).copied().unwrap_or(0);
                }
            }
            _ => {}
        }
    }
    if !written.is_empty() {
        notes.push(format!("{} texture(s) written as BLP ({CAP} a side at most), their paths {}", written.len(), if folder.is_empty() { "their names (beside the model, at the map's root)".to_string() } else { format!("under {folder}") }));
    }
    if dropped > 0 {
        notes.push(format!("{dropped} texture(s) nothing uses any longer taken out"));
    }
    if !failed.is_empty() {
        notes.push(format!("not found, their paths left: {}", failed.join("; ")));
    }
    let model = c.to_bytes().map_err(|e| e.to_string())?;
    mdx_rs::parse(&model).map_err(|e| format!("as classic, read back: {e}"))?;
    Ok(Classic { model, textures: written, notes })
}

/// A texture of `path` added (its pixels made here).
fn apply_texture(c: &mut mdx_rs::Model, path: &str) {
    for ch in &mut c.chunks {
        if let mdx_rs::Chunk::Textures(v) = ch {
            v.push(mdx_rs::Texture { replaceable_id: 0, path: mdx_rs::Fixed::new(path, 260), flags: 0 });
        }
    }
}

/// A BLP of RGBA pixels: JPEG, its mipmaps.
fn blp_of(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let image = blp::AnyImage::from_rgba(rgba.to_vec(), width, height).map_err(|e| format!("{e:?}"))?;
    image.encode(&blp::EncodeOptions::Blp { quality: crate::minimap::QUALITY, mip_options: None, raw: None }).map_err(|e| format!("{e:?}"))
}

#[cfg(test)]
#[path = "classic.test.rs"]
mod tests;
