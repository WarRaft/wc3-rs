//! Changing the terrain with brushes, as World Editor's terrain palette
//! does: a tool, a brush (a circle `size` cells across, its strength),
//! laid on the ground where the ray from the camera meets it, again and
//! again while the mouse is held (a stroke). Every stroke can be undone
//! and redone. Heights are the points' (`war3map.w3e`: 512 a layer).
//!
//! - **Raise, Lower**: the ground up or down, most in the middle (a
//!   cosine falloff), `strength` layers a step there.
//! - **Plateau**: to the height the stroke started on.
//! - **Smooth**: each point toward the average of it and its neighbours.
//! - **Ripple**: rings of waves around the brush's middle, a crest and a
//!   trough every half of its radius, `strength` layers high in the
//!   middle and less to its edge (the falloff's); a stroke dragged
//!   leaves the ground in waves. World Editor's own Ripple isn't known
//!   (HiveWE has none either): this is ours.
//! - **Texture**: the points' ground texture, a tile id of the palette's
//!   (added to the terrain's list when it isn't there and there's room),
//!   its variation `variation`, or (-1) one at random as World Editor
//!   gives them (`ground_variation`), when the texture is new there
//!   (or, asked to, where it was already: `Brush::again`).
//! - **Cliff up, Cliff down**: the points' cliff layer to the one the
//!   stroke started on, one up or down, in the cliff texture `value`;
//!   the cliff variation `variation` (0-7) on the corners under it and
//!   around (a cliff's piece has its cell's bottom left corner's), or
//!   (-1) at random 0-2 as World Editor's, on a corner its layer changed.
//! - **Water, Dry**: water shown or not on the points.
//! - **Pathing replace, Pathing on, Pathing off** (`war3map.wpm`, four
//!   cells a terrain cell, as HiveWE's `PathingBrush`): the brush's
//!   `flags` (2 no walking, 4 no flying, 8 no building) replacing the
//!   three, added or removed on the cells in it (circle, square or
//!   diamond, snapped to the pathing grid), `0x80` kept in step with
//!   no walking on dry land.

use parser_rs::bin::Rawcode;
use w3e_rs::ramps::Ramps;
use w3e_rs::{Point, Terrain};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Plateau,
    Smooth,
    Texture,
    CliffUp,
    CliffDown,
    Water,
    Dry,
    PathingOn,
    PathingOff,
    /// A ramp down a cliff, toward the brush's middle (HiveWE's
    /// `CliffOperator::update_ramp`).
    Ramp,
    /// World Editor's shallow and deep water: the cliff a layer or two
    /// down, water over it a layer or two above the ground (HiveWE's
    /// `cliff_operation::shallow_water`, `deep_water`).
    ShallowWater,
    DeepWater,
    /// Blight, not by a cliff (HiveWE's blight texture); a texture laid
    /// takes it off.
    Blight,
    /// World Editor's boundary: cells (their bottom left corners'
    /// flag) nothing passes, and taken off again (HiveWE's
    /// `add_boundary`, `remove_boundary`, a cell brush).
    BoundaryOn,
    BoundaryOff,
    /// World Editor's Apply Height Noise: each point up or down at random,
    /// `strength` layers at most in the middle (the falloff's).
    Noise,
    /// Rings of waves around the middle (ours: World Editor's Ripple isn't
    /// known).
    Ripple,
    /// HiveWE's `PathingBrush::Operation::replace`: the three pathing flags
    /// (`NO_WALK | NO_FLY | NO_BUILD`) replaced by the brush's `flags`.
    PathingReplace,
}

/// The tools by their code on the wire.
pub const TOOLS: [Tool; 20] = [
    Tool::Raise,
    Tool::Lower,
    Tool::Plateau,
    Tool::Smooth,
    Tool::Texture,
    Tool::CliffUp,
    Tool::CliffDown,
    Tool::Water,
    Tool::Dry,
    Tool::PathingOn,
    Tool::PathingOff,
    Tool::Ramp,
    Tool::ShallowWater,
    Tool::DeepWater,
    Tool::Blight,
    Tool::BoundaryOn,
    Tool::BoundaryOff,
    Tool::Noise,
    Tool::Ripple,
    Tool::PathingReplace,
];

/// The flags a pathing brush edits (`wpm_rs`: 2 no walking, 4 no flying, 8 no building).
pub const PATHING_MASK: u8 = wpm_rs::NO_WALK | wpm_rs::NO_FLY | wpm_rs::NO_BUILD;

/// World Editor's and HiveWE's brush shapes (`Brush::Shape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Circle = 0,
    Square = 1,
    Diamond = 2,
    /// Drawn by cells (its `mask`), stretched over its size.
    Mask = 3,
}

/// The shapes' names in commands, tools and `brushes.bni`, by their bytes.
pub const SHAPES: [&str; 4] = ["circle", "square", "diamond", "mask"];

impl Shape {
    pub fn from_byte(b: u8) -> Shape {
        match b {
            1 => Shape::Square,
            2 => Shape::Diamond,
            3 => Shape::Mask,
            _ => Shape::Circle,
        }
    }

    /// How far `(dx, dy)` is from the brush's middle, by its shape.
    pub fn distance(self, dx: f32, dy: f32) -> f32 {
        match self {
            Shape::Circle => (dx * dx + dy * dy).sqrt(),
            Shape::Square => dx.abs().max(dy.abs()),
            Shape::Diamond => dx.abs() + dy.abs(),
            // (A drawn one's reach is `Shape::reach`'s; as wide as a square.)
            Shape::Mask => dx.abs().max(dy.abs()),
        }
    }

    /// How far `(dx, dy)` is from the middle if a brush of this shape (`r`
    /// from its middle to its edge; `mask` its cells, if it's drawn) reaches
    /// it: a drawn one's cells all as the middle (laid alike), the rest by
    /// their shape.
    pub fn reach(self, mask: &[u8], dx: f32, dy: f32, r: f32) -> Option<f32> {
        if self != Shape::Mask {
            let d = self.distance(dx, dy);
            return (d <= r).then_some(d);
        }
        let n = (mask.len() as f64).sqrt() as usize;
        if n == 0 || n * n != mask.len() || dx.abs() > r || dy.abs() > r {
            return None;
        }
        let cell = |v: f32| (((v + r) / (2.0 * r).max(1e-6) * n as f32).floor() as usize).min(n - 1);
        (mask[cell(dy) * n + cell(dx)] != 0).then_some(0.0)
    }

