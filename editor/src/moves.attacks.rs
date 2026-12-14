//! Units attacking, ordered to or by themselves, for the Console view. As
//! 1.26a has it (wc3-run's `tests/maps/code-fights`): near enough (its
//! range from edge to edge) it swings, told (`..._UNIT_ATTACKED`), hits at
//! its damage point or lets a missile go, lets its arms down, waits for its
//! cooldown: what's broken off before the hit has none. One with nothing to
//! do looks for an enemy now and then (the nearest, buildings last), one
//! hit goes for who did it, its own near come too; after it, it's back
//! where it was. An attack's dice are the game's: the middle of them here.

use super::events::Event;
use super::fights::{Blow, What};
use super::orders::{At, Doing, MOVE, Stage};
use super::*;
use crate::console::Map;

const ATTACKED: [i64; 2] = [18, 62];
const ACQUIRED: i64 = 60;
/// What a creep's told come back.
const BACK: i64 = 851987;

/// How soon it begins (the game's: up to 0.3 s), how often those with
/// nothing to do look round.
const BEGINS: f64 = 0.12;
const LOOKS: f64 = 0.25;
/// How near its place one comes back.
const HOME: f64 = 50.0;
/// How far from it one chases, for how long yet since it's hit; it's the
/// first time so long after it's begun.
const CHASES: f64 = 1000.0;
const FOR: f64 = 5.0;
const FIRST: f64 = 4.0;
/// How far a peon hit runs.
const RUNS: f64 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// On its way to it, or waiting: looked at then.
    Seeks(f64),
    Swings(f64),
    /// Its arms let down.
    After(f64),
    /// There's no one: on then.
    Over(f64),
}

impl Phase {
    fn due(self) -> f64 {
        let (Phase::Seeks(t) | Phase::Swings(t) | Phase::After(t) | Phase::Over(t)) = self;
        t
    }
}

#[derive(Debug, Clone)]
struct Fight {
    /// Whom, or where.
    foe: At,
    /// No one's order.
    own: bool,
    phase: Phase,
    /// When it goes off.
    from: f64,
    /// Chased since.
    since: f64,
    /// When the swing began.
    began: f64,
}

#[derive(Debug, Default)]
pub(super) struct Attacks {
    all: std::collections::BTreeMap<usize, Fight>,
    /// When each can swing again.
    ready: HashMap<usize, f64>,
    /// Where those at it by themselves were; those going back there,
    /// told to.
    homes: HashMap<usize, [f64; 2]>,
    returning: HashSet<usize>,
    /// Those that look round before the others do.
    soon: Vec<(usize, f64)>,
    looked: f64,
    /// Immolation: whose, when it burns next, for the first time.
    burns: std::collections::BTreeMap<usize, (f64, bool)>,
}

