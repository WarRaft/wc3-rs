//! Those on their way who meet others on theirs, for the Console view: one
//! waits, one goes round. As Game.dll 1.26a has it (its code read; wc3-run's
//! `tests/maps/code-crowds` tells the same): a tick (0.03 s) at a time, each
//! looks at the cells a cell ahead. One who goes there: it's waited for
//! (five ticks), unless it's the player's own and slower, then it waits (21)
//! and is gone round. One who stands, waits: another way's looked for, round
//! all who don't go just then; some tries (one near where it goes), then the
//! order's over.

use super::cells::{self, Area, Cell};
use super::*;
use crate::console::Map;

/// How often the game moves them.
pub(super) const TICK: f64 = 0.03;
/// The tick a time's in.
pub(super) fn tick_of(at: f64) -> i64 {
    (at / TICK + 1e-4).floor() as i64
}

/// When one told to go now sets off: the next tick.
pub(super) fn sets_off(now: f64) -> f64 {
    (tick_of(now) + 1) as f64 * TICK
}
/// How long one waits for who's in its way; a slower one for who's not.
const WAITS: u32 = 4;
const LETS: u32 = 20;
/// How many times it looks for another way: from afar, near the end (12
/// cells), alone.
const TRIES: u32 = 8;
const TRIES_NEAR: u32 = 2;
const NEAR: f64 = 384.0;
/// A search of so many looks: no other till so many ticks after.
const LOOKS: usize = 64;
const RESTS: i64 = 10;
/// How near two can be to meet.
const REACH: f64 = 200.0;

/// One who goes: where to, how near, to whom, since when.
#[derive(Debug, Clone)]
pub(super) struct Goes {
    pub(super) u: usize,
    pub(super) goal: [f64; 2],
    pub(super) near: f64,
    pub(super) to: Option<usize>,
    pub(super) from: f64,
    pub(super) speed: f64,
}

/// How one's met.
#[derive(Debug, Clone, Default)]
pub(super) struct Meet {
    /// What it was decided for: the tick, where to.
    tick: i64,
    goal: [f64; 2],
    pub(super) goes: bool,
    wait: u32,
    whom: Option<usize>,
    tries: u32,
    /// Another way's to be looked for.
    again: bool,
    looked: (i64, usize),
    /// It turns where it stands.
    turns: bool,
    /// How quick it goes since its last tick, as the game has it ([`quick`]).
    quick: f64,
    /// Where it was when its tick came.
    was: Option<[f64; 2]>,
}

impl Meet {
    fn stands(&self) -> bool {
        !self.goes || self.turns
    }
}