    /// A brush's shape as commands and tools give it: `shape` (a circle
    /// without it), a drawn one's cells from `mask`: its rows, the north
    /// first, `#` (or `x`, `1`) a cell on, a list or a string split by `/`;
    /// kept as a brush has them (rows from the south, square, [`MASK_MAX`]
    /// across at most).
    pub fn read(c: &serde_json::Value) -> Result<(Shape, Vec<u8>), String> {
        use serde_json::Value;
        let name = c.get("shape").and_then(Value::as_str).unwrap_or(SHAPES[0]);
        let at = SHAPES.iter().position(|s| *s == name).ok_or_else(|| format!("no shape {name}: {}", SHAPES.join(", ")))?;
        let shape = Shape::from_byte(at as u8);
        if shape != Shape::Mask {
            return Ok((shape, Vec::new()));
        }
        let rows: Vec<String> = match c.get("mask") {
            None => return Err("`mask` (the drawn shape's rows) is missing".into()),
            Some(Value::String(t)) => t.split('/').map(str::to_string).collect(),
            Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or("`mask`: rows of text")).collect::<Result<_, _>>()?,
            Some(_) => return Err("`mask`: rows of text, # a cell on".into()),
        };
        let n = rows.len().max(rows.iter().map(|r| r.chars().count()).max().unwrap_or(0));
        if n == 0 || n > MASK_MAX {
            return Err(format!("`mask`: 1 to {MASK_MAX} cells across, not {n}"));
        }
        let mut cells = vec![0u8; n * n];
        for (k, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                cells[(n - 1 - k) * n + x] = u8::from(matches!(ch, '#' | 'x' | 'X' | '1'));
            }
        }
        Ok((shape, cells))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    pub tool: Tool,
    /// Across, in cells.
    pub size: f32,
    /// Raise and Lower: layers a step in the middle; Smooth: how far
    /// toward the average (0-1).
    pub strength: f32,
    /// Texture: the tile id; Cliff: the cliff texture (an index into the
    /// terrain's, or -1 to keep each point's).
    pub texture: Option<Rawcode>,
    pub cliff: i32,
    /// Pathing: the flags set or cleared.
    pub flags: u8,
    /// Texture: the ground variation (0-17); Cliff, water: the cliff
    /// variation (0-7); -1 at random, as World Editor's.
    pub variation: i32,
    /// Cliff, water: the corners around pulled to within two layers of the
    /// brush's (World Editor's); off, only the brush's own change, and a
    /// step of three layers or more has no cliff model: a hole.
    pub pull: bool,
    /// Texture, at random: a corner that has the texture already is given
    /// a variation again too, once a stroke; off (World Editor's), only
    /// where the texture is new.
    pub again: bool,
    /// Its shape, `size` across.
    pub shape: Shape,
    /// A drawn shape's cells (`Shape::Mask`): `n` by `n`, a byte each (0
    /// off), rows from the south; empty: none drawn.
    pub mask: Vec<u8>,
}

/// The most cells a drawn brush is across.
pub const MASK_MAX: usize = 16;

impl Brush {
    /// How far `(dx, dy)` is from the brush's middle, by its shape: a
    /// circle's distance, a square's larger of the two, a diamond's sum.
    pub fn distance(&self, dx: f32, dy: f32) -> f32 {
        self.shape.distance(dx, dy)
    }

    /// Whether the brush reaches `(dx, dy)`, and how far that is ([`Shape::reach`]).
    pub fn reach(&self, dx: f32, dy: f32, r: f32) -> Option<f32> {
        self.shape.reach(&self.mask, dx, dy, r)
    }
}

/// A stroke going on.
#[derive(Debug, Clone)]
struct Stroke {
    before: Snapshot,
    label: String,
    /// The height (Plateau) or layer (Cliff) the stroke started on.
    start: Option<i32>,
    /// The corners given a variation at random in it (`Brush::again`).
    varied: std::collections::HashSet<usize>,
}

/// What an edit changed, as it was before: the terrain's points and
/// ground list, the doodads, the units.
#[derive(Debug, Clone)]
pub enum Snapshot {
    Terrain(Vec<Point>, Vec<Rawcode>),
    Doodads(Vec<doo_rs::Doodad>),
    /// `war3map.doo`'s special doodads (`crate::specials`).
    Specials(Vec<doo_rs::Special>),
    Units(Vec<doo_rs::Unit>),
    Regions(Vec<w3r_rs::Region>),
    Cameras(Vec<w3c_rs::Camera>),
    Sounds(Vec<w3s_rs::Sound>),
    /// A kind's object data, whole (`None`: the map had no file).
    Objects(w3abdhqtu_rs::Kind, Option<w3abdhqtu_rs::ObjectData>),
    /// The map's strings' text, whole (`placed::Files::strings`).
    Strings(Option<(String, bool)>),
    /// The map's info (`war3map.w3i`), whole.
    Info(Box<Option<w3i_rs::Info>>),
    /// Several, undone as one (an object pasted and the strings it
    /// copied).
    Many(Vec<Snapshot>),
    Pathing(Vec<u8>),
    /// The pathing with what it's the difference from and the tiles' own
    /// (`placed::Files`), as one: a save or a tile's pathing set between
    /// two steps changes what a painted cell means.
    Laid(Box<Laid>),
    /// The whole terrain (the tile setter's: its list, cliffs, tileset).
    Whole(Box<Terrain>),
    /// The gameplay constants' or the game interface's text, whole
    /// (`placed::Files::books`).
    Book(crate::constants::Book, Option<String>),
}

/// The pathing of `placed::Files`, whole.
#[derive(Debug, Clone)]
pub struct Laid {
    pathing: Option<wpm_rs::Pathing>,
    made: Option<wpm_rs::Pathing>,
    paint: crate::pathing::Manual,
    specials: bool,
    tiles: wc3_server::tile_pathing::Rules,
}

impl Laid {
    pub fn of(files: &crate::placed::Files) -> Snapshot {
        Snapshot::Laid(Box::new(Laid { pathing: files.pathing.clone(), made: files.pathing_made.clone(), paint: files.paint.clone(), specials: files.specials_laid, tiles: files.tile_pathing.clone() }))
    }
}

