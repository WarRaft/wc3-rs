//! What's told of a spell as a unit casts it, for the Console view. As
//! 1.26a has it (wc3-run's `tests/maps/code-spells`): there and faced, it's
//! SPELL_CHANNEL, SPELL_CAST at once, SPELL_EFFECT after the caster's
//! casting point, its mana and cooldown after that; SPELL_FINISH and
//! SPELL_ENDCAST at its end, what it was for let go by then (null, 0,0);
//! what's done at once has all five where it's ordered. Broken off (another
//! order, a death, a pause, the ability taken) it's SPELL_ENDCAST only,
//! before the order that does it is told, what it was for still there.
//! How an ability is cast (what it's held for, what isn't told) no table
//! says: `ability-orders.txt`.

use super::events::Event;
use super::orders::{At, Doing, Stage};
use super::*;
use crate::console::Map;

const CHANNEL: i64 = 272;
const CAST: i64 = 273;
const EFFECT: i64 = 274;
pub(super) const FINISH: i64 = 275;
const ENDCAST: i64 = 276;
/// From a player's units' event to a unit's own.
const OWN: i64 = 17;

/// How nearly a unit faces what it casts at, in degrees.
pub(super) const FACED: f64 = 3.0;

/// How an ability is cast.
#[derive(Debug, Default)]
pub(super) struct How {
    /// None of its events are told.
    pub(super) quiet: bool,
    at_once: bool,
    /// Its effect as it begins.
    now: bool,
    /// `GetSpellTargetUnit` is its caster.
    own: bool,
    unfinished: bool,
    /// How long after its effect it ends: seconds, or its data's fields
    /// multiplied.
    ends: Option<&'static str>,
}

impl How {
    pub(super) fn of(map: &Map, ability: &str) -> How {
        let mut how = How::default();
        let mut words = super::orders::measured(map.code_of(ability)).unwrap_or("").split(' ');
        how.at_once = words.next().is_some_and(|w| w.contains('!'));
        for w in words {
            match w {
                "quiet" => how.quiet = true,
                "now" => how.now = true,
                "self" => how.own = true,
                "unfinished" => how.unfinished = true,
                _ => how.ends = w.strip_prefix('+'),
            }
        }
        how
    }
}

