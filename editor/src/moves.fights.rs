//! Damage, its deaths, their experience and bounty, for the Console view.
//! As 1.26a has it (wc3-run's `tests/maps/code-damage`): what's done is of
//! the attack's kind by the armor's (`DamageBonus...`), then, of
//! `DAMAGE_TYPE_NORMAL` alone, of how much armor there is; it's told where
//! it's done, the life taken after; with 0.405 or less it's dead, its
//! killer's heroes have the experience, then it's told of. Those within
//! 1200 share it, each by the own level; none's there: all the player's
//! do. One removed has its part till the turn's over.

use super::events::Event;
use super::orders::{DEATH, OWN_DEATH};
use super::*;
use crate::console::Map;
use crate::console::units::number_of;

const DAMAGED: i64 = 52;
/// `ALLIANCE_SHARED_XP`.
const SHARED_XP: i64 = 3;
const LEVEL: [i64; 2] = [41, 78];
const SKILL: [i64; 2] = [42, 79];

/// `ATTACK_TYPE_...`, `DAMAGE_TYPE_...`: None is none (null).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Blow {
    pub by: usize,
    pub much: f64,
    pub attack: Option<i64>,
    pub damage: Option<i64>,
}

/// At whom it is: all in a circle; what an attack's bursts over.
#[derive(Debug, Clone, Copy)]
pub(super) enum What {
    One(usize),
    Round([f64; 3]),
    Burst([f64; 2], u32),
}

/// One to come, when.
#[derive(Debug, Clone)]
struct Later {
    at: f64,
    what: What,
    blow: Blow,
}

#[derive(Debug, Default)]
pub(super) struct Fights {
    later: Vec<Later>,
    /// `SetPlayerHandicapXP`.
    rates: HashMap<i64, f64>,
    /// Their experience stopped.
    still: HashSet<usize>,
    /// Removed, alive, when.
    left: Vec<(usize, f64)>,
}

