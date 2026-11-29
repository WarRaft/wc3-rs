//! A new map's files, as World Editor makes them (HiveWE's New Map, its
//! values checked against Blizzard's maps): a flat Lordaeron Summer
//! terrain of grass at layer 2 (`war3map.w3e`), its info (`war3map.w3i`:
//! the playable area inside World Editor's boundary of 6, 6, 4 and 8
//! cells left, right, bottom, top; the camera bounds 4 and 2 cells in
//! from it; one player, one force), its strings (`war3map.wts`) and no
//! doodads or units (`war3map.doo`, `war3mapUnits.doo`). The rest
//! (pathing, shadows, the minimap) the editor makes as it saves.

use parser_rs::bin::Rawcode;

/// The cells World Editor leaves outside the playable area: left, right,
/// bottom, top.
pub const BOUNDARY: [i32; 4] = [6, 6, 4, 8];

/// What a new map is.
#[derive(Debug, Clone, Copy)]
pub struct NewMap {
    /// In cells (the terrain has a point more each way).
    pub width: u32,
    pub height: u32,
    /// For Reforged (1.32 and later: `war3map.w3i` 31, skins in the
    /// placement files), else the classic game's (1.26: 25).
    pub reforged: bool,
}

/// World Editor's ground variations and their chances out of 570 (the
/// six plain ones most, the decorated ones rarely).
const VARIATIONS: [(u8, u32); 18] = [
    (0, 85), (4, 85), (8, 85), (12, 85), (16, 85), (17, 85),
    (1, 10), (5, 10), (9, 10), (13, 10),
    (2, 4), (6, 4), (10, 4), (14, 4),
    (3, 1), (7, 1), (11, 1), (15, 1),
];

/// The variation for a draw of 0 to 569.
fn variation(draw: u32) -> u8 {
    let mut left = draw;
    for (v, chance) in VARIATIONS {
        if left < chance {
            return v;
        }
        left -= chance;
    }
    0
}

/// The terrain: every point at height 0 (`0x2000`), water at its level
/// 0, the boundary's points marked the map's edge, grass with World
/// Editor's random variations (the same every time for a size), layer 2,
/// no cliff texture.
pub fn terrain(n: &NewMap) -> w3e_rs::Terrain {
    let ground: Vec<Rawcode> = ["Ldrt", "Ldro", "Ldrg", "Lrok", "Lgrs", "Lgrd"].iter().map(|s| Rawcode::parse(s).expect("four characters")).collect();
    let grass = 4;
    let (w, h) = (n.width + 1, n.height + 1);
    let [left, right, bottom, top] = BOUNDARY.map(|b| b as u32);
    let mut seed: u32 = 0x9E37_79B9 ^ (n.width << 16 | n.height);
    let mut points = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            // The points of the boundary's cells (the last row and column
            // have none of their own).
            let edge = (x < left || (x >= n.width - right && x < n.width)) || (y < bottom || (y >= n.height - top && y < n.height));
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let mut p = w3e_rs::Point { height: w3e_rs::ZERO_HEIGHT, water: 0, flags: 0, variation: 0, layer: 0 };
            p.set_water_height(w3e_rs::ZERO_HEIGHT);
            p.set_edge(edge);
            p.set_texture(w3e_rs::Version::of(11), grass);
            p.set_ground_variation(variation(seed % 570));
            p.set_layer_height(2);
            p.set_cliff_texture(15);
            points.push(p);
        }
    }
    w3e_rs::Terrain {
        version: 11,
        tileset: b'L',
        custom_tilesets: 1,
        ground,
        cliffs: ["CLdi", "CLgr"].iter().map(|s| Rawcode::parse(s).expect("four characters")).collect(),
        width: w,
        height: h,
        offset_x: -(n.width as f32) * 64.0,
        offset_y: -(n.height as f32) * 64.0,
        points,
    }
}

/// The map's strings, by their `TRIGSTR_` number.
pub const STRINGS: [(u32, &str); 6] = [
    (1, "Just another Warcraft III map"),
    (2, "Unknown"),
    (3, "Nondescript"),
    (4, "Any"),
    (5, "Player 1"),
    (6, "Force 1"),
];

