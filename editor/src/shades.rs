//! What the game lays on the ground under what stands on the map: its
//! shadows, besides the baked ones (`war3map.shd`, `crate::shadows`), and
//! the buildings' splats. Read from Game.dll 1.26a:
//!
//! - A building's (`buildingShadow`) and a destructable's (`shadow`): a
//!   picture of `ReplaceableTextures\Shadows` stamped on the shadow map's
//!   cells (0x6F76DE70, 0x6F7493F0), a pixel a cell, not turned. How many
//!   cover a cell, and the baked one, make how dark it is (0x6F748890).
//! - A unit's (`unitShadow`) and an item's: its picture itself, laid on the
//!   ground (`Terrain_MakeCover` 0x6F75A7B0).
//! - A unit's splat (`uberSplat`: whatever the unit, buildings have it): a
//!   picture of `Splats\UberSplatData.slk` laid the same, twice its `Scale`
//!   wide around the thing, lit as the ground, under the shadows
//!   (`UberSplat_Init` 0x6F76FA90). Its colour is the middle one, as long as
//!   the building stands; `BlendMode` isn't asked.
//!
//! The page lays them: `terrain.js`.

use std::collections::HashMap;

use w3abdhqtu_rs::Kind;
use w3e_rs::Terrain;
use wc3_server::game::Game;

use crate::overlays::Grid;
use crate::placed::Files;
use crate::textures::Layers;
use crate::tileset::Slk;
use crate::types::Types;

/// The shadows, for the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShadesMsg {
    /// How many stamps cover each cell of the shadow map, 0 to 7: the
    /// destructables' in the low four bits, the buildings' in the high.
    pub cells: Grid,
    /// The colour (RGBA) of each byte of the fog of war, the shadows' too.
    pub fog: Vec<[u8; 4]>,
    /// The pictures' colour.
    pub color: [u8; 4],
    /// The pictures laid: left, bottom, width, height (cells of the
    /// terrain), the layer, whether over water (1).
    pub images: Vec<f32>,
    /// The splats laid: left, bottom, width, height, the layer, the colour
    /// (r, g, b, a: 0 to 1).
    pub splats: Vec<f32>,
    /// The shadows' textures, the splats'; `None`: as they were.
    pub textures: Option<[Layers; 2]>,
}

/// A shadow's picture as the game stamps it: rows from the bottom.
#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    width: usize,
    height: usize,
    cells: Vec<bool>,
    /// The pixel put at the thing's place.
    anchor: [usize; 2],
}

impl Stamp {
    /// A cell where the picture's alpha is over 0x80; its anchor the last
    /// pixel with any red, by rows from the bottom (0x6F74E170).
    fn of(width: usize, height: usize, rgba: &[u8]) -> Stamp {
        let mut stamp = Stamp { width, height, cells: Vec::with_capacity(width * height), anchor: [0; 2] };
        for y in 0..height {
            for x in 0..width {
                let px = &rgba[((height - 1 - y) * width + x) * 4..][..4];
                stamp.cells.push(px[3] > 0x80);
                if px[0] != 0 {
                    stamp.anchor = [x, y];
                }
            }
        }
        stamp
    }
}

/// What the game's files say of them, read once.
#[derive(Debug, Clone, Default)]
struct Art {
    fog: Vec<[u8; 4]>,
    color: [u8; 4],
    /// Every item's: its picture, size and offset.
    item: Option<(String, [f32; 2], [f32; 2])>,
}

/// The shadows' pictures read, and what the page was last told.
#[derive(Debug, Clone, Default)]
pub struct Shades {
    art: Option<Art>,
    stamps: HashMap<String, Option<Stamp>>,
    /// The laid pictures' paths, a layer each: the shadows', the splats'.
    layers: [Vec<String>; 2],
    splats: Option<Slk>,
    told: Option<ShadesMsg>,
}

/// The path of the shadow a type names, when it names one.
fn picture_of(types: &Types, kind: Kind, id: &str, key: &str) -> Option<String> {
    types.get(kind, id, key).map(str::trim).filter(|n| !n.is_empty() && *n != "_" && !n.eq_ignore_ascii_case("none")).map(path)
}

