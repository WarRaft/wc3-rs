//! Symmetry: areas of the terrain's grid, each a kind (left and right
//! mirrored, top and bottom, or the four quarters) and on or off, where
//! an edit is made again in its mirrors: a brush laid, a thing placed or
//! pasted, a thing deleted with its twins. Kept in `symmetry.bni` beside
//! `wc3.bni` (an editor's aid, not the map's), written at once.
//!
//! No cycle can happen: a mirror's copy is never mirrored again; and a
//! point in more than one area is mirrored by one, the last of the list
//! that's on and has it (the panel's lowest, drawn over the others), so
//! overlapping areas don't make copies of copies either.

/// How an area mirrors what's done in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Left and right: over its upright middle line.
    Vertical,
    /// Top and bottom: over its level middle line.
    Horizontal,
    /// The four quarters: left and right, top and bottom, and across.
    Quad,
}

impl Kind {
    pub const NAMES: [&'static str; 3] = ["vertical", "horizontal", "quad"];

    pub fn of(n: u8) -> Kind {
        match n {
            1 => Kind::Horizontal,
            2 => Kind::Quad,
            _ => Kind::Vertical,
        }
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    fn named(name: &str) -> Option<Kind> {
        Kind::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.trim())).map(|i| Kind::of(i as u8))
    }
}

/// An area: its name, kind, whether it's on, and its box: the corners
/// of the grid (cells) left, bottom, right, top.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub name: String,
    pub kind: Kind,
    pub on: bool,
    pub cells: [i32; 4],
}

/// A mirror: x turned over, y turned over (both: across).
pub type Flip = (bool, bool);

impl Area {
    fn has(&self, x: f32, y: f32) -> bool {
        let [l, b, r, t] = self.cells.map(|v| v as f32);
        x >= l && x <= r && y >= b && y <= t
    }

    /// The mirrors it makes of what's done.
    pub fn flips(&self) -> &'static [Flip] {
        match self.kind {
            Kind::Vertical => &[(true, false)],
            Kind::Horizontal => &[(false, true)],
            Kind::Quad => &[(true, false), (false, true), (true, true)],
        }
    }

    /// `(x, y)` (cells) in the mirror `flip`.
    pub fn mirror(&self, (x, y): (f32, f32), (fx, fy): Flip) -> (f32, f32) {
        let [l, b, r, t] = self.cells.map(|v| v as f32);
        (if fx { l + r - x } else { x }, if fy { b + t - y } else { y })
    }
}

/// A facing (radians) in the mirror `flip`: turned over as the place is.
pub fn facing(a: f32, (fx, fy): Flip) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = if fx { PI - a } else { a };
    let a = if fy { -a } else { a };
    a.rem_euclid(TAU)
}

/// The area that mirrors what's done at `(x, y)` (cells): the last on
/// that has it.
pub fn area_at(areas: &[Area], x: f32, y: f32) -> Option<&Area> {
    areas.iter().rev().find(|a| a.on && a.has(x, y))
}

/// Where what's done at `(x, y)` (cells) is done again, each with its
/// mirror; a mirror on the point itself (on a middle line) left out.
pub fn images(areas: &[Area], x: f32, y: f32) -> Vec<((f32, f32), Flip)> {
    let Some(a) = area_at(areas, x, y) else { return Vec::new() };
    a.flips()
        .iter()
        .map(|f| (a.mirror((x, y), *f), *f))
        .filter(|((mx, my), _)| (mx - x).abs() > 1e-3 || (my - y).abs() > 1e-3)
        .collect()
}

/// The pairs of areas (their places in the list) that overlap, both on.
pub fn overlaps(areas: &[Area]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (i, a) in areas.iter().enumerate() {
        for (j, b) in areas.iter().enumerate().skip(i + 1) {
            let [al, ab, ar, at] = a.cells;
            let [bl, bb, br, bt] = b.cells;
            if a.on && b.on && al < br && bl < ar && ab < bt && bb < at {
                out.push((i as u32, j as u32));
            }
        }
    }
    out
}

/// The areas of `symmetry.bni`'s text, in its order: a section each,
/// `kind=`, `box=` four numbers, `on=` 1 or 0. A section without a box
/// isn't one.
pub fn read(text: &str) -> Vec<Area> {
    let mut out: Vec<Area> = Vec::new();
    let mut current: Option<Area> = None;
    let push = |a: Option<Area>, out: &mut Vec<Area>| {
        if let Some(a) = a.filter(|a| a.cells[0] < a.cells[2] && a.cells[1] < a.cells[3]) {
            out.push(a);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            push(current.take(), &mut out);
            current = Some(Area { name: name.trim().to_string(), kind: Kind::Vertical, on: true, cells: [0; 4] });
            continue;
        }
        let (Some(a), Some((key, value))) = (current.as_mut(), line.split_once('=')) else { continue };
        match key.trim().to_ascii_lowercase().as_str() {
            "kind" => a.kind = Kind::named(value).unwrap_or(a.kind),
            "on" => a.on = value.trim() != "0",
            "box" => {
                let v: Vec<i32> = value.split_whitespace().filter_map(|n| n.parse().ok()).collect();
                if let [l, b, r, t] = v[..] {
                    a.cells = [l.min(r), b.min(t), l.max(r), b.max(t)];
                }
            }
            _ => {}
        }
    }
    push(current, &mut out);
    out
}

/// `symmetry.bni`'s text of `areas`.
pub fn write(areas: &[Area]) -> String {
    let mut out = String::from("; The World Editor's symmetry: what's done in an area is done again in its mirrors.\n; kind: vertical (left and right), horizontal (top and bottom), quad (the four quarters);\n; box: the grid's corners left bottom right top; on: 1 or 0. The last area on that has a point mirrors it.\n");
    for a in areas {
        let [l, b, r, t] = a.cells;
        out += &format!("\n[{}]\nkind={}\nbox={l} {b} {r} {t}\non={}\n", a.name, Kind::NAMES[a.kind.index() as usize], u8::from(a.on));
    }
    out
}

#[cfg(test)]
#[path = "symmetry.test.rs"]
mod tests;