impl Snapshot {
    /// What it's of, said: the files it changes.
    pub fn about(&self) -> String {
        match self {
            Snapshot::Terrain(..) => "terrain".into(),
            Snapshot::Whole(_) => "the whole terrain".into(),
            Snapshot::Doodads(_) => "doodads and destructables".into(),
            Snapshot::Specials(_) => "cliff doodads".into(),
            Snapshot::Units(_) => "units and items".into(),
            Snapshot::Regions(_) => "regions".into(),
            Snapshot::Cameras(_) => "cameras".into(),
            Snapshot::Sounds(_) => "sounds".into(),
            Snapshot::Objects(kind, _) => format!("object data ({kind:?})"),
            Snapshot::Strings(_) => "strings".into(),
            Snapshot::Info(_) => "the map's info".into(),
            Snapshot::Many(all) => {
                let mut said: Vec<String> = Vec::new();
                for a in all.iter().map(Snapshot::about) {
                    if !said.contains(&a) {
                        said.push(a);
                    }
                }
                said.join(" + ")
            }
            Snapshot::Pathing(_) | Snapshot::Laid(_) => "pathing".into(),
            Snapshot::Book(b, _) => format!("{b:?}"),
        }
    }
}

/// Which files have changes not saved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dirty {
    pub terrain: bool,
    pub doodads: bool,
    pub units: bool,
    pub regions: bool,
    pub pathing: bool,
    /// `war3map.w3c`.
    pub cameras: bool,
    /// `war3map.w3s`.
    pub sounds: bool,
    /// The object data's files: a bit each, by `objdata::KINDS`' order.
    pub objects: u8,
    /// `war3map.wts`.
    pub strings: bool,
    /// `war3map.w3i` (its playable area, its tileset).
    pub info: bool,
    /// `war3map.shd`, a root's own (`[build] keep=`).
    pub shadows: bool,
    /// `war3mapMisc.txt`, `war3mapSkin.txt` (`constants::BOOKS`).
    pub books: [bool; 2],
    /// The minimap's picture and icons to be made again: what they show
    /// changed and they aren't written yet into `.generated` (one that
    /// couldn't be stays due).
    pub minimap: bool,
    /// The shadows (`war3map.shd`) the same, by the terrain and the doodads.
    pub baked: bool,
}

impl Dirty {
    pub fn any(self) -> bool {
        self.terrain || self.doodads || self.units || self.regions || self.pathing || self.cameras || self.sounds || self.objects != 0 || self.strings || self.info || self.shadows || self.books.iter().any(|b| *b) || self.minimap || self.baked
    }
}

/// What an undo or redo works on.
pub struct Target<'a> {
    pub terrain: &'a mut Terrain,
    pub files: &'a mut crate::placed::Files,
    /// The map's info (`war3map.w3i`).
    pub info: &'a mut Option<w3i_rs::Info>,
}

/// The changes: undo and redo, what's unsaved.
#[derive(Debug, Default)]
pub struct Edits {
    /// Each step with its name (the history window's).
    undo: Vec<(Snapshot, String)>,
    redo: Vec<(Snapshot, String)>,
    stroke: Option<Stroke>,
    /// The name of the next step recorded (what's being done, set by the
    /// dispatcher from the message); empty: by what it changes.
    pub label: String,
    /// Grows at each change of the history: told again when it has.
    pub generation: u64,
    /// Changes since the last save (or the files as read).
    pub dirty: Dirty,
    seed: u32,
}

impl Edits {
    /// A number below `n`, the next of the brushes' own sequence.
    fn roll(&mut self, n: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.seed >> 16) % n
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// How many undos there are (a stroke going on ended first).
    pub fn depth(&mut self) -> usize {
        self.end();
        self.undo.len()
    }

    /// The undos recorded since there were `depth` joined into one, undone
    /// together (the last first).
    pub fn join(&mut self, depth: usize) {
        self.end();
        if self.undo.len() > depth + 1 {
            let all = self.undo.split_off(depth);
            let label = all[0].1.clone();
            self.undo.push((Snapshot::Many(all.into_iter().map(|(s, _)| s).collect()), label));
        }
    }

    /// The history: what each undo takes back, the next last (a stroke
    /// going on the next), and each redo, the next last.
    pub fn history(&self) -> (Vec<String>, Vec<String>) {
        let mut undo: Vec<String> = self.undo.iter().map(|(_, l)| l.clone()).collect();
        undo.extend(self.stroke.as_ref().map(|s| s.label.clone()));
        (undo, self.redo.iter().map(|(_, l)| l.clone()).collect())
    }

    /// What the next undo (or redo) takes back: the files it's of, said
    /// (`None`: nothing to take back); a stroke going on is the next.
    pub fn next(&self, redo: bool) -> Option<String> {
        if redo {
            self.redo.last().map(|(_, l)| l.clone())
        } else {
            self.stroke.as_ref().map(|s| s.label.clone()).or(self.undo.last().map(|(_, l)| l.clone()))
        }
    }

