//! The ways units go, for the Console view: round the trees, the
//! buildings, those who stand ([`super::cells`] looks for them); where one
//! made, put where something stands comes to be. As 1.26a has them (wc3-run's
//! `tests/maps/code-ways`). A way's kept till something stands across it.
//! Those who meet: [`super::meets`]. Not there: a group's order keeps no formation, turning takes no time.

use std::cell::RefCell;

use super::cells::{self, Area, Cell, Cells, To, Who};
use super::meets::{Meet, TICK};
use super::orders::{At, Doing, Stage};
use super::*;
use crate::console::{Map, Stands};

/// A pathing's cell.
const CELL: f64 = 32.0;
/// How often what's across a way is looked for along it.
const STEP: f64 = 8.0;

type Point2 = [f64; 2];

/// One on its way.
#[derive(Debug)]
struct Plan {
    goal: Point2,
    near: f64,
    /// Where it's now; what's left, the last first.
    at: Point2,
    points: Vec<Point2>,
    left: f64,
    /// What's left of it where something new stands across: another way's
    /// looked for from there.
    halts: Option<f64>,
    who: Option<Who>,
    /// Does it come there?
    comes: bool,
}

/// What a tree, a building takes: the cells shut, those one walks on.
type Taken = (Vec<Cell>, Vec<Cell>);

#[derive(Debug, Default)]
pub(super) struct Ways {
    /// The map's; None: it isn't known.
    cells: RefCell<Option<Cells>>,
    ready: bool,
    from: Point2,
    trees: HashMap<usize, Taken>,
    /// The trees made, gone since.
    changed: Vec<usize>,
    /// Those removed, when: in the way till the time goes on.
    left: Vec<(usize, f64)>,
    builds: HashMap<usize, (Point2, String, Taken)>,
    stand: HashMap<usize, Area>,
    plans: RefCell<HashMap<usize, Plan>>,
    /// Those who stood till just now, when: so others see them then.
    stood: HashMap<usize, (Area, f64)>,
    /// Those who have met others on their way.
    pub(super) meets: HashMap<usize, Meet>,
    /// What the units' types take: how big, stopped by which flags; None:
    /// nothing (it flies, it's a building).
    kinds: RefCell<HashMap<String, Option<(usize, u8)>>>,
}

fn far(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Ways {
    pub(super) fn in_cells(&self, p: Point2) -> Point2 {
        [0, 1].map(|i| (p[i] - self.from[i]) / CELL)
    }

    fn in_world(&self, p: Point2) -> Point2 {
        [0, 1].map(|i| p[i] * CELL + self.from[i])
    }

    /// A unit's type's.
    pub(super) fn kind(&self, map: &Map, u: &Stands) -> Option<(usize, u8)> {
        let id = u.type_id();
        if let Some(k) = self.kinds.borrow().get(id) {
            return *k;
        }
        let is = map.takes_ground(u);
        self.kinds.borrow_mut().insert(id.to_string(), is);
        is
    }

    /// Where one goes next.
    pub(super) fn next_of(&self, u: usize) -> Option<Point2> {
        self.plans.borrow().get(&u)?.points.last().copied()
    }

    /// How many more turns it has.
    pub(super) fn points_of(&self, u: usize) -> usize {
        self.plans.borrow().get(&u).map_or(0, |p| p.points.len())
    }

    /// One goes no further.
    pub(super) fn ends(&mut self, u: usize) {
        if let Some(p) = self.plans.get_mut().get_mut(&u) {
            p.points.clear();
            (p.left, p.halts, p.comes) = (0.0, None, false);
        }
    }

    /// Something stands there now: those going across it go up to it, then
    /// another way.
    fn across(&mut self, of: &HashSet<Cell>) {
        let (Some(a), Some(b)) = (of.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1])]), of.iter().copied().reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])])) else { return };
        let from = self.from;
        // (Whoever's as big as can be.)
        let low = [0, 1].map(|i| (a[i] - 2) as f64 * CELL + from[i]);
        let high = [0, 1].map(|i| (b[i] + 3) as f64 * CELL + from[i]);
        for p in self.plans.get_mut().values_mut() {
            let Some(who) = p.who else { continue };
            let (mut at, mut left) = (p.at, p.left);
            'way: for to in p.points.iter().rev() {
                let long = far(at, *to);
                if crosses(at, *to, low, high) {
                    let mut gone = 0.0;
                    while gone < long {
                        let next = (gone + STEP).min(long);
                        let place = [0, 1].map(|i| (at[i] + (to[i] - at[i]) * next / long - from[i]) / CELL);
                        if cells::cells(cells::area(who.size, cells::cell(place))).any(|c| of.contains(&c)) {
                            let halts = left - gone;
                            p.halts = Some(p.halts.map_or(halts, |h| h.max(halts)));
                            break 'way;
                        }
                        gone = next;
                    }
                }
                left -= long;
                at = *to;
            }
        }
    }
}

