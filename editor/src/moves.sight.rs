//! What each player sees, for the Console view. As 1.26a has it (wc3-run's
//! `tests/maps/code-sight`): the ground is cells of 128, each masked, fogged
//! or seen; what's seen is looked at anew each 0.4 s, what's put by the code
//! (the fog's state, a modifier made, a unit made) at once. A unit's sight
//! is a circle of cells round its own, cut by higher ground; by day and by
//! night, going from one to the other in time. It's kept only if the code
//! asks of it.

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
/// `FOG_OF_WAR_...`.
const MASKED: u8 = 1;
const FOGGED: u8 = 2;
const SEEN: u8 = 4;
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
    /// Each cell's lowest, highest ground.
    levels: Vec<[u8; 2]>,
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
                // (The small ones have gaps.)
                let small: &[[i64; 2]] = match r {
                    1 => &[[-1, -1], [0, -1], [-1, 0], [0, 0]],
                    2 => &[[0, -2], [-1, -1], [0, -1], [-2, 0], [-1, 0], [0, 0], [2, 0], [0, 2]],
                    _ => &[],
                };
                if !small.is_empty() {
                    return small.iter().filter_map(|[a, b]| self.at([x + a, y + b])).collect();
                }
                // (Never its northmost row.)
                (-r..r).flat_map(|b| (-r..=r).map(move |a| [a, b])).filter(|[a, b]| a * a + b * b < r * r + r).filter_map(|[a, b]| self.at([x + a, y + b])).collect()
            }
        }
    }

    /// The cells one sees from there: flying, over all.
    fn seen(&self, at: [f64; 2], r: i64, flies: bool) -> Vec<usize> {
        let me = self.cell(at);
        let own = self.at(me).map_or(0, |c| self.levels[c][0]);
        let plain = flies || self.levels.iter().all(|l| l[1] <= own);
        let clear = |to: [i64; 2]| {
            let Some(c) = self.at(to) else { return false };
            if plain {
                return true;
            }
            let steps = (to[0] - me[0]).abs().max((to[1] - me[1]).abs()) * 4;
            self.levels[c][0] <= own
                && (1..steps).all(|i| {
                    let on = std::array::from_fn(|k| me[k] + ((to[k] - me[k]) as f64 * i as f64 / steps as f64).round() as i64);
                    on == to || on == me || self.at(on).is_none_or(|c| self.levels[c][1] <= own)
                })
        };
        (-r..=r)
            .flat_map(|b| (-r..=r).map(move |a| [a, b]))
            .filter(|[a, b]| a * a + b * b < (r * r + r - 1).max(1))
            .map(|[a, b]| [me[0] + a, me[1] + b])
            .filter(|c| clear(*c))
            .filter_map(|c| self.at(c))
            .collect()
    }

    /// What a place is to a player: seen, fogged, masked.
    fn state(&self, player: i64, at: [f64; 2]) -> u8 {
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
        s.levels = (0..s.wide * s.high)
            .map(|c| {
                let (x, y) = ((c % s.wide) as u32, (c / s.wide) as u32);
                let all = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| t.point(x + a, y + b).map_or(0, |p| p.layer_height()));
                [all.iter().copied().min().unwrap_or(0), all.iter().copied().max().unwrap_or(0)]
            })
            .collect();
        self.looks_round();
    }

    /// The next look, if there's any.
    pub(super) fn next_sight(&self) -> Option<f64> {
        (self.sight.used && self.sight.wide > 0).then(|| (self.sight.looks + 1.0) * EACH)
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

    fn looks_round(&mut self) {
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
        let r = if owner >= 12 || map.plays(owner) || map.is_type(me, 2) { (far / CELL - 0.5).ceil() as i64 } else { NO_ONES };
        let cells = self.sight.seen(at, r, map.is_type(me, 3));
        self.sight.far.insert(u, far);
        for p in (0..16).filter(|p| *p == owner || self.allied(owner, *p, SHARED) || self.sight.lent.contains(&(u, *p))).collect::<Vec<_>>() {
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