    /// Lays `brush` at `(x, y)` (cells) on `t`, a step of the stroke
    /// (`start`: its first). The error says why nothing changed (the
    /// terrain's list of textures full).
    pub fn apply(&mut self, t: &mut Terrain, x: f32, y: f32, brush: &Brush, start: bool) -> Result<(), String> {
        if start || self.stroke.is_none() {
            self.end();
            self.stroke = Some(Stroke { before: Snapshot::Terrain(t.points.clone(), t.ground.clone()), label: std::mem::take(&mut self.label), start: None, varied: Default::default() });
        }
        let v = t.flags_version();
        let (w, h) = (t.width as i64, t.height as i64);
        let r = (brush.size / 2.0).max(0.5);
        // The smallest is the corner (or the cell) nearest: a circle one
        // cell across would have none between them.
        let mouse = (x, y);
        let (x, y) = match brush.tool {
            _ if r > 0.5 || brush.shape == Shape::Mask => (x, y),
            Tool::BoundaryOn | Tool::BoundaryOff => (x.floor() + 0.5, y.floor() + 0.5),
            _ => ((x + 0.5).floor(), (y + 0.5).floor()),
        };
        let at = |px: i64, py: i64| (py * w + px) as usize;
        let nearest = (x.round() as i64).clamp(0, w - 1);
        let nearest_y = (y.round() as i64).clamp(0, h - 1);
        let stroke = self.stroke.as_mut().unwrap();
        let start_value = *stroke.start.get_or_insert_with(|| {
            let p = &t.points[at(nearest, nearest_y)];
            match brush.tool {
                Tool::Plateau => p.height as i32,
                Tool::CliffUp => (p.layer_height() as i32 + 1).min(15),
                Tool::CliffDown => (p.layer_height() as i32 - 1).max(0),
                // Into water: a layer or two down; from the other water:
                // the cliff a layer the other way, its surface kept.
                Tool::ShallowWater | Tool::DeepWater => {
                    // (By its cliff's layer, as the brush sets it: the
                    // ground's height under it may be anything.)
                    let deep = p.has_water(v) && water_layers(p) - (p.layer_height() as f32 - 2.0) > 1.5;
                    let l = p.layer_height() as i32;
                    match (brush.tool, p.has_water(v)) {
                        (Tool::ShallowWater, false) => l - 1,
                        (Tool::DeepWater, false) => l - 2,
                        (Tool::ShallowWater, true) if deep => l + 1,
                        (Tool::DeepWater, true) if !deep => l - 1,
                        _ => l,
                    }
                    .clamp(0, 15)
                }
                _ => 0,
            }
        });
        let texture = match (brush.tool, brush.texture) {
            (Tool::Texture, Some(id)) => Some(match t.ground.iter().position(|g| *g == id) {
                Some(i) => i,
                None if t.ground.len() < v.textures() => {
                    t.ground.push(id);
                    t.ground.len() - 1
                }
                None => {
                    let message = format!("The terrain has {} ground textures, as many as it can: {id} can't be added.", t.ground.len());
                    return Err(self.failed(start, message));
                }
            }),
            (Tool::Texture, None) => return Err(self.failed(start, "No texture picked.".into())),
            _ => None,
        };
        let before = t.points.clone();
        // The cliff brush's corners, to pull those around them after.
        let mut seeds = Vec::new();
        let (x0, x1) = (((x - r).floor() as i64).max(0), ((x + r).ceil() as i64).min(w - 1));
        let (y0, y1) = (((y - r).floor() as i64).max(0), ((y + r).ceil() as i64).min(h - 1));
        if matches!(brush.tool, Tool::BoundaryOn | Tool::BoundaryOff) {
            // The cells whose middle is under the brush.
            for py in y0..h - 1 {
                for px in x0..w - 1 {
                    if py > y1 || px > x1 || brush.reach(px as f32 + 0.5 - x, py as f32 + 0.5 - y, r).is_none() {
                        continue;
                    }
                    t.points[at(px, py)].set_boundary(v, brush.tool == Tool::BoundaryOn);
                }
            }
            self.dirty.terrain = true;
            return Ok(());
        }
        if brush.tool == Tool::Ramp {
            // Each corner under the brush: a ramp down from it, toward the
            // mouse; again while any's laid: one refused beside a ramp not
            // yet there may go now.
            let sign = |d: f32| if d > 0.0 { 1 } else if d < 0.0 { -1 } else { 0 };
            for _ in 0..4 {
                let mut laid = false;
                for py in y0..=y1 {
                    for px in x0..=x1 {
                        if brush.reach(px as f32 - x, py as f32 - y, r).is_some() {
                            laid |= whole_ramp_at(t, px, py, sign(mouse.0 - px as f32), sign(mouse.1 - py as f32));
                        }
                    }
                }
                if !laid {
                    break;
                }
            }
            self.dirty.terrain = true;
            return Ok(());
        }
        for py in y0..=y1 {
            for px in x0..=x1 {
                let Some(d) = brush.reach(px as f32 - x, py as f32 - y, r) else { continue };
                let falloff = 0.5 + 0.5 * (std::f32::consts::PI * d / r).cos();
                let i = at(px, py);
                let p = &mut t.points[i];
                let step = (brush.strength * 512.0 * falloff).round() as i32;
                match brush.tool {
                    Tool::Raise => p.height = (p.height as i32 + step).clamp(0, 0xFFFF) as u16,
                    Tool::Lower => p.height = (p.height as i32 - step).clamp(0, 0xFFFF) as u16,
                    Tool::Noise => {
                        // Up or down at random, as far as the step at most.
                        let n = self.roll(2 * step.max(0) as u32 + 1) as i32 - step.max(0);
                        p.height = (p.height as i32 + n).clamp(0, 0xFFFF) as u16;
                    }
                    Tool::Ripple => {
                        // A wave of length half the radius (a cell at least).
                        let length = (r / 2.0).max(1.0);
                        let wave = (std::f32::consts::TAU * d / length).cos();
                        p.height = (p.height as i32 + (step as f32 * wave).round() as i32).clamp(0, 0xFFFF) as u16;
                    }
                    Tool::Plateau => p.height = start_value.clamp(0, 0xFFFF) as u16,
                    Tool::Smooth => {
                        let mut sum = 0i64;
                        let mut n = 0i64;
                        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                            let (qx, qy) = (px + dx, py + dy);
                            if qx >= 0 && qy >= 0 && qx < w && qy < h {
                                sum += before[at(qx, qy)].height as i64;
                                n += 1;
                            }
                        }
                        let avg = sum as f32 / n as f32;
                        let k = (brush.strength * falloff).clamp(0.0, 1.0);
                        p.height = (p.height as f32 + (avg - p.height as f32) * k).round() as u16;
                    }
                    Tool::Texture => {
                        p.set_blight(v, false);
                        let new = p.texture(v) != texture.unwrap() as u16;
                        p.set_texture(v, texture.unwrap() as u16);
                        if brush.variation >= 0 {
                            p.set_ground_variation(brush.variation.min(17) as u8);
                        } else if (new || brush.again) && self.stroke.as_mut().is_none_or(|s| s.varied.insert(i)) {
                            // Not again on every step of a stroke.
                            p.set_ground_variation(ground_variation(self.roll(GROUND_CHANCES_SUM)));
                        }
                    }
                    Tool::CliffUp | Tool::CliffDown | Tool::ShallowWater | Tool::DeepWater => {
                        // A corner of another layer: no ramp's any more.
                        if p.layer_height() as i32 != start_value {
                            p.set_ramp(v, false);
                            if brush.variation < 0 {
                                p.set_cliff_variation(self.roll(3) as u8);
                            }
                        }
                        if brush.variation >= 0 {
                            p.set_cliff_variation(brush.variation.min(7) as u8);
                        }
                        p.set_layer_height(start_value as u8);
                        match brush.tool {
                            // Its surface a layer (shallow) or two (deep)
                            // above the ground's layer.
                            Tool::ShallowWater | Tool::DeepWater => {
                                let surface = start_value - if brush.tool == Tool::ShallowWater { 1 } else { 0 };
                                p.set_has_water(v, true);
                                p.set_water_height((surface * 512 + 0x2000).clamp(0, 0x3FFF) as u16);
                            }
                            _ => dry_under(p, v),
                        }
                        if brush.cliff >= 0 && (brush.cliff as usize) < t.cliffs.len() {
                            p.set_cliff_texture(brush.cliff as u8);
                        }
                        seeds.push((px, py));
                    }
                    Tool::Blight => {
                        // Not where a cliff is near (a corner of the 3 by 3
                        // around it a cliff's).
                        let near = (-1..=1).any(|dy| (-1..=1).any(|dx| cliff_corner(&before, w, h, px + dx, py + dy)));
                        if !near {
                            t.points[i].set_blight(v, true);
                        }
                    }
                    Tool::Water => p.set_has_water(v, true),
                    Tool::Dry => p.set_has_water(v, false),
                    // Not the terrain's: `pathing`; the ramps above.
                    Tool::PathingReplace | Tool::PathingOn | Tool::PathingOff | Tool::Ramp | Tool::BoundaryOn | Tool::BoundaryOff => {}
                }
            }
        }
        if !seeds.is_empty() {
            let cliff = (brush.cliff >= 0 && (brush.cliff as usize) < t.cliffs.len()).then_some(brush.cliff as u8);
            pull_nearby(t, &seeds, cliff, brush.pull);
            // The brush's own variation on the corners around too: a cliff's
            // piece has its cell's bottom left corner's, often outside it.
            if brush.variation >= 0 {
                for &(sx, sy) in &seeds {
                    for ny in (sy - 1).max(0)..=(sy + 1).min(h - 1) {
                        for nx in (sx - 1).max(0)..=(sx + 1).min(w - 1) {
                            t.points[at(nx, ny)].set_cliff_variation(brush.variation.min(7) as u8);
                        }
                    }
                }
            }
            clean_cliffs(t);
        }
        self.dirty.terrain = true;
        Ok(())
    }

    /// An edit of the things placed about to be made: what it changes, as
    /// it is, to undo it.
    pub fn record(&mut self, before: Snapshot) {
        self.end();
        self.mark(&before);
        let label = self.take_label(&before);
        self.undo.push((before, label));
        self.redo.clear();
        self.generation += 1;
    }

    /// The name of a step of `before`: the label set, else what it changes.
    fn take_label(&mut self, before: &Snapshot) -> String {
        let label = std::mem::take(&mut self.label);
        if label.is_empty() { before.about() } else { label }
    }

    /// The files `s` changes have changes not saved.
    fn mark(&mut self, s: &Snapshot) {
        match s {
            Snapshot::Terrain(..) | Snapshot::Whole(_) => self.dirty.terrain = true,
            Snapshot::Doodads(_) | Snapshot::Specials(_) => self.dirty.doodads = true,
            Snapshot::Units(_) => self.dirty.units = true,
            Snapshot::Regions(_) => self.dirty.regions = true,
            Snapshot::Cameras(_) => self.dirty.cameras = true,
            Snapshot::Sounds(_) => self.dirty.sounds = true,
            Snapshot::Objects(kind, _) => self.dirty.objects |= crate::objdata::bit(*kind),
            Snapshot::Strings(_) => self.dirty.strings = true,
            Snapshot::Book(b, _) => self.dirty.books[b.index()] = true,
            Snapshot::Info(_) => self.dirty.info = true,
            Snapshot::Pathing(_) | Snapshot::Laid(_) => self.dirty.pathing = true,
            Snapshot::Many(all) => all.iter().for_each(|s| self.mark(s)),
        }
    }

    /// A pathing brush's stroke about to start: the pathing as it is.
    pub fn pathing_start(&mut self, files: &crate::placed::Files) {
        self.end();
        self.stroke = Some(Stroke { before: Laid::of(files), label: std::mem::take(&mut self.label), start: None, varied: Default::default() });
    }

    /// Lays a pathing brush at `(x, y)` (terrain cells) on `p`, snapped to
    /// the pathing grid (four cells a terrain cell, as HiveWE's
    /// `PathingBrush`): its `flags` replacing the three (`PathingReplace`),
    /// added (`PathingOn`) or removed (`PathingOff`) on the cells in its
    /// shape, `0x80` kept in step with `NO_WALK` on dry land.
    pub fn pathing(&mut self, p: &mut wpm_rs::Pathing, x: f32, y: f32, brush: &Brush, start: bool) {
        if start || self.stroke.is_none() {
            self.end();
            self.stroke = Some(Stroke { before: Snapshot::Pathing(p.cells.clone()), label: std::mem::take(&mut self.label), start: None, varied: Default::default() });
        }
        let n = (brush.size * 4.0).round().max(1.0) as i64;
        let x0 = (x * 4.0 - n as f32 / 2.0 + 0.5).floor() as i64;
        let y0 = (y * 4.0 - n as f32 / 2.0 + 0.5).floor() as i64;
        let c = (n - 1) as f32 / 2.0;
        let limit = (n / 2) as f32 + 1e-4;
        let mask = brush.flags & PATHING_MASK;
        let (w, h) = (p.width as i64, p.height as i64);
        for j in 0..n {
            let py = y0 + j;
            if py < 0 || py >= h {
                continue;
            }
            for i in 0..n {
                let px = x0 + i;
                if px < 0 || px >= w {
                    continue;
                }
                // A drawn shape stretched over the n by n cells; the rest by theirs.
                let off = if brush.shape == Shape::Mask {
                    let m = (brush.mask.len() as f64).sqrt() as i64;
                    m == 0 || m * m != brush.mask.len() as i64 || brush.mask[((j * m / n) * m + i * m / n) as usize] == 0
                } else {
                    brush.distance(i as f32 - c, j as f32 - c) > limit
                };
                if off {
                    continue;
                }
                let cell = &mut p.cells[(py * w + px) as usize];
                match brush.tool {
                    Tool::PathingReplace => *cell = (*cell & !PATHING_MASK) | mask,
                    Tool::PathingOn => *cell |= mask,
                    Tool::PathingOff => *cell &= !mask,
                    _ => {}
                }
                if *cell & wpm_rs::NO_WALK != 0 && *cell & wpm_rs::NO_WATER != 0 {
                    *cell |= wpm_rs::BOUNDARY;
                } else {
                    *cell &= !wpm_rs::BOUNDARY;
                }
            }
        }
        self.dirty.pathing = true;
    }

    /// A step that changed nothing: a stroke it started is no stroke.
    fn failed(&mut self, start: bool, message: String) -> String {
        if start {
            self.stroke = None;
        }
        message
    }

    /// Nothing to undo or redo any more (a resize's: as World Editor's,
    /// the changes before it can't be undone over it).
    pub fn forget(&mut self) {
        self.stroke = None;
        self.undo.clear();
        self.redo.clear();
        self.generation += 1;
    }

    /// The doodads as they were before the stroke going on moved them
    /// (with the ground under them): undone with it. Only the first
    /// call of a stroke counts (later ones are the stroke's own moves).
    pub fn stroke_doodads(&mut self, before: &[doo_rs::Doodad]) {
        self.stroke_with(|s| matches!(s, Snapshot::Doodads(_)), || Snapshot::Doodads(before.to_vec()));
    }

    /// The special doodads as they were before the stroke going on, as
    /// [`stroke_doodads`](Self::stroke_doodads).
    pub fn stroke_specials(&mut self, before: &[doo_rs::Special]) {
        self.stroke_with(|s| matches!(s, Snapshot::Specials(_)), || Snapshot::Specials(before.to_vec()));
    }

    /// `more` undone with a terrain stroke, unless one that `is` it already is.
    fn stroke_with(&mut self, is: impl Fn(&Snapshot) -> bool, more: impl FnOnce() -> Snapshot) {
        let Some(stroke) = self.stroke.as_mut() else { return };
        if let Snapshot::Terrain(..) = stroke.before {
            let terrain = std::mem::replace(&mut stroke.before, Snapshot::Many(Vec::new()));
            stroke.before = Snapshot::Many(vec![terrain]);
        }
        let Snapshot::Many(all) = &mut stroke.before else { return };
        if !all.iter().any(is) {
            all.push(more());
            self.dirty.doodads = true;
        }
    }

    /// A stroke of the terrain begun, not by a brush.
    pub fn begin(&mut self, t: &Terrain) {
        self.end();
        self.stroke = Some(Stroke { before: Snapshot::Terrain(t.points.clone(), t.ground.clone()), label: std::mem::take(&mut self.label), start: None, varied: Default::default() });
        self.dirty.terrain = true;
    }

    /// The stroke done: it can be undone.
    pub fn end(&mut self) {
        if let Some(s) = self.stroke.take() {
            let label = if s.label.is_empty() { s.before.about() } else { s.label };
            self.undo.push((s.before, label));
            self.redo.clear();
            self.generation += 1;
        }
    }

    /// What was undone isn't to be done again (an edit taken back as it was made).
    pub fn no_redo(&mut self) {
        self.redo.clear();
        self.generation += 1;
    }

    /// Back to before the last edit: what it was of (the snapshot of
    /// the state undone, for redo), or `None` with nothing to undo.
    pub fn undo(&mut self, target: Target) -> Option<Snapshot> {
        self.end();
        let (before, label) = self.undo.pop()?;
        let now = self.swap(before, target);
        self.redo.push((now.clone(), label));
        self.generation += 1;
        Some(now)
    }

    pub fn redo(&mut self, target: Target) -> Option<Snapshot> {
        self.end();
        let (after, label) = self.redo.pop()?;
        let now = self.swap(after, target);
        self.undo.push((now.clone(), label));
        self.generation += 1;
        Some(now)
    }

    /// Puts `s` in place; what was there.
    fn swap(&mut self, s: Snapshot, t: Target) -> Snapshot {
        match s {
            Snapshot::Terrain(points, ground) => {
                self.dirty.terrain = true;
                Snapshot::Terrain(std::mem::replace(&mut t.terrain.points, points), std::mem::replace(&mut t.terrain.ground, ground))
            }
            Snapshot::Whole(terrain) => {
                self.dirty.terrain = true;
                Snapshot::Whole(Box::new(std::mem::replace(t.terrain, *terrain)))
            }
            Snapshot::Doodads(d) => {
                self.dirty.doodads = true;
                let file = t.files.doodads.get_or_insert_with(|| new_doodads(t.files.layout));
                Snapshot::Doodads(std::mem::replace(&mut file.doodads, d))
            }
            Snapshot::Specials(d) => {
                self.dirty.doodads = true;
                let file = t.files.doodads.get_or_insert_with(|| new_doodads(t.files.layout));
                Snapshot::Specials(std::mem::replace(&mut file.specials, d))
            }
            Snapshot::Units(u) => {
                self.dirty.units = true;
                let file = t.files.units.get_or_insert_with(|| new_units(t.files.layout));
                Snapshot::Units(std::mem::replace(&mut file.units, u))
            }
            Snapshot::Regions(r) => {
                self.dirty.regions = true;
                let file = t.files.regions.get_or_insert_with(w3r_rs::Regions::new);
                Snapshot::Regions(std::mem::replace(&mut file.regions, r))
            }
            Snapshot::Cameras(c) => {
                self.dirty.cameras = true;
                let file = t.files.cameras.get_or_insert_with(|| w3c_rs::Cameras::new(Default::default()));
                Snapshot::Cameras(std::mem::replace(&mut file.cameras, c))
            }
            Snapshot::Sounds(s) => {
                self.dirty.sounds = true;
                let file = t.files.sounds.get_or_insert_with(w3s_rs::Sounds::new);
                Snapshot::Sounds(std::mem::replace(&mut file.sounds, s))
            }
            Snapshot::Objects(kind, data) => {
                self.dirty.objects |= crate::objdata::bit(kind);
                let before = match data {
                    Some(d) => t.files.objects.insert(kind, d),
                    None => t.files.objects.remove(&kind),
                };
                Snapshot::Objects(kind, before)
            }
            Snapshot::Many(all) => {
                // Put back the last first; what each held, in that order: put
                // back the last first again (redo), the state they were made to.
                let back: Vec<Snapshot> = all.into_iter().rev().map(|s| self.swap(s, Target { terrain: &mut *t.terrain, files: &mut *t.files, info: &mut *t.info })).collect();
                Snapshot::Many(back)
            }
            Snapshot::Info(info) => {
                self.dirty.info = true;
                Snapshot::Info(Box::new(std::mem::replace(t.info, *info)))
            }
            Snapshot::Strings(text) => {
                self.dirty.strings = true;
                Snapshot::Strings(std::mem::replace(&mut t.files.strings, text))
            }
            Snapshot::Book(b, text) => {
                self.dirty.books[b.index()] = true;
                Snapshot::Book(b, std::mem::replace(&mut t.files.books[b.index()], text))
            }
            Snapshot::Pathing(cells) => {
                self.dirty.pathing = true;
                match t.files.pathing.as_mut() {
                    Some(p) => Snapshot::Pathing(std::mem::replace(&mut p.cells, cells)),
                    None => Snapshot::Pathing(cells),
                }
            }
            Snapshot::Laid(l) => {
                self.dirty.pathing = true;
                let now = Laid::of(t.files);
                (t.files.pathing, t.files.pathing_made, t.files.tile_pathing) = (l.pathing, l.made, l.tiles);
                (t.files.paint, t.files.specials_laid) = (l.paint, l.specials);
                now
            }
        }
    }
}