impl Run<'_> {
    pub(super) fn attacks(&self, u: usize) -> bool {
        self.attacks.all.contains_key(&u)
    }

    /// Does anyone (for the page)?
    pub(super) fn anyone_fights(&self) -> bool {
        !self.attacks.all.is_empty() || !self.attacks.burns.is_empty()
    }

    pub(super) fn anyone_seeks(&self) -> bool {
        self.attacks.all.values().any(|f| matches!(f.phase, Phase::Seeks(_)))
    }

    /// Another order, its death: it's over.
    pub(super) fn lets_be(&mut self, u: usize) {
        self.attacks.all.remove(&u);
        self.attacks.homes.remove(&u);
        self.attacks.returning.remove(&u);
    }

    /// Looks round then.
    pub(super) fn looks_at(&mut self, u: usize, after: f64) {
        self.attacks.soon.push((u, self.timers.clock + after));
        self.auto_soon(u);
    }

    /// Ordered to attack one, or the ground.
    pub(super) fn set_on(&mut self, u: usize, foe: At) {
        let Some(map) = self.defs.map() else { return };
        self.begins(map, u, foe, false);
    }

    fn begins(&mut self, map: &Map, u: usize, foe: At, own: bool) {
        let now = self.timers.clock;
        let d = Doing { at: foe, ..Doing::told(0) };
        let turn = if map.goes(&self.units.all[u]) { map.turning(&self.units.all[u], self.turn_left(u, &d).abs()) } else { 0.0 };
        let mut f = Fight { foe, own, phase: Phase::Seeks(now), from: now + BEGINS, since: now + FIRST, began: now };
        // (One who goes turns on its way.)
        let (me, to) = (self.units.all[u].at, self.goal(u, &d));
        if (to[0] - me[0]).hypot(to[1] - me[1]) <= self.reach(map, u, &f) + 1e-3 {
            f.from += turn;
        }
        f.phase = Phase::Seeks(f.from);
        self.attacks.all.insert(u, f);
    }

    /// When something of it comes next.
    pub(super) fn next_attack(&self) -> Option<f64> {
        let looks = (!self.units.all.is_empty()).then_some(self.attacks.looked + LOOKS);
        let all = self.attacks.all.values().map(|f| f.phase.due());
        all.chain(self.attacks.soon.iter().map(|s| s.1)).chain(self.attacks.burns.values().map(|b| b.0)).chain(looks).min_by(f64::total_cmp)
    }

    pub(super) fn attack(&mut self, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let due = self.timers.clock + 1e-7;
        if let Some(u) = self.attacks.all.iter().find(|f| f.1.phase.due() <= due).map(|f| *f.0) {
            return self.fights_on(map, u, line);
        }
        if let Some(u) = self.attacks.burns.iter().find(|b| b.1.0 <= due).map(|b| *b.0) {
            return self.burn(map, u, line);
        }
        if let Some(i) = self.attacks.soon.iter().position(|s| s.1 <= due) {
            let (u, _) = self.attacks.soon.remove(i);
            return self.look_round(map, u, line);
        }
        self.attacks.looked = self.timers.clock;
        // (Only where there's more than one side.)
        let mut sides: Vec<i64> = self.units.all.iter().filter(|u| !u.gone && u.life > 0.0).map(|u| u.owner).collect();
        sides.sort_unstable();
        sides.dedup();
        if sides.iter().any(|a| sides.iter().any(|b| !self.friends(*a, *b))) {
            for u in 0..self.units.all.len() {
                self.look_round(map, u, line);
            }
        }
        for u in 0..self.units.all.len() {
            if !self.attacks.burns.contains_key(&u) && self.there_is(u) && map.always_burns(&self.units.all[u]) {
                self.burns(u, true);
            }
        }
        for u in self.attacks.burns.keys().copied().collect::<Vec<_>>() {
            if self.units.all[u].mana <= 0.0 && !map.always_burns(&self.units.all[u]) {
                self.attacks.burns.remove(&u);
                map.douse(&mut self.units.all[u]);
            }
        }
    }

    /// May it attack by itself now?
    fn idles(&self, map: &Map, u: usize) -> bool {
        let idle = match self.orders.doing.get(&u) {
            None => true,
            Some(d) if d.open => false,
            Some(d) => d.id == 0 || matches!((d.id, d.at), (super::orders::ATTACK | super::orders::PATROL | super::orders::PATROLLING, At::Point(_))),
        };
        idle && !self.works.busy(u) && !self.works.inside(u) && self.there_is(u) && !self.attacks(u) && !map.stunned(&self.units.all[u]) && !map.disarmed(&self.units.all[u]) && !self.orders.paused.contains_key(&u) && map.fights(&self.units.all[u]) && !map.is_type(&self.units.all[u], 16)
    }

    /// How far apart they are, edge to edge.
    fn between(&self, map: &Map, u: usize, w: usize) -> f64 {
        let [a, b] = [u, w].map(|i| &self.units.all[i]);
        (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) - map.collision(a) - map.collision(b)
    }

    fn look_round(&mut self, map: &Map, u: usize, line: usize) {
        if !self.idles(map, u) {
            return;
        }
        let me = &self.units.all[u];
        // (Unseen, it waits to be told.)
        if map.unseen(me) {
            return;
        }
        let mine = me.owner;
        let stays = self.orders.held.contains(&u) || !map.goes(me);
        let far = if stays { map.range(me) } else { map.acquires(me).max(map.range(me)) };
        let best = (0..self.units.all.len())
            .filter(|w| {
                let t = &self.units.all[*w];
                let near = (t.at[0] - me.at[0]).abs() <= far + 400.0 && (t.at[1] - me.at[1]).abs() <= far + 400.0;
                near && t.owner != mine && self.there_is(*w) && t.owner != 15 && !self.friends(mine, t.owner) && !map.safe(t)
            })
            .filter_map(|w| {
                let n = map.weapon(me, &self.units.all[w])?;
                let away = self.between(map, u, w);
                (away <= if stays { map.range_of(me, n) } else { far }).then(|| (map.built(&self.units.all[w]) && !map.fights(&self.units.all[w]), away, w))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let Some((_, _, w)) = best else { return };
        // (Its camp's with it.)
        let at = self.units.all[u].at;
        self.acquires(map, u, w, line);
        if mine >= 12 {
            for c in 0..self.units.all.len() {
                let t = &self.units.all[c];
                if t.owner == mine && (t.at[0] - at[0]).hypot(t.at[1] - at[1]) <= map.calls(true) && self.idles(map, c) && map.weapon(t, &self.units.all[w]).is_some() && map.goes(t) {
                    self.acquires(map, c, w, line);
                }
            }
        }
    }

    /// It's found whom to attack.
    fn acquires(&mut self, map: &Map, u: usize, w: usize, line: usize) {
        let own = self.orders.doing.get(&u).is_none_or(|d| d.id == 0);
        if own {
            let at = self.units.all[u].at;
            self.attacks.homes.entry(u).or_insert(at);
            self.orders.doing.remove(&u);
        }
        self.begins(map, u, At::Unit(w), own);
        let mut e = Event::default();
        e.data = super::units::of_unit(None, "", u);
        e.data.extend([("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))), ("GetEventTargetUnit", Val::Unit(w))]);
        self.tell_of_unit(-1, ACQUIRED, u, e, line);
    }

    /// One's hit by another: it goes for it, so do those near; a peon runs.
    pub(super) fn struck(&mut self, u: usize, by: usize, attacked: bool, line: usize) {
        let Some(map) = self.defs.map() else { return };
        if !self.there_is(u) || !self.there_is(by) || self.friends(self.units.all[u].owner, self.units.all[by].owner) {
            return;
        }
        let (now, creep) = (self.timers.clock, self.units.all[u].owner >= 12);
        if let Some(f) = self.attacks.all.get_mut(&u).filter(|_| !creep) {
            f.since = f.since.max(now);
        }
        self.auto_soon(u);
        let peon = map.is_type(&self.units.all[u], 16);
        if (peon || attacked && !map.fights(&self.units.all[u])) && !self.orders.doing.contains_key(&u) && !self.orders.held.contains(&u) && !self.attacks(u) && map.goes(&self.units.all[u]) {
            self.runs(u, if peon { MOVE } else { super::orders::ATTACK }, by, RUNS, line);
        }
        let (owner, help) = (self.units.all[u].owner, map.calls(creep));
        let at = self.units.all[u].at;
        let near = |w: &usize| {
            let t = &self.units.all[*w];
            t.owner == owner && self.idles(map, *w) && (t.at[0] - at[0]).hypot(t.at[1] - at[1]) <= help
        };
        let mut all: Vec<usize> = (0..self.units.all.len()).filter(near).collect();
        all.sort_by_key(|w| *w != u);
        for w in all {
            let me = &self.units.all[w];
            let Some(n) = map.weapon(me, &self.units.all[by]) else { continue };
            let stays = self.orders.held.contains(&w) || !map.goes(me);
            if self.there_is(by) && (!stays || self.between(map, w, by) <= map.range_of(me, n)) {
                self.acquires(map, w, by, line);
            }
        }
    }

    /// One's gone: those at it go on.
    pub(super) fn no_more(&mut self, w: usize) {
        let then = self.timers.clock + LOOKS;
        for f in self.attacks.all.values_mut().filter(|f| f.foe == At::Unit(w)) {
            f.phase = Phase::Over(then);
        }
    }

    /// Has one to come nearer to whom it fights?
    pub(super) fn seeks_far(&self, map: &Map, u: usize) -> bool {
        let Some(f) = self.attacks.all.get(&u).filter(|f| matches!(f.phase, Phase::Seeks(_))) else { return false };
        let me = &self.units.all[u];
        let to = match f.foe {
            At::Unit(w) => self.units.all[w].at,
            At::Point(p) => p,
            _ => return false,
        };
        let stays = f.own && self.orders.held.contains(&u) || !map.goes(me);
        !stays && !self.way_done(u) && (to[0] - me.at[0]).hypot(to[1] - me.at[1]) > self.reach(map, u, f) + 1e-3
    }

    /// Where a fight takes one, how near, to whom: for the time going on.
    pub(super) fn chased(&self, map: &Map) -> Vec<(usize, [f64; 2], f64, f64, Option<usize>)> {
        let far = |u: usize, f: &Fight| {
            let me = &self.units.all[u];
            let stays = f.own && self.orders.held.contains(&u) || !map.goes(me);
            let to = match f.foe {
                At::Unit(w) => self.units.all[w].at,
                At::Point(p) => p,
                _ => return None,
            };
            let whom = if let At::Unit(w) = f.foe { Some(w) } else { None };
            (!stays && matches!(f.phase, Phase::Seeks(_))).then(|| (u, to, self.reach(map, u, f), f.from, whom))
        };
        self.attacks.all.iter().filter_map(|(u, f)| far(*u, f)).collect()
    }

    /// How near one has to be, from middle to middle.
    fn reach(&self, map: &Map, u: usize, f: &Fight) -> f64 {
        let me = &self.units.all[u];
        match f.foe {
            At::Unit(w) => {
                let to = &self.units.all[w];
                map.range_of(me, map.weapon(me, to).unwrap_or(1)) + map.collision(me) + map.collision(to)
            }
            _ => map.range(me) + map.collision(me),
        }
    }

    /// What comes next of one's fight.
    fn fights_on(&mut self, map: &Map, u: usize, line: usize) {
        let now = self.timers.clock;
        let Some(f) = self.attacks.all.get(&u).cloned() else { return };
        let there = match f.foe {
            At::Unit(w) => self.there_is(w) && !map.safe(&self.units.all[w]),
            _ => true,
        };
        if !self.there_is(u) || !there || matches!(f.phase, Phase::Over(_)) {
            return self.over(u, line);
        }
        let to = match f.foe {
            At::Unit(w) => self.units.all[w].at,
            At::Point(p) => p,
            _ => return self.over(u, line),
        };
        let kept = self.kept_till(u);
        if kept > now + 1e-6 && !matches!(f.phase, Phase::After(_)) {
            if let Some(f) = self.attacks.all.get_mut(&u) {
                f.phase = Phase::Seeks(kept);
            }
            return;
        }
        let me = &self.units.all[u];
        let n = if let At::Unit(w) = f.foe { map.weapon(me, &self.units.all[w]) } else { Some(1) };
        let Some(n) = n else { return self.over(u, line) };
        let way = (to[0] - me.at[0]).hypot(to[1] - me.at[1]);
        let reach = self.reach(map, u, &f);
        let (left, comes) = self.way(u, to, reach, if let At::Unit(w) = f.foe { Some(w) } else { None });
        // (At a building's side, it's there, however far its middle.)
        let way = if left <= 1e-3 && comes { way.min(reach) } else { way };
        let quick = map.haste(me);
        // (Too far from where it was, for too long: a creep though it
        // fights.)
        if matches!(f.phase, Phase::Seeks(_)) && (way > reach + 1e-3 || me.owner >= 12)
            && let Some(home) = self.attacks.homes.get(&u).copied().filter(|h| f.own && now >= f.since + FOR && (h[0] - me.at[0]).hypot(h[1] - me.at[1]) > CHASES)
        {
            self.take_up(u, Doing { at: At::Point(home), lit: "CmdMove".into(), stage: Stage::Going, ..Doing::told(MOVE) }, line);
            self.attacks.returning.insert(u);
            return self.tell_order(u, MOVE, At::Point(home), line);
        }
        let phase = match f.phase {
            Phase::Seeks(_) if way <= reach + 1e-3 => {
                let ready = self.attacks.ready.get(&u).copied().unwrap_or(0.0);
                if ready > now + 1e-7 {
                    Phase::Seeks(ready)
                } else {
                    let face = (to[1] - me.at[1]).atan2(to[0] - me.at[0]).to_degrees();
                    let point = map.swing(me, n)[0] / quick;
                    self.units.all[u].facing = face;
                    if let Some(f) = self.attacks.all.get_mut(&u) {
                        (f.began, f.phase) = (now, Phase::Swings(now + point));
                    }
                    if let At::Unit(w) = f.foe {
                        let mut e = Event::default();
                        e.data = super::units::of_unit(None, "", w);
                        e.data.extend([("GetTriggerPlayer", Val::Player(self.owner(w).unwrap_or(0))), ("GetAttacker", Val::Unit(u))]);
                        self.tell_of_unit(ATTACKED[0], ATTACKED[1], w, e, line);
                    }
                    return;
                }
            }
            Phase::Seeks(_) => {
                if f.own && self.orders.held.contains(&u) || !map.goes(me) {
                    return self.over(u, line);
                }
                let speed = map.walks(me);
                // (There's no way to it.)
                if speed <= 0.0 || left <= 1e-3 {
                    return self.over(u, line);
                }
                // (Who's chased may go on, or come nearer.)
                let moves = matches!(f.foe, At::Unit(w) if self.orders.doing.get(&w).is_some_and(|d| d.stage == Stage::Going) || self.attacks(w));
                let left = left / speed;
                Phase::Seeks(now.max(f.from) + if moves { (left / 2.0).clamp(0.03, 0.25) } else { left.max(1e-3) })
            }
            Phase::Swings(_) => {
                let [_, back, cool] = map.swing(me, n);
                self.attacks.ready.insert(u, f.began + cool / quick);
                if let Some(f) = self.attacks.all.get_mut(&u) {
                    f.phase = Phase::After(now + back / quick);
                }
                if way <= reach + map.keeps(me, n) {
                    self.lets_go(map, u, n, &f, to, way, line);
                }
                return;
            }
            _ => Phase::Seeks(now),
        };
        if let Some(f) = self.attacks.all.get_mut(&u) {
            f.phase = phase;
        }
    }

    /// The hit, or what's shot.
    #[allow(clippy::too_many_arguments)]
    fn lets_go(&mut self, map: &Map, u: usize, n: u32, f: &Fight, to: [f64; 2], way: f64, line: usize) {
        let me = &self.units.all[u].clone();
        let more = map.arms(me).map_or(0, |id| map.tech(me.owner, crate::console::units::number_of(&id), &self.players.techs).1);
        let blow = Blow { by: u, much: map.blow(me, n, more), attack: map.attack_kind(me, n), damage: Some(4) };
        self.seen(u);
        if map.rolls(me, n) {
            self.note(line, "an attack's damage is the game's dice: the middle of it here");
        }
        let speed = map.missile(me, n);
        let edge = if let At::Unit(w) = f.foe { map.collision(&self.units.all[w]) } else { 0.0 };
        let flies = if speed > 0.0 { (way - edge).max(0.0) / speed } else { 0.0 };
        let what = match f.foe {
            At::Unit(w) if !map.bursts(me, n) => What::One(w),
            _ => What::Burst(to, n),
        };
        let mut blow = blow;
        if let What::One(w) = what
            && let Some(of) = self.arrow(map, u, w)
        {
            blow.much += self.shoots(map, u, w, &of, flies);
        }
        match what {
            What::One(w) if flies <= 0.0 => self.hit(w, blow, line),
            _ => self.lands(flies, what, blow),
        }
    }

    /// It's attacked otherwise: when it may again.
    pub(super) fn swung(&mut self, u: usize, till: f64) {
        self.attacks.ready.insert(u, till);
    }

    /// There's no one to attack any more.
    fn over(&mut self, u: usize, line: usize) {
        let Some(f) = self.attacks.all.remove(&u) else { return };
        if !self.there_is(u) {
            return;
        }
        let now = self.timers.clock;
        if f.own {
            let at = self.units.all[u].at;
            match self.attacks.homes.get(&u).copied() {
                Some(h) if (h[0] - at[0]).hypot(h[1] - at[1]) > HOME && !self.orders.held.contains(&u) && self.defs.map().is_some_and(|m| m.goes(&self.units.all[u])) => {
                    self.orders.given += 1;
                    let n = self.orders.given;
                    self.orders.doing.insert(u, Doing { at: At::Point(h), lit: "CmdStop".into(), near: HOME, stage: Stage::Going, n, from: super::meets::sets_off(now), ..Doing::told(0) });
                }
                _ => _ = self.attacks.homes.remove(&u),
            }
        } else {
            match self.orders.doing.get_mut(&u) {
                // (On its way again.)
                Some(d) if matches!(d.at, At::Point(_)) && f.foe != d.at => d.from = super::meets::sets_off(now),
                _ => _ = self.orders.doing.remove(&u),
            }
        }
        _ = line;
        // (Another one's looked for at once.)
        self.looks_at(u, 0.0);
    }

    /// Come where it was sent: it looks round; a creep back is told so.
    pub(super) fn arrived(&mut self, u: usize, line: usize) {
        self.attacks.homes.remove(&u);
        if self.attacks.returning.remove(&u) && self.units.all[u].owner >= 12 {
            self.tell_order(u, BACK, At::Nothing, line);
            return self.looks_at(u, 1.0);
        }
        self.looks_at(u, 0.0);
    }

    /// Immolation turned on, or off.
    pub(super) fn burns(&mut self, u: usize, on: bool) {
        if on {
            self.attacks.burns.insert(u, (self.timers.clock + 0.01, true));
        } else {
            self.attacks.burns.remove(&u);
        }
    }

    pub(super) fn burns_from(&mut self, u: usize, after: f64) {
        self.attacks.burns.insert(u, (self.timers.clock + after, true));
    }

    /// The mana it takes a second.
    pub(super) fn burnt(&self, map: &Map, u: usize) -> f64 {
        if self.attacks.burns.contains_key(&u) { map.burning(&self.units.all[u]).map_or(0.0, |b| b.1[1]) } else { 0.0 }
    }

    /// Those round it burn: each second, a paused one the first time.
    fn burn(&mut self, map: &Map, u: usize, line: usize) {
        let Some((ability, [much, _, area])) = map.burning(&self.units.all[u]).filter(|_| self.there_is(u)) else {
            self.attacks.burns.remove(&u);
            return;
        };
        let Some(b) = self.attacks.burns.get_mut(&u) else { return };
        let first = std::mem::take(&mut b.1);
        b.0 += 1.0;
        let at = self.units.all[u].at;
        for w in 0..self.units.all.len() {
            let t = &self.units.all[w];
            let near = (t.at[0] - at[0]).hypot(t.at[1] - at[1]) - map.collision(t) <= area;
            if near && w != u && self.there_is(w) && self.may(map, &ability, u, w) && (first || !self.orders.paused.contains_key(&w)) {
                self.hit(w, Blow { by: u, much, attack: Some(0), damage: Some(8) }, line);
            }
        }
    }
}