impl Run<'_> {
    /// A native of these; None: it's none.
    pub(super) fn fights(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let konst = |i: usize| if let Some(Some(Val::Const(n))) = v.get(i) { Some(*n) } else { None };
        let unit = |i: usize| if let Some(Some(Val::Unit(u))) = v.get(i) { Some(*u) } else { None };
        let null = |i: usize| matches!(v.get(i), Some(Some(Val::Null)));
        let first = v.first().cloned().flatten();
        Some(match name {
            "ConvertAttackType" | "ConvertDamageType" | "ConvertWeaponType" => if let Some(Val::Int(i)) = first { Some(Val::Const(i)) } else { None },
            "GetEventDamage" | "GetEventDamageSource" | "GetLearnedSkill" | "GetLearnedSkillLevel" | "GetTrainedUnitType" | "GetTrainedUnit" | "GetResearched" | "GetSummonedUnit" | "GetSummoningUnit" => {
                let now = self.events.now();
                match now.and_then(|n| n.data.iter().find(|d| d.0 == name)) {
                    Some((_, v)) => Some(v.clone()),
                    None if now.is_some_and(|n| n.made) || !self.events.playing => None,
                    None if name == "GetEventDamage" => Some(Val::Real(0.0)),
                    None if matches!(name, "GetEventDamageSource" | "GetTrainedUnit" | "GetSummonedUnit" | "GetSummoningUnit") => Some(Val::Null),
                    None => Some(Val::Int(0)),
                }
            }
            "UnitDamageTarget" => {
                if null(0) || null(1) {
                    return Some(Some(Val::Bool(false)));
                }
                let (Some(by), Some(to), Some(much)) = (unit(0), unit(1), real(2)) else {
                    self.note(line, "who's damaged, how much, isn't known without the game: not done here");
                    return Some(None);
                };
                self.hit(to, Blow { by, much, attack: konst(5), damage: konst(6) }, line);
                Some(Val::Bool(true))
            }
            "UnitDamagePoint" => {
                if null(0) {
                    return Some(Some(Val::Bool(false)));
                }
                let (Some(by), Some(wait), Some(far), Some(x), Some(y), Some(much)) = (unit(0), real(1), real(2), real(3), real(4), real(5)) else {
                    self.note(line, "who's damaged, how much, isn't known without the game: not done here");
                    return Some(None);
                };
                let blow = Blow { by, much, attack: konst(8), damage: konst(9) };
                if wait > 0.0 {
                    self.fights.later.push(Later { at: self.timers.clock + wait, what: What::Round([x, y, far]), blow });
                } else {
                    self.hit_round([x, y, far], blow, line);
                }
                Some(Val::Bool(true))
            }
            "SetUnitInvulnerable" => {
                let (Some(map), Some(u), Some(Some(Val::Bool(on)))) = (self.defs.map(), unit(0), v.get(1)) else { return Some(None) };
                let id = number_of("Avul");
                if *on { map.give(&mut self.units.all[u], id) } else { map.take(&mut self.units.all[u], id) };
                None
            }
            "SetPlayerHandicapXP" => {
                if let (Some(Val::Player(p)), Some(rate)) = (first, real(1)) {
                    self.fights.rates.insert(p, rate);
                }
                None
            }
            "GetPlayerHandicapXP" => if let Some(Val::Player(p)) = first { Some(Val::Real(self.fights.rates.get(&p).copied().unwrap_or(1.0))) } else { None },
            "SuspendHeroXP" => {
                if let (Some(u), Some(Some(Val::Bool(on)))) = (unit(0), v.get(1)) {
                    if *on { self.fights.still.insert(u) } else { self.fights.still.remove(&u) };
                }
                None
            }
            "IsSuspendedXP" => unit(0).map(|u| Val::Bool(self.fights.still.contains(&u))),
            _ => return None,
        })
    }

    /// The next blow to come, for the time.
    pub(super) fn next_blow(&self) -> Option<f64> {
        self.fights.later.iter().map(|l| l.at).min_by(f64::total_cmp)
    }

    /// It's come.
    pub(super) fn blows(&mut self, line: usize) {
        let now = self.timers.clock;
        let Some(i) = self.fights.later.iter().position(|l| l.at <= now + 1e-7) else { return };
        let due = self.fights.later.remove(i);
        match due.what {
            What::One(w) => self.hit(w, due.blow, line),
            What::Round(r) => self.hit_round(r, due.blow, line),
            What::Burst(at, n) => self.burst(at, n, due.blow, line),
        }
    }

    /// Shot: there so long after.
    pub(super) fn lands(&mut self, after: f64, what: What, blow: Blow) {
        self.fights.later.push(Later { at: self.timers.clock + after, what, blow });
    }

    /// All round where it falls, the less the farther.
    fn burst(&mut self, at: [f64; 2], n: u32, blow: Blow, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let by = self.units.all[blow.by].clone();
        let part = |w: usize| {
            let t = &self.units.all[w];
            let far = (t.at[0] - at[0]).hypot(t.at[1] - at[1]) - map.collision(t);
            (w != blow.by && self.there_is(w) && map.bursts_on(&by, n, t, self.friends(by.owner, t.owner))).then(|| map.burst_part(&by, n, far))
        };
        let all: Vec<(usize, f64)> = (0..self.units.all.len()).filter_map(|w| Some((w, part(w).filter(|p| *p > 0.0)?))).collect();
        for (w, part) in all {
            self.hit(w, Blow { much: blow.much * part, ..blow }, line);
        }
    }

    fn hit_round(&mut self, [x, y, far]: [f64; 3], blow: Blow, line: usize) {
        let mut all: Vec<usize> = (0..self.units.all.len()).filter(|u| self.there_is(*u)).collect();
        all.retain(|u| (self.units.all[*u].at[0] - x).hypot(self.units.all[*u].at[1] - y) <= far);
        self.in_place(&mut all);
        for u in all {
            self.hit(u, blow, line);
        }
    }

    /// How much of it is done.
    pub(super) fn done_of(&self, map: &Map, to: usize, blow: &Blow) -> f64 {
        let me = &self.units.all[to];
        if map.safe(me) {
            return 0.0;
        }
        let more = map.armored(me).map_or(0, |id| map.tech(me.owner, number_of(&id), &self.players.techs).1);
        blow.much.max(0.0) * map.taken_of(me, blow.attack, blow.damage, more)
    }

    /// Damage done to one: told, its life taken, its death.
    pub(super) fn hit(&mut self, to: usize, blow: Blow, line: usize) {
        let Some(map) = self.defs.map() else { return };
        if !self.there_is(to) {
            return;
        }
        let much = self.done_of(map, to, &blow);
        if much > 0.0 {
            self.struck(to, blow.by, blow.damage == Some(4), line);
        }
        let mut e = Event::default();
        e.data = super::units::of_unit(None, "", to);
        e.data.extend([("GetTriggerPlayer", Val::Player(self.owner(to).unwrap_or(0))), ("GetEventDamage", Val::Real(much)), ("GetEventDamageSource", Val::Unit(blow.by))]);
        self.tell_of_unit(-1, DAMAGED, to, e, line);
        if !self.there_is(to) || much <= 0.0 {
            return;
        }
        let was = self.eaten();
        let me = &mut self.units.all[to];
        me.life = (me.life - much).min(me.max[0]);
        self.wakes_up(to);
        let me = &mut self.units.all[to];
        if me.life <= super::healing::DEAD {
            if !self.eggs(map, to, line) {
                self.units.all[to].life = 0.0;
                self.killed(to, blow.by, line);
            }
        }
        self.eaten_since(was, line);
        self.limits(false, line);
    }

    /// One killed by another: the experience, the bounty, its death told.
    pub(super) fn killed(&mut self, u: usize, by: usize, line: usize) {
        self.lost(u);
        if let Some(map) = self.defs.map() {
            self.experience(map, u, by, line);
            self.bounty(map, u, by, line);
        }
        self.fell(u, Some(by), line);
    }

    /// Shared by those near it; by all of the player's, if none's near.
    fn experience(&mut self, map: &Map, u: usize, by: usize, line: usize) {
        let dead = &self.units.all[u];
        let (owner, at) = (self.units.all[by].owner, dead.at);
        if self.friends(owner, dead.owner) || owner == dead.owner {
            return;
        }
        let worth = map.worth(dead);
        if worth <= 0.0 {
            return;
        }
        let creep = dead.owner >= 12;
        let now = self.timers.clock;
        self.fights.left.retain(|l| l.1 >= now - 1e-7);
        let is = |w: usize| {
            let t = &self.units.all[w];
            map.is_type(t, 0) && (self.there_is(w) || self.fights.left.iter().any(|l| l.0 == w))
        };
        let gets = |p: i64| p == owner || self.allied(owner, p, SHARED_XP);
        let heroes: Vec<usize> = (0..self.units.all.len()).filter(|w| is(*w) && gets(self.units.all[*w].owner)).collect();
        let far = map.reach_of_xp();
        let mut near = heroes.clone();
        near.retain(|w| (self.units.all[*w].at[0] - at[0]).hypot(self.units.all[*w].at[1] - at[1]) <= far);
        let all = if near.is_empty() && map.xp_anywhere() { heroes } else { near };
        let part = worth / all.len().max(1) as f64;
        for w in all {
            if !self.there_is(w) || self.fights.still.contains(&w) {
                continue;
            }
            let t = &self.units.all[w];
            let rate = self.fights.rates.get(&t.owner).copied().unwrap_or(1.0);
            let has = (part * map.xp_rate(t, creep) * rate + 0.5 + 1e-6).floor() as i64;
            self.learns(w, line, |map, t| {
                let had = map.number_asked(t, "GetHeroXP").unwrap_or(0);
                map.set_xp(t, had + has);
            });
        }
    }

    /// What's done to a hero's experience or level: a new level's told.
    pub(super) fn learns(&mut self, u: usize, line: usize, does: impl FnOnce(&Map, &mut crate::console::Stands)) {
        let Some(map) = self.defs.map() else { return };
        let level = |t: &crate::console::Stands| map.number_asked(t, "GetHeroLevel").unwrap_or(0);
        let t = &mut self.units.all[u];
        let was = level(t);
        does(map, t);
        if level(t) > was {
            self.tell_hero(LEVEL, u, Vec::new(), line);
        }
    }

    /// A skill learnt is told of.
    pub(super) fn learnt(&mut self, u: usize, id: i64, level: i64, line: usize) {
        self.tell_hero(SKILL, u, vec![("GetLearnedSkill", Val::Int(id)), ("GetLearnedSkillLevel", Val::Int(level))], line);
    }

    fn tell_hero(&mut self, [any, own]: [i64; 2], u: usize, more: Vec<(&'static str, Val)>, line: usize) {
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(any), "", u);
        e.data.push(("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))));
        e.data.extend(more);
        self.tell_of_unit(any, own, u, e, line);
    }

    /// Of those whose player gives it: the creeps', by default.
    fn bounty(&mut self, map: &Map, u: usize, by: usize, line: usize) {
        let (from, to) = (self.units.all[u].owner, self.units.all[by].owner);
        if from == to || self.friends(to, from) || !self.gives_bounty(from) {
            return;
        }
        let [gold, lumber] = map.bounty(&self.units.all[u]);
        if gold + lumber > 0 {
            self.note(line, "a bounty is the game's dice: the middle of it here");
            self.pay(to, [-gold, -lumber], line);
        }
    }

    /// Removed: what there is to share is shared with it yet.
    pub(super) fn leaves(&mut self, u: usize) {
        if self.units.all[u].life > 0.0 {
            self.fights.left.push((u, self.timers.clock));
        }
    }

    /// Its death told, its killer if there's one.
    pub(super) fn tell_death(&mut self, u: usize, by: Option<usize>, line: usize) {
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(DEATH), "", u);
        e.data.push(("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))));
        e.data.extend(by.map(|w| ("GetKillingUnit", Val::Unit(w))));
        self.tell_of_unit(DEATH, OWN_DEATH, u, e, line);
    }
}
