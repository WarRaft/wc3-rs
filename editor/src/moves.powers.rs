//! The rest of what spells do ([`super`]'s casts): shapes, those that
//! dispel, take another's unit, raise the dead, burn a place. As 1.26a has
//! it (wc3-run's `tests/maps/code-powers`); what isn't seen there (another's
//! unit taken) by its data.

use super::*;

/// Those an attack's with, one or each.
pub(in crate::moves) const ARROWS: [&str; 7] = ["AHfa", "ANba", "ANia", "AEpa", "ACcw", "AHca", "ANpo"];

/// What comes later of these.
#[derive(Debug, Clone)]
pub(in crate::moves) enum Power {
    /// A purge's slow, a part less each: whose, its end, how many parts.
    Frees(usize, f64, f64),
    /// What's bad on those round it off.
    Cleans(f64),
    /// One held by another, while both are there.
    Leash(usize, usize),
    /// It flies at one and is no more.
    Bursts(usize),
    /// Killed for gold.
    Gold(usize),
    /// Another's from now on; what it's cast by goes.
    Owned(usize, usize),
    Enters(usize),
    /// Another type of unit.
    Becomes(usize),
    /// A buff gone over to another.
    Steals(usize),
    /// A corpse eaten, a tenth of a second of it.
    Eats(usize, f64),
    /// Its parts one again.
    Rejoins(Vec<usize>),
    /// A factory's next: what it makes, till when.
    Makes(usize, f64),
}

