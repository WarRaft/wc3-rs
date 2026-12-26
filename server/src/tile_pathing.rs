//! What the ground tiles forbid: the tables' word (`TerrainArt\Terrain.slk`
//! `walkable`, `flyable`, `buildable`) and the project's over it
//! (`tiles.bni` beside `wc3.bni`). Only an editor goes by them: the game
//! has `war3map.wpm`'s cells alone.
//!
//! A map's own `Terrain.slk` taken away takes what it said of its tiles
//! with it. So a project's table is remembered as long as it's there
//! (`Workspace::tables_changed`), and once it's gone the editor asks
//! whether the difference from the table that counts now goes to
//! `tiles.bni` (`ServerMsg::TilesLost`, `ClientMsg::KeepTiles`).

use std::collections::BTreeMap;
use std::path::Path;

/// The project's own, beside `wc3.bni`.
pub const FILE: &str = "tiles.bni";
pub const TABLE: &str = "TerrainArt\\Terrain.slk";

/// Tiles by id: what each forbids (`wpm_rs` flags).
pub type Rules = BTreeMap<String, u8>;

/// The numbers of a line, in their order.
const FLAGS: [u8; 3] = [wpm_rs::NO_WALK, wpm_rs::NO_FLY, wpm_rs::NO_BUILD];

/// `tiles.bni`: `[forbids]`, a tile's id and three numbers: walking,
/// flying, building, 1 forbidden (as `war3map.wpm`'s bits). A line that
/// isn't so is left out.
pub fn read(text: &str) -> Rules {
    let mut out = Rules::new();
    let mut ours = false;
    for line in text.lines().map(|l| l.split("//").next().unwrap_or("").trim()) {
        if line.starts_with('[') {
            ours = line.eq_ignore_ascii_case("[forbids]");
        } else if let Some((id, numbers)) = line.split_once('=').filter(|_| ours)
            && let Some(f) = flags(numbers)
        {
            out.insert(id.trim().to_string(), f);
        }
    }
    out
}

fn flags(numbers: &str) -> Option<u8> {
    let numbers: Vec<&str> = numbers.split(',').map(str::trim).collect();
    if numbers.len() != FLAGS.len() || numbers.iter().any(|n| !["0", "1"].contains(n)) {
        return None;
    }
    Some(numbers.iter().zip(FLAGS).filter(|(n, _)| **n == "1").fold(0, |all, (_, f)| all | f))
}

pub fn write(rules: &Rules) -> String {
    let mut out = String::from("// What a ground tile forbids wherever it lies, over Terrain.slk's:\n// tile=walking,flying,building (1 forbidden, 0 allowed)\n[forbids]\n");
    for (id, f) in rules {
        out += &format!("{}\n", line(id, *f));
    }
    out
}

/// A tile's line: `Oaby=0,0,1`.
pub fn line(id: &str, forbids: u8) -> String {
    let numbers: Vec<&str> = FLAGS.iter().map(|f| if forbids & f != 0 { "1" } else { "0" }).collect();
    format!("{id}={}", numbers.join(","))
}

/// `tiles.bni` of the project in `root`; none: no rules.
pub fn of(root: &Path) -> Rules {
    std::fs::read_to_string(root.join(FILE)).map(|t| read(&t)).unwrap_or_default()
}

/// What each tile of a `Terrain.slk` forbids: a 0 in its column.
pub fn of_table(text: &str) -> Rules {
    let table = slk_rs::Table::new(&slk_rs::parse(text));
    let column = |n: &str| (1..=table.cols()).find(|&c| table.text(1, c).trim().eq_ignore_ascii_case(n));
    let columns = ["walkable", "flyable", "buildable"].map(column);
    (2..=table.rows())
        .filter_map(|row| {
            let id = table.text(row, 1).trim().to_string();
            let no = |c: Option<u32>| c.is_some_and(|c| table.text(row, c).trim().parse::<f32>() == Ok(0.0));
            let forbids = columns.iter().zip(FLAGS).filter(|(c, _)| no(**c)).fold(0, |all, (_, f)| all | f);
            (!id.is_empty()).then_some((id, forbids))
        })
        .collect()
}

/// What's lost with the table `before` as `now` counts instead: its tiles
/// that forbade something else, as they were; not those `rules` has.
pub fn lost(before: &Rules, now: &Rules, rules: &Rules) -> Rules {
    before.iter().filter(|(id, f)| !rules.contains_key(*id) && now.get(*id).copied().unwrap_or(0) != **f).map(|(id, f)| (id.clone(), *f)).collect()
}

#[cfg(test)]
#[path = "tile_pathing.test.rs"]
mod tests;