impl Run<'_> {
    /// Something new a unit's at, what it was at broken off; which it is.
    pub(super) fn take_up(&mut self, u: usize, d: Doing, line: usize) -> usize {
        self.cut(u, line);
        self.lets_be(u);
        self.quits(u, line);
        self.orders.given += 1;
        let n = self.orders.given;
        self.orders.doing.insert(u, Doing { n, from: super::meets::sets_off(self.timers.clock), ..d });
        n
    }

    /// Is it still at that one?
    pub(super) fn at_same(&self, u: usize, n: usize) -> bool {
        self.orders.doing.get(&u).is_some_and(|d| d.n == n)
    }

    /// The spell it casts broken off, told.
    pub(super) fn cut(&mut self, u: usize, line: usize) {
        let Some(d) = self.orders.doing.get_mut(&u).filter(|d| d.open) else { return };
        d.open = false;
        let (of, at) = (d.of.clone().unwrap_or_default(), if d.let_go { At::Nothing } else { d.at });
        let used = d.item.filter(|_| std::mem::take(&mut d.used));
        self.tell_spell(ENDCAST, u, &of, at, line);
        if let Some(i) = used {
            self.used(u, i, line);
        }
    }

    /// An ability's taken from it: cast no more.
    pub(super) fn taken(&mut self, u: usize, id: i64, line: usize) {
        if self.orders.doing.get(&u).and_then(|d| d.of.as_ref()).is_some_and(|of| crate::console::units::number_of(of) == id) {
            self.cut(u, line);
            self.orders.doing.remove(&u);
        }
    }

    /// Does what it casts take no other order till it's done (Channel's
    /// "Disable Other Abilities")? A stop is taken, and nothing's done.
    pub(super) fn locked(&self, map: &Map, u: usize) -> bool {
        let of = self.orders.doing.get(&u).filter(|d| d.open).and_then(|d| d.of.as_ref());
        of.is_some_and(|of| map.code_of(of) == "ANcl" && map.at_level(&self.units.all[u], of, "datae") == 1.0)
    }

    /// How far it has to turn to what it casts at, in degrees.
    pub(super) fn turn_left(&self, u: usize, d: &Doing) -> f64 {
        let (me, to) = (&self.units.all[u], self.goal(u, d));
        let way = [to[0] - me.at[0], to[1] - me.at[1]];
        if way == [0.0; 2] {
            return 0.0;
        }
        (way[1].atan2(way[0]).to_degrees() - me.facing + 180.0).rem_euclid(360.0) - 180.0
    }

    /// It casts what it's at.
    pub(super) fn cast_now(&mut self, map: &Map, u: usize, line: usize) {
        let Some(d) = self.orders.doing.get_mut(&u) else { return };
        let Some(of) = d.of.clone() else { return };
        let (n, at) = (d.n, d.at);
        if let Some(i) = d.item {
            return self.use_now(map, u, (n, i), &of, at, line);
        }
        if let At::Unit(w) = at
            && map.mending(&of).is_some()
        {
            return self.mends_now(u, &of, w, line);
        }
        if map.muted(&self.units.all[u]) {
            _ = self.orders.doing.remove(&u);
            return;
        }
        self.seen(u);
        let Some(d) = self.orders.doing.get_mut(&u) else { return };
        let how = How::of(map, &of);
        d.open = !how.quiet;
        self.tell_spell(CHANNEL, u, &of, at, line);
        // (Stopped here, or at the next, it's told finished all the same;
        // what's done at once is done.)
        if !self.at_same(u, n) && !how.at_once {
            return self.tell_spell(FINISH, u, &of, At::Nothing, line);
        }
        self.tell_spell(CAST, u, &of, at, line);
        let me = &self.units.all[u];
        // (Blink is as quick as its data says.)
        let point = map.casting(me)[0];
        let after = self.timers.clock
            + match map.code_of(&of) {
                "AEbl" => point.min(map.at_level(me, &of, "dur")),
                "ANdc" | "Apos" => point + map.at_level(me, &of, "cast"),
                // (An attack with an arrow.)
                code if super::casts::ARROWS.contains(&code) => map.swing(me, 1)[0] / map.haste(me),
                _ => point,
            };
        if how.at_once {
            self.tell_spell(EFFECT, u, &of, at, line);
            self.spend(map, u, &of);
            self.cast_does(map, u, &of, at, line);
            if self.at_same(u, n) {
                self.finish(map, u, line);
            }
        } else if !self.at_same(u, n) {
            if !how.quiet {
                self.orders.late.push((u, after, of));
            }
        } else if how.now {
            self.effect(map, u, line);
        } else if let Some(d) = self.orders.doing.get_mut(&u) {
            d.stage = Stage::Casting(after);
        }
    }

    /// The same of an item: all its events at once, but what it's cast for
    /// a while (a town portal) before its SPELL_CAST, what it's held for
    /// after.
    fn use_now(&mut self, map: &Map, u: usize, (n, i): (usize, usize), of: &str, at: At, line: usize) {
        if self.item(i).by.is_none_or(|b| b.0 != u) {
            _ = self.orders.doing.remove(&u);
            return;
        }
        if let Some(d) = self.orders.doing.get_mut(&u) {
            d.open = true;
        }
        self.tell_spell(CHANNEL, u, of, at, line);
        if !self.at_same(u, n) {
            return self.tell_spell(FINISH, u, of, At::Nothing, line);
        }
        let takes = map.at_level(&self.units.all[u], of, "cast");
        match self.orders.doing.get_mut(&u).filter(|_| takes > 0.0) {
            Some(d) => d.stage = Stage::Casting(self.timers.clock + takes),
            None => self.item_effect(map, u, line),
        }
    }

    fn item_effect(&mut self, map: &Map, u: usize, line: usize) {
        let Some(d) = self.orders.doing.get(&u).cloned() else { return };
        let (Some(of), Some(i)) = (d.of, d.item) else { return };
        self.tell_spell(CAST, u, &of, d.at, line);
        self.tell_spell(EFFECT, u, &of, d.at, line);
        if self.item(i).by.is_none_or(|b| b.0 != u) {
            return self.finish(map, u, line);
        }
        self.spend_item(map, u, i, &of);
        self.item_does(map, u, &of, d.at, line);
        let ends = How::of(map, &of).ends.map_or(0.0, |e| e.split('*').map(|f| f.parse().unwrap_or_else(|_| map.at_level(&self.units.all[u], &of, f))).product::<f64>());
        if !self.at_same(u, d.n) {
            return self.used(u, i, line);
        }
        if let Some(d) = self.orders.doing.get_mut(&u) {
            (d.used, d.stage) = (true, Stage::Ending(self.timers.clock + ends));
        }
        if ends <= 0.0 {
            self.finish(map, u, line);
        }
    }

    /// What a spell does.
    fn cast_does(&mut self, map: &Map, u: usize, of: &str, at: At, line: usize) {
        if !self.there_is(u) || self.casts(map, u, of, at, line) || How::of(map, of).quiet || map.code_of(of) == "ANcl" {
            return;
        }
        self.note(line, &format!("{}: what it does isn't followed here, but its events, its mana and its cooldown", map.ability_name(of)));
    }

    /// Its effect: none, if what it's for is dead by now.
    pub(super) fn effect(&mut self, map: &Map, u: usize, line: usize) {
        let Some(d) = self.orders.doing.get(&u).cloned() else { return };
        if d.item.is_some() {
            return self.item_effect(map, u, line);
        }
        let of = d.of.unwrap_or_default();
        if let At::Unit(w) = d.at
            && !self.there_is(w)
            && !map.takes_dead(&of)
        {
            return self.finish(map, u, line);
        }
        self.tell_spell(EFFECT, u, &of, d.at, line);
        self.spend(map, u, &of);
        self.cast_does(map, u, &of, d.at, line);
        if !self.at_same(u, d.n) {
            return;
        }
        let me = &self.units.all[u];
        let field = |f: &str| f.parse().unwrap_or_else(|_| map.at_level(me, &of, f));
        let ends = match How::of(map, &of).ends {
            _ if super::casts::ARROWS.contains(&map.code_of(&of)) => (map.swing(me, 1)[2] - map.swing(me, 1)[0]) / map.haste(me),
            Some(e) => e.split('*').map(field).product(),
            None => map.casting(me)[1],
        };
        if ends <= 0.0 {
            return self.finish(map, u, line);
        }
        if let Some(d) = self.orders.doing.get_mut(&u) {
            d.stage = Stage::Ending(self.timers.clock + ends);
        }
    }

    /// Its end come to.
    pub(super) fn finish(&mut self, map: &Map, u: usize, line: usize) {
        let Some(d) = self.orders.doing.get_mut(&u) else { return };
        d.let_go = true;
        let (n, of) = (d.n, d.of.clone().unwrap_or_default());
        if !How::of(map, &of).unfinished {
            self.tell_spell(FINISH, u, &of, At::Nothing, line);
        }
        if self.at_same(u, n) {
            self.cut(u, line);
        }
        if self.at_same(u, n) {
            self.orders.doing.remove(&u);
        }
        self.auto_soon(u);
    }

    /// A spell's triggers run.
    pub(super) fn tell_spell(&mut self, which: i64, u: usize, ability: &str, at: At, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let how = How::of(map, ability);
        if how.quiet {
            return;
        }
        let mut data = super::units::of_unit(Some(which), "", u);
        data.push(("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))));
        data.push(("GetSpellAbilityId", Val::Int(crate::console::units::number_of(ability))));
        match at {
            At::Unit(w) => {
                let [x, y] = self.units.all[w].at;
                data.extend([("GetSpellTargetUnit", Val::Unit(w)), ("GetSpellTargetX", Val::Real(x)), ("GetSpellTargetY", Val::Real(y))]);
            }
            At::Point([x, y]) => data.extend([("GetSpellTargetX", Val::Real(x)), ("GetSpellTargetY", Val::Real(y))]),
            // (What was for a unit, a place is for none then.)
            _ if how.own && map.takes(ability).is_some_and(|t| t.contains('I')) => data.extend([("GetSpellTargetUnit", Val::Unit(u)), ("GetSpellTargetX", Val::Real(0.0)), ("GetSpellTargetY", Val::Real(0.0))]),
            // (Let go: at 0,0, not none.)
            _ if map.takes(ability).is_some_and(|t| !t.contains('I')) => data.extend([("GetSpellTargetX", Val::Real(0.0)), ("GetSpellTargetY", Val::Real(0.0))]),
            _ => {}
        }
        let mut e = Event::default();
        e.data = data;
        self.tell_of_unit(which, which + OWN, u, e, line);
    }
}