/// Is corner `(x, y)` a cliff's: its tile's (it the bottom left) corners
/// not all of one layer (HiveWE's `corner_cliff`)? Off the terrain: no.
fn cliff_corner(points: &[Point], w: i64, h: i64, x: i64, y: i64) -> bool {
    if x < 0 || y < 0 || x + 1 >= w || y + 1 >= h {
        return false;
    }
    let layer = |x: i64, y: i64| points[(y * w + x) as usize].layer_height();
    let l = layer(x, y);
    layer(x + 1, y) != l || layer(x, y + 1) != l || layer(x + 1, y + 1) != l
}

/// A corner's water surface and ground, in layers (HiveWE's
/// `corner_water_height`, `corner_final_ground_height`; the tileset's
/// water offset left out).
fn water_layers(p: &Point) -> f32 {
    crate::terrain::water_level(p)
}

fn ground_layers(p: &Point) -> f32 {
    crate::terrain::ground_height(p) + p.layer_height() as f32 - 2.0
}

/// Water under the ground now (its corner raised by a cliff): none.
pub(crate) fn dry_under(p: &mut Point, v: w3e_rs::Version) {
    if p.has_water(v) && water_layers(p) < ground_layers(p) {
        p.set_has_water(v, false);
    }
}

/// A cliff takes the blight off its corners.
pub(crate) fn clean_cliffs(t: &mut Terrain) {
    let v = t.flags_version();
    let (w, h) = (t.width as i64, t.height as i64);
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        if cliff_corner(&t.points, w, h, x, y) {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                t.points[((y + dy) * w + x + dx) as usize].set_blight(v, false);
            }
        }
    }
}