impl Run<'_> {
    /// All of them go, till then.
    pub(super) fn go_all(&mut self, map: &Map, mut all: Vec<Goes>, was: f64, then: f64) {
        all.retain(|g| g.speed > 0.0);
        // (The last told first: so the game has them.)
        all.sort_by_key(|g| std::cmp::Reverse((self.orders.doing.get(&g.u).map_or(0, |d| d.n), g.u)));
        let ground: Vec<bool> = all.iter().map(|g| self.ways.kind(map, &self.units.all[g.u]).is_some()).collect();
        let meet = |a: &Goes, b: &Goes| {
            let [p, q] = [a.u, b.u].map(|u| self.units.all[u].at);
            (p[0] - q[0]).hypot(p[1] - q[1]) < REACH + (a.speed + b.speed) * (then - was)
        };
        let near = (0..all.len()).any(|i| ground[i] && (0..i).any(|k| ground[k] && meet(&all[i], &all[k])));
        if !near {
            self.ways.meets.clear();
            for g in &all {
                self.goes_by(g.u, g.goal, g.near, g.to, g.speed * (then - was.max(g.from)).max(0.0));
            }
            return;
        }
        self.ways.meets.retain(|u, _| all.iter().any(|g| g.u == *u));
        let mut at = was;
        while at < then - 1e-9 {
            self.ways.now = Some(at);
            let tick = tick_of(at);
            let end = ((tick + 1) as f64 * TICK).min(then);
            for i in 0..all.len() {
                if let Some(w) = all[i].to {
                    all[i].goal = self.units.all[w].at;
                }
                let g = all[i].clone();
                let by = g.speed * (end - at.max(g.from));
                if by <= 0.0 {
                    continue;
                }
                if ground[i] {
                    self.meets(map, &all, &g, tick);
                    if !self.ways.meets.get(&g.u).is_none_or(|m| m.goes) {
                        let face = self.units.all[g.u].facing;
                        self.ways.turned.entry(g.u).or_default().push(((end - at) / TICK, face));
                        continue;
                    }
                }
                let turns = self.ways.points_of(g.u);
                self.goes_by(g.u, g.goal, g.near, g.to, by);
                if self.ways.points_of(g.u) != turns {
                    self.looks_on(g.u, turns, cells::On::Past);
                    if let Some(m) = self.ways.meets.get_mut(&g.u) {
                        m.tries = 0;
                    }
                }
            }
            at = end;
        }
        self.ways.now = None;
        self.ways.others.clear();
    }

    /// Where one is for the others: where it was when its last tick came.
    fn takes(&self, map: &Map, u: usize) -> Option<Area> {
        let me = &self.units.all[u];
        let (size, _) = self.ways.kind(map, me)?;
        let at = self.ways.meets.get(&u).and_then(|m| m.was).unwrap_or(me.at);
        Some(cells::area(size, cells::cell(self.ways.in_cells(at))))
    }

    /// Does one stand since its last tick (or hasn't set off yet)?
    fn stands(&self, u: usize) -> bool {
        self.ways.meets.get(&u).map_or_else(|| self.quick(u) <= 0.0, Meet::stands)
    }

    /// How quick one goes since its last tick, squared, by the game's sums: one
    /// who goes along an axis can be a hair quicker than one as quick aslant,
    /// and so the other lets it past.
    fn quick(&self, u: usize) -> f64 {
        let is = self.ways.moving.get(&u).filter(|m| m.1 == self.units.all[u].at);
        is.map_or(0.0, |m| f64::from(soft::squared(m.0)))
    }

    /// Does one go this tick?
    fn meets(&mut self, map: &Map, all: &[Goes], g: &Goes, tick: i64) {
        let mut m = self.ways.meets.get(&g.u).cloned().unwrap_or_else(|| Meet { goes: true, tick: -1, goal: g.goal, quick: self.quick(g.u), looked: (i64::MIN / 2, 0), ..Meet::default() });
        if m.tick == tick {
            return;
        }
        m.tick = tick;
        if m.goal != g.goal {
            (m.goal, m.again, m.tries) = (g.goal, false, if g.to.is_some() { m.tries } else { 0 });
        }
        m.goes = self.goes_tick(map, all, g, tick, &mut m);
        m.quick = self.ways.velocity_next(g.u).filter(|_| !m.stands()).map_or(0.0, |v| f64::from(soft::squared(v)));
        self.ways.meets.insert(g.u, m);
    }

    fn goes_tick(&mut self, map: &Map, all: &[Goes], g: &Goes, tick: i64, m: &mut Meet) -> bool {
        m.turns = false;
        m.was = Some(self.units.all[g.u].at);
        if m.wait > 0 {
            m.wait -= 1;
            self.stands_by(map, g.u, self.part_end(g.u, g.goal));
            return false;
        }
        let others: Vec<Area> = all.iter().filter(|o| o.u != g.u && g.to != Some(o.u) && self.stands(o.u)).filter_map(|o| self.takes(map, o.u)).collect();
        // (Told just now: it looks for its way now.)
        let fresh = tick == tick_of(g.from) && self.orders.doing.contains_key(&g.u);
        if m.again || fresh {
            if m.looked.1 >= LOOKS && tick - m.looked.0 < RESTS {
                return false;
            }
            m.again = false;
            m.looked = (tick, self.way_round(g.u, g.goal, g.near, g.to, &others, !fresh));
        }
        // (Round those too, at a corner.)
        self.ways.others = others;
        if self.way(g.u, g.goal, g.near, g.to).0 <= 0.0 {
            return false;
        }
        m.turns = self.ways.turns_there(g.u);
        let at = self.units.all[g.u].at;
        let (Some(to), Some((size, _))) = (self.ways.next_of(g.u), self.ways.kind(map, &self.units.all[g.u])) else { return true };
        // The cells ahead.
        let (a, b) = (self.ways.in_cells(at), self.ways.in_cells(to));
        let long = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
        let next = cells::cell([0, 1].map(|i| a[i] + (b[i] - a[i]) / long));
        // (Aslant: the corners beside it too. In the same cell still: all of
        // its own.)
        let own = cells::cell(a);
        let ahead: Vec<Cell> = if own == next { cells::cells(cells::area(size, own)).collect() } else { cells::new_cells(size, own, next).collect() };
        m.whom = None;
        let mut met = false;
        for o in all {
            if o.u == g.u || g.to == Some(o.u) {
                continue;
            }
            let Some([low, high]) = self.takes(map, o.u) else { continue };
            let there = |c: &Cell| (0..2).all(|i| (low[i]..=high[i]).contains(&c[i]));
            if !ahead.iter().any(there) {
                continue;
            }
            met = true;
            let other = self.ways.meets.get(&o.u);
            if other.is_some_and(|m| m.stands() || m.whom.is_some()) {
                continue;
            }
            let his = other.map_or_else(|| self.quick(o.u), |m| m.quick);
            if his >= m.quick || self.owner(o.u) != self.owner(g.u) {
                (m.wait, m.whom) = (WAITS, Some(o.u));
                self.stands_by(map, g.u, to);
                return false;
            }
            let other = self.ways.meets.entry(o.u).or_insert_with(|| Meet { goes: true, tick: -1, goal: o.goal, quick: his, looked: (i64::MIN / 2, 0), ..Meet::default() });
            (other.wait, other.whom) = (other.wait.max(LETS), Some(g.u));
        }
        if !met {
            return true;
        }
        let end = self.part_end(g.u, g.goal);
        match m.tries {
            0 => m.tries = if (at[0] - end[0]).hypot(at[1] - end[1]) > NEAR { TRIES } else { TRIES_NEAR },
            1 => {
                m.tries = 0;
                self.ways.ends(g.u);
                return false;
            }
            _ => {}
        }
        m.tries -= 1;
        m.again = true;
        self.stands_by(map, g.u, self.part_end(g.u, g.goal));
        false
    }
}