impl Run<'_> {
    /// A spell's effect, if it's one of these.
    pub(super) fn powers(&mut self, map: &Map, u: usize, of: &str, at: At, place: [f64; 2], line: usize) -> bool {
        let code = map.code_of(of).to_string();
        let me = self.units.all[u].clone();
        let v = |key: &str| map.at_level(&me, of, key);
        let [a, b, c, d, e, f] = ["dataa", "datab", "datac", "datad", "datae", "dataf"].map(v);
        let (area, dur, now) = (v("area"), v("dur"), self.timers.clock);
        let n = self.orders.doing.get(&u).map_or(0, |d| d.n);
        let speed = map.thrown(of);
        let far = self.away(u, place);
        let flies = if speed > 0.0 { far / speed } else { 0.0 };
        let to = if let At::Unit(w) = at { Some(w) } else { None };
        let under = |which: usize| Under { of: of.into(), buff: map.buff(of, which), bad: true, ..Under::default() };
        let good = |which: usize| Under { bad: false, ..under(which) };
        let on = |leaves: Under| Does { leaves: Some(leaves), lasts: -1.0, ..Does::default() };
        let lasts = |run: &Self, w: usize| map.lasts(&me, of, &run.units.all[w]);
        let later = |run: &mut Self, after: f64, what: What| run.casts_later(after, u, of, what);
        let power = |run: &mut Self, after: f64, what: Power| run.casts_later(after, u, of, What::Power(what));
        match (code.as_str(), to) {
            // Held on a place, or round its caster.
            ("ANrf" | "ACrf", _) => {
                // (What burns on begins as the fire falls again.)
                let does = Does { hurts: b + e, each: Some([e, 1.0, 1.001]), ..on(under(0)) };
                let every = v("cast").max(0.1);
                later(self, every - 0.05, What::Held { n, at: Some(place), far: area, does, every, till: now + a * every });
            }
            ("AOww", _) => later(self, 0.2, What::Held { n: 0, at: None, far: area, does: Does { hurts: a * 0.2, ..Does::default() }, every: 0.2, till: now + dur }),
            ("AUdd", _) => {
                self.note(line, &format!("{}: when in a second each is hurt is the game's dice: all at once here", map.ability_name(of)));
                let does = Does { hurts: a, part: true, ..Does::default() };
                later(self, 0.0, What::Held { n, at: Some(place), far: area, does, every: 1.0, till: now + dur + 0.02 });
                self.lays_round(map, u, place, area, &good(0), dur, line);
            }
            ("ANst", _) => {
                self.note(line, &format!("{}: where its beasts run is the game's dice: one by each it may each 3 s here", map.ability_name(of)));
                later(self, 1.5, What::Held { n, at: Some(place), far: d + 100.0, does: Does { hurts: c, ..Does::default() }, every: 3.0, till: now + dur });
            }
            ("ANvc", _) => {
                self.note(line, &format!("{}: where its rocks fall is the game's dice: half of one's damage each time here", map.ability_name(of)));
                let does = Does { hurts: e * f, armored: true, ..on(Under { stuns: true, ..under(1) }) };
                later(self, 1.8, What::Held { n, at: Some(place), far: area, does, every: c.max(0.1), till: now + b * c });
            }
            ("AUls", _) => {
                self.note(line, &format!("{}: whom a locust goes for is the game's dice: each in its area each 0.5 s here", map.ability_name(of)));
                later(self, 1.0, What::Held { n: 0, at: None, far: area, does: Does { hurts: a, armored: true, ..Does::default() }, every: 0.5, till: now + dur });
            }
            ("AOvd", _) => {
                self.lays(map, u, u, good(1), None, dur, line);
                let does = Does { lasts: 0.8, leaves: Some(Under { safe: true, ..good(0) }), ..Does::default() };
                later(self, 0.25, What::Held { n, at: None, far: area, does, every: 0.5, till: now + dur });
                // (What's bad on them is off.)
                power(self, 0.26, Power::Cleans(area));
            }
            ("Aclf", _) => self.lays_round(map, u, place, area, &Under { disarms: true, ..under(0) }, dur, line),
            // On one.
            ("AUfu" | "AUfa" | "ACfu" | "ACfa", Some(w)) => {
                // (Its data's time is of the cold it leaves.)
                let does = Does { lasts: a, ..on(Under { armor: b, ..good(0) }) };
                self.does(map, u, of, w, &does, line);
            }
            ("Aams" | "ACam", Some(w)) => self.does(map, u, of, w, &on(Under { immune: true, ..good(0) }), line),
            ("Aivs", Some(w)) => self.does(map, u, of, w, &on(Under { unseen: true, ..good(0) }), line),
            ("Acyc" | "ACcy", Some(w)) => self.does(map, u, of, w, &on(Under { stuns: true, safe: true, ..under(1) }), line),
            ("Amls", Some(w)) => {
                let all = lasts(self, w);
                self.lays(map, u, u, good(0), None, all, line);
                self.lays(map, u, w, Under { of: format!("{of}+"), stuns: true, ..under(1) }, Some([a, 1.0, 0.0]), all, line);
                power(self, 0.1, Power::Leash(n, w));
            }
            ("ANpa" | "ACpa", Some(w)) => later(self, flies, What::One(w, Does { each: Some([a, 1.0, 0.0]), ..on(under(0)) })),
            ("Aspl", Some(w)) => {
                let mut near: Vec<usize> = (0..self.units.all.len()).filter(|t| *t != w && self.there_is(*t) && self.away(*t, place) <= area && self.may(map, of, u, *t)).collect();
                near.sort_by(|x, y| self.away(*x, place).total_cmp(&self.away(*y, place)));
                near.truncate((b as usize).saturating_sub(1));
                for t in std::iter::once(w).chain(near) {
                    self.does(map, u, of, t, &on(good(0)), line);
                }
            }
            ("Ambt", Some(w)) => {
                // (Its life first, then its mana, as far as there's some.)
                let t = &self.units.all[w];
                let life = (t.max[0] - t.life).min(me.mana / b.max(0.01));
                let mana = (t.max[1] - t.mana).min((me.mana - life * b).max(0.0) / a.max(0.01));
                self.units.all[w].mended([life, mana]);
                self.units.all[u].mana -= life * b + mana * a;
                self.limits(false, line);
            }
            // Arrows: an attack more, then at it.
            (code, Some(w)) if ARROWS.contains(&code) => {
                let Some(n) = map.weapon(&me, &self.units.all[w]) else { return true };
                let more = map.arms(&me).map_or(0, |id| map.tech(me.owner, crate::console::units::number_of(&id), &self.players.techs).1);
                self.note(line, "an attack's damage is the game's dice: the middle of it here");
                let speed = map.missile(&me, n);
                let flies = if speed > 0.0 { far / speed } else { 0.0 };
                self.swung(u, now + map.swing(&me, n)[2] / map.haste(&me) - map.swing(&me, n)[0] / map.haste(&me));
                self.lands(flies, super::super::fights::What::One(w), Blow { by: u, much: map.blow(&me, n, more) + a, attack: map.attack_kind(&me, n), damage: Some(4) });
                if code != "AHfa" {
                    later(self, flies, What::One(w, on(under(0))));
                }
            }
            ("ANtm", Some(w)) => power(self, flies, Power::Gold(w)),
            ("Auco", Some(w)) => power(self, 0.5, Power::Bursts(w)),
            ("Asps", Some(w)) => power(self, flies, Power::Steals(w)),
            ("ANdc", Some(w)) => {
                self.does(map, u, of, w, &on(Under { stuns: true, ..under(0) }), line);
                power(self, lasts(self, w), Power::Becomes(w));
            }
            ("ANch" | "ACch" | "Acmg", Some(w)) => self.another_s(w, me.owner, line),
            ("Apos", Some(w)) => self.enters(map, u, of, w, line),
            ("Aps2" | "ACps", Some(w)) => {
                self.lays(map, u, u, Under { takes: b - 1.0, ..under(1) }, None, dur, line);
                self.lays(map, u, w, Under { of: format!("{of}+"), stuns: true, ..under(0) }, None, dur, line);
                power(self, dur - 0.01, Power::Owned(n, w));
            }
            // What's on them taken off.
            ("Adis" | "Aadm" | "ACdm" | "Adtn" | "Adch", _) => {
                let all = if to.is_some() && code != "Adtn" { to.into_iter().collect() } else { self.round(map, u, of, place, area) };
                let (drains, hurts) = if code == "Adtn" { (a, b) } else { (0.0, b) };
                for w in all.into_iter().filter(|w| *w != u) {
                    self.dispels(map, u, w, hurts, line);
                    let t = &mut self.units.all[w];
                    t.mana = (t.mana - drains).max(0.0);
                }
                if code == "Adtn" {
                    self.ends(u, line);
                }
            }
            ("Aprg" | "ACpu", Some(w)) => {
                self.dispels(map, u, w, c, line);
                if !self.there_is(w) {
                    return true;
                }
                let (all, parts) = (lasts(self, w), a.max(1.0));
                self.lays(map, u, w, Under { speed: -1.0, ..under(0) }, None, all, line);
                power(self, all / parts, Power::Frees(w, now + all, parts));
            }
            // Its own.
            ("Absk", _) => self.does(map, u, of, u, &on(Under { speed: a, haste: b, takes: c, ..good(0) }), line),
            ("Afzy", _) => self.does(map, u, of, u, &on(Under { haste: a, speed: b, takes: c, ..good(0) }), line),
            ("Apsh", _) => self.does(map, u, of, u, &on(Under { unseen: true, safe: true, ..good(0) }), line),
            ("Amfl", _) => {
                self.note(line, &format!("{}: whom it burns as they cast isn't followed here", map.ability_name(of)));
                self.does(map, u, of, u, &on(good(0)), line);
            }
            ("ANef", _) => {
                let mut all = Vec::new();
                for (i, id) in map.said_all(&me, of, "dataa").into_iter().enumerate() {
                    let turn = (me.facing + 120.0 * i as f64).to_radians();
                    let there = [me.at[0] + area * turn.cos(), me.at[1] + area * turn.sin()];
                    if let Some(w) = self.summons(map, u, &id, there, dur, false, line) {
                        if map.always_burns(&self.units.all[w]) {
                            self.burns_from(w, 1.0);
                        }
                        all.push(w);
                    }
                }
                let away = Under { safe: true, disarms: true, buff: String::new(), ..good(0) };
                self.lays(map, u, u, away, None, dur, line);
                power(self, dur - 0.01, Power::Rejoins(all));
            }
            ("ANsy", _) => {
                let id = map.said_at(&me, of, "unitid");
                if let Some(new) = self.made_for(map, me.owner, crate::console::units::number_of(&id), place, me.facing) {
                    self.units.all.push(new);
                    let w = self.units.all.len() - 1;
                    self.lives_for(w, "", dur);
                    power(self, a + 0.5, Power::Makes(w, now + dur));
                }
            }
            ("Atau" | "ANta", _) => {
                for w in self.round(map, u, of, me.at, area) {
                    if map.fights(&self.units.all[w]) && !map.disarmed(&self.units.all[w]) && !map.stunned(&self.units.all[w]) {
                        self.set_on(w, At::Unit(u));
                    }
                }
            }
            // The dead.
            ("AHre" | "AUan" | "AIrs" | "AIan" | "ACad", _) => {
                let lasts = matches!(code.as_str(), "AUan" | "AIan" | "ACad");
                let mut all: Vec<usize> = (0..self.units.all.len()).filter(|w| self.corpse(map, *w) && self.away(*w, me.at) <= area && (lasts || self.units.all[*w].owner == me.owner)).collect();
                all.sort_by(|x, y| map.unit_level(&self.units.all[*y]).cmp(&map.unit_level(&self.units.all[*x])).then(self.away(*x, me.at).total_cmp(&self.away(*y, me.at))));
                all.truncate(a as usize);
                for w in all {
                    let was = self.eaten();
                    let t = &mut self.units.all[w];
                    t.life = t.max[0];
                    self.given_to(w, me.owner, line);
                    if code == "AIrs" {
                        self.units.all[w].at = self.free_by(map, w, me.at);
                    }
                    self.eaten_since(was, line);
                    if lasts {
                        map.summoned(&mut self.units.all[w], None);
                        self.lives_for(w, &map.buff(of, 0), dur);
                        if b > 0.0 {
                            self.lays(map, u, w, Under { safe: true, ..good(0) }, None, dur, line);
                        }
                    }
                    self.crossed();
                    self.tell_summoned(u, w, line);
                }
            }
            ("AIrd" | "Arai", _) => {
                let near = (0..self.units.all.len()).filter(|w| self.corpse(map, *w) && self.away(*w, me.at) <= area).min_by(|x, y| self.away(*x, me.at).total_cmp(&self.away(*y, me.at)));
                if let Some(w) = near {
                    self.units.all[w].gone = true;
                    let at = self.units.all[w].at;
                    for (many, key) in [(a, "datac"), (b, "datad")] {
                        for _ in 0..many as usize {
                            self.summons(map, u, &map.said_at(&me, of, key), at, dur, false, line);
                        }
                    }
                }
            }
            ("AItp", _) => {
                // (Where its place is: the nearest hall of its player's.)
                let hall = to.or_else(|| (0..self.units.all.len()).filter(|w| self.there_is(*w) && self.units.all[*w].owner == me.owner && map.is_type(&self.units.all[*w], 18)).min_by(|x, y| self.away(*x, place).total_cmp(&self.away(*y, place))));
                let Some(hall) = hall else { return true };
                let there = self.units.all[hall].at;
                let mut all: Vec<usize> = (0..self.units.all.len()).filter(|w| *w != u && self.there_is(*w) && self.units.all[*w].owner == me.owner && self.away(*w, me.at) <= area && map.goes(&self.units.all[*w])).collect();
                all.truncate((a as usize).saturating_sub(1));
                let half = map.ground_of(self.units.all[hall].placed().kind_id());
                for w in std::iter::once(u).chain(all) {
                    if w != u {
                        self.put_at(w, line);
                    }
                    self.units.all[w].at = self.free_by(map, w, [there[0] + half[0] + 32.0, there[1] - half[1] - 32.0]);
                }
                self.crossed();
            }
            ("Acan", _) => {
                let near = (0..self.units.all.len()).filter(|w| self.corpse(map, *w) && self.away(*w, me.at) <= b).min_by(|x, y| self.away(*x, me.at).total_cmp(&self.away(*y, me.at)));
                if let Some(w) = near {
                    self.units.all[w].gone = true;
                    power(self, 0.1, Power::Eats(n, now + dur));
                }
            }
            // What it shows: nothing the panel has.
            ("AOfs" | "Afla", _) => {}
            _ => return false,
        }
        true
    }

    /// An arrow its attacks are with now, its mana enough; who's attacked
    /// may be a target of it.
    pub(in crate::moves) fn arrow(&self, map: &Map, u: usize, w: usize) -> Option<String> {
        let me = &self.units.all[u];
        map.lit(me, &ARROWS).filter(|of| self.can(map, u, of) && self.may(map, of, u, w))
    }

    /// Its mana spent, what it leaves as it comes; how much more it hurts.
    pub(in crate::moves) fn shoots(&mut self, map: &Map, u: usize, w: usize, of: &str, flies: f64) -> f64 {
        self.spend(map, u, of);
        if map.code_of(of) != "AHfa" {
            let leaves = Under { of: of.into(), buff: map.buff(of, 0), bad: true, ..Under::default() };
            self.casts_later(flies, u, of, What::One(w, Does { leaves: Some(leaves), lasts: -1.0, ..Does::default() }));
        }
        map.at_level(&self.units.all[u], of, "dataa")
    }

    /// Dying, what's on it makes one of it.
    pub(in crate::moves) fn rises(&mut self, u: usize, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let Some(l) = self.casts.lies.iter().find(|l| l.unit == u && map.code_of(&l.is.of) == "ANba").cloned() else { return };
        let (id, lasts) = (map.said_at(&self.units.all[l.by], &l.is.of, "unitid"), map.at_level(&self.units.all[l.by], &l.is.of, "datac"));
        self.summons(map, l.by, &id, self.units.all[u].at, lasts, false, line);
    }

    /// What comes of one later.
    pub(super) fn power(&mut self, map: &Map, u: usize, of: &str, what: Power, line: usize) {
        let v = |run: &Self, key: &str| map.at_level(&run.units.all[u], of, key);
        match what {
            Power::Frees(w, till, parts) => {
                let Some(b) = self.casts.lies.iter_mut().find(|b| b.unit == w && b.is.of == of && b.till == till) else { return };
                b.is.speed = (b.is.speed + 1.0 / parts).min(0.0);
                let each = (till - b.since) / parts;
                self.lie(w);
                if self.timers.clock + each < till - 1e-6 {
                    self.casts_later(each, u, of, What::Power(Power::Frees(w, till, parts)));
                }
            }
            Power::Cleans(far) => {
                let mut all = self.round(map, u, of, self.units.all[u].at, far);
                all.retain(|w| *w != u);
                for w in all {
                    self.lifts(w, |b| b.bad && b.of != TIMED);
                }
            }
            Power::Leash(n, w) => {
                // (Either let go: the other too.)
                let tied = self.casts.lies.iter().any(|b| b.unit == w && b.by == u && b.is.of == format!("{of}+"));
                if self.at_same(u, n) && tied && self.there_is(u) {
                    return self.casts_later(0.05, u, of, What::Power(Power::Leash(n, w)));
                }
                self.lifts(w, |b| b.of == format!("{of}+"));
                self.lifts(u, |b| b.of == of);
                if self.at_same(u, n) {
                    self.finish(map, u, line);
                }
            }
            Power::Bursts(to) => {
                if !self.there_is(u) {
                    return;
                }
                let (most, far, less) = (v(self, "datab"), v(self, "datac"), v(self, "datad"));
                let at = self.units.all[to].at;
                let mut all = self.round(map, u, of, at, far);
                all.retain(|w| *w != to);
                self.ends(u, line);
                for (w, much) in std::iter::once((to, most)).chain(all.into_iter().map(|w| (w, less))) {
                    self.hurts(u, w, much, line);
                }
            }
            Power::Gold(w) => {
                if self.there_is(w) {
                    let price = [map.number_of_unit(&self.units.all[w], "goldcost") * v(self, "dataa"), map.number_of_unit(&self.units.all[w], "lumbercost") * v(self, "datab")];
                    self.kills(w, u, line);
                    self.pay(self.units.all[u].owner, price.map(|p| -(p as i64)), line);
                }
            }
            Power::Owned(n, w) => {
                if self.at_same(u, n) && self.there_is(u) && self.there_is(w) {
                    self.lifts(w, |b| b.of == format!("{of}+"));
                    self.lifts(u, |b| b.of == of);
                    self.enters(map, u, of, w, line);
                } else {
                    self.lifts(w, |b| b.of == format!("{of}+"));
                    self.lifts(u, |b| b.of == of);
                }
            }
            Power::Enters(w) => {
                if self.there_is(u) && self.there_is(w) {
                    self.another_s(w, self.units.all[u].owner, line);
                    self.no_one(u, line);
                } else {
                    self.lifts(u, |b| b.of == of);
                }
            }
            Power::Becomes(w) => {
                if self.there_is(w) {
                    let was = self.eaten();
                    self.lifts(w, |b| b.of == of);
                    let id = map.said_at(&self.units.all[u], of, "unitid");
                    map.reshaped(&mut self.units.all[w], &id, 0);
                    let t = &mut self.units.all[w];
                    t.life = t.max[0];
                    self.eaten_since(was, line);
                    // (Told of its caster's, though it's whose it was.)
                    let by = self.units.all[u].owner;
                    let own = std::mem::replace(&mut self.units.all[w].owner, by);
                    self.tell_summoned(u, w, line);
                    self.units.all[w].owner = own;
                }
            }
            Power::Steals(w) => {
                let friend = self.friends(self.units.all[u].owner, self.units.all[w].owner);
                let Some(i) = self.casts.lies.iter().position(|b| b.unit == w && b.is.of != TIMED && b.is.bad == friend) else { return };
                let (at, far) = (self.units.all[w].at, map.at_level(&self.units.all[u], of, "area"));
                // (To the nearest of the others' side.)
                let to = (0..self.units.all.len())
                    .filter(|t| *t != w && self.there_is(*t) && self.away(*t, at) <= far && !map.built(&self.units.all[*t]) && self.friends(self.units.all[u].owner, self.units.all[*t].owner) != friend)
                    .min_by(|x, y| self.away(*x, at).total_cmp(&self.away(*y, at)));
                let l = self.casts.lies[i].clone();
                self.lifts(w, |b| *b == l.is);
                if let Some(t) = to {
                    self.lays(map, u, t, l.is, l.each.map(|e| [e[0], e[1], e[1]]), l.till - self.timers.clock, line);
                }
            }
            Power::Eats(n, till) => {
                if !self.at_same(u, n) || !self.there_is(u) {
                    return;
                }
                let much = v(self, "dataa");
                self.units.all[u].mended([much * 0.1, 0.0]);
                self.limits(false, line);
                let me = &self.units.all[u];
                if me.life >= me.max[0] || self.timers.clock >= till {
                    self.finish(map, u, line);
                } else {
                    self.casts_later(0.1, u, of, What::Power(Power::Eats(n, till)));
                }
            }
            Power::Rejoins(all) => {
                let left: Vec<usize> = all.into_iter().filter(|w| self.there_is(*w)).collect();
                self.lifts(u, |b| b.of == of);
                match left.first() {
                    Some(w) => {
                        self.units.all[u].at = self.units.all[*w].at;
                        for w in left {
                            self.units.all[w].gone = true;
                            self.lost(w);
                            self.casts_over(w);
                        }
                        self.crossed();
                    }
                    None => self.ends(u, line),
                }
            }
            Power::Makes(w, till) => {
                if !self.there_is(w) || self.timers.clock > till {
                    return;
                }
                let id = map.said_at(&self.units.all[u], of, "datab");
                let (owner, at, facing) = (self.units.all[w].owner, self.units.all[w].at, self.units.all[w].facing);
                if let Some(new) = self.made_for(map, owner, crate::console::units::number_of(&id), at, facing) {
                    self.units.all.push(new);
                    let made = self.units.all.len() - 1;
                    self.units.all[made].at = self.free_by(map, made, at);
                    self.lives_for(made, "", v(self, "datac"));
                }
                self.casts_later(v(self, "dataa").max(0.5), u, of, What::Power(Power::Makes(w, till)));
            }
        }
    }

    /// Is there one dead near for what needs one?
    pub(in crate::moves) fn any_dead(&self, map: &Map, u: usize, of: &str) -> bool {
        let code = map.code_of(of);
        if !matches!(code, "AIrs" | "AIan" | "ACad" | "AIrd" | "AHre" | "AUan") {
            return true;
        }
        let me = &self.units.all[u];
        let own = matches!(code, "AIrs" | "AHre");
        (0..self.units.all.len()).any(|w| self.corpse(map, w) && (!own || self.units.all[w].owner == me.owner) && self.away(w, me.at) <= map.at_level(me, of, "area"))
    }

    /// One of the dead there's something left of.
    fn corpse(&self, map: &Map, w: usize) -> bool {
        let t = &self.units.all[w];
        !t.gone && t.life <= 0.0 && !map.built(t) && !map.is_type(t, 0) && !map.is_type(t, 10) && !map.is_type(t, 15)
    }

    fn lays_round(&mut self, map: &Map, u: usize, at: [f64; 2], far: f64, is: &Under, lasts: f64, line: usize) {
        for w in self.round(map, u, &is.of, at, far) {
            self.lays(map, u, w, is.clone(), None, lasts, line);
        }
    }

    /// What's on one is gone; one summoned is hurt.
    fn dispels(&mut self, map: &Map, u: usize, w: usize, much: f64, line: usize) {
        self.lifts(w, |b| b.of != TIMED);
        if much > 0.0 && map.is_type(&self.units.all[w], 10) {
            self.hurts(u, w, much, line);
        }
    }

    fn another_s(&mut self, w: usize, owner: i64, line: usize) {
        let was = self.eaten();
        self.idle(w, line);
        self.given_to(w, owner, line);
        self.eaten_since(was, line);
        self.looks_at(w, 0.0);
    }

    /// It flies into another, to be it.
    fn enters(&mut self, map: &Map, u: usize, of: &str, w: usize, line: usize) {
        let flies = self.away(u, self.units.all[w].at) / map.thrown(of).max(1.0);
        self.lays(map, u, u, Under { of: of.into(), stuns: true, ..Under::default() }, None, 0.0, line);
        self.casts_later(flies, u, of, What::Power(Power::Enters(w)));
    }

    /// It dies of itself.
    fn ends(&mut self, u: usize, line: usize) {
        let was = self.eaten();
        self.units.all[u].life = 0.0;
        self.dies(u, line);
        self.eaten_since(was, line);
    }

    /// Gone, its death told.
    fn no_one(&mut self, u: usize, line: usize) {
        self.ends(u, line);
        self.units.all[u].gone = true;
    }

    /// Told as one summoned.
    pub(super) fn tell_summoned(&mut self, by: usize, w: usize, line: usize) {
        let mut e = Event::default();
        e.data = super::super::units::of_unit(Some(SUMMON), "", w);
        e.data.extend([("GetSummonedUnit", Val::Unit(w)), ("GetSummoningUnit", Val::Unit(by)), ("GetTriggerPlayer", Val::Player(self.owner(w).unwrap_or(0)))]);
        self.tell_of_unit(SUMMON, OWN_SUMMON, w, e, line);
    }
}