fn path(name: &str) -> String {
    format!("ReplaceableTextures\\Shadows\\{name}")
}

/// The colours between two, as the game's table of 256 has them
/// (0x6F7475D0): `at` of the way.
fn between(a: [u8; 4], b: [u8; 4], at: f32) -> [u8; 4] {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * at).round_ties_even() as u8)
}

impl Art {
    fn read(game: &Game) -> Art {
        let values = |file: &str| {
            let doc = game.read_patched(file).map(|t| bni_rs::parse(&t));
            move |key: &str| -> Option<String> {
                let item = doc.as_ref()?.sections.iter().flat_map(|s| &s.items).find(|i| i.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case(key)))?;
                Some(item.value_text().trim().to_string())
            }
        };
        let numbers = |v: String| -> Vec<f32> { v.split(',').filter_map(|n| n.trim().parse().ok()).collect() };
        let ui = values("UI\\MiscData.txt");
        // Alpha, red, green, blue.
        let color = |key: &str, default: [u8; 4]| match ui(key).map(numbers).as_deref() {
            Some([a, r, g, b, ..]) => [*r as u8, *g as u8, *b as u8, *a as u8],
            _ => default,
        };
        let (fogged, masked) = (color("FoggedTerrain", [16, 16, 32, 170]), color("BlackMaskedTerrain", [0, 0, 0, 255]));
        // Clear, at 0x80 the fogged ground's, at 0xFF the unexplored's.
        let fog = (0..=255u8).map(|b| if b <= 0x80 { between([0; 4], fogged, b as f32 / 128.0) } else { between(fogged, masked, (b - 0x80) as f32 / 127.0) }).collect();
        let units = values("Units\\MiscData.txt");
        let pair = |key: &str| match units(key).map(numbers).as_deref() {
            Some([x, y, ..]) => Some([*x, *y]),
            _ => None,
        };
        let item = units("ItemShadowFile").filter(|n| !n.is_empty()).map(|n| (path(&n), pair("ItemShadowSize").unwrap_or([120.0; 2]), pair("ItemShadowOffset").unwrap_or([50.0; 2])));
        Art { fog, color: color("ShadowImageColor", [0, 0, 0, 170]), item }
    }
}

impl Shades {
    /// The shadows of what's placed, when they aren't what the page has.
    pub fn msg(&mut self, game: &Game, t: &Terrain, types: &Types, files: &Files) -> Option<ShadesMsg> {
        let art = self.art.get_or_insert_with(|| Art::read(game)).clone();
        let known = self.layers.each_ref().map(Vec::len);
        let (w, h) = ((t.width as usize).saturating_sub(1) * 4, (t.height as usize).saturating_sub(1) * 4);
        let mut cells = vec![0u8; w * h];
        let (mut images, mut splats) = (Vec::new(), Vec::new());
        for d in files.doodads.iter().flat_map(|d| &d.doodads) {
            let p = &d.placement;
            // (Neither one not there, nor a dead one.)
            if d.flags & 3 == 0 || d.life == 0 {
                continue;
            }
            let id = p.id.to_string();
            if types.has(Kind::Doodad, &id) {
                continue;
            }
            if let Some(path) = picture_of(types, Kind::Destructable, &id, "shadow") {
                self.stamp(game, path, [p.x - t.offset_x, p.y - t.offset_y], &mut cells, w, 0);
            }
        }
        for u in files.units.iter().flat_map(|u| &u.units) {
            let p = &u.placement;
            let id = p.id.to_string();
            let at = [p.x - t.offset_x, p.y - t.offset_y];
            let laid = if types.has(Kind::Unit, &id) {
                if let Some((path, scale, color)) = types.get(Kind::Unit, &id, "uberSplat").and_then(|name| self.splat(game, name)) {
                    let layer = self.layer(1, path);
                    splats.extend([(at[0] - scale) / 128.0, (at[1] - scale) / 128.0, scale / 64.0, scale / 64.0, layer as f32]);
                    splats.extend(color);
                }
                if let Some(path) = picture_of(types, Kind::Unit, &id, "buildingShadow") {
                    self.stamp(game, path, at, &mut cells, w, 4);
                }
                let n = |key: &str| types.number(Kind::Unit, &id, key).unwrap_or(0.0);
                picture_of(types, Kind::Unit, &id, "unitShadow").map(|path| (path, [n("shadowW"), n("shadowH")], [n("shadowX"), n("shadowY")], n("shadowOnWater") != 0.0))
            } else if types.has(Kind::Item, &id) {
                art.item.clone().map(|(path, size, offset)| (path, size, offset, true))
            } else {
                None
            };
            let Some((path, size, offset, water)) = laid.filter(|l| l.1[0] > 0.0 && l.1[1] > 0.0) else { continue };
            let layer = self.layer(0, path);
            images.extend([(at[0] - offset[0]) / 128.0, (at[1] - offset[1]) / 128.0, size[0] / 128.0, size[1] / 128.0, layer as f32, water as u8 as f32]);
        }
        let mut msg = ShadesMsg { cells: Grid { width: w as u32, height: h as u32, data: cells }, fog: art.fog, color: art.color, images, splats, textures: None };
        if self.told.as_ref() == Some(&msg) {
            return None;
        }
        self.told = Some(msg.clone());
        if self.layers.each_ref().map(Vec::len) != known {
            msg.textures = Some([0, 1].map(|of| self.textures(game, of)));
        }
        Some(msg)
    }