/// Does a line go through a rect?
fn crosses(a: Point2, b: Point2, low: Point2, high: Point2) -> bool {
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for i in 0..2 {
        let by = b[i] - a[i];
        if by.abs() < 1e-9 {
            if a[i] < low[i] || a[i] > high[i] {
                return false;
            }
        } else {
            let (x, y) = ((low[i] - a[i]) / by, (high[i] - a[i]) / by);
            (from, to) = (from.max(x.min(y)), to.min(x.max(y)));
        }
    }
    from <= to
}

impl Run<'_> {
    /// A tree's made, or no more, or alive again.
    pub(super) fn tree_changed(&mut self, t: usize) {
        self.ways.changed.push(t);
        if self.trees.all[t].gone {
            self.ways.left.push((t, self.timers.clock));
        }
    }

    /// What stands now.
    pub(super) fn ways_now(&mut self) {
        let Some(map) = self.defs.map() else { return };
        if !self.ways.ready {
            self.ways.ready = true;
            let Some((from, wide, flags)) = map.ground_cells() else { return };
            self.ways.from = from;
            self.ways.cells = RefCell::new(Some(Cells::new(wide, flags)));
            self.ways.changed = (0..self.trees.all.len()).collect();
        }
        if self.ways.cells.get_mut().is_none() {
            return;
        }
        let mut new: HashSet<Cell> = HashSet::new();
        let now = self.timers.clock;
        self.ways.changed.extend(self.ways.left.iter().filter(|l| l.1 < now).map(|l| l.0));
        self.ways.left.retain(|l| l.1 >= now);
        for t in std::mem::take(&mut self.ways.changed) {
            let gone = self.trees.all[t].gone && !self.ways.left.iter().any(|l| l.0 == t);
            let is = map.tree_takes(&self.trees.all[t], |p| self.ways.in_cells(p)).filter(|_| !gone);
            let was = self.ways.trees.remove(&t);
            let Some(cells) = self.ways.cells.get_mut() else { return };
            if let Some((shut, decks)) = was {
                cells.build(&shut, &decks, false);
            }
            if let Some((shut, decks)) = is {
                cells.build(&shut, &decks, true);
                new.extend(&shut);
                self.ways.trees.insert(t, (shut, decks));
            }
        }
        self.ways.across(&new);
        for u in 0..self.units.all.len() {
            let me = &self.units.all[u];
            let there = self.there_is(u) && !self.works.inside(u);
            let built = there && map.built(me);
            let id = me.type_id();
            if self.ways.builds.get(&u).is_some_and(|b| !built || b.0 != me.at || b.1 != id)
                && let Some((_, _, (shut, decks))) = self.ways.builds.remove(&u)
                && let Some(cells) = self.ways.cells.get_mut()
            {
                cells.build(&shut, &decks, false);
            }
            if built && !self.ways.builds.contains_key(&u) {
                let of = map.building_takes(id, self.ways.in_cells(me.at));
                if let Some(cells) = self.ways.cells.get_mut() {
                    cells.build(&of.0, &of.1, true);
                }
                let new = of.0.iter().copied().collect();
                self.ways.builds.insert(u, (me.at, id.to_string(), of));
                self.ways.across(&new);
            }
            let is = if there && !built && !self.goes_now(map, u) { self.ways.kind(map, me).map(|(size, _)| cells::area(size, cells::cell(self.ways.in_cells(me.at)))) } else { None };
            let was = self.ways.stand.get(&u).copied();
            if was != is {
                let Some(cells) = self.ways.cells.get_mut() else { return };
                if let Some(a) = was {
                    self.ways.stand.remove(&u);
                    cells.put(a, false);
                    if is.is_none() && there {
                        self.ways.stood.insert(u, (a, now));
                    }
                }
                if let Some(a) = is {
                    self.ways.stand.insert(u, a);
                    cells.put(a, true);
                    // (Its own way is its own.)
                    let own = self.ways.plans.get_mut().remove(&u);
                    self.ways.across(&cells::cells(a).collect());
                    if let Some(p) = own {
                        self.ways.plans.get_mut().insert(u, p);
                    }
                }
            }
        }
    }

    /// Is one on its way?
    fn goes_now(&self, map: &Map, u: usize) -> bool {
        if self.attacks(u) {
            return self.seeks_far(map, u);
        }
        let Some(d) = self.orders.doing.get(&u) else { return false };
        let to = || far(self.units.all[u].at, self.goal(u, d)) > d.near + 1e-6;
        match d.stage {
            Stage::Going => to() && !map.stunned(&self.units.all[u]),
            Stage::There => matches!(d.at, At::Unit(_)) && to(),
            _ => false,
        }
    }

    fn goer(&self, map: &Map, u: usize) -> Option<Who> {
        let (size, by) = self.ways.kind(map, &self.units.all[u])?;
        Some(Who { size, by, own: self.ways.stand.get(&u).copied() })
    }

    /// Where there's room for one, there or nearest to it.
    pub(super) fn free_by(&mut self, map: &Map, u: usize, at: Point2) -> Point2 {
        let at = self.in_map(at);
        self.ways_now();
        let Some(mut who) = self.goer(map, u) else { return at };
        let Some(mut all) = self.ways.cells.take() else { return at };
        // (Those going are in the way too, here.)
        let others: Vec<Area> = (0..self.units.all.len())
            .filter(|w| *w != u && !self.ways.stand.contains_key(w) && self.there_is(*w) && !self.works.inside(*w))
            .filter_map(|w| {
                let (size, _) = self.ways.kind(map, &self.units.all[w])?;
                Some(cells::area(size, cells::cell(self.ways.in_cells(self.units.all[w].at))))
            })
            .collect();
        let own = who.own.take();
        others.iter().for_each(|a| all.put(*a, true));
        own.iter().for_each(|a| all.put(*a, false));
        // (As high: a bridge's deck, though it's just removed.)
        let high = |p: Point2| {
            let decks = self.ways.left.iter().filter_map(|l| self.trees.all[l.0].deck_was(p));
            decks.fold(self.level(p), |h, d| h.max(self.cliff(p).map_or(0.0, f64::from) * 128.0 + d))
        };
        let level = high(at);
        let is = all.room(&who, self.ways.in_cells(at), |c| high(self.ways.in_world(c.map(|v| v as f64 + 0.5))) == level);
        own.iter().for_each(|a| all.put(*a, true));
        others.iter().for_each(|a| all.put(*a, false));
        *self.ways.cells.get_mut() = Some(all);
        let is = self.ways.in_world(is);
        // (Just there, not by a sum of it.)
        if far(is, at) < 1e-6 { at } else { is }
    }

    /// One told to go from where a tree, a building stands: out of it.
    pub(super) fn steps_out(&mut self, map: &Map, u: usize) {
        self.ways_now();
        let Some(who) = self.goer(map, u) else { return };
        let at = self.units.all[u].at;
        let stuck = self.ways.cells.get_mut().as_ref().is_some_and(|c| c.stuck(&who, cells::cell([0, 1].map(|i| (at[i] - self.ways.from[i]) / CELL))));
        if stuck {
            self.units.all[u].at = self.free_by(map, u, at);
        }
    }

    /// What one has to go: how far, does it come there.
    pub(super) fn way(&self, u: usize, goal: Point2, near: f64, to: Option<usize>) -> (f64, bool) {
        let me = &self.units.all[u];
        let straight = far(me.at, goal) - near;
        if straight <= 0.0 {
            return (0.0, true);
        }
        let Some(map) = self.defs.map() else { return (straight, true) };
        if let Some(p) = self.ways.plans.borrow().get(&u).filter(|p| p.goal == goal && p.near == near && p.at == me.at) {
            return (p.left, p.comes);
        }
        // (Those told before it haven't begun yet: they stand.)
        let n = |u: usize| self.orders.doing.get(&u).map_or(0, |d| d.n);
        let now = self.timers.clock;
        let others: Vec<Area> = self.ways.stood.iter().filter(|(w, s)| **w != u && to != Some(**w) && s.1 == now && n(**w) < n(u)).map(|(_, s)| s.0).collect();
        let plan = self.planned_by(map, u, goal, near, to, &others);
        let out = (plan.left, plan.comes);
        self.ways.plans.borrow_mut().insert(u, plan);
        out
    }

    /// Another way, round those standing there: after how many looks.
    pub(super) fn way_round(&mut self, u: usize, goal: Point2, near: f64, to: Option<usize>, others: &[Area]) -> usize {
        let Some(map) = self.defs.map() else { return 0 };
        let plan = self.planned_by(map, u, goal, near, to, others);
        self.ways.plans.get_mut().insert(u, plan);
        self.ways.cells.get_mut().as_ref().map_or(0, |c| c.looks.get())
    }

    /// Round those too, who'll go on.
    fn planned_by(&self, map: &Map, u: usize, goal: Point2, near: f64, to: Option<usize>, others: &[Area]) -> Plan {
        let put = |there| others.iter().for_each(|a| self.ways.cells.borrow_mut().iter_mut().for_each(|c| c.put(*a, there)));
        put(true);
        let mut plan = self.planned(map, u, goal, near, to);
        put(false);
        // (Not there by them: looked for again there.)
        if !others.is_empty() && !plan.comes && plan.left > 1.0 {
            plan.halts = Some(1.0);
        }
        plan
    }

    fn planned(&self, map: &Map, u: usize, goal: Point2, near: f64, to: Option<usize>) -> Plan {
        let me = &self.units.all[u];
        let speed = map.walks(me);
        let mut cells = self.ways.cells.borrow_mut();
        let found = match (self.goer(map, u).filter(|_| speed > 0.0), cells.as_mut()) {
            (Some(who), Some(cells)) => {
                let (a, b) = (self.ways.in_cells(me.at), self.ways.in_cells(goal));
                let own = to.and_then(|t| self.ways.stand.get(&t).copied());
                // (After one that goes: straight, if it can.)
                let goes = to.is_some_and(|t| own.is_none() && !self.ways.builds.contains_key(&t));
                if goes && cells.clear(&who, a, b, None) {
                    None
                } else {
                    let built = to.and_then(|t| self.ways.builds.get(&t)).map(|b| &b.2);
                    let mut of = To { own, ..To::default() };
                    // (What it goes to isn't in its way; it's there at its
                    // side.)
                    if let Some((shut, decks)) = built {
                        cells.build(shut, decks, false);
                        of.touch = shut.iter().copied().collect();
                    }
                    let way = cells.way(&who, a, b, &of, speed * TICK / CELL);
                    if let Some((shut, decks)) = built {
                        cells.build(shut, decks, true);
                    }
                    Some(way)
                }
            }
            _ => None,
        };
        let (mut points, mut comes) = found.map_or_else(|| (vec![goal], true), |(p, c)| (p.into_iter().map(|p| self.ways.in_world(p)).collect(), c));
        // (The last step's to the place itself.)
        if comes && near == 0.0 && points.last().is_none_or(|p| far(*p, goal) <= CELL / 2.0) {
            points.pop();
            points.push(goal);
        }
        // As near as it has to be.
        let (mut at, mut left) = (me.at, 0.0);
        for i in 0..points.len() {
            let to = points[i];
            let long = far(at, to);
            if near > 0.0
                && let Some(part) = comes_near(at, to, goal, near)
            {
                points.truncate(i);
                points.push([0, 1].map(|k| at[k] + (to[k] - at[k]) * part));
                (left, comes) = (left + long * part, true);
                break;
            }
            left += long;
            at = to;
        }
        points.reverse();
        Plan { goal, near, at: me.at, points, left, halts: None, who: self.goer(map, u), comes }
    }

    /// One goes so far on its way.
    pub(super) fn goes_by(&mut self, u: usize, goal: Point2, near: f64, to: Option<usize>, by: f64) {
        let mut by = by;
        // (Up to what's come across it; then again.)
        for _ in 0..8 {
            let (left, _) = self.way(u, goal, near, to);
            let halts = self.ways.plans.borrow().get(&u).and_then(|p| p.halts).map_or(0.0, |h| h.min(left));
            let now = by.min(left - halts);
            self.walks_by(u, now);
            if halts <= 0.0 || now < left - halts {
                return;
            }
            self.ways.plans.get_mut().remove(&u);
            by -= now;
        }
    }

    fn walks_by(&mut self, u: usize, by: f64) {
        let mut by = by;
        if by <= 0.0 {
            return;
        }
        let Some(p) = self.ways.plans.get_mut().get_mut(&u) else { return };
        // (There: just there.)
        if by >= p.left - 1e-6 {
            by = f64::INFINITY;
        }
        let me = &mut self.units.all[u];
        while let Some(to) = p.points.last().copied() {
            let long = far(p.at, to);
            if long > 0.0 {
                me.facing = (to[1] - p.at[1]).atan2(to[0] - p.at[0]).to_degrees();
            }
            if long > by {
                p.at = [0, 1].map(|i| p.at[i] + (to[i] - p.at[i]) * by / long);
                p.left -= by;
                break;
            }
            by -= long;
            p.left -= long;
            p.at = to;
            p.points.pop();
        }
        if p.points.is_empty() {
            p.left = 0.0;
        }
        me.at = p.at;
    }

    /// Has one come to its way's end?
    pub(super) fn way_done(&self, u: usize) -> bool {
        self.ways.plans.borrow().get(&u).is_some_and(|p| p.left <= 0.0 && p.at == self.units.all[u].at)
    }

    /// What a unit's at has to go.
    pub(super) fn way_of(&self, u: usize, d: &Doing) -> (f64, bool) {
        self.way(u, self.goal(u, d), d.near, if let At::Unit(w) = d.at { Some(w) } else { None })
    }
}

/// Where along a line one's so near a place first.
fn comes_near(a: Point2, b: Point2, to: Point2, near: f64) -> Option<f64> {
    let (by, off) = ([b[0] - a[0], b[1] - a[1]], [a[0] - to[0], a[1] - to[1]]);
    let (x, y, z) = (by[0] * by[0] + by[1] * by[1], 2.0 * (off[0] * by[0] + off[1] * by[1]), off[0] * off[0] + off[1] * off[1] - near * near);
    if z <= 0.0 {
        return Some(0.0);
    }
    let d = y * y - 4.0 * x * z;
    let part = (-y - d.max(0.0).sqrt()) / (2.0 * x);
    (x > 0.0 && d >= 0.0 && (0.0..=1.0).contains(&part)).then_some(part)
}
