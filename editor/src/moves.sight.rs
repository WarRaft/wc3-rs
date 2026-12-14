//! What each player sees, for the Console view. As 1.26a has it (wc3-run's
//! `tests/maps/code-sight`): the ground is cells of 128, each masked, fogged
//! or seen; what's seen is looked at anew each 0.4 s, what's put by the code
//! (the fog's state, a modifier made, a unit made) at once. A unit's sight
//! is a circle of cells round its own; by day and by night, going from one
//! to the other in time. In its way (`tests/maps/code-trees`, and Game.dll's
//! own code, 0x6F409E00): each cell has a height, its cliff's and the tree's
//! (the gate's, the creeps' building's) in it; the circle's cells come from
//! the middle out, each with two nearer ones it's seen past, and one higher
//! than the unit's ground is seen itself and hides what's past it. It's kept
//! only if the code asks of it.

use super::*;
use crate::console::Map;

/// How often it's looked at.
const EACH: f64 = 0.4;
const CELL: f64 = 128.0;
/// How fast sight becomes the night's or the day's, a second.
const CHANGES: f64 = 200.0;
/// How many cells the units (not the buildings) see of a player the map
/// hasn't.
const NO_ONES: i64 = 4;
/// How high a cliff's level is.
const LEVEL: f64 = 128.0;
/// `FOG_OF_WAR_...`.
const MASKED: u8 = 1;
const FOGGED: u8 = 2;
const SEEN: u8 = 4;
/// How many players see by their units.
const PLAYERS: i64 = 12;
/// `ALLIANCE_SHARED_VISION`.
const SHARED: i64 = 5;

/// Does this native ask what's seen?
pub(super) fn asks(name: &str) -> bool {
    matches!(name, "IsVisibleToPlayer" | "IsFoggedToPlayer" | "IsMaskedToPlayer" | "IsLocationVisibleToPlayer" | "IsLocationFoggedToPlayer" | "IsLocationMaskedToPlayer" | "IsUnitVisible" | "IsUnitFogged" | "IsUnitMasked" | "IsUnitInvisible" | "IsUnitDetected")
}

#[derive(Debug, Clone, Copy)]
enum Area {
    Round([f64; 2], f64),
    Rect([f64; 4]),
}

#[derive(Debug, Clone)]
struct Modifier {
    player: i64,
    state: u8,
    area: Area,
    shared: bool,
    /// Over what the units see.
    over: bool,
    on: bool,
    gone: bool,
}

/// A circle's cell, from its middle, and the two it's seen past.
#[derive(Debug)]
struct Node {
    at: [i64; 2],
    past: [usize; 2],
}

/// How wide a circle is, by its rows: the game's, drawn by eighths.
fn rows(r: i64) -> Vec<i64> {
    let mut out = vec![0; (2 * r + 1) as usize];
    let put = |out: &mut Vec<i64>, row: i64, wide: i64| [r - row, r + row].into_iter().for_each(|i| out[i as usize] = wide);
    put(&mut out, 0, r);
    let (mut x, mut y, mut d, mut n, mut next) = (0, r, 3 - 2 * r, 0, 1);
    while x <= y {
        if d < 0 {
            d += 4 * x + 6;
        } else {
            put(&mut out, r - n, x);
            while next <= x {
                put(&mut out, next, r - n);
                next += 1;
            }
            d += 4 * (x - y) + 10;
            (n, y) = (n + 1, y - 1);
        }
        x += 1;
    }
    out
}

/// A circle's cells: the nine in the middle, then ring by ring.
fn circle(r: i64) -> Vec<Node> {
    let wide = rows(r);
    let mut out: Vec<Node> = (0..9).map(|i| Node { at: [i % 3 - 1, i / 3 - 1], past: [0; 2] }).collect();
    let mut of: HashMap<[i64; 2], usize> = out.iter().enumerate().map(|(i, n)| (n.at, i)).collect();
    // (Out, along.)
    const WAYS: [([i64; 2], [i64; 2]); 8] = [([0, -1], [1, 0]), ([0, 1], [-1, 0]), ([1, 0], [0, 1]), ([-1, 0], [0, -1]), ([0, -1], [-1, 0]), ([0, 1], [1, 0]), ([1, 0], [0, -1]), ([-1, 0], [0, 1])];
    for ring in 1..=r {
        for (way, (to, along)) in WAYS.iter().enumerate() {
            // (The four last haven't their ends: so it is in the game.)
            let far = wide[(r - ring) as usize].min(ring);
            let steps = if way < 4 { 0..=far } else { 1..=far - 1 };
            for s in steps {
                let at: [i64; 2] = std::array::from_fn(|i| to[i] * ring + along[i] * s);
                if of.contains_key(&at) {
                    continue;
                }
                let near = std::array::from_fn(|i| at[i] - to[i]);
                let by = std::array::from_fn(|i| near[i] - along[i]);
                let past = if s == 0 { [near; 2] } else if s == ring { [by; 2] } else { [near, by] };
                let Some(past) = past.iter().map(|p| of.get(p).copied()).collect::<Option<Vec<_>>>() else { continue };
                of.insert(at, out.len());
                out.push(Node { at, past: [past[0], past[1]] });
            }
        }
    }
    out
}

