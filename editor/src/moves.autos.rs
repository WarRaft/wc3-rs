//! What units do with no one's order but their data's, for the Console
//! view: cast by themselves what's lit (Heal, Slow, Bloodlust ...), come
//! back of an egg, go to a hall to be militia. As 1.26a has it (wc3-run's
//! `tests/maps/code-buffs`): one with nothing to do looks round as it's
//! there, as it's done, as it's hit, and each 3 s; heals whoever's hurt,
//! else helps or harms those that fight and haven't its buff yet. Which of
//! several the game takes isn't known: the nearest here.

use super::orders::{At, Doing, Stage};
use super::*;
use crate::console::Map;
use crate::console::casts::Under;

/// How often one looks, how soon after what it did.
const LOOKS: f64 = 3.0;
const SOON: f64 = 0.02;

/// A phoenix's to an egg and back; its spell's own.
pub(super) const MORPHS: i64 = 852482;
const CONVERT: i64 = 852071;
const UNCONVERT: i64 = 852651;
const SPELL: [i64; 3] = [272, 273, 274];

/// A hall's nearer than this by so much from edge to edge.
const DOOR: f64 = 32.0;

#[derive(Debug, Default)]
pub(super) struct Autos {
    /// When each looks next; how many units were asked if they do.
    next: std::collections::BTreeMap<usize, f64>,
    asked: usize,
}

/// Whom one's for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum For {
    Hurt,
    Friends,
    Foes,
}

fn for_whom(code: &str) -> Option<For> {
    Some(match code {
        "Ahea" | "Anhe" | "Anh1" | "Anh2" => For::Hurt,
        "Ainf" | "ACif" | "Ablo" | "ACbb" | "ACbl" => For::Friends,
        "Aslo" | "ACsw" | "Acrs" | "ACcs" | "Afae" | "ACff" | "Acri" | "Scri" => For::Foes,
        _ => return None,
    })
}

