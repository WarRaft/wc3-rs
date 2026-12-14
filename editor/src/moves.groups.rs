//! A group told to go to a place, for the Console view: those of it near
//! enough go together, in rows by their types' `formation`, at the slowest's
//! pace, those who belong behind waiting till they're. As Game.dll 1.26a has
//! it (its CPrCluster read: 0x6F490FC0 and round it; wc3-run's
//! `tests/maps/code-formation` tells the same).

use std::collections::{HashMap, HashSet};

use super::cells::Who;
use super::meets::tick_of;
use super::orders::{At, Stage};
use super::ways::far;
use super::*;
use crate::console::Map;

type Point2 = [f64; 2];

const CELL: f64 = 32.0;
/// How many of a group are told.
pub(super) const MOST: usize = 12;
/// How near another (by the way to it) they go together, in how many looks.
const JOINS: f64 = 40.0;
const JOIN_LOOKS: usize = 60;
/// A place in the rows that's farther by the way to it isn't taken.
const ASIDE: f64 = 20.0;
const ASIDE_LOOKS: usize = 30;
/// How many stand in a row, of so many: of one rank alone, of one of some;
/// the same of big ones (a collision of 48 and more).
const ROWS: [[[usize; 13]; 2]; 2] = [
    [[0, 1, 2, 3, 2, 3, 3, 3, 3, 3, 4, 4, 4], [0, 1, 2, 3, 2, 3, 3, 3, 3, 3, 3, 3, 3]],
    [[0, 1, 2, 3, 4, 3, 3, 4, 4, 4, 4, 4, 4], [0, 1, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3]],
];
const BIG: f64 = 1.5;
/// Between those side by side, the rows, the ranks: cells.
const BESIDE: f64 = 2.0;
const BEHIND: f64 = 2.5;
const RANKS: f64 = 5.5;
/// So near its place it's waited for no more as another's there.
const NEAR: f64 = 16.0;
/// Ticks: how long it's waited for; how long none's held back for its rank
/// once one's place couldn't be had; how long those who haven't set off yet
/// aren't in one another's way.
const WAITS: u32 = 99;
const LOOSE: u32 = 66;
const TOGETHER: u32 = 65;

/// Those of an order who go together.
#[derive(Debug)]
pub(super) struct Cluster {
    /// Who, by which of all orders given.
    of: Vec<Member>,
    /// The points of their way left, the next first; the one before.
    points: Vec<Point2>,
    from: Point2,
    heads: f32,
    /// Their places by the next point aren't given yet.
    fresh: bool,
    tick: i64,
    since: u32,
    first: bool,
    waited: u32,
    loose: u32,
}

#[derive(Debug, Clone)]
struct Member {
    u: usize,
    n: usize,
    /// Its place, in cells from the point; squeezed: there was no room.
    squeezed: bool,
    /// It has moved: in its mates' way.
    moved: bool,
    held: bool,
}

/// Where one of a group goes now.
#[derive(Debug, Clone, Copy)]
pub(super) struct Slot {
    pub(super) n: usize,
    pub(super) at: Point2,
    /// The last of its way's.
    pub(super) last: bool,
    pub(super) held: bool,
    /// In none of its mates' way yet.
    pub(super) unseen: bool,
    pub(super) mates: usize,
    /// How quick, if not at its own speed.
    pub(super) pace: Option<f64>,
}

/// Sorted as the game does: the least by `less` last, put there by swaps
/// (those as far on can change places).
fn sorted<T>(all: &mut [T], less: impl Fn(&T, &T) -> bool) {
    for last in (1..all.len()).rev() {
        let mut is = last;
        for k in (0..last).rev() {
            if less(&all[k], &all[is]) {
                is = k;
            }
        }
        all.swap(is, last);
    }
}

