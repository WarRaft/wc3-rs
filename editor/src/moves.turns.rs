//! How units turn on their way, for the Console view: so far a tick
//! (`turnRate`), standing while it's more than they go at (`propWin`); a
//! corner's passed half a cell before it, the goal's come to as near. Their
//! bodies turn after them in their own way (`orientInterp`): what
//! `GetUnitFacing` says. As Game.dll 1.26a has it (Mover_Steer, Mover_Pace,
//! Mover_Turn read; wc3-run's `tests/maps/code-turns`).

use super::meets::TICK;
use super::*;

type Point2 = [f64; 2];

/// So near a place it's there (0.49 of a cell).
pub(super) const HERE: f64 = 0.49 * 32.0;
/// So little to turn to it: it's faced.
const FACED: f32 = 0.2;
/// One that can't come to a place by its turns (round and round): so many
/// ticks, then straight.
const MOST: usize = 400;

/// A part of a way: one tick of turning, or straight on.
#[derive(Debug, Clone)]
pub(super) struct Leg {
    pub(super) to: Point2,
    /// How far it'd go in the time.
    pub(super) cost: f64,
    /// Of that, a tick's.
    pub(super) step: f64,
    pub(super) face: f64,
    /// How quick it goes, as the game has it: cells a second.
    pub(super) velocity: [f32; 2],
    /// The way's corner it goes to, which one.
    pub(super) corner: Point2,
    pub(super) nth: usize,
    /// It doesn't turn where it stands.
    pub(super) goes: bool,
}

/// One that goes: from where (counted from the map's corner, `from`), faced
/// where, how quick now, how far a tick, turning how far, going while it has
/// no more to turn; how it's gone.
pub(super) struct Goer {
    pub(super) from: Point2,
    pub(super) at: Point2,
    pub(super) facing: f64,
    pub(super) velocity: [f32; 2],
    pub(super) step: f64,
    pub(super) turn: f64,
    pub(super) window: f64,
    pub(super) legs: Vec<Leg>,
    pub(super) ticks: usize,
    /// Which of the game's ticks it is.
    pub(super) tick: i64,
    /// How many corners it's gone to.
    pub(super) corner: usize,
    /// The end of its way's part (in cells): near it it goes there no more.
    pub(super) till: Option<Point2>,
}

/// So near the end of its way's part the next's looked for: 0.49 of a square
/// of two cells.
pub(super) fn nears(at: Point2, end: Point2) -> bool {
    soft::near([0, 1].map(|i| ((end[i] - at[i]) / 2.0) as f32), 0.49, false)
}