impl Run<'_> {
    pub(super) fn next_auto(&self) -> Option<f64> {
        if self.autos.asked < self.units.all.len() {
            return Some(self.timers.clock);
        }
        self.autos.next.values().copied().min_by(f64::total_cmp)
    }

    /// Looks again soon, if it does at all.
    pub(super) fn auto_soon(&mut self, u: usize) {
        let at = self.timers.clock + SOON;
        if let Some(t) = self.autos.next.get_mut(&u) {
            *t = at;
        }
    }

    /// One turned on (off: it finds nothing to cast).
    pub(super) fn auto_set(&mut self, u: usize) {
        self.autos.next.entry(u).or_insert(self.timers.clock + LOOKS);
    }

    pub(super) fn auto(&mut self, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let now = self.timers.clock;
        while self.autos.asked < self.units.all.len() {
            let u = self.autos.asked;
            self.autos.asked += 1;
            if map.by_itself(&self.units.all[u]).iter().any(|a| for_whom(map.code_of(a)).is_some()) {
                self.autos.next.insert(u, now + SOON);
            }
        }
        let Some(u) = self.autos.next.iter().find(|n| *n.1 <= now + 1e-7).map(|n| *n.0) else { return };
        if !self.there_is(u) {
            self.autos.next.remove(&u);
            return;
        }
        self.autos.next.insert(u, now + LOOKS);
        let me = &self.units.all[u];
        // (One that runs stops for it.)
        let busy = |d: &Doing| d.id != 0 && !(d.id == super::orders::ATTACK && d.lit == "CmdMove");
        if self.orders.doing.get(&u).is_some_and(busy) || self.orders.paused.contains_key(&u) || map.stunned(me) || map.muted(me) {
            return;
        }
        for of in map.by_itself(me) {
            let Some(whom) = for_whom(map.code_of(&of)).filter(|_| self.can(map, u, &of)) else { continue };
            let Some(order) = map.order_number(&of) else { continue };
            let Some(w) = self.in_need(map, u, &of, whom) else { continue };
            if self.give(u, order, At::Unit(w), line) {
                return;
            }
        }
    }

    fn in_need(&self, map: &Map, u: usize, of: &str, whom: For) -> Option<usize> {
        let me = &self.units.all[u];
        let far = map.cast_range(of).max(map.acquires(me));
        let buff = map.buff(of, 0);
        let needs = |w: &usize| {
            let t = &self.units.all[*w];
            match whom {
                For::Hurt => t.life < t.max[0] - 0.5,
                _ => self.attacks(*w) && !map.buffed(t, &buff),
            }
        };
        let away = |w: &usize| {
            let t = &self.units.all[*w];
            (t.at[0] - me.at[0]).hypot(t.at[1] - me.at[1])
        };
        (0..self.units.all.len()).filter(|w| self.there_is(*w) && away(w) <= far && needs(w) && (whom == For::Foes) != self.friends(me.owner, self.units.all[*w].owner) && self.may(map, of, u, *w)).min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    /// A phoenix with no life left: an egg soon, if it isn't one; is it?
    pub(super) fn eggs(&mut self, map: &Map, u: usize, line: usize) -> bool {
        let Some(of) = map.egg_of(&self.units.all[u]) else { return false };
        if self.orders.doing.get(&u).is_some_and(|d| d.id == MORPHS) {
            return true;
        }
        // (It's at none there, and not dead.)
        self.units.all[u].life = super::healing::DEAD + 0.01;
        self.morphs(u, &of, line);
        let takes = map.at_level(&self.units.all[u], &of, "dur") + map.at_level(&self.units.all[u], &of, "datad");
        self.lays(map, u, u, Under { of: of.clone(), safe: true, ..Under::default() }, None, takes, line);
        self.casts_later(takes, u, &of, super::casts::What::Egg);
        true
    }

    /// The spell of it told, as it begins.
    fn morphs(&mut self, u: usize, of: &str, line: usize) {
        self.take_up(u, Doing { of: Some(of.into()), open: true, stage: Stage::There, ..Doing::told(MORPHS) }, line);
        self.tell_order(u, MORPHS, At::Nothing, line);
        for which in SPELL {
            self.tell_spell(which, u, of, At::Nothing, line);
        }
    }

    /// It's an egg now; it's one no more, if it's lived till then.
    pub(super) fn egg(&mut self, map: &Map, u: usize, of: &str, line: usize) {
        if !self.there_is(u) {
            return;
        }
        let me = self.units.all[u].clone();
        let (own, egg) = (map.said_at(&me, of, "dataa"), map.said_at(&me, of, "unitid"));
        let was = self.eaten();
        if *me.placed().kind_id() == egg {
            self.morphs(u, of, line);
            map.reshaped(&mut self.units.all[u], &own, 0);
            let ends = self.timers.clock + map.at_level(&me, of, "dur");
            if let Some(d) = self.orders.doing.get_mut(&u).filter(|d| d.id == MORPHS) {
                d.stage = Stage::Ending(ends);
            }
        } else {
            self.finish(map, u, line);
            map.reshaped(&mut self.units.all[u], &egg, 0);
            self.casts_later(map.at_level(&me, of, "herodur"), u, of, super::casts::What::Egg);
        }
        let me = &mut self.units.all[u];
        me.life = me.max[0];
        self.eaten_since(was, line);
        self.looks_at(u, 0.0);
    }

    /// A peasant's order to be militia, or no more; a hall's bell, for all
    /// near it. None: another's.
    pub(super) fn militia(&mut self, map: &Map, u: usize, id: i64, name: &str, of: &str, line: usize) -> Option<bool> {
        let off = map.order_is(of, "unorder", name);
        match map.code_of(of) {
            "Amil" => {
                let hall = self.hall(map, u, of, off)?;
                Some(hall.is_some_and(|w| {
                    self.to_hall(map, u, id, of, w, line);
                    true
                }))
            }
            "Amic" => {
                self.take_up(u, Doing::told(id), line);
                self.tell_order(u, id, At::Nothing, line);
                if self.current(u) == id {
                    self.orders.doing.remove(&u);
                }
                let (at, owner, far) = (self.units.all[u].at, self.units.all[u].owner, map.at_level(&self.units.all[u], of, "area"));
                for w in (0..self.units.all.len()).rev() {
                    let t = &self.units.all[w];
                    if t.owner != owner || !self.there_is(w) || (t.at[0] - at[0]).hypot(t.at[1] - at[1]) > far {
                        continue;
                    }
                    let Some(of) = map.called_up(t) else { continue };
                    if let Some(Some(_)) = self.hall(map, w, &of, off) {
                        self.to_hall(map, w, if off { UNCONVERT } else { CONVERT }, &of, u, line);
                    }
                }
                Some(true)
            }
            _ => None,
        }
    }

    /// The nearest hall it can go to; none if it's what it's to be.
    #[allow(clippy::option_option)]
    fn hall(&self, map: &Map, u: usize, of: &str, off: bool) -> Option<Option<usize>> {
        let me = &self.units.all[u];
        let from = map.said_at(me, of, if off { "datab" } else { "dataa" });
        if *me.placed().kind_id() != from {
            return Some(None);
        }
        let away = |w: &usize| {
            let t = &self.units.all[*w];
            (t.at[0] - me.at[0]).hypot(t.at[1] - me.at[1])
        };
        Some((0..self.units.all.len()).filter(|w| self.units.all[*w].owner == me.owner && self.there_is(*w) && !self.works.site(*w) && map.is_type(&self.units.all[*w], 18)).min_by(|a, b| away(a).total_cmp(&away(b))))
    }

    fn to_hall(&mut self, map: &Map, u: usize, id: i64, of: &str, hall: usize, line: usize) {
        let near = map.collision(&self.units.all[u]) + map.collision(&self.units.all[hall]) + DOOR;
        self.take_up(u, Doing { of: Some(of.into()), lit: of.into(), at: At::Unit(hall), near, stage: Stage::Going, ..Doing::told(id) }, line);
        self.tell_order(u, id, At::Nothing, line);
        // (There already: at once.)
        if self.orders.doing.get(&u).is_some_and(|d| d.id == id && self.way_left(u, d) <= 0.0) {
            self.called(map, u, of, line);
        }
    }

    /// At the hall: it's the other now, militia for so long.
    pub(super) fn called(&mut self, map: &Map, u: usize, of: &str, line: usize) {
        let me = self.units.all[u].clone();
        let (own, other) = (map.said_at(&me, of, "dataa"), map.said_at(&me, of, "datab"));
        self.orders.doing.remove(&u);
        self.casts_never(u, of);
        let back = *me.placed().kind_id() == other;
        let was = self.eaten();
        map.reshaped(&mut self.units.all[u], if back { &own } else { &other }, 0);
        self.eaten_since(was, line);
        if !back {
            self.casts_later(map.at_level(&me, of, "dur"), u, of, super::casts::What::Back(own, 0));
        }
        self.looks_at(u, 0.0);
    }

    /// Nothing it can fight with, and hit: it runs.
    pub(super) fn runs(&mut self, u: usize, id: i64, by: usize, far: f64, line: usize) {
        let [a, b] = [u, by].map(|i| self.units.all[i].at);
        let way = (a[0] - b[0]).hypot(a[1] - b[1]).max(1.0);
        let to = At::Point([a[0] + (a[0] - b[0]) / way * far, a[1] + (a[1] - b[1]) / way * far]);
        self.take_up(u, Doing { at: to, lit: "CmdMove".into(), stage: Stage::Going, ..Doing::told(id) }, line);
        self.tell_order(u, id, to, line);
    }

    /// Stunned, asleep: told as a pause is, what it was at is kept for it.
    pub(super) fn knocked(&mut self, u: usize, line: usize) {
        if self.orders.stuns.contains_key(&u) || !self.there_is(u) {
            return;
        }
        if let Some(was) = self.orders.paused.get(&u) {
            self.orders.stuns.insert(u, *was);
            return;
        }
        // (A spell whose effect has been is over.)
        let was = self.orders.doing.get(&u).filter(|d| d.id > 0 && (!d.open || matches!(d.stage, Stage::Casting(_)))).map(|d| (d.id, d.at));
        self.take_up(u, Doing::told(super::orders::PAUSED), line);
        self.orders.stuns.insert(u, was);
        self.tell_order(u, super::orders::PAUSED, At::Point([0.0; 2]), line);
    }

    /// It's itself again, if nothing else keeps it.
    pub(super) fn comes_to(&mut self, map: &Map, u: usize) {
        if map.stunned(&self.units.all[u]) {
            return;
        }
        if let Some(was) = self.orders.stuns.remove(&u)
            && !self.orders.paused.contains_key(&u)
        {
            self.orders.wakes.push((u, self.timers.clock + super::orders::WAKES, was));
        }
    }
}