/// Where each stands round a point, by where it is, its rank, how big it is:
/// cells.
fn places(of: &[([f32; 2], usize, f64)], heads: f32) -> Vec<Point2> {
    if of.len() < 2 {
        return vec![[0.0; 2]; of.len()];
    }
    // Each rank: who, how far on, aside.
    let mut ranks: Vec<Vec<(usize, [f32; 2])>> = vec![Vec::new(); 16];
    for (i, (p, rank, _)) in of.iter().enumerate() {
        ranks[*rank].push((i, soft::turned_by(*p, -heads)));
    }
    let some = usize::from(ranks.iter().filter(|r| !r.is_empty()).count() > 1);
    let rows: Vec<(f64, usize)> = ranks
        .iter()
        .map(|r| {
            let wide = r.iter().map(|m| of[m.0].2).fold(0.0, f64::max);
            (2.0 * wide, ROWS[some][usize::from(wide >= BIG)][r.len().min(MOST)])
        })
        .collect();
    let wide = rows.iter().filter(|r| r.1 > 0).map(|(wide, n)| wide * *n as f64 + (wide + BESIDE) * (*n as f64 - 1.0)).fold(0.0, f64::max);
    let mut out = vec![[0.0; 2]; of.len()];
    let mut on = 0.0;
    for (rank, (body, n)) in ranks.iter_mut().zip(&rows).filter(|r| r.1.1 > 0) {
        // (The foremost in the first row.)
        sorted(rank, |a, b| a.1[0] < b.1[0]);
        for (i, row) in rank.chunks_mut(*n).enumerate() {
            on -= if i > 0 { body + BEHIND } else { 0.0 };
            sorted(row, |a, b| a.1[1] > b.1[1]);
            let step = (wide - body) / (row.len() as f64 - 1.0).max(1.0);
            for (k, m) in row.iter().enumerate() {
                out[m.0] = [on, if row.len() == 1 { wide * 0.5 } else { body * 0.5 + step * k as f64 }];
            }
        }
        on -= RANKS;
    }
    let middle = [0, 1].map(|i| out.iter().map(|p| p[i]).sum::<f64>() / out.len() as f64);
    out.iter().map(|p| soft::turned_by([0, 1].map(|i| (p[i] - middle[i]) as f32), heads).map(f64::from)).collect()
}

/// Who's held back: one of a rank behind's others while any before it in rank
/// is behind it, or beside (`of`: how far on from, to, the rank; None: it's
/// there).
fn held(of: &[Option<(f64, f64, usize)>]) -> HashSet<usize> {
    let mut all: Vec<usize> = (0..of.len()).filter(|i| of[*i].is_some()).collect();
    let is = |i: usize| of[i].unwrap_or_default();
    all.sort_by(|a, b| is(*b).0.total_cmp(&is(*a).0));
    let (mut out, mut least) = (HashSet::new(), usize::MAX);
    while let Some(i) = all.pop() {
        let (_, to, rank) = is(i);
        if rank > least || all.iter().rev().take_while(|k| is(**k).0 < to).any(|k| is(*k).2 < rank) {
            out.insert(i);
        }
        least = least.min(rank);
    }
    out
}

