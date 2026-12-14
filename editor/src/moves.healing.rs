//! Life and mana coming back as the time goes on, for the Console view. As
//! 1.26a has it (wc3-run's `tests/maps/code-healing`): all the time, not in
//! steps; a unit's own (by its kind: always, at night, on blight), a hero's
//! of its strength and intelligence (not while it's paused), its items'; an
//! aura's by buffs of 4 s given every 2 s, the first half a second on (its
//! owner has its own at once; a fountain's are added to one another); a
//! potion's each second. Coming to a limit (`TriggerRegisterUnitStateEvent`)
//! is told just then, the limit registered last first; one that holds
//! already isn't, nor "equal" and "not equal" ever. The time of the day too.

use super::events::Event;
use super::told::holds;
use super::*;
use crate::console::Map;
use crate::console::units::Healing as Own;

const LIMIT: i64 = 59;
/// `GAME_STATE_TIME_OF_DAY`.
const DAY: i64 = 2;

/// An aura's: how soon the first, how often, how long one lasts.
const SOON: f64 = 0.5;
const EVERY: f64 = 2.0;
const LASTS: f64 = 4.0;

/// With this life it's dead.
pub(super) const DEAD: f64 = 0.405;
/// What's so near a limit is there.
const THERE: f64 = 1e-6;

#[derive(Debug, Clone)]
struct Limit {
    /// Which of the told's.
    of: usize,
    unit: usize,
    state: i64,
    op: i64,
    limit: f64,
    held: bool,
}

/// An aura's buff: what it gives a second.
#[derive(Debug, Clone)]
struct Buff {
    unit: usize,
    /// What it works by, whose: the same are one, but a fountain's.
    code: String,
    by: usize,
    gives: [f64; 2],
    till: f64,
}

/// A potion's: so much a second, so many times yet.
#[derive(Debug, Clone)]
struct Pour {
    unit: usize,
    gives: [f64; 2],
    left: i64,
    next: f64,
}

/// The time of the day: the hour it was then.
#[derive(Debug)]
struct Day {
    hour: f64,
    then: f64,
    scale: f64,
    stopped: bool,
    /// The code has to do with it.
    used: bool,
}

impl Default for Day {
    fn default() -> Day {
        Day { hour: 0.0, then: 0.0, scale: 1.0, stopped: false, used: false }
    }
}

#[derive(Debug, Default)]
pub(super) struct Healing {
    limits: Vec<Limit>,
    /// The auras there are (whose, the ability), when each gives next.
    auras: HashMap<(usize, String), f64>,
    buffs: Vec<Buff>,
    pours: Vec<Pour>,
    day: Day,
    /// Blight put and taken off by the code: where, is it on.
    blight: Vec<([f64; 4], Option<f64>, bool)>,
    /// What the tables say of a type.
    own: HashMap<String, std::rc::Rc<Own>>,
}