/// The info: its name, author, description and suggested players
/// `TRIGSTR_`s of [`STRINGS`], the playable area and the camera bounds,
/// World Editor's flags for a new map (masked areas partially visible,
/// the properties menu opened, waves on cliff and rolling shores, The
/// Frozen Throne, item classification), the fog's, one player (a human,
/// Player 1) and one force of everyone.
pub fn info(n: &NewMap) -> w3i_rs::Info {
    let trig = |k: u32| format!("TRIGSTR_{k:03}");
    let mut i = w3i_rs::Info::new(if n.reforged { 31 } else { 25 });
    i.editor_version = if n.reforged { 6116 } else { 6072 };
    if n.reforged {
        i.game_version = [1, 32, 10, 18820];
    }
    i.name = trig(1);
    i.author = trig(2);
    i.description = trig(3);
    i.players_recommended = trig(4);
    let [left, right, bottom, top] = BOUNDARY;
    let (w, h) = (n.width as i32, n.height as i32);
    let (ox, oy) = (-(n.width as f32) * 64.0, -(n.height as f32) * 64.0);
    let x = |cells: i32| cells as f32 * 128.0 + ox;
    let y = |cells: i32| cells as f32 * 128.0 + oy;
    // Left bottom, right top, left top, right bottom.
    i.camera_bounds = [x(left + 4), y(bottom + 2), x(w - right - 4), y(h - top - 2), x(left + 4), y(h - top - 2), x(w - right - 4), y(bottom + 2)];
    i.camera_complements = BOUNDARY;
    i.playable_width = w - left - right;
    i.playable_height = h - bottom - top;
    i.flags = 0x10 | 0x400 | 0x800 | 0x1000 | 0x4000 | 0x8000;
    i.tileset = b'L';
    i.fog = w3i_rs::Fog { style: 0, start_z: 3000.0, end_z: 5000.0, density: 0.5, color: [0, 0, 0, 255] };
    i.water_color = [255, 255, 255, 255];
    i.camera_distance = [1250, 1250];
    i.camera_min_distance = 1250;
    i.players = vec![w3i_rs::Player { number: 0, kind: 1, race: 1, name: trig(5), ..Default::default() }];
    i.forces = vec![w3i_rs::Force { flags: 0, players: u32::MAX, name: trig(6) }];
    i
}

/// The strings' file.
pub fn strings() -> String {
    STRINGS.iter().map(|(k, s)| format!("STRING {k}\r\n{{\r\n{s}\r\n}}\r\n\r\n")).collect()
}

/// Every file of a new map `n`, by its name in the map.
pub fn files(n: &NewMap) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    if n.width < 32 || n.height < 32 || n.width > 480 || n.height > 480 || n.width % 32 != 0 || n.height % 32 != 0 {
        return Err(format!("a map is 32 to 480 cells each way, a multiple of 32 ({} by {} isn't)", n.width, n.height));
    }
    let info = info(n);
    let layout = doo_rs::Layout::from_w3i_version(info.version);
    let (version, subversion) = (8, 11);
    let doodads = doo_rs::Doodads { version, subversion, layout, doodads: Vec::new(), special_version: 0, specials: Vec::new() };
    let units = doo_rs::Units { version, subversion, layout, units: Vec::new() };
    Ok(vec![
        ("war3map.w3e", terrain(n).to_bytes().map_err(|e| e.to_string())?),
        ("war3map.w3i", info.to_bytes().map_err(|e| e.to_string())?),
        ("war3map.wts", strings().into_bytes()),
        ("war3map.doo", doodads.to_bytes().map_err(|e| e.to_string())?),
        ("war3mapUnits.doo", units.to_bytes().map_err(|e| e.to_string())?),
    ])
}

/// A new map's [`files`] written into `root`: a folder (made when
/// missing) or a map (inside it, as any change to it). A file the root
/// has already is left as it is: a new map is made only where there's
/// none.
pub fn write(root: &std::path::Path, n: &NewMap) -> Result<(), String> {
    let made = files(n)?;
    if wc3_server::map::is_map_name(root) {
        let mut fs = wc3_server::mapfs::MapFs::default();
        for (name, bytes) in made {
            let path = root.join(name);
            if fs.stat(&path).is_ok() {
                continue;
            }
            fs.write(&path, bytes, true, false).map_err(|e| format!("{}: {e:?}", path.display()))?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    for (name, bytes) in made {
        let path = root.join(name);
        if path.exists() {
            continue;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "newmap.test.rs"]
mod tests;