impl Run<'_> {
    /// Those told just now to go to a place together.
    /// (A patrol: each by itself.)
    pub(super) fn forms(&mut self, all: &[usize], since: usize) {
        let Some(map) = self.defs.map() else { return };
        self.ways_now();
        let goes = |u: &usize| self.orders.doing.get(u).is_some_and(|d| d.n > since && matches!(d.stage, Stage::Going) && matches!(d.at, At::Point(_)) && d.near == 0.0 && d.of.is_none() && d.item.is_none() && d.back.is_none());
        let mut left: Vec<usize> = all.iter().copied().filter(goes).collect();
        while !left.is_empty() {
            let mut of = vec![left.remove(0)];
            let mut i = 0;
            while i < of.len() {
                let near: Vec<usize> = left.iter().copied().filter(|w| self.near_by(map, of[i], *w)).collect();
                left.retain(|w| !near.contains(w));
                of.extend(near);
                i += 1;
            }
            if of.len() < 2 {
                continue;
            }
            let goal = self.goal(of[0], &self.orders.doing[&of[0]].clone());
            let at = |u: usize| self.units.all[u].at;
            // (Of those who walk, if any does.)
            let walk = |u: usize| self.ways.kind(map, &self.units.all[u]);
            let first = of.iter().copied().min_by(|a, b| (walk(*a).is_none(), far(at(*a), goal)).partial_cmp(&(walk(*b).is_none(), far(at(*b), goal))).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(of[0]);
            let size = of.iter().filter_map(|u| walk(*u)).map(|k| k.0).max();
            let from = at(first);
            let points = match (walk(first), size) {
                (Some((_, by)), Some(size)) => self.ways.points(&Who { size, by, own: None }, from, goal),
                _ => vec![goal],
            };
            let of: Vec<Member> = of.iter().map(|u| Member { u: *u, n: self.orders.doing[u].n, squeezed: false, moved: false, held: false }).collect();
            let heads = soft::way_to([0, 1].map(|i| goal[i] - from[i]));
            let mut c = Cluster { of, points, from, heads, fresh: false, tick: -1, since: 0, first: true, waited: 0, loose: 0 };
            self.placed(map, &mut c);
            self.ways.groups.push(c);
        }
    }

    /// Is another so near that they go together?
    fn near_by(&self, map: &Map, u: usize, w: usize) -> bool {
        let [a, b] = [u, w].map(|u| &self.units.all[u]);
        match (self.ways.kind(map, a), self.ways.kind(map, b)) {
            (Some((s, by)), Some((t, _))) => self.ways.between(&Who { size: s.max(t), by, own: None }, a.at, b.at, JOIN_LOOKS).is_ok_and(|l| l <= JOINS),
            _ => (far(a.at, b.at) / CELL).floor() <= JOINS,
        }
    }

    /// Each gets its place by the next point.
    fn placed(&mut self, map: &Map, c: &mut Cluster) {
        let to = c.points[0];
        if far(c.from, to) > 0.0 {
            c.heads = soft::way_to([0, 1].map(|i| (to[i] - c.from[i]) / CELL));
        }
        (c.from, c.fresh) = (to, false);
        let of: Vec<_> = c.of.iter().map(|m| &self.units.all[m.u]).map(|u| (self.ways.in_cells(u.at).map(|v| v as f32), map.formation(u), map.collision(u) / CELL)).collect();
        let mates = c.of.iter().map(|m| m.n).min().unwrap_or(0);
        for (m, by) in c.of.iter_mut().zip(places(&of, c.heads)) {
            let mut at = [0, 1].map(|i| to[i] + by[i] * CELL);
            m.squeezed = false;
            if by != [0.0; 2]
                && let Some((size, kind)) = self.ways.kind(map, &self.units.all[m.u])
            {
                match self.ways.between(&Who { size, by: kind, own: None }, to, at, ASIDE_LOOKS) {
                    Ok(l) if l <= ASIDE => {}
                    Ok(_) => (at, m.squeezed) = (to, true),
                    Err(near) => (at, m.squeezed) = (near, true),
                }
            }
            let last = c.points.len() == 1;
            self.ways.slots.insert(m.u, Slot { n: m.n, at, last, held: false, unseen: !m.moved, mates, pace: None });
        }
    }

    /// One of a group's: where it goes now.
    pub(super) fn slot(&self, u: usize) -> Option<&Slot> {
        let d = self.orders.doing.get(&u)?;
        self.ways.slots.get(&u).filter(|s| s.n == d.n && matches!(d.stage, Stage::Going) && matches!(d.at, At::Point(_)))
    }

    /// Do two go together?
    pub(super) fn mates(&self, u: usize, w: usize) -> bool {
        matches!((self.slot(u), self.slot(w)), (Some(a), Some(b)) if a.mates == b.mates)
    }

    /// How quick one goes.
    pub(super) fn pace(&self, map: &Map, u: usize) -> f64 {
        let own = map.walks(&self.units.all[u]);
        self.slot(u).and_then(|s| s.pace).map_or(own, |p| own.min(p))
    }

    /// The groups' tick: who waits, how quick they go, the next point once
    /// they're at this.
    pub(super) fn groups_tick(&mut self, map: &Map, at: f64) {
        let tick = tick_of(at);
        let mut groups = std::mem::take(&mut self.ways.groups);
        for c in &mut groups {
            if c.tick == tick {
                continue;
            }
            c.of.retain(|m| self.slot(m.u).is_some_and(|s| s.n == m.n) && !self.attacks(m.u) && self.there_is(m.u));
            if c.of.is_empty() || c.of.iter().any(|m| self.orders.doing[&m.u].from > at + 1e-7) {
                continue;
            }
            c.tick = tick;
            let went: Vec<bool> = c.of.iter().map(|m| self.ways.moving.get(&m.u).is_some_and(|v| v.0 != [0.0; 2] && v.1 == self.units.all[m.u].at)).collect();
            c.of.iter_mut().zip(went).for_each(|(m, went)| m.moved |= went);
            if c.fresh {
                self.placed(map, c);
            }
            let there: Vec<bool> = c.of.iter().map(|m| self.ways.there(m.u, self.units.all[m.u].at, self.ways.slots[&m.u].at)).collect();
            c.of.iter_mut().for_each(|m| m.held = false);
            if c.of.len() > 1 && c.loose == 0 {
                if c.of.iter().any(|m| m.squeezed) {
                    c.loose = LOOSE;
                } else {
                    let (s, k) = f64::from(c.heads).sin_cos();
                    let of: Vec<_> = c
                        .of
                        .iter()
                        .zip(&there)
                        .map(|(m, there)| {
                            let u = &self.units.all[m.u];
                            let (on, wide) = ((u.at[0] * k + u.at[1] * s) / CELL, map.collision(u) / CELL + 1.0);
                            (!there).then_some((on - wide, on + wide, map.formation(u)))
                        })
                        .collect();
                    held(&of).into_iter().for_each(|i| c.of[i].held = true);
                }
            }
            if !c.first || c.since > TOGETHER {
                c.of.iter_mut().for_each(|m| m.moved = true);
            }
            c.since += 1;
            let alone = there.iter().any(|t| *t) || c.of.iter().any(|m| m.held);
            let pace = (!alone).then(|| c.of.iter().map(|m| map.walks(&self.units.all[m.u])).fold(f64::INFINITY, f64::min));
            for m in &c.of {
                let Some(s) = self.ways.slots.get_mut(&m.u) else { continue };
                (s.held, s.unseen) = (m.held, !m.moved && !m.held);
                if std::mem::replace(&mut s.pace, pace) != pace {
                    self.ways.paced(m.u);
                }
            }
            let n = there.iter().filter(|t| **t).count();
            if n > 0 && c.points.len() > 1 {
                let near = c.of.iter().zip(&there).filter(|(m, there)| !**there && far(self.units.all[m.u].at, self.ways.slots[&m.u].at) < NEAR * CELL).count();
                if c.loose > 0 || n + near == c.of.len() || c.waited > WAITS {
                    c.points.remove(0);
                    (c.fresh, c.first, c.since, c.waited) = (true, false, 0, 0);
                } else {
                    c.waited += 1;
                }
            }
            c.loose = c.loose.saturating_sub(1);
        }
        groups.retain(|c| !c.of.is_empty());
        self.ways.groups = groups;
        if self.ways.groups.is_empty() {
            self.ways.slots.clear();
        }
    }
}

/// By whom one's in whose way: not its mates', that hasn't set off.
pub(super) fn unseen(slots: &HashMap<usize, Slot>, by: usize, u: usize) -> bool {
    matches!((slots.get(&by), slots.get(&u)), (Some(a), Some(b)) if b.unseen && a.mates == b.mates)
}
