//! The ways units go, for the Console view: round the trees, the
//! buildings, those who stand ([`super::cells`] looks for them); where one
//! made, put where something stands comes to be. As 1.26a has them (wc3-run's
//! `tests/maps/code-ways`). A way's kept till something stands across it.
//! Those who meet: [`super::meets`], how one
//! turns, sets off, stops: [`super::turns`]; a group's order: [`super::groups`].

use std::cell::RefCell;
use std::rc::Rc;

use super::cells::{self, Area, Cell, Cells, Found, Kept, On, To, Who};
use super::groups::{Cluster, Slot};
use super::meets::{Asks, Meet, TICK};
use super::turns::{Body, Goer, HERE, Leg};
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
pub(super) struct Plan {
    goal: Point2,
    near: f64,
    /// Where it's now; what's left, the last first.
    pub(super) at: Point2,
    pub(super) legs: Vec<Leg>,
    /// How far it'd go till there (turning takes time too).
    left: f64,
    /// What's left of it where something new stands across: another way's
    /// looked for from there.
    halts: Option<f64>,
    /// The way as found.
    found: Option<Rc<Found>>,
    /// It's to be gone on: at which corner, how (past one it looks which of
    /// the next points it sees now).
    stale: Option<(usize, On)>,
    /// It's not there by those who'll go on: looked for again there.
    again: bool,
    /// It halts just as it's at that corner.
    halts_at: Option<usize>,
    who: Option<Who>,
    /// Does it come there?
    comes: bool,
}

/// What a tree, a building takes: the cells shut, those one walks on.
type Taken = (Vec<Cell>, Vec<Cell>);

#[derive(Debug, Default)]
pub(super) struct Ways {
    /// The map's; None: it isn't known.
    pub(super) cells: RefCell<Option<Cells>>,
    ready: bool,
    from: Point2,
    trees: HashMap<usize, Taken>,
    /// The trees made, gone since.
    changed: Vec<usize>,
    /// Those removed, when: in the way till the time goes on.
    left: Vec<(usize, f64)>,
    builds: HashMap<usize, (Point2, String, Taken)>,
    pub(super) stand: HashMap<usize, Area>,
    pub(super) plans: RefCell<HashMap<usize, Plan>>,
    /// Those who stood till just now, when: so others see them then.
    stood: HashMap<usize, (Area, f64)>,
    /// Those who have met others on their way.
    pub(super) meets: HashMap<usize, Meet>,
    /// How their bodies are turned; where those on their way turned just now
    /// (for how many ticks).
    pub(super) bodies: HashMap<usize, Body>,
    pub(super) turned: HashMap<usize, Vec<(f64, f64)>>,
    /// How quick those on their way went till just now, where they were then.
    pub(super) moving: HashMap<usize, ([f32; 2], Point2)>,
    /// The time it is, while they go tick by tick.
    pub(super) now: Option<f64>,
    /// Those who stand then, though they'll go on: for whom goes now.
    pub(super) others: Vec<Area>,
    /// Each player's searches.
    pub(super) asks: HashMap<Option<i64>, Asks>,
    /// Those who go together; where each of them goes now.
    pub(super) groups: Vec<Cluster>,
    pub(super) slots: HashMap<usize, Slot>,
    /// What the units' types take: how big, stopped by which flags; None:
    /// nothing (it flies, it's a building).
    kinds: RefCell<HashMap<String, Option<(usize, u8)>>>,
}