    /// The splat a unit names: its picture, `Scale`, colour.
    fn splat(&mut self, game: &Game, name: &str) -> Option<(String, f32, [f32; 4])> {
        let table = self.splats.get_or_insert_with(|| Slk::read(game, "Splats\\UberSplatData.slk").unwrap_or_default());
        let number = |key: &str| table.get(name, key).and_then(|v| v.parse::<f32>().ok());
        let scale = number("Scale").filter(|s| *s > 0.0)?;
        let color = ["MiddleR", "MiddleG", "MiddleB", "MiddleA"].map(|k| number(k).unwrap_or(255.0).clamp(0.0, 255.0) / 255.0);
        Some((format!("{}\\{}", table.get(name, "Dir")?, table.get(name, "file")?), scale, color))
    }

    /// The layer of the picture at `path` among the shadows' (0) or the
    /// splats' (1).
    fn layer(&mut self, of: usize, path: String) -> usize {
        let layers = &mut self.layers[of];
        layers.iter().position(|l| l.eq_ignore_ascii_case(&path)).unwrap_or_else(|| {
            layers.push(path);
            layers.len() - 1
        })
    }

    /// The laid pictures; one that isn't there lays nothing.
    fn textures(&self, game: &Game, of: usize) -> Layers {
        let (mut layers, errors) = crate::textures::whole(game, &self.layers[of]);
        let bytes = (layers.size * layers.size * 4) as usize;
        for (layer, _) in layers.rgba.chunks_mut(bytes).zip(&errors).filter(|(_, e)| !e.is_empty()) {
            layer.fill(0);
        }
        layers
    }

    /// The picture at `path` stamped for a thing `at` (from the terrain's
    /// corner), counted in the four bits from `shift` (0x6F7493F0).
    fn stamp(&mut self, game: &Game, path: String, at: [f32; 2], cells: &mut [u8], width: usize, shift: u32) {
        let read = |path: &str| crate::textures::capped(game, path, 1 << 16).ok().map(|(w, h, rgba)| Stamp::of(w as usize, h as usize, &rgba));
        let stamp = self.stamps.entry(path.to_ascii_lowercase()).or_insert_with(|| read(&path));
        let Some(s) = stamp else { return };
        let height = cells.len().checked_div(width).unwrap_or(0) as i64;
        let from = [0, 1].map(|i| (at[i] / 32.0) as i64 - s.anchor[i] as i64);
        for y in 0..s.height {
            for x in 0..s.width {
                let (cx, cy) = (from[0] + x as i64, from[1] + y as i64);
                if !s.cells[y * s.width + x] || cx < 0 || cy < 0 || cx >= width as i64 || cy >= height {
                    continue;
                }
                let cell = &mut cells[cy as usize * width + cx as usize];
                if (*cell >> shift) & 15 < 7 {
                    *cell += 1 << shift;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "shades.test.rs"]
mod tests;