fn apart(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl Goer {
    fn cells(&self, p: Point2) -> [f32; 2] {
        [0, 1].map(|i| ((p[i] - self.from[i]) / 32.0) as f32)
    }

    /// How far it's to a place, how far to turn to it.
    fn sees(&self, to: Point2) -> ([f32; 2], f32) {
        let (a, b) = (self.cells(self.at), self.cells(to));
        let way = [0, 1].map(|i| b[i] - a[i]);
        (way, soft::turn(self.heads(), soft::way_to(way.map(f64::from))))
    }

    /// Where it faces: as it goes; standing: as it's turned.
    fn heads(&self) -> f32 {
        soft::heads(self.velocity).unwrap_or(self.facing.to_radians() as f32)
    }

    /// A tick: it turns so far, goes on that way.
    fn goes_tick(&mut self, turn: f32, goes: bool, to: Point2) {
        let most = self.turn.to_radians() as f32;
        let is = self.heads();
        let is = if turn == 0.0 { is } else { soft::turned(is, turn.clamp(-most, most)) };
        // (Round and round, that is.)
        self.ticks += usize::from(turn.abs() > 0.05);
        self.facing = f64::from(soft::whole(is)).to_degrees();
        self.velocity = soft::velocity(self.velocity, if goes { (self.step / TICK / 32.0) as f32 } else { 0.0 }, is);
        let at = if goes { soft::moved(self.cells(self.at), self.velocity, soft::tick(self.tick)) } else { self.cells(self.at) };
        self.tick += 1;
        self.leg([0, 1].map(|k| f64::from(at[k]) * 32.0 + self.from[k]), self.step, to);
    }

    fn leg(&mut self, to: Point2, cost: f64, corner: Point2) {
        let nth = self.corner;
        let goes = to != self.at;
        self.at = to;
        // (Straight on: the same leg.)
        if let Some(l) = self.legs.last_mut().filter(|l| l.nth == nth && l.velocity == self.velocity && l.goes && goes) {
            l.to = to;
            l.cost += cost;
            return;
        }
        self.legs.push(Leg { to, cost, step: self.step, face: self.facing, velocity: self.velocity, corner, nth, goes });
    }

    /// It goes to a corner till it's there (`goal`: to what it goes to).
    pub(super) fn goes(&mut self, to: Point2, goal: bool) {
        self.corner += 1;
        loop {
            let way = [to[0] - self.at[0], to[1] - self.at[1]];
            let long = way[0].hypot(way[1]);
            if self.step <= 0.0 {
                // (How far it would have to.)
                self.step = 1.0;
                self.leg(to, long, to);
                self.step = 0.0;
                return;
            }
            let (by, turn) = self.sees(to);
            if soft::near(by, 0.49, goal) || self.till.is_some_and(|t| nears(self.cells(self.at).map(f64::from), t)) {
                return;
            }
            if self.ticks > MOST {
                let goes = ((long - HERE) / self.step).ceil().max(1.0) * self.step;
                return self.leg([0, 1].map(|k| self.at[k] + way[k] * goes / long), goes, to);
            }
            self.goes_tick(turn, f64::from(turn.abs()) <= self.window.to_radians(), to);
        }
    }

    /// It stands a tick, turns to a place.
    pub(super) fn stands(&mut self, to: Point2) {
        let (_, turn) = self.sees(to);
        self.goes_tick(turn, false, to);
    }

    /// There, it turns to the place itself.
    pub(super) fn faces(&mut self, to: Point2) {
        while self.step > 0.0 && self.ticks <= MOST {
            let (_, turn) = self.sees(to);
            if turn.abs() <= FACED {
                return;
            }
            self.goes_tick(turn, false, to);
        }
    }

    /// Its way's over once it's so near a place: does it come so near?
    pub(super) fn till(&mut self, from: Point2, goal: Point2, near: f64) -> bool {
        let mut at = from;
        for i in 0..self.legs.len() {
            let leg = &mut self.legs[i];
            if let Some(part) = super::ways::comes_near(at, leg.to, goal, near) {
                leg.to = [0, 1].map(|k| at[k] + (leg.to[k] - at[k]) * part);
                leg.cost *= part;
                self.legs.truncate(i + 1);
                return true;
            }
            at = leg.to;
        }
        false
    }
}

/// How a body turns, by `orientInterp`: gathering so much a tick, so much at
/// most, slower when there's less left than that, how much (radians).
const BODIES: [[f64; 4]; 9] = [
    [0.07, 0.2, 0.2, 0.25],
    [0.03, 0.1, 0.2, 0.25],
    [0.015, 0.4, 0.8, 0.25],
    [0.005, 0.1, 1.2, 0.5],
    [0.04, 0.15, 1.2, 0.6],
    [0.05, 0.18, 1.2, 0.6],
    [0.1, 0.3, 0.8, 0.4],
    [0.003, 0.08, 1.2, 0.5],
    [0.001, 0.05, 1.4, 0.5],
];

/// Where a body faces (degrees), how fast it turns, the part of a tick gone.
#[derive(Debug, Clone, Copy)]
pub(super) struct Body {
    pub(super) face: f64,
    spin: f64,
    part: f64,
    /// Where it turns to.
    to: f64,
}

impl Body {
    pub(super) fn of(face: f64) -> Body {
        Body { face, spin: 0.0, part: 0.0, to: face }
    }

    fn turns(&mut self, to: f64, ticks: f64, how: usize) {
        let [gathers, most, slows, as_] = BODIES[if how < BODIES.len() { how } else { 0 }];
        self.part += ticks;
        self.to = to;
        while self.part >= 1.0 - 1e-3 {
            self.part -= 1.0;
            let by = apart(self.face, to).to_radians();
            if by.abs() < 1e-4 {
                // (There, till it turns again.)
                *self = Body { part: self.part.rem_euclid(1.0), ..Body::of(to) };
                return;
            }
            self.spin += if by < 0.0 { -gathers } else { gathers };
            let limit = by.abs().min(most) * (by.abs() / slows).min(1.0).powf(as_);
            self.spin = self.spin.clamp(-limit, limit);
            self.face = (self.face + self.spin.to_degrees()).rem_euclid(360.0);
        }
    }
}

impl Run<'_> {
    /// The time's gone on so far: the bodies turn.
    pub(super) fn bodies_turn(&mut self, map: &crate::console::Map, by: f64) {
        for u in 0..self.units.all.len() {
            let me = &self.units.all[u];
            let turned = self.ways.turned.remove(&u);
            let Some(body) = self.ways.bodies.get_mut(&u) else {
                self.ways.bodies.insert(u, Body::of(me.facing));
                continue;
            };
            if turned.is_none() && body.face == me.facing {
                continue;
            }
            let how = map.turns_as(me);
            let turned = turned.unwrap_or_default();
            let left = (by / TICK - turned.iter().map(|t| t.0).sum::<f64>()).max(0.0);
            let there = self.ways.plans.get_mut().get(&u).is_none_or(|p| p.legs.is_empty());
            if !there {
                // (Before it set off.)
                body.turns(body.to, left, how);
                if left > 1e-3 {
                    body.part = 0.0;
                }
            }
            let went = !turned.is_empty();
            for (ticks, face) in turned {
                body.turns(face, ticks, how);
            }
            if there {
                // (It has turned a tick further than it's gone: [`Run::faces`].)
                body.turns(me.facing, left + f64::from(u8::from(went)), how);
            }
        }
    }

    /// Where a unit's seen to face: one on its way turns first, goes there the
    /// next tick.
    pub(super) fn faces(&self, u: usize) -> f64 {
        let me = &self.units.all[u];
        let Some(mut body) = self.ways.bodies.get(&u).copied() else { return me.facing };
        let begun = self.orders.doing.get(&u).is_some_and(|d| d.stage == super::orders::Stage::Going && d.from <= self.timers.clock + 1e-7);
        if let Some(map) = self.defs.map().filter(|_| begun)
            && let Some(p) = self.ways.plans.borrow().get(&u).filter(|p| p.at == me.at)
            && let Some(leg) = p.legs.last()
        {
            body.turns(leg.face, 1.0, map.turns_as(me));
        }
        body.face
    }
}