impl Run<'_> {
    /// A native of these; None: it's none.
    pub(super) fn heals(&mut self, name: &str, v: &[Option<Val>]) -> Option<Option<Val>> {
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let on = |i: usize| if let Some(Some(Val::Bool(b))) = v.get(i) { Some(*b) } else { None };
        let day = matches!(v.first(), Some(Some(Val::Const(DAY))));
        match name {
            "ConvertFGameState" | "ConvertIGameState" => return Some(if let Some(Some(Val::Int(i))) = v.first() { Some(Val::Const(*i)) } else { None }),
            "GetFloatGameState" if day => {
                self.healing.day.used = true;
                return Some(Some(Val::Real(self.hour())));
            }
            "GetTimeOfDayScale" => return Some(Some(Val::Real(self.healing.day.scale))),
            "SetFloatGameState" if day => {
                let hour = real(1)?;
                (self.healing.day.hour, self.healing.day.then) = (hour, self.timers.clock);
            }
            "SuspendTimeOfDay" | "SetTimeOfDayScale" => {
                (self.healing.day.hour, self.healing.day.then) = (self.hour(), self.timers.clock);
                if name == "SetTimeOfDayScale" { self.healing.day.scale = real(0)? } else { self.healing.day.stopped = on(0)? }
            }
            "SetBlight" => {
                let (x, y, r, on) = (real(1)?, real(2)?, real(3)?, on(4)?);
                self.healing.blight.push(([x - r, y - r, x + r, y + r], Some(r), on));
                return Some(None);
            }
            "SetBlightRect" => {
                let sides = self.sides(v.get(1))?;
                self.healing.blight.push((sides, None, on(2)?));
                return Some(None);
            }
            _ => return None,
        }
        self.healing.day.used = true;
        Some(None)
    }

    /// The hour now.
    fn hour(&self) -> f64 {
        let d = &self.healing.day;
        if d.stopped {
            return d.hour;
        }
        let (length, hours, ..) = self.day_of();
        (d.hour + (self.timers.clock - d.then) * d.scale * hours / length).rem_euclid(hours)
    }

    /// The hour, if the code has to do with it (for the page).
    pub(super) fn hour_set(&self) -> Option<f64> {
        self.healing.day.used.then(|| self.hour())
    }

    /// Is there a unit the time alone changes yet (for the page)?
    pub(super) fn mends(&mut self) -> bool {
        let Some(map) = self.defs.map() else { return false };
        let night = self.night().0;
        (0..self.units.all.len()).any(|u| {
            let moves = self.mending(map, u).then(|| self.rates(map, u, night));
            let me = &self.units.all[u];
            moves.is_some_and(|r| r[0] < 0.0 || r[0] > 0.0 && me.life < me.max[0] || r[1] > 0.0 && me.mana < me.max[1])
        }) || !self.healing.pours.is_empty() || self.anyone_fights() || self.works.go_on() || self.casts_go_on()
    }

    /// How long a day is in seconds, in hours; its dawn, its dusk.
    fn day_of(&self) -> (f64, f64, f64, f64) {
        self.defs.map().map_or((480.0, 24.0, 6.0, 18.0), Map::day)
    }

    /// Is it night; how soon it isn't (or is), if ever.
    pub(super) fn night(&self) -> (bool, Option<f64>) {
        let (length, hours, dawn, dusk) = self.day_of();
        let (hour, d) = (self.hour(), &self.healing.day);
        // (Come to it, it is.)
        let hour = [dawn, dusk].into_iter().find(|h| (h - hour).abs() < THERE).unwrap_or(hour);
        let night = hour < dawn || hour >= dusk;
        let left = (if night { dawn - hour } else { dusk - hour }).rem_euclid(hours);
        let speed = if d.stopped { 0.0 } else { d.scale * hours / length };
        (night, (speed > 0.0).then(|| left / speed))
    }

    /// Blight put round a place.
    pub(super) fn blights(&mut self, [x, y]: [f64; 2], far: f64) {
        self.healing.blight.push(([x - far, y - far, x + far, y + far], Some(far), true));
    }

    pub(super) fn blighted(&self, at: [f64; 2]) -> bool {
        let last = self.healing.blight.iter().rev().find(|(r, round, _)| match round {
            Some(far) => (at[0] - (r[0] + r[2]) / 2.0).hypot(at[1] - (r[1] + r[3]) / 2.0) <= *far,
            None => at[0] >= r[0] && at[0] <= r[2] && at[1] >= r[1] && at[1] <= r[3],
        });
        last.map_or_else(|| self.defs.map().is_some_and(|m| m.grounds.blighted(at)), |b| b.2)
    }

    fn own_of(&mut self, map: &Map, u: usize) -> std::rc::Rc<Own> {
        let id = self.units.all[u].placed().kind_id();
        if let Some(own) = self.healing.own.get(id) {
            return own.clone();
        }
        let own = std::rc::Rc::new(map.healing(id));
        self.healing.own.insert(id.clone(), own.clone());
        own
    }

    /// The life and mana a unit has back a second.
    fn rates(&mut self, map: &Map, u: usize, night: bool) -> [f64; 2] {
        // (Neither, while it's to be an egg.)
        if self.orders.doing.get(&u).is_some_and(|d| d.id == super::autos::MORPHS) {
            return [0.0; 2];
        }
        let own = self.own_of(map, u);
        let me = &self.units.all[u];
        let when = match own.when.as_str() {
            "always" => true,
            "night" => night,
            "day" => !night,
            "blight" => self.blighted(me.at),
            _ => false,
        };
        let [mut life, mut mana] = map.heals(me, &own, when, self.orders.paused.contains_key(&u));
        mana -= self.burnt(map, u);
        // (Of those of one kind, the most; a fountain's all.)
        let mut best: HashMap<&str, [f64; 2]> = HashMap::new();
        for b in self.healing.buffs.iter().filter(|b| b.unit == u) {
            let had = best.entry(&b.code).or_default();
            let adds = matches!(b.code.as_str(), "Aoar" | "Aarm");
            *had = std::array::from_fn(|i| if adds { had[i] + b.gives[i] } else { had[i].max(b.gives[i]) });
        }
        for [l, m] in best.into_values() {
            (life, mana) = (life + l, mana + m);
        }
        [life, if me.max[1] > 0.0 { mana } else { 0.0 }]
    }

    /// Does it change by itself? One that's whole doesn't, but one that
    /// loses life.
    fn mending(&mut self, map: &Map, u: usize) -> bool {
        let me = &self.units.all[u];
        !me.gone && me.life > 0.0 && (me.life < me.max[0] || me.mana < me.max[1] || self.own_of(map, u).life < 0.0)
    }

    /// The auras there are now; those gone let go.
    fn auras(&mut self, map: &Map) {
        let now = self.timers.clock;
        let mut there = Vec::new();
        for u in 0..self.units.all.len() {
            if self.there_is(u) {
                let own = self.own_of(map, u);
                there.extend(map.auras(&self.units.all[u], &own).into_iter().map(|a| (u, a)));
            }
        }
        self.healing.auras.retain(|k, _| there.contains(k));
        for k in there {
            if self.healing.auras.contains_key(&k) {
                continue;
            }
            // (Its own one's it has at once.)
            let code = map.code_of(&k.1).to_string();
            let gives = |f| map.at_level(&self.units.all[k.0], &k.1, f);
            let own = match code.as_str() {
                "AHab" => Some([0.0, gives("dataa")]),
                "AUau" => Some([gives("datab"), 0.0]),
                _ => None,
            };
            self.healing.buffs.extend(own.map(|gives| Buff { unit: k.0, code, by: k.0, gives, till: now + LASTS }));
            self.healing.auras.insert(k, now + SOON);
        }
    }

    /// Those in an aura given its buff.
    fn give_aura(&mut self, map: &Map, by: usize, ability: &str) {
        let code = map.code_of(ability).to_string();
        let now = self.timers.clock;
        let me = &self.units.all[by];
        let (at, area) = (me.at, map.at_level(me, ability, "area"));
        let [a, b] = ["dataa", "datab"].map(|f| map.at_level(me, ability, f));
        for w in 0..self.units.all.len() {
            let t = &self.units.all[w];
            if !self.there_is(w) || (t.at[0] - at[0]).hypot(t.at[1] - at[1]) > area || !self.may(map, ability, by, w) {
                continue;
            }
            let part = |of: f64| if b == 1.0 { a * of } else { a };
            let gives = match code.as_str() {
                "Aoar" => [part(t.max[0]), 0.0],
                "Aarm" => [0.0, part(t.max[1])],
                "AHab" => [0.0, a],
                _ => [b, 0.0],
            };
            self.healing.buffs.push(Buff { unit: w, code: code.clone(), by, gives, till: now + LASTS });
            // (A fountain's two are there at once, another's is the same again.)
            if !matches!(code.as_str(), "Aoar" | "Aarm") {
                let last = self.healing.buffs.len() - 1;
                let mut i = 0;
                self.healing.buffs.retain(|b| {
                    i += 1;
                    i > last || (b.unit, b.by) != (w, by) || b.code != code
                });
            }
        }
    }

    /// Life and mana over a while, so much at once each second: of the
    /// same kind the last one's.
    pub(super) fn pours(&mut self, unit: usize, all: [f64; 2], lasts: f64) {
        let left = lasts.round() as i64;
        if left > 0 {
            self.healing.pours.retain(|p| p.unit != unit);
            self.healing.pours.push(Pour { unit, gives: all.map(|v| v / lasts), left, next: self.timers.clock + 1.0 });
        }
    }

    /// How soon something of it changes: an aura gives, a buff's over, a
    /// potion's next, dawn, dusk.
    fn turn_of_it(&self) -> f64 {
        let h = &self.healing;
        let all = h.auras.values().copied().chain(h.buffs.iter().map(|b| b.till)).chain(h.pours.iter().map(|p| p.next));
        all.chain(self.night().1.map(|left| self.timers.clock + left.max(THERE))).fold(f64::INFINITY, f64::min)
    }

    /// The time goes on to `to`: what comes back till then. (The clock's
    /// put on by it; those that walk are where they were.)
    pub(super) fn heal(&mut self, to: f64) {
        let Some(map) = self.defs.map() else {
            self.timers.clock = to;
            return;
        };
        while self.timers.clock < to {
            let now = self.timers.clock;
            self.auras(map);
            let till = self.turn_of_it().clamp(now, to);
            let by = till - now;
            if by > 0.0 {
                let night = self.night().0;
                for u in 0..self.units.all.len() {
                    if self.mending(map, u) {
                        let rates = self.rates(map, u, night);
                        let me = &mut self.units.all[u];
                        me.life = (me.life + rates[0] * by).clamp(0.0, me.max[0]);
                        me.mana = (me.mana + rates[1] * by).clamp(0.0, me.max[1]);
                    }
                }
            }
            self.timers.clock = till;
            let due: Vec<(usize, String)> = self.healing.auras.iter().filter(|a| *a.1 <= till + 1e-9).map(|a| a.0.clone()).collect();
            self.healing.buffs.retain(|b| b.till > till + 1e-9);
            for (u, ability) in due {
                self.give_aura(map, u, &ability);
                self.healing.auras.insert((u, ability), till + EVERY);
            }
            for p in &mut self.healing.pours {
                if p.next <= till + 1e-9 {
                    (p.next, p.left) = (till + 1.0, p.left - 1);
                    let me = &mut self.units.all[p.unit];
                    if !me.gone && me.life > 0.0 {
                        me.mended(p.gives);
                    }
                }
            }
            self.healing.pours.retain(|p| p.left > 0);
            if till >= to {
                break;
            }
        }
        self.timers.clock = to;
    }

    /// `TriggerRegisterUnitStateEvent`; its number.
    pub(super) fn limit_heard(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<i64> {
        if name != "TriggerRegisterUnitStateEvent" {
            return None;
        }
        if let [_, Some(Val::Unit(unit)), Some(Val::Const(state)), Some(Val::Const(op)), Some(limit)] = v
            && let Some(limit) = limit.real()
        {
            if matches!(op, 2 | 5) {
                self.note(line, "1.26a never tells of a unit's state equal or not equal to a limit: its trigger never runs");
            } else {
                let held = holds(*op, self.state_of(*unit, *state), limit);
                self.healing.limits.push(Limit { of: self.told.count(), unit: *unit, state: *state, op: *op, limit, held });
            }
        }
        Some(LIMIT)
    }

    fn state_of(&self, u: usize, state: i64) -> f64 {
        let me = &self.units.all[u];
        match state {
            0 => me.life,
            1 => me.max[0],
            2 => me.mana,
            _ => me.max[1],
        }
    }

    /// When a unit next comes to a limit by itself, or dies of it. (Where
    /// what it has back changes before that, there.)
    pub(super) fn next_limit(&mut self) -> Option<f64> {
        let map = self.defs.map()?;
        let now = self.timers.clock;
        let mut waits: Vec<(usize, Option<(i64, f64)>)> = self.healing.limits.iter().filter(|l| !l.held && l.state % 2 == 0 && self.hears_still(l.of)).map(|l| (l.unit, Some((l.state, l.limit)))).collect();
        for u in 0..self.units.all.len() {
            if self.there_is(u) && self.own_of(map, u).life < 0.0 {
                waits.push((u, None));
            }
        }
        waits.retain(|w| self.there_is(w.0));
        if waits.is_empty() {
            return None;
        }
        self.auras(map);
        let night = self.night().0;
        let turn = self.turn_of_it();
        let mut next = f64::INFINITY;
        for (u, limit) in waits {
            if !self.mending(map, u) {
                continue;
            }
            let rates = self.rates(map, u, night);
            let (state, limit) = limit.unwrap_or((0, DEAD));
            let (has, rate) = (self.state_of(u, state), rates[usize::from(state == 2)]);
            let left = limit - has;
            // (What's whole goes no further.)
            let goes = rate < 0.0 || rate > 0.0 && has < self.state_of(u, state + 1);
            let there = left.abs() < THERE || left / rate > 0.0;
            next = next.min(turn).min(if goes && there { now + (left / rate).max(0.0) } else { f64::INFINITY });
        }
        next.is_finite().then_some(next.max(now))
    }

    /// Does it go over its limit next, not only up to it?
    fn goes_on(&mut self, l: &Limit, has: f64) -> bool {
        let Some(map) = self.defs.map().filter(|_| l.state % 2 == 0) else { return false };
        let night = self.night().0;
        let rate = self.rates(map, l.unit, night)[usize::from(l.state == 2)];
        if l.op < 2 { rate < 0.0 } else { rate > 0.0 && has < self.state_of(l.unit, l.state + 1) }
    }

    /// Come there: told, or dead.
    pub(super) fn come(&mut self, line: usize) {
        self.limits(true, line);
        let map = self.defs.map();
        for u in 0..self.units.all.len() {
            let me = &mut self.units.all[u];
            if !me.gone && me.life > 0.0 && me.life <= DEAD + THERE {
                if !map.is_some_and(|m| self.eggs(m, u, line)) {
                    self.units.all[u].life = 0.0;
                    self.dies(u, line);
                }
            }
        }
        self.limits(false, line);
        self.turns(line);
    }

    /// The limits units have come to are told, the last registered first;
    /// `there`: as near as can be is there.
    pub(super) fn limits(&mut self, there: bool, line: usize) {
        // (Known before any's told: what those do is told in its turn.)
        let mut told = Vec::new();
        for i in (0..self.healing.limits.len()).rev() {
            let l = self.healing.limits[i].clone();
            if self.units.all[l.unit].gone || !self.hears_still(l.of) {
                continue;
            }
            let has = self.state_of(l.unit, l.state);
            let near = (has - l.limit).abs() < THERE;
            let now = holds(l.op, has, l.limit) || near && (l.held || there && self.goes_on(&l, has));
            self.healing.limits[i].held = now;
            if now && !l.held {
                told.push(l);
            }
        }
        for l in told {
            let mut e = Event::default();
            e.data = super::units::of_unit(Some(LIMIT), "", l.unit);
            e.data.extend([("GetTriggerEventId", Val::Const(LIMIT)), ("GetEventUnitState", Val::Const(l.state)), ("GetTriggerPlayer", Val::Player(self.owner(l.unit).unwrap_or(0)))]);
            let (name, trigger, _) = self.told.one(l.of);
            self.run_within(&name, trigger, line, e);
            self.line = line;
        }
    }
}