/// World Editor's ground variations and how often it gives each (in its
/// maps: the whole ones 0, 4, 8, 12 and the extended 16, 17 alike, each
/// first's three after it ever less; HiveWE's table has 0 twice for 17).
const GROUND_CHANCES: [(u8, u32); 18] = [
    (0, 85), (16, 85), (17, 85), (1, 10), (2, 4), (3, 1), (4, 85), (5, 10), (6, 4), (7, 1),
    (8, 85), (9, 10), (10, 4), (11, 1), (12, 85), (13, 10), (14, 4), (15, 1),
];
const GROUND_CHANCES_SUM: u32 = 570;

/// The ground variation a roll (below 570) gives.
pub fn ground_variation(roll: u32) -> u8 {
    let mut left = roll;
    for (n, chance) in GROUND_CHANCES {
        if left < chance {
            return n;
        }
        left -= chance;
    }
    0
}

/// The corners around those a cliff brush set (`seeds`), pulled to within
/// two layers of them, and those around them in turn, as HiveWE's
/// `CliffOperator::check_nearby`: a step of three layers has no model.
/// Those pulled are no ramp's; they and the seeds' neighbours take the
/// brush's cliff type (`cliff`), when it has one. Without `pull` (the
/// brush's, off) only that type is set, no layer.
pub(crate) fn pull_nearby(t: &mut Terrain, seeds: &[(i64, i64)], cliff: Option<u8>, pull: bool) {
    const MAX: i64 = 2;
    let v = t.flags_version();
    let (w, h) = (t.width as i64, t.height as i64);
    let at = |x: i64, y: i64| (y * w + x) as usize;
    let mut brushed = vec![false; t.points.len()];
    for &(x, y) in seeds {
        brushed[at(x, y)] = true;
    }
    // +1 pulls the corners too low up, -1 those too high down.
    for direction in [1i64, -1] {
        let mut stack: Vec<(i64, i64)> = seeds.to_vec();
        while let Some((cx, cy)) = stack.pop() {
            let target = t.points[at(cx, cy)].layer_height() as i64 - direction * MAX;
            for ny in (cy - 1).max(0)..=(cy + 1).min(h - 1) {
                for nx in (cx - 1).max(0)..=(cx + 1).min(w - 1) {
                    let i = at(nx, ny);
                    if let Some(c) = cliff {
                        t.points[i].set_cliff_texture(c);
                    }
                    if !pull || brushed[i] || direction * (t.points[i].layer_height() as i64 - target) >= 0 {
                        continue;
                    }
                    let p = &mut t.points[i];
                    p.set_layer_height(target.clamp(0, 15) as u8);
                    p.set_ramp(v, false);
                    stack.push((nx, ny));
                }
            }
        }
    }
}