/// The small circles have gaps.
fn small(r: i64) -> Option<&'static [[i64; 2]]> {
    match r {
        0 => Some(&[]),
        1 => Some(&[[-1, -1], [0, -1], [-1, 0], [0, 0]]),
        2 => Some(&[[0, -2], [-1, -1], [0, -1], [-2, 0], [-1, 0], [0, 0], [2, 0], [0, 2]]),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub(super) struct Sight {
    /// Does the code ask of it?
    used: bool,
    no_fog: bool,
    no_mask: bool,
    /// Each player's cells, the bottom left's first.
    cells: HashMap<i64, Vec<u8>>,
    wide: usize,
    high: usize,
    from: [f64; 2],
    /// How high each cell is: what's in it higher than the unit's hides
    /// what's past it.
    heights: Vec<f64>,
    /// The units (buildings) in the way: their heights, where.
    stand: HashMap<usize, ([f64; 2], f64)>,
    /// The circles seen, by their cells' count.
    circles: HashMap<i64, Rc<Vec<Node>>>,
    /// How far a unit sees now, as it changes.
    far: HashMap<usize, f64>,
    modifiers: Vec<Modifier>,
    /// Units whose sight is another's too.
    lent: HashSet<(usize, i64)>,
    /// How many times it's been looked at.
    looks: f64,
}

impl Sight {
    /// Kept if the code asks of it.
    pub(super) fn asked(used: bool) -> Sight {
        Sight { used, ..Sight::default() }
    }

    fn cell(&self, at: [f64; 2]) -> [i64; 2] {
        std::array::from_fn(|i| ((at[i] - self.from[i]) / CELL).floor() as i64)
    }

    fn at(&self, [x, y]: [i64; 2]) -> Option<usize> {
        ((0..self.wide as i64).contains(&x) && (0..self.high as i64).contains(&y)).then(|| y as usize * self.wide + x as usize)
    }

    fn put(&mut self, player: i64, cells: &[usize], state: u8) {
        let all = self.cells.entry(player).or_insert_with(|| vec![MASKED; self.wide * self.high]);
        cells.iter().for_each(|c| all[*c] = state);
    }

    /// A place's cells, as a modifier has them.
    fn area(&self, area: Area) -> Vec<usize> {
        match area {
            Area::Rect([l, b, r, t]) => {
                let ([l, b], [r, t]) = (self.cell([l, b]), self.cell([r, t]));
                (b..t).flat_map(|y| (l..r).map(move |x| [x, y])).filter_map(|c| self.at(c)).collect()
            }
            Area::Round(at, far) => {
                let [x, y] = self.cell(at);
                let r = (far / CELL).floor() as i64;
                if let Some(small) = small(r) {
                    return small.iter().filter_map(|[a, b]| self.at([x + a, y + b])).collect();
                }
                // (Never its northmost row.)
                let wide = rows(r);
                (-r..r).flat_map(|b| { let w = wide[(b + r) as usize]; (-w..=w).map(move |a| [x + a, y + b]) }).filter_map(|c| self.at(c)).collect()
            }
        }
    }

    /// The cells one so high sees from there; None: flying, over all.
    fn seen(&mut self, at: [f64; 2], r: i64, high: Option<f64>) -> Vec<usize> {
        let [x, y] = self.cell(at);
        if let Some(small) = small(r) {
            return small.iter().filter_map(|[a, b]| self.at([x + a, y + b])).collect();
        }
        let Some(own) = high else {
            let wide = rows(r);
            return (-r..=r).flat_map(|b| { let w = wide[(b + r) as usize]; (-w..=w).map(move |a| [x + a, y + b]) }).filter_map(|c| self.at(c)).collect();
        };
        let circle = self.circles.entry(r).or_insert_with(|| Rc::new(circle(r))).clone();
        // What's past each: 1 hidden, 2 off the map.
        let mut past = vec![0u8; circle.len()];
        let mut out = Vec::new();
        // (By the map's edge the middle's cells are taken one by one, the
        // last ones off it wherever they are: a fault of the game's.)
        let off = x < r || y < r || x + r >= self.wide as i64 || y + r >= self.high as i64;
        past[..9].fill(if off { 2 } else { 0 });
        let middle = circle[..9].iter().filter_map(|n| self.at([x + n.at[0], y + n.at[1]]));
        for (i, c) in middle.enumerate() {
            past[i] = u8::from(self.heights[c] > own);
            out.push(c);
        }
        for (i, n) in circle.iter().enumerate().skip(9) {
            past[i] = past[n.past[0]] | past[n.past[1]];
            if past[i] & 2 != 0 {
                continue;
            }
            let Some(c) = self.at([x + n.at[0], y + n.at[1]]) else {
                past[i] |= 2;
                continue;
            };
            if past[i] == 0 {
                out.push(c);
            }
            past[i] |= u8::from(self.heights[c] > own);
        }
        out
    }

    /// What a place is to a player: seen, fogged, masked.
    fn state(&self, player: i64, at: [f64; 2]) -> u8 {
        // (The creeps see all.)
        if player >= PLAYERS {
            return SEEN;
        }
        let is = self.at(self.cell(at)).map_or(MASKED, |c| self.cells.get(&player).map_or(MASKED, |all| all[c]));
        match is {
            MASKED if !self.no_mask => MASKED,
            _ if self.no_fog => SEEN,
            MASKED => FOGGED,
            s => s,
        }
    }
}

impl Run<'_> {
    /// The map's ground, the units it begins with.
    pub(super) fn sight_begins(&mut self) {
        let Some(t) = self.defs.map().and_then(|m| m.grounds.terrain.as_ref()).filter(|_| self.sight.used) else { return };
        let s = &mut self.sight;
        (s.wide, s.high) = ((t.width as usize).saturating_sub(1), (t.height as usize).saturating_sub(1));
        s.from = [t.offset_x, t.offset_y].map(f64::from);
        s.heights = (0..s.wide * s.high)
            .map(|c| {
                let (x, y) = ((c % s.wide) as u32, (c / s.wide) as u32);
                let all = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| t.point(x + a, y + b).map_or(0, |p| p.layer_height()));
                f64::from(all.into_iter().max().unwrap_or(0)) * LEVEL
            })
            .collect();
        for t in 0..self.trees.all.len() {
            self.in_the_way(t);
        }
        self.looks_round();
    }

    /// The next look, if there's any.
    pub(super) fn next_sight(&self) -> Option<f64> {
        (self.sight.used && self.sight.wide > 0).then_some((self.sight.looks + 1.0) * EACH)
    }

    /// Time for a look.
    pub(super) fn looks_again(&mut self) {
        self.sight.looks += 1.0;
        let Some(map) = self.defs.map() else { return };
        let night = self.night().0;
        for u in 0..self.units.all.len() {
            let to = map.sees(&self.units.all[u], night);
            self.sight.far.entry(u).and_modify(|f| *f = if *f < to { (*f + CHANGES * EACH).min(to) } else { (*f - CHANGES * EACH).max(to) }).or_insert(to);
        }
        self.looks_round();
    }

    /// The cliff level there: the nearest point's to the pathing's cell.
    pub(super) fn cliff(&self, at: [f64; 2]) -> Option<u8> {
        let t = self.defs.map()?.grounds.terrain.as_ref()?;
        let from = [t.offset_x, t.offset_y].map(f64::from);
        let cell = |i: usize, last: u32| ((((at[i] - from[i]) / 32.0).floor() * 32.0 + 16.0) / CELL).round().clamp(0.0, f64::from(last.saturating_sub(1))) as u32;
        t.point(cell(0, t.width), cell(1, t.height)).map(|p| p.layer_height())
    }

    /// How high the ground is there: the nearest point's cliff, a bridge's.
    pub(super) fn level(&self, at: [f64; 2]) -> f64 {
        let ground = self.cliff(at).map_or(0.0, f64::from) * LEVEL;
        ground + self.trees.all.iter().filter_map(|t| t.deck(at)).fold(0.0, f64::max)
    }

    /// Does one stand on a bridge?
    fn on_deck(&self, at: [f64; 2]) -> bool {
        self.trees.all.iter().any(|t| t.deck(at).is_some())
    }

    /// A destructable that stands is in sight's way.
    pub(super) fn in_the_way(&mut self, t: usize) {
        self.tree_changed(t);
        let t = &self.trees.all[t];
        if t.life > 0.0 {
            self.heightens(t.at, t.high);
        }
    }

    /// Its height changed: whatever else is there.
    pub(super) fn way_is(&mut self, t: usize) {
        let (at, high) = (self.trees.all[t].at, self.trees.all[t].high);
        let is = self.level(at) + high;
        if let Some(c) = self.sight.at(self.sight.cell(at)) {
            self.sight.heights[c] = is;
        }
    }

    pub(super) fn out_of_the_way(&mut self, t: usize) {
        self.tree_changed(t);
        self.lowers(self.trees.all[t].at, self.trees.all[t].high);
    }

    fn heightens(&mut self, at: [f64; 2], high: f64) {
        let is = self.level(at) + high;
        if let Some(c) = self.sight.at(self.sight.cell(at)) {
            self.sight.heights[c] = self.sight.heights[c].max(is);
        }
    }

    /// Its ground alone (another's as high there goes with it; a bridge's
    /// removed stays: so the game has it).
    fn lowers(&mut self, at: [f64; 2], high: f64) {
        let ground = self.level(at);
        if let Some(c) = self.sight.at(self.sight.cell(at)).filter(|c| self.sight.heights[*c] <= ground + high) {
            self.sight.heights[c] = ground;
        }
    }

    /// The buildings come and gone since.
    fn buildings(&mut self) {
        let Some(map) = self.defs.map() else { return };
        for u in 0..self.units.all.len() {
            let high = map.unit_high(&self.units.all[u]);
            match (high > 0.0 && self.there_is(u), self.sight.stand.get(&u).copied()) {
                (true, None) => {
                    let at = self.units.all[u].at;
                    self.heightens(at, high);
                    self.sight.stand.insert(u, (at, high));
                }
                (false, Some((at, high))) => {
                    self.lowers(at, high);
                    self.sight.stand.remove(&u);
                }
                _ => {}
            }
        }
    }

    fn looks_round(&mut self) {
        self.buildings();
        self.sight.cells.values_mut().flatten().filter(|c| **c == SEEN).for_each(|c| *c = FOGGED);
        self.modifies(false);
        for u in 0..self.units.all.len() {
            self.sees(u);
        }
        self.modifies(true);
    }

    /// What one sees is seen by its player, by those who share it.
    pub(super) fn sees(&mut self, u: usize) {
        let Some(map) = self.defs.map().filter(|_| self.sight.used && self.sight.wide > 0 && self.there_is(u)) else { return };
        let me = &self.units.all[u];
        let (at, owner) = (me.at, me.owner);
        let far = self.sight.far.get(&u).copied().unwrap_or_else(|| map.sees(me, self.night().0));
        let r = if owner >= PLAYERS || map.plays(owner) || map.is_type(me, 2) { (far / CELL + 0.5).floor() as i64 } else { NO_ONES };
        let high = (!map.is_type(me, 3)).then(|| {
            let own = self.level(at);
            // (On a bridge, as high as its cell.)
            let cell = self.sight.at(self.sight.cell(at)).filter(|_| self.on_deck(at));
            cell.map_or(own, |c| own.max(self.sight.heights[c]))
        });
        let cells = self.sight.seen(at, r, high);
        self.sight.far.insert(u, far);
        for p in (0..PLAYERS).filter(|p| *p == owner || self.allied(owner, *p, SHARED) || self.sight.lent.contains(&(u, *p))).collect::<Vec<_>>() {
            self.sight.put(p, &cells, SEEN);
        }
    }

    fn modifies(&mut self, over: bool) {
        for m in self.sight.modifiers.clone().iter().filter(|m| m.on && !m.gone && m.over == over) {
            self.modified(m);
        }
    }

    fn modified(&mut self, m: &Modifier) {
        let cells = self.sight.area(m.area);
        for p in (0..16).filter(|p| *p == m.player || m.shared && self.allied(m.player, *p, SHARED)).collect::<Vec<_>>() {
            self.sight.put(p, &cells, m.state);
        }
    }

    /// Has the player one near that sees the unseen?
    fn detected(&self, map: &Map, u: usize, player: i64) -> bool {
        (0..self.units.all.len()).any(|w| self.there_is(w) && self.units.all[w].owner == player && map.detects(&self.units.all[w]).is_some_and(|far| {
            let [a, b] = [u, w].map(|u| self.units.all[u].at);
            (a[0] - b[0]).hypot(a[1] - b[1]) <= far
        }))
    }

    /// A native of these; None: it's none.
    pub(super) fn sights(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let player = |i: usize| if let Some(Some(Val::Player(p))) = v.get(i) { Some(*p) } else { None };
        let on = |i: usize| if let Some(Some(Val::Bool(b))) = v.get(i) { Some(*b) } else { None };
        let modifier = || if let Some(Some(Val::Fog(m))) = v.first() { Some(*m) } else { None };
        Some(match name {
            "ConvertFogState" => if let Some(Some(Val::Int(i))) = v.first() { Some(Val::Const(*i)) } else { None },
            "GetTerrainCliffLevel" => {
                let at = [real(0)?, real(1)?];
                self.cliff(at).map(|l| Val::Int(i64::from(l)))
            }
            "IsFogEnabled" => Some(Val::Bool(!self.sight.no_fog)),
            "IsFogMaskEnabled" => Some(Val::Bool(!self.sight.no_mask)),
            "FogEnable" | "FogMaskEnable" => {
                let off = !on(0)?;
                *if name == "FogEnable" { &mut self.sight.no_fog } else { &mut self.sight.no_mask } = off;
                None
            }
            "IsVisibleToPlayer" | "IsFoggedToPlayer" | "IsMaskedToPlayer" => {
                let is = self.sight.state(player(2)?, [real(0)?, real(1)?]);
                (self.sight.wide > 0).then(|| Val::Bool(is == if name.starts_with("IsV") { SEEN } else if name.starts_with("IsF") { FOGGED } else { MASKED }))
            }
            "IsUnitVisible" | "IsUnitFogged" | "IsUnitMasked" | "IsUnitInvisible" | "IsUnitDetected" => {
                let u = match v.first()? {
                    Some(Val::Unit(u)) if !self.units.all[*u].gone => *u,
                    Some(Val::Unit(_) | Val::Null) => return Some(Some(Val::Bool(false))),
                    _ => return Some(None),
                };
                let (p, map) = (player(1)?, self.defs.map()?);
                let own = self.units.all[u].owner == p;
                let detected = self.detected(map, u, p);
                if name == "IsUnitDetected" {
                    return Some(Some(Val::Bool(detected)));
                }
                if self.sight.wide == 0 {
                    // (No terrain: nothing's known of the fog.)
                    return Some((name == "IsUnitInvisible").then(|| Val::Bool(!own && !detected && map.hidden(&self.units.all[u]))));
                }
                let is = self.sight.state(p, self.units.all[u].at);
                let seen = own || is == SEEN && (detected || !map.hidden(&self.units.all[u]));
                Some(Val::Bool(match name {
                    "IsUnitVisible" => seen,
                    "IsUnitInvisible" => !seen,
                    "IsUnitFogged" => !own && is == FOGGED,
                    _ => !own && is == MASKED,
                }))
            }
            "UnitShareVision" => {
                if let (Some(Some(Val::Unit(u))), Some(p), Some(is)) = (v.first(), player(1), on(2)) {
                    if is { self.sight.lent.insert((*u, p)) } else { self.sight.lent.remove(&(*u, p)) };
                }
                None
            }
            "SetFogStateRect" | "SetFogStateRadius" | "CreateFogModifierRect" | "CreateFogModifierRadius" => {
                let rect = name.ends_with("Rect");
                let area = if rect { self.sides(v.get(2)).map(Area::Rect) } else { real(2).zip(real(3)).zip(real(4)).map(|((x, y), r)| Area::Round([x, y], r)) };
                let state = if let Some(Some(Val::Const(s))) = v.get(1) { Some(*s as u8) } else { None };
                let next = if rect { 3 } else { 5 };
                let (Some(area), Some(player), Some(state)) = (area, player(0), state) else {
                    self.note(line, "whose fog, or where, isn't known without the game: it stays as it was");
                    return Some(None);
                };
                let m = Modifier { player, state, area, shared: on(next) == Some(true), over: on(next + 1) == Some(true), on: false, gone: false };
                // (One made is as if it were on, till the next look.)
                if self.sight.wide > 0 {
                    self.modified(&m);
                }
                if name.starts_with("Set") {
                    return Some(None);
                }
                self.sight.modifiers.push(m);
                Some(Val::Fog(self.sight.modifiers.len() - 1))
            }
            "FogModifierStart" | "FogModifierStop" | "DestroyFogModifier" => {
                if let Some(m) = modifier() {
                    let m = &mut self.sight.modifiers[m];
                    m.on = name == "FogModifierStart";
                    m.gone |= name == "DestroyFogModifier";
                }
                None
            }
            _ => return None,
        })
    }

    pub(super) fn fog_gone(&self, m: usize) -> bool {
        self.sight.modifiers[m].gone
    }
}