pub(super) fn far(a: Point2, b: Point2) -> f64 {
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

    /// The points of a way for some together.
    pub(super) fn points(&self, who: &Who, from: Point2, goal: Point2) -> Vec<Point2> {
        let (a, b) = (self.in_cells(from), self.in_cells(goal));
        let mut out: Vec<Point2> = self.cells.borrow_mut().as_mut().map_or_else(Vec::new, |c| c.points(who, a, b)).into_iter().map(|p| self.in_world(p)).collect();
        out.pop();
        out.push(goal);
        out
    }

    /// How far it is there by the way, in cells; else the nearest come to.
    pub(super) fn between(&self, who: &Who, from: Point2, goal: Point2, looks: usize) -> Result<f64, Point2> {
        let (a, b) = (self.in_cells(from), self.in_cells(goal));
        self.cells.borrow_mut().as_mut().map_or(Ok(far(a, b)), |c| c.between(who, a, b, looks)).map_err(|p| self.in_world(p))
    }

    /// One goes at another pace now: its way's gone on at it.
    pub(super) fn paced(&mut self, u: usize) {
        let nth = self.points_of(u);
        let plans = self.plans.get_mut();
        match plans.get_mut(&u) {
            Some(p) if p.found.is_some() && !p.legs.is_empty() => p.stale = p.stale.or(Some((nth, On::To))),
            Some(_) => _ = plans.remove(&u),
            None => {}
        }
    }

    /// Has one come to the end of its way there? (Nothing's looked for.)
    pub(super) fn there(&self, u: usize, at: Point2, goal: Point2) -> bool {
        self.plans.borrow().get(&u).is_some_and(|p| p.left <= 0.0 && p.stale.is_none() && p.at == at && p.goal == goal)
    }

    /// None's among others now: one whose way didn't come there by them looks
    /// again at its end.
    pub(super) fn alone(&mut self) {
        for p in self.plans.get_mut().values_mut().filter(|p| p.halts.is_none()) {
            p.looked_again(p.again, false);
        }
    }

    /// Where one goes next.
    pub(super) fn next_of(&self, u: usize) -> Option<Point2> {
        self.plans.borrow().get(&u)?.legs.last().map(|l| l.corner)
    }

    /// How quick one goes the next tick of its way.
    pub(super) fn velocity_next(&self, u: usize) -> Option<[f32; 2]> {
        self.plans.borrow().get(&u)?.legs.last().map(|l| l.velocity)
    }

    /// Does one turn where it stands?
    pub(super) fn turns_there(&self, u: usize) -> bool {
        self.plans.borrow().get(&u).is_some_and(|p| p.legs.last().is_some_and(|l| !l.goes))
    }

    /// Which of its way's corners one goes to.
    pub(super) fn points_of(&self, u: usize) -> usize {
        self.plans.borrow().get(&u).map_or(0, |p| p.legs.last().map_or(0, |l| l.nth))
    }

    /// One goes no further.
    pub(super) fn ends(&mut self, u: usize) {
        if let Some(p) = self.plans.get_mut().get_mut(&u) {
            p.legs.clear();
            (p.left, p.halts, p.stale, p.comes, p.again) = (0.0, None, None, false, false);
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
            'way: for leg in p.legs.iter().rev() {
                let (to, long) = (&leg.to, far(at, leg.to));
                if crosses(at, *to, low, high) {
                    let mut gone = 0.0;
                    while gone < long {
                        let next = (gone + STEP).min(long);
                        let place = [0, 1].map(|i| (at[i] + (to[i] - at[i]) * next / long - from[i]) / CELL);
                        if cells::cells(cells::area(who.size, cells::cell(place))).any(|c| of.contains(&c)) {
                            let halts = left - leg.cost * gone / long;
                            p.halts = Some(p.halts.map_or(halts, |h| h.max(halts)));
                            break 'way;
                        }
                        gone = next;
                    }
                }
                left -= leg.cost;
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

impl Plan {
    /// (`met`: among others it's seen to each tick.)
    fn looked_again(&mut self, again: bool, met: bool) {
        self.again = again;
        if again && !met && !self.comes && self.left > 1.0 {
            self.halts = Some(1.0);
        }
    }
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
        if self.slot(u).is_some_and(|s| !s.last) {
            return true;
        }
        let to = || far(self.units.all[u].at, self.goal(u, d)) > if d.near > 0.0 { d.near + 1e-6 } else { HERE };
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
        let stale = match self.ways.plans.borrow().get(&u).filter(|p| p.goal == goal && p.near == near && p.at == me.at) {
            // (Among others: in its tick alone, by who stands then.)
            Some(Plan { stale: Some((nth, on)), found: Some(f), again, .. }) if self.ways.now.is_some() || !self.ways.meets.contains_key(&u) => Some((f.clone(), *nth, *on, *again)),
            Some(p) => return (p.left, p.comes),
            None => None,
        };
        if let Some((found, nth, on, again)) = stale {
            let mut plan = self.planned_by(map, u, goal, near, to, &self.ways.others, Some(Kept { found: &found, nth, on }));
            plan.looked_again(again || plan.again, self.ways.now.is_some());
            let out = (plan.left, plan.comes);
            self.ways.plans.borrow_mut().insert(u, plan);
            return out;
        }
        // (Those told before it haven't begun yet: they stand.)
        let n = |u: usize| self.orders.doing.get(&u).map_or(0, |d| d.n);
        let now = self.timers.clock;
        let others: Vec<Area> = self.ways.stood.iter().filter(|(w, s)| **w != u && to != Some(**w) && s.1 == now && n(**w) < n(u)).map(|(_, s)| s.0).collect();
        let mut plan = self.planned_by(map, u, goal, near, to, &others, None);
        // (At its first corner they've gone.)
        let first = plan.legs.last().map_or(0, |l| l.nth);
        let after = plan.legs.iter().filter(|l| l.nth != first).map(|l| l.cost).sum::<f64>();
        if !others.is_empty() && after > 0.0 {
            (plan.halts, plan.halts_at) = (Some(after), Some(first));
        }
        let out = (plan.left, plan.comes);
        self.ways.plans.borrow_mut().insert(u, plan);
        out
    }

    /// Another way, round those standing there: after how many looks.
    pub(super) fn way_round(&mut self, u: usize, goal: Point2, near: f64, to: Option<usize>, others: &[Area], on_it: bool) -> usize {
        let Some(map) = self.defs.map() else { return 0 };
        // (The same part of it, when it's on one.)
        let was = self.ways.plans.get_mut().remove(&u).filter(|p| on_it && p.goal == goal);
        let nth = was.as_ref().map_or(0, |p| p.legs.last().map_or(0, |l| l.nth));
        let found = was.and_then(|p| p.found).filter(|_| nth > 0);
        let kept = found.as_ref().map(|found| Kept { found, nth, on: On::Anew });
        let plan = self.planned_by(map, u, goal, near, to, others, kept);
        self.ways.plans.get_mut().insert(u, plan);
        self.ways.cells.get_mut().as_ref().map_or(0, |c| c.looks.get())
    }

    /// Round those too, who'll go on.
    fn planned_by(&self, map: &Map, u: usize, goal: Point2, near: f64, to: Option<usize>, others: &[Area], kept: Option<Kept>) -> Plan {
        let put = |there| others.iter().for_each(|a| self.ways.cells.borrow_mut().iter_mut().for_each(|c| c.put(*a, there)));
        put(true);
        let mut plan = self.planned(map, u, goal, near, to, kept);
        put(false);
        plan.looked_again(!others.is_empty(), self.ways.now.is_some());
        plan
    }

    fn planned(&self, map: &Map, u: usize, goal: Point2, near: f64, to: Option<usize>, kept: Option<Kept>) -> Plan {
        let me = &self.units.all[u];
        let speed = map.walks(me);
        let mut cells = self.ways.cells.borrow_mut();
        let mut goer = self.who_goes(map, u);
        let found = match (self.goer(map, u).filter(|_| speed > 0.0), cells.as_mut()) {
            (Some(who), Some(cells)) => {
                let (a, b) = (self.ways.in_cells(me.at), self.ways.in_cells(goal));
                let own = to.and_then(|t| self.ways.stand.get(&t).copied());
                // (After one that goes: straight, if it can.)
                let goes = to.is_some_and(|t| own.is_none() && !self.ways.builds.contains_key(&t));
                if kept.is_none() && goes && cells.clear(&who, a, b, None) {
                    None
                } else {
                    let built = to.and_then(|t| self.ways.builds.get(&t)).map(|b| &b.2);
                    let mut of = To { own, touch: own.into_iter().flat_map(cells::cells).collect() };
                    // (What it goes to isn't in its way; it's there at its
                    // side.)
                    if let Some((shut, decks)) = built {
                        cells.build(shut, decks, false);
                        of.touch = shut.iter().copied().collect();
                    }
                    let way = cells.way(&who, a, b, &of, kept, &mut |p, till| {
                        // (The last step's to the place itself.)
                        let to = self.ways.in_world(p);
                        let last = far(to, goal) < 1e-6;
                        goer.till = till;
                        goer.goes(if near == 0.0 && last { goal } else { to }, last);
                        self.ways.in_cells(goer.at)
                    });
                    if let Some((shut, decks)) = built {
                        cells.build(shut, decks, true);
                    }
                    Some((way.0, Some(way.1)))
                }
            }
            _ => None,
        };
        let (mut comes, found) = found.unwrap_or_else(|| {
            goer.goes(goal, true);
            (true, None)
        });
        if near > 0.0 {
            // (As near as it has to be.)
            comes |= goer.till(me.at, goal, near);
        } else if comes {
            goer.faces(goal);
        }
        let mut legs = goer.legs;
        legs.reverse();
        Plan { goal, near, at: me.at, left: legs.iter().map(|l| l.cost).sum(), legs, halts: None, found: found.map(Rc::new), stale: None, again: false, halts_at: None, who: self.goer(map, u), comes }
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
            by -= now;
            let plans = self.ways.plans.get_mut();
            match plans.get_mut(&u).map(|p| (p.halts_at, p)) {
                Some((Some(nth), p)) => p.stale = Some((nth, On::Past)),
                _ => {
                    plans.remove(&u);
                }
            }
        }
    }

    /// One's at a corner, or stood a while: its way's gone on from there.
    pub(super) fn looks_on(&mut self, u: usize, nth: usize, on: On) {
        if let Some(p) = self.ways.plans.get_mut().get_mut(&u).filter(|p| !p.legs.is_empty() && p.stale.is_none() && p.found.is_some()) {
            p.stale = Some((nth, on));
        }
    }

    /// Which of its way's parts one's on.
    pub(super) fn part_of(&self, u: usize) -> Option<usize> {
        let nth = self.ways.points_of(u);
        self.ways.plans.borrow().get(&u)?.found.as_ref()?.part_of(nth)
    }

    /// What one goes to now: the end of its way's part.
    pub(super) fn part_end(&self, u: usize, goal: Point2) -> Point2 {
        let nth = self.ways.points_of(u);
        let plans = self.ways.plans.borrow();
        plans.get(&u).and_then(|p| p.found.as_ref()?.part_end(nth)).map_or(goal, |p| self.ways.in_world(p))
    }

    /// One stands a tick, turning to a place.
    pub(super) fn stands_by(&mut self, map: &Map, u: usize, to: Point2) {
        let nth = self.ways.points_of(u);
        self.looks_on(u, nth, On::To);
        let mut goer = self.who_goes(map, u);
        goer.stands(to);
        self.units.all[u].facing = goer.facing;
        self.ways.moving.remove(&u);
    }

    fn who_goes(&self, map: &Map, u: usize) -> Goer {
        let me = &self.units.all[u];
        let (turn, window) = map.steers(me);
        let velocity = self.ways.moving.get(&u).filter(|m| m.1 == me.at).map_or([0.0; 2], |m| m.0);
        Goer { from: self.ways.from, at: me.at, facing: me.facing, velocity, step: self.pace(map, u) * TICK, turn, window, legs: Vec::new(), ticks: 0, tick: self.tick_now(u), corner: 0, till: None }
    }

    /// The tick one goes from.
    fn tick_now(&self, u: usize) -> i64 {
        let from = self.orders.doing.get(&u).map_or(0.0, |d| d.from);
        super::meets::tick_of(self.ways.now.unwrap_or(self.timers.clock).max(from))
    }

    fn walks_by(&mut self, u: usize, by: f64) {
        let mut by = by;
        let Some(p) = self.ways.plans.get_mut().get_mut(&u) else { return };
        // (A tick hasn't quite come.)
        if by <= 1e-3 && by < p.left - 1e-6 {
            return;
        }
        self.ways.bodies.entry(u).or_insert_with(|| Body::of(self.units.all[u].facing));
        // (There: just there.)
        if by >= p.left - 1e-6 {
            by = f64::INFINITY;
        }
        let me = &mut self.units.all[u];
        let turned = self.ways.turned.entry(u).or_default();
        let mut velocity = [0.0; 2];
        while let Some(leg) = p.legs.last_mut().filter(|_| by > 1e-3) {
            me.facing = leg.face;
            velocity = leg.velocity;
            // (All but a hair: its tick's over.)
            let whole = leg.cost <= by + 1e-3;
            let goes = if whole { leg.cost } else { by };
            turned.push((goes / leg.step, leg.face));
            p.left -= goes;
            if !whole {
                p.at = [0, 1].map(|i| p.at[i] + (leg.to[i] - p.at[i]) * by / leg.cost);
                leg.cost -= by;
                break;
            }
            by = (by - leg.cost).max(0.0);
            p.at = leg.to;
            p.legs.pop();
        }
        if p.legs.is_empty() {
            p.left = 0.0;
            velocity = [0.0; 2];
        }
        me.at = p.at;
        self.ways.moving.insert(u, (velocity, me.at));
    }

    /// Has one come to its way's end?
    pub(super) fn way_done(&self, u: usize) -> bool {
        self.ways.plans.borrow().get(&u).is_some_and(|p| p.left <= 0.0 && p.at == self.units.all[u].at)
    }

    /// Is it at the end of a way that doesn't come there, by those who stand
    /// now: to look again?
    pub(super) fn short(&self, u: usize) -> bool {
        self.ways.meets.contains_key(&u) && self.ways.plans.borrow().get(&u).is_some_and(|p| p.again && !p.comes && p.halts.is_none() && p.left <= 0.0)
    }

    /// What a unit's at has to go.
    pub(super) fn way_of(&self, u: usize, d: &Doing) -> (f64, bool) {
        let (left, comes) = self.way(u, self.goal(u, d), d.near, if let At::Unit(w) = d.at { Some(w) } else { None });
        // (By its group's next point it's not there yet.)
        match (self.slot(u), self.defs.map()) {
            (_, Some(map)) if self.short(u) => (self.pace(map, u) * TICK, true),
            (Some(s), Some(map)) if !s.last => (left.max(self.pace(map, u) * TICK), true),
            _ => (left, comes),
        }
    }
}

/// Where along a line one's so near a place first.
pub(super) fn comes_near(a: Point2, b: Point2, to: Point2, near: f64) -> Option<f64> {
    let (by, off) = ([b[0] - a[0], b[1] - a[1]], [a[0] - to[0], a[1] - to[1]]);
    let (x, y, z) = (by[0] * by[0] + by[1] * by[1], 2.0 * (off[0] * by[0] + off[1] * by[1]), off[0] * off[0] + off[1] * off[1] - near * near);
    if z <= 0.0 {
        return Some(0.0);
    }
    let d = y * y - 4.0 * x * z;
    let part = (-y - d.max(0.0).sqrt()) / (2.0 * x);
    (x > 0.0 && d >= 0.0 && (0.0..=1.0).contains(&part)).then_some(part)
}