/// [`ramp_at`], taken back where it leaves a cell the game has no model for
/// ([`Ramps::broken`]), as World Editor refuses such a one. Did it change
/// anything?
fn whole_ramp_at(t: &mut Terrain, i: i64, j: i64, horizontal: i64, vertical: i64) -> bool {
    let (w, h) = (t.width as i64, t.height as i64);
    // The corners it may change, and the cells those are seen in.
    let around = |by: i64| (((i - by).max(0), (i + by).min(w - 1)), ((j - by).max(0), (j + by).min(h - 1)));
    let ((x0, x1), (y0, y1)) = around(2);
    let row = |y: i64| (y * w + x0) as usize..(y * w + x1 + 1) as usize;
    let before: Vec<Vec<Point>> = (y0..=y1).map(|y| t.points[row(y)].to_vec()).collect();
    let broken = |t: &Terrain| {
        let ((x0, x1), (y0, y1)) = around(6);
        let ramps = Ramps::new(t);
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| ramps.broken(x as usize, y as usize)).count()
    };
    ramp_at(t, i, j, horizontal, vertical);
    if (y0..=y1).zip(&before).all(|(y, b)| t.points[row(y)] == b[..]) {
        return false;
    }
    let now = broken(t);
    if now > 0 {
        let after: Vec<Vec<Point>> = (y0..=y1).map(|y| t.points[row(y)].to_vec()).collect();
        let put = |t: &mut Terrain, rows: &[Vec<Point>]| (y0..=y1).zip(rows).for_each(|(y, r)| t.points[row(y)].copy_from_slice(r));
        put(t, &before);
        // Those that were there are no fault of this one.
        if now > broken(t) {
            return false;
        }
        put(t, &after);
    }
    true
}

