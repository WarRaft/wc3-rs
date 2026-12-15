//! The map's minimap, as World Editor writes it on save: its picture
//! (`war3mapMap.blp`) and its icons (`war3map.mmp`), both over the
//! playable area (the map less its `camera_complements`), 256 across its
//! larger side.
//!
//! The picture: the terrain from above (`picture::paint`) fitted in,
//! its shape kept and centred (the rest black: a playable area 180 by
//! 116 a band across the middle), outside the camera bounds darker, and
//! on it each doodad and destructable the game's tables show on the
//! minimap in its colour (`showInMM`, `useMMColor`, `MMRed` ...: a tree
//! a dark green dot); not the units (the game draws them); filtered as
//! World Editor filters it (`[MinimapGeneration]`: a median, a blur;
//! [`Filter`]). Written as
//! World Editor writes it ([`blp`]): a JPEG BLP1, one mip.
//!
//! The icons ([`icons`]): a gold mine (its type's abilities have
//! `Agld`), a neutral building (its type's `nbmmIcon`), a player's start
//! location in its colour ([`PLAYER_COLORS`]); placed as World Editor
//! places them ([`icon_at`]).

/// The picture's size.
pub const SIZE: u32 = 256;

/// The players' colours, as World Editor writes a start location's
/// icon (red 255,3,3, blue 0,66,255 ...); 24 since 1.29.
pub const PLAYER_COLORS: [[u8; 3]; 24] = [
    [255, 3, 3],
    [0, 66, 255],
    [28, 230, 185],
    [84, 0, 129],
    [255, 252, 1],
    [254, 138, 14],
    [32, 192, 0],
    [229, 91, 176],
    [149, 150, 151],
    [126, 191, 241],
    [16, 98, 70],
    [78, 42, 4],
    [155, 0, 0],
    [0, 0, 195],
    [0, 234, 255],
    [190, 0, 254],
    [235, 205, 135],
    [248, 164, 139],
    [191, 255, 128],
    [220, 185, 235],
    [40, 40, 40],
    [235, 240, 255],
    [0, 120, 30],
    [164, 111, 51],
];

/// An icon's kind (`mmp_rs::KINDS`).
pub const GOLD_MINE: i32 = 0;
pub const NEUTRAL_BUILDING: i32 = 1;
pub const START_LOCATION: i32 = 2;

/// The picture: `picture` the terrain's (a pixel a point, rows from the
/// top), `area` the part shown (cells: left, bottom, right, top: the
/// playable area), `dots` the things on it (cells from the bottom left,
/// a colour each), `bounds` the camera bounds (cells). RGBA, rows from
/// the top.
pub fn image(picture: (u32, u32, &[u8]), area: [f32; 4], dots: &[(f32, f32, [u8; 3])], bounds: Option<[f32; 4]>, filter: Filter) -> Vec<u8> {
    let (pw, ph, px) = picture;
    let [al, ab, ar, at_] = area;
    let (cw, ch) = ((ar - al).max(1.0), (at_ - ab).max(1.0));
    let [[iw, x0, sx], [ih, y0, sy]] = fit(cw, ch);
    let mut out = vec![0u8; (SIZE * SIZE * 4) as usize];
    for py in 0..SIZE {
        for qx in 0..SIZE {
            let at = ((py * SIZE + qx) * 4) as usize;
            out[at + 3] = 255;
            let (fx, fy) = (qx as f32 + 0.5 - x0, py as f32 + 0.5 - y0);
            if fx < 0.0 || fy < 0.0 || fx >= iw || fy >= ih {
                continue;
            }
            // The cell's point: x from the left, y from the bottom.
            let (cx, cy) = (al + fx / sx, at_ - fy / sy);
            let (x, y) = (cx.round().max(0.0) as u32, cy.round().max(0.0) as u32);
            let src = (((ph - 1 - y.min(ph - 1)) * pw + x.min(pw - 1)) * 4) as usize;
            let mut c = [px[src], px[src + 1], px[src + 2]];
            if let Some([l, b, r, t]) = bounds
                && (cx < l || cx > r || cy < b || cy > t)
            {
                c = c.map(|v| (v as f32 * 0.35) as u8);
            }
            out[at..at + 3].copy_from_slice(&c);
        }
    }
    // World Editor's filters, its `[MinimapGeneration]`'s.
    if filter.median > 0 {
        out = median(&out, filter.median);
    }
    if filter.blur > 0.0 {
        out = blur(&out, filter.blur);
    }
    // A dot a thing, a cell across (a pixel at least).
    let half = (sx.min(sy) / 2.0).max(0.5);
    for &(x, y, color) in dots {
        let (cx, cy) = (x0 + (x - al) * sx, y0 + (at_ - y) * sy);
        for py in ((cy - half).floor() as i64).max(0)..((cy + half).ceil() as i64).min(SIZE as i64) {
            for qx in ((cx - half).floor() as i64).max(0)..((cx + half).ceil() as i64).min(SIZE as i64) {
                let at = ((py as u32 * SIZE + qx as u32) * 4) as usize;
                out[at..at + 3].copy_from_slice(&color);
            }
        }
    }
    out
}

/// How World Editor fits the playable area (`w` by `h` cells) in the
/// picture: across each side its size in whole pixels (the larger 256,
/// the other `ceil(h / w * 256)`), centred (half a pixel too), each
/// side's own scale. `[size, margin, scale]` across and down. (The icons'
/// are whole: [`icon_at`].)
fn fit(w: f32, h: f32) -> [[f32; 3]; 2] {
    let k = SIZE as f32 / w.max(h);
    [w, h].map(|v| {
        let size = (v * k - 1e-4).ceil().min(SIZE as f32);
        [size, (SIZE as f32 - size) / 2.0, size / v.max(1.0)]
    })
}

/// Where an icon goes for a thing at `(x, y)` (cells from the bottom
/// left), the playable area `area` (cells): as World Editor's
/// (worldedit.exe 0x595E50, 0x595470): the shorter side its whole pixels,
/// centred by a whole number of them (so a pixel more on it when that
/// doesn't halve), the thing's part of each side in whole pixels from the
/// left and from the bottom.
pub fn icon_at(area: [f32; 4], x: f32, y: f32) -> (i32, i32) {
    let [l, b, r, t] = area;
    let (w, h) = ((r - l).max(1.0), (t - b).max(1.0));
    let longer = w.max(h);
    // The pixels before a side: none of the longer's.
    let before = |v: f32| (SIZE as i32 - (v as f64 / longer as f64 * SIZE as f64) as i32) / 2;
    let along = |part: f32, v: f32| ((part / v) as f64 * (SIZE as i32 - 2 * before(v)) as f64) as i32;
    (before(w) + along(x - l, w), SIZE as i32 - before(h) - along(y - b, h))
}

/// The icons: each `(kind, x, y, colour)` (cells from the bottom left)
/// placed over `area`.
pub fn icons(area: [f32; 4], things: &[(i32, f32, f32, [u8; 3])]) -> mmp_rs::MinimapIcons {
    let icons = things
        .iter()
        .map(|&(kind, x, y, [red, green, blue])| {
            let (x, y) = icon_at(area, x, y);
            mmp_rs::Icon { kind, x, y, red, green, blue, alpha: 255 }
        })
        .collect();
    mmp_rs::MinimapIcons { version: mmp_rs::VERSION, icons }
}

/// World Editor's `[MinimapGeneration]` (`UI\\WorldEditData.txt`):
/// a median filter's radius, a blur's, noise (a percent: left out, as
/// it's random and only moves a picture further from World Editor's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filter {
    pub median: i64,
    pub blur: f32,
}

impl Default for Filter {
    /// The game's: a median of 2, a blur of 0.5.
    fn default() -> Filter {
        Filter { median: 2, blur: 0.5 }
    }
}

impl Filter {
    /// From `UI\\WorldEditData.txt`'s text, the game's for what it hasn't.
    pub fn from_text(text: &str) -> Filter {
        let doc = bni_rs::parse(text);
        let mut f = Filter::default();
        if let Some(section) = doc.section("MinimapGeneration") {
            for item in &section.items {
                let (Some(k), Some(v)) = (&item.key, item.fields.first()) else { continue };
                let v = v.text().trim().to_string();
                match k.text.trim() {
                    "MedianRadius" => f.median = v.parse().unwrap_or(f.median),
                    "BlurRadius" => f.blur = v.parse().unwrap_or(f.blur),
                    _ => {}
                }
            }
        }
        f
    }
}

/// Each pixel the median of its channel over the square `radius`
/// around it.
fn median(rgba: &[u8], radius: i64) -> Vec<u8> {
    let n = SIZE as i64;
    let mut out = rgba.to_vec();
    let mut window = Vec::with_capacity(((2 * radius + 1) * (2 * radius + 1)) as usize);
    for y in 0..n {
        for x in 0..n {
            for k in 0..3 {
                window.clear();
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let (qx, qy) = ((x + dx).clamp(0, n - 1), (y + dy).clamp(0, n - 1));
                        window.push(rgba[((qy * n + qx) * 4 + k) as usize]);
                    }
                }
                window.sort_unstable();
                out[((y * n + x) * 4 + k) as usize] = window[window.len() / 2];
            }
        }
    }
    out
}

/// A blur of `radius` pixels (World Editor's 0.5: each pixel half
/// itself, half its four neighbours'; more, more of them).
fn blur(rgba: &[u8], radius: f32) -> Vec<u8> {
    // Its neighbours' share: the radius (0.5: half), at most all of it.
    let side = radius.clamp(0.0, 1.0);
    let n = SIZE as i64;
    let mut out = rgba.to_vec();
    for y in 0..n {
        for x in 0..n {
            for k in 0..3 {
                let at = |qx: i64, qy: i64| rgba[((qy.clamp(0, n - 1) * n + qx.clamp(0, n - 1)) * 4 + k) as usize] as f32;
                let v = at(x, y) * (1.0 - side) + (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) * side / 4.0;
                out[((y * n + x) * 4 + k) as usize] = v.round() as u8;
            }
        }
    }
    out
}

/// `rgba` (`width` by `height`, rows from the top) as World Editor
/// writes the picture: a JPEG BLP1, its one mip (blp-rs, libjpeg-turbo).
pub fn blp(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let image = blp::AnyImage::from_rgba(rgba.to_vec(), width, height).map_err(|e| format!("{e:?}"))?;
    let one = blp::EncodeMipOptions { mip_count: Some(1), ..Default::default() };
    let mut bytes = image.encode(&blp::EncodeOptions::Blp { quality: QUALITY, mip_options: Some(one), raw: None }).map_err(|e| format!("{e:?}"))?;
    // World Editor's header: no alpha, its picture type 5.
    bytes[8..12].copy_from_slice(&0u32.to_le_bytes());
    bytes[20..24].copy_from_slice(&5u32.to_le_bytes());
    Ok(bytes)
}

/// The JPEG's quality.
pub const QUALITY: u8 = 85;

#[cfg(test)]
#[path = "minimap.test.rs"]
mod tests;