/// A ramp from corner `(i, j)` down a layer, `horizontal` and `vertical`
/// its way (-1, 0, 1), as HiveWE's `CliffOperator::update_ramp` lays one:
/// across (three corners in a row), up (three in a column) or both (the
/// nine), where the two corners after it are a layer below and nothing
/// beside it is higher; the corners of an L between two filled.
fn ramp_at(t: &mut Terrain, i: i64, j: i64, horizontal: i64, vertical: i64) {
    let v = t.flags_version();
    let (w, h) = (t.width as i64, t.height as i64);
    let inside = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h;
    let at = |x: i64, y: i64| (y * w + x) as usize;
    let level = |t: &Terrain, x: i64, y: i64| if inside(x, y) { t.points[at(x, y)].layer_height() as i64 } else { i64::MIN };
    let is_ramp = |t: &Terrain, x: i64, y: i64| inside(x, y) && t.points[at(x, y)].ramp(v);
    let origin = level(t, i, j);
    let target = origin - 1;
    let tex = t.points[at(i, j)].cliff_texture();
    let valid = |t: &Terrain, x: i64, y: i64| inside(x, y) && level(t, x, y) == target;
    let direction = |t: &Terrain, dx: i64, dy: i64| -> bool {
        if (dx == 0 && dy == 0) || !inside(i + 2 * dx, j + 2 * dy) {
            return false;
        }
        if !(1..=2).all(|s| valid(t, i + s * dx, j + s * dy)) {
            return false;
        }
        // Nothing higher beside it.
        if level(t, i + dy, j + dx) > origin || level(t, i - dy, j - dx) > origin {
            return false;
        }
        // Not beside an edge whose ramp goes the other way alone.
        for side in [-1, 1] {
            if is_ramp(t, i, j + side) && (!is_ramp(t, i + dx, j + side + dy) || !is_ramp(t, i + 2 * dx, j + side + 2 * dy)) {
                return false;
            }
            if is_ramp(t, i + side, j) && (!is_ramp(t, i + side + dx, j + dy) || !is_ramp(t, i + side + 2 * dx, j + 2 * dy)) {
                return false;
            }
        }
        true
    };
    let across = horizontal != 0 && direction(t, horizontal, 0);
    let up = vertical != 0 && direction(t, 0, vertical);
    let diagonal = horizontal != 0 && vertical != 0 && (0..=2).all(|dx| (0..=2).all(|dy| (dx == 0 && dy == 0) || valid(t, i + dx * horizontal, j + dy * vertical)));
    let set = |t: &mut Terrain, x: i64, y: i64| {
        if inside(x, y) {
            let p = &mut t.points[at(x, y)];
            p.set_ramp(v, true);
            p.set_cliff_texture(tex);
        }
    };
    if across {
        for s in 0..=2 {
            set(t, i + s * horizontal, j);
        }
    }
    if up {
        for s in 0..=2 {
            set(t, i, j + s * vertical);
        }
    }
    if diagonal {
        for dx in 0..=2 {
            for dy in 0..=2 {
                set(t, i + dx * horizontal, j + dy * vertical);
            }
        }
    }
    // The middle of an L: its corner a ramp's too.
    if across || diagonal {
        for side in [1, -1] {
            if valid(t, i + horizontal, j + side) && (0..=2).all(|s| is_ramp(t, i + s, j)) && (1..=2).all(|s| is_ramp(t, i, j + s * side)) {
                let (x, y) = (i + horizontal, j + side);
                t.points[at(x, y)].set_ramp(v, true);
            }
        }
    }
    if up || diagonal {
        for side in [1, -1] {
            if valid(t, i + side, j + vertical) && (0..=2).all(|s| is_ramp(t, i, j + s)) && (1..=2).all(|s| is_ramp(t, i + s * side, j)) {
                let (x, y) = (i + side, j + vertical);
                t.points[at(x, y)].set_ramp(v, true);
            }
        }
    }
}

/// An empty `war3map.doo`, as The Frozen Throne writes it.
pub fn new_doodads(layout: doo_rs::Layout) -> doo_rs::Doodads {
    doo_rs::Doodads { version: 8, subversion: 11, layout, doodads: Vec::new(), special_version: 0, specials: Vec::new() }
}

/// An empty `war3mapUnits.doo`.
pub fn new_units(layout: doo_rs::Layout) -> doo_rs::Units {
    doo_rs::Units { version: 8, subversion: 11, layout, units: Vec::new() }
}

#[cfg(test)]
#[path = "edit.test.rs"]
mod tests;
