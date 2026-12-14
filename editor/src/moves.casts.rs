//! What the spells cast do, for the Console view. As 1.26a has it
//! (wc3-run's `tests/maps/code-casts`): by what an ability works by and its
//! data: damage, healing, at once or as what's thrown comes; what's left on
//! a unit (its buff, what it changes, what it takes each second), units
//! summoned, another shape; what's done while it's held (Blizzard) is over
//! with it. What's at random there (where a star falls) is each in turn
//! here. One whose code isn't known here is noted.

use super::events::Event;
use super::fights::Blow;
use super::orders::At;
use super::*;
use crate::console::casts::Under;
use crate::console::{Map, Stands};

#[path = "moves.powers.rs"]
mod powers;
pub(super) use powers::ARROWS;
use powers::Power;

/// What a timed life is here.
pub(super) const TIMED: &str = "timed";

const SUMMON: i64 = 47;
const OWN_SUMMON: i64 = 84;

/// What's done to one.
#[derive(Debug, Clone, Default)]
pub(super) struct Does {
    hurts: f64,
    /// Its armor counts; it's so much of its most life.
    armored: bool,
    part: bool,
    /// Life and mana.
    heals: [f64; 2],
    leaves: Option<Under>,
    /// What's taken (given: below 0) each so many seconds, the first time
    /// so soon; for how long all of it lasts.
    each: Option<[f64; 3]>,
    lasts: f64,
}

/// What's on a unit.
#[derive(Debug, Clone)]
struct Lies {
    unit: usize,
    by: usize,
    is: Under,
    since: f64,
    till: f64,
    /// So much, each, when next.
    each: Option<[f64; 3]>,
}

#[derive(Debug, Clone)]
pub(super) enum What {
    One(usize, Does),
    /// Those round a place.
    Round([f64; 2], f64, Does),
    /// From one to another, so much less each; those it's been at, how many
    /// yet.
    Jumps { to: usize, does: Does, less: f64, left: i64, been: Vec<usize> },
    /// Over and over while it's held: those round a place, or each in turn
    /// so far apart; till when.
    Held { n: usize, at: Option<[f64; 2]>, far: f64, does: Does, every: f64, till: f64 },
    /// Life drained by its caster.
    Drains { n: usize, to: usize, much: f64, left: i64 },
    Burns(usize, f64),
    /// What's next, so long after, if it's held till then.
    If(usize, Vec<(f64, What)>),
    /// Where those round it are taken.
    Takes { n: usize, to: usize },
    Images,
    /// Back to its own shape.
    Back(String, i64),
    /// A slow that wears off: whose, its end.
    Fades(usize, f64),
    /// An egg, or a phoenix again.
    Egg,
    /// Its effect told once more.
    Told,
    Power(Power),
}

#[derive(Debug, Clone)]
struct Later {
    at: f64,
    by: usize,
    ability: String,
    what: What,
}

#[derive(Debug, Default)]
pub(super) struct Casts {
    later: Vec<Later>,
    lies: Vec<Lies>,
    /// Those that live so long.
    timed: Vec<(usize, f64)>,
}

/// By what they work those that summon, at their caster's front.
const FRONT: [&str; 10] = ["AEsv", "AEst", "ANwm", "AHwe", "AOsf", "ANsg", "ANsq", "ANsw", "ANlm", "AHpx"];
/// Where they're told to.
const THERE: [&str; 8] = ["AOwd", "Aeye", "Ahwd", "Asta", "AUin", "ANin", "ANto", "AEfn"];
/// Another shape.
const SHAPES: [&str; 8] = ["Abur", "Astn", "Acpf", "AEme", "ANrg", "ANcr", "Abrf", "Aetf"];

impl Run<'_> {
    /// When something of it comes next.
    pub(super) fn next_cast(&self) -> Option<f64> {
        let c = &self.casts;
        let lies = c.lies.iter().map(|l| l.each.map_or(l.till, |e| e[2].min(l.till)));
        c.later.iter().map(|l| l.at).chain(lies).chain(c.timed.iter().map(|t| t.1)).filter(|t| t.is_finite()).min_by(f64::total_cmp)
    }

    /// Does anything of it come yet (for the page)?
    pub(super) fn casts_go_on(&self) -> bool {
        self.next_cast().is_some()
    }

    /// A unit's number of a spell on it; what's on it told the tables.
    fn lie(&mut self, u: usize) {
        let Some(map) = self.defs.map() else { return };
        let all = self.casts.lies.iter().filter(|l| l.unit == u).map(|l| l.is.clone()).collect();
        map.lies(&mut self.units.all[u], all);
    }

    /// A spell's effect; false: what it does isn't known here.
    pub(super) fn casts(&mut self, map: &Map, u: usize, of: &str, at: At, line: usize) -> bool {
        let code = map.code_of(of).to_string();
        let code = code.as_str();
        let me = self.units.all[u].clone();
        let v = |key: &str| map.at_level(&me, of, key);
        let [a, b, c, d, e] = ["dataa", "datab", "datac", "datad", "datae"].map(v);
        let area = v("area");
        let to = match at {
            At::Unit(w) => Some(w),
            _ => None,
        };
        let place = match at {
            At::Unit(w) => self.units.all[w].at,
            At::Point(p) => p,
            _ => me.at,
        };
        let far = (place[0] - me.at[0]).hypot(place[1] - me.at[1]);
        let speed = map.thrown(of);
        let flies = if speed > 0.0 { far / speed } else { 0.0 };
        let lasts = |run: &Self, w: usize| map.lasts(&me, of, &run.units.all[w]);
        let under = |which: usize| Under { of: of.into(), buff: map.buff(of, which), bad: true, ..Under::default() };
        let hurts = |hurts: f64| Does { hurts, ..Does::default() };
        let heals = |life: f64, mana: f64| Does { heals: [life, mana], ..Does::default() };
        // (On those round a place it's by each one's kind how long: below 0.)
        let on = |leaves: Under, lasts: f64| Does { leaves: Some(leaves), lasts, ..Does::default() };
        const OWN: f64 = -1.0;
        let friend = |run: &Self, w: usize| run.friends(me.owner, run.units.all[w].owner);
        let later = |run: &mut Self, after: f64, what: What| run.casts.later.push(Later { at: run.timers.clock + after, by: u, ability: of.into(), what });
        match (code, to) {
            // Those at one.
            ("AHtb" | "Awfb" | "ACtb", Some(w)) => {
                let does = Does { hurts: a, ..on(Under { stuns: true, ..under(0) }, lasts(self, w)) };
                later(self, flies, What::One(w, does));
            }
            ("AHhb" | "AUdc", Some(w)) => {
                let does = if friend(self, w) { heals(a, 0.0) } else { hurts(a / 2.0) };
                later(self, flies, What::One(w, does));
            }
            ("Ahea" | "Anhe", Some(w)) => self.does(map, u, of, w, &heals(a, 0.0), line),
            ("AEmb", Some(w)) => later(self, b, What::Burns(w, a * c)),
            ("AEsh", Some(w)) => {
                let does = Does { hurts: e, each: Some([a, d, d]), ..on(Under { speed: -b, haste: -c, wears: Some(-b), ..under(0) }, lasts(self, w)) };
                later(self, flies, What::One(w, does));
            }
            ("AEer" | "Aenr", Some(w)) => {
                let does = Does { each: Some([a, 1.0, 0.0]), ..on(Under { roots: true, disarms: true, ..under(0) }, lasts(self, w)) };
                self.does(map, u, of, w, &does, line);
            }
            ("Aens" | "Aweb", Some(w)) => {
                let air = map.is_type(&self.units.all[w], 3);
                let does = on(Under { roots: true, ..under(usize::from(!air)) }, lasts(self, w));
                later(self, flies, What::One(w, does));
            }
            ("AOhx" | "Aply", Some(w)) => {
                let shape = map.said_at(&me, of, "datab");
                let does = on(Under { shape: Some(shape), mutes: true, disarms: true, ..under(0) }, lasts(self, w));
                self.does(map, u, of, w, &does, line);
            }
            ("ANso", Some(w)) => {
                let does = Does { each: Some([a, b.max(0.1), 0.0]), ..on(Under { mutes: true, much: -c, ..under(0) }, lasts(self, w)) };
                self.does(map, u, of, w, &does, line);
            }
            ("ANdo", Some(w)) => {
                let does = Does { each: Some([a, b.max(0.1), 0.0]), ..on(Under { mutes: true, ..under(0) }, f64::INFINITY) };
                self.does(map, u, of, w, &does, line);
            }
            ("AHbn" | "ACbn", Some(w)) => self.does(map, u, of, w, &on(Under { ethereal: true, speed: -a, haste: -b, bad: !friend(self, w), ..under(0) }, lasts(self, w)), line),
            ("AUsl" | "ACsl", Some(w)) => {
                let all = lasts(self, w);
                self.does(map, u, of, w, &on(Under { sleeps: true, ..under(0) }, all), line);
                self.lays(map, u, w, Under { of: format!("{of}+"), safe: true, ..under(1) }, None, a.min(all), line);
            }
            ("Aslo" | "ACsw", Some(w)) => self.does(map, u, of, w, &on(Under { speed: -a, haste: -b, ..under(0) }, lasts(self, w)), line),
            ("Acri" | "Scri", Some(w)) => self.does(map, u, of, w, &on(Under { speed: -a, haste: -b, much: -c, ..under(0) }, lasts(self, w)), line),
            ("Acrs" | "ACcs", Some(w)) => self.does(map, u, of, w, &on(under(0), lasts(self, w)), line),
            ("Afae" | "ACff", Some(w)) => self.does(map, u, of, w, &on(Under { armor: -a, ..under(0) }, lasts(self, w)), line),
            ("Ainf" | "ACif", Some(w)) => self.does(map, u, of, w, &on(Under { much: a, armor: b, bad: false, ..under(0) }, lasts(self, w)), line),
            ("Ablo" | "ACbb", Some(w)) => self.does(map, u, of, w, &on(Under { haste: a, speed: b, bad: false, ..under(0) }, lasts(self, w)), line),
            ("Auhf" | "Suhf", Some(w)) => {
                let does = Does { each: Some([b, 1.0, 0.0]), ..on(Under { haste: a, bad: !friend(self, w), ..under(0) }, lasts(self, w)) };
                self.does(map, u, of, w, &does, line);
            }
            ("Arej" | "ACrj", Some(w)) => {
                let all = lasts(self, w);
                self.lays(map, u, w, Under { bad: false, ..under(0) }, None, all, line);
                self.pours(w, [a, b], all);
            }
            ("AOcl" | "ACcl", Some(w)) => later(self, 0.25, What::Jumps { to: w, does: hurts(a), less: c, left: b as i64, been: vec![] }),
            ("AOhw", Some(w)) => later(self, 0.25, What::Jumps { to: w, does: heals(a, 0.0), less: c, left: b as i64, been: vec![] }),
            ("ANfl", Some(w)) => {
                let mut near: Vec<usize> = (0..self.units.all.len()).filter(|t| *t != w && self.there_is(*t) && self.away(*t, place) <= d.max(area) && self.may(map, of, u, *t)).collect();
                near.sort_by(|x, y| self.away(*x, place).total_cmp(&self.away(*y, place)));
                near.truncate((b as usize).saturating_sub(1));
                for t in std::iter::once(w).chain(near) {
                    self.does(map, u, of, t, &hurts(a), line);
                }
            }
            ("AUfn", Some(w)) => {
                let [slow, weak] = map.frost();
                let does = Does { hurts: a, ..on(Under { speed: -slow, haste: -weak, ..under(0) }, OWN) };
                for t in self.round(map, u, of, place, area) {
                    self.does(map, u, of, t, &Does { hurts: a + if t == w { b } else { 0.0 }, ..does.clone() }, line);
                }
            }
            ("AUdr" | "AUdp", Some(w)) => {
                let had = self.units.all[w].life;
                self.kills(w, u, line);
                if self.there_is(u) {
                    self.units.all[u].mended([had * b, had * a]);
                }
            }
            ("AHdr", Some(w)) => {
                let n = self.orders.doing.get(&u).map_or(0, |d| d.n);
                let all = lasts(self, w);
                self.lays(map, u, u, Under { buff: "Bdcl".into(), bad: false, ..under(0) }, None, all, line);
                self.lays(map, u, w, Under { of: format!("{of}+"), buff: "Bdtl".into(), ..under(0) }, None, all, line);
                later(self, c.max(0.1), What::Drains { n, to: w, much: a, left: (all / c.max(0.1)).round() as i64 });
            }
            ("ANab", Some(w)) => {
                for t in self.round(map, u, of, place, area) {
                    let each = if t == w { d } else { e };
                    let does = Does { each: Some([each, 1.0, 0.0]), ..on(Under { armor: -c, ..under(0) }, lasts(self, t)) };
                    later(self, flies, What::One(t, does));
                }
            }
            ("AHmt", Some(w)) => {
                let n = self.orders.doing.get(&u).map_or(0, |d| d.n);
                later(self, b, What::Takes { n, to: w });
            }
            ("Alsh" | "ACls", Some(w)) => {
                let all = lasts(self, w);
                self.lays(map, u, w, Under { bad: false, ..under(0) }, Some([a / 2.0, 0.5, 0.0]), all, line);
            }
            // Those round it, or a place.
            ("AHtc" | "ACtc", _) => self.all_round(map, u, of, me.at, area, &Does { hurts: a, ..on(Under { speed: -c, haste: -d, ..under(0) }, OWN) }, line),
            ("AOws" | "Awrs", _) => self.all_round(map, u, of, me.at, area, &Does { hurts: a, ..on(Under { stuns: true, ..under(0) }, OWN) }, line),
            ("ANht", _) => self.all_round(map, u, of, me.at, area, &on(Under { much: -a, armor: -b, ..under(0) }, OWN), line),
            ("Aroa" | "ACro", _) => {
                let does = on(Under { much: a, armor: b, bad: false, ..under(0) }, OWN);
                self.all_round(map, u, of, me.at, area, &does, line);
            }
            ("ANsi", _) => {
                for t in self.round(map, u, of, place, area).into_iter().filter(|t| self.units.all[*t].max[1] > 0.0).collect::<Vec<_>>() {
                    self.does(map, u, of, t, &on(Under { mutes: true, ..under(0) }, OWN), line);
                }
            }
            ("ANdh", _) => later(self, flies, What::Round(place, area, on(Under { speed: -c, ..under(0) }, OWN))),
            ("AEfk", _) => {
                for t in self.round(map, u, of, me.at, area) {
                    let away = self.away(t, me.at).hypot(60.0);
                    later(self, (away / speed.max(1.0)).max(0.15), What::One(t, hurts(a)));
                }
            }
            // A wave along the way: so far, so wide at its end.
            ("AOsh" | "ACsh" | "AUcs" | "ANbf", _) => {
                for (t, way) in self.along(map, u, of, place, (c, area, d)) {
                    later(self, ((way - 1.5 * area) / speed.max(1.0)).max(0.03), What::One(t, hurts(a)));
                }
            }
            ("AUim", _) => {
                for (t, way) in self.along(map, u, of, place, (a, area / 2.0, area / 2.0)) {
                    let after = ((way - 125.0) / 2000.0).max(0.03);
                    let all = d + lasts(self, t);
                    later(self, after, What::One(t, on(Under { stuns: true, ..under(0) }, all)));
                    later(self, after + d, What::One(t, hurts(c)));
                }
            }
            // Held.
            ("AHbz", _) => {
                let (n, now, each) = (self.orders.doing.get(&u).map_or(0, |d| d.n), self.timers.clock, v("cast").max(0.1));
                later(self, each - 0.05, What::Held { n, at: Some(place), far: area, does: hurts(b), every: each, till: now + a * each });
            }
            ("AHfs", _) => {
                let (n, takes, whole) = (self.orders.doing.get(&u).map_or(0, |d| d.n), v("cast"), v("herodur"));
                let now = self.timers.clock + takes;
                let each = b.max(0.05) * 1.01;
                let first = What::Held { n: 0, at: Some(place), far: area, does: hurts(a), every: each, till: now + whole };
                let then = What::Held { n: 0, at: Some(place), far: area, does: hurts(c), every: d.max(0.05), till: now + v("dur") };
                later(self, takes, What::If(n, vec![(0.0, first), (whole + d, then)]));
            }
            ("AOeq", _) => {
                let (n, now) = (self.orders.doing.get(&u).map_or(0, |d| d.n), self.timers.clock);
                let does = Does { hurts: b, ..on(Under { speed: -c, ..under(1) }, 2.0) };
                later(self, 0.5, What::Held { n, at: Some(place), far: area.max(d), does, every: 1.0, till: now + v("dur") });
            }
            ("AEsf" | "ANmo", _) => {
                let (n, now) = (self.orders.doing.get(&u).map_or(0, |d| d.n), self.timers.clock);
                let every = b + c / 2.0;
                self.note(line, &format!("{}: when each it falls on is struck is the game's dice: each in turn here", map.ability_name(of)));
                later(self, every, What::Held { n, at: Some(if code == "AEsf" { me.at } else { place }), far: area, does: hurts(a), every, till: now + v("dur") });
            }
            ("AEtq", _) => {
                let (n, now) = (self.orders.doing.get(&u).map_or(0, |d| d.n), self.timers.clock);
                later(self, b, What::Held { n, at: None, far: area, does: heals(a, 0.0), every: b.max(0.1), till: now + v("dur") });
            }
            ("ANcs", _) => {
                // (As much in all as its most.)
                let each = b.max(0.05);
                let there = self.round(map, u, of, place, area).len().max(1) as f64;
                let times = (d / (a * there).max(1.0)).ceil().max(1.0);
                let now = self.timers.clock;
                let does = Does { hurts: a, ..on(Under { stuns: true, buff: "BPSE".into(), ..under(0) }, OWN) };
                later(self, 0.78, What::Held { n: 0, at: Some(place), far: area, does, every: each, till: now + 0.78 + each * (times - 0.5) });
            }
            ("ANhs", _) => {
                let n = self.orders.doing.get(&u).map_or(0, |d| d.n);
                let now = self.timers.clock;
                later(self, 0.78, What::Held { n, at: Some(place), far: area, does: heals(a, 0.0), every: b.max(0.1), till: now + 0.78 + b * (c - 0.5) });
            }
            // Its own.
            ("AHds", _) => self.does(map, u, of, u, &on(Under { safe: true, bad: false, ..under(0) }, lasts(self, u)), line),
            ("AOwk", _) => self.does(map, u, of, u, &on(Under { speed: b, unseen: true, flat: c, bad: false, ..under(0) }, lasts(self, u)), line),
            ("AHav", _) => {
                map.more_life(&mut self.units.all[u], b as i64);
                let all = lasts(self, u);
                self.does(map, u, of, u, &on(Under { flat: c, armor: a, bad: false, ..under(0) }, all), line);
                later(self, all, What::Back(String::new(), b as i64));
            }
            ("AEbl", _) => {
                let way = far.max(1.0);
                let by = far.min(if a > 0.0 { a } else { far });
                let to = [me.at[0] + (place[0] - me.at[0]) / way * by, me.at[1] + (place[1] - me.at[1]) / way * by];
                self.units.all[u].at = self.free_by(map, u, to);
                self.crossed();
            }
            (code, _) if SHAPES.contains(&code) => self.shapes(map, u, of),
            ("AOmi", _) => later(self, 0.5, What::Images),
            (code, _) if FRONT.contains(&code) || THERE.contains(&code) => {
                let id = map.said_at(&me, of, "unitid");
                let many = if code == "AOsf" || code == "AEfn" { b } else if matches!(code, "AUin" | "ANin") || a <= 0.0 { 1.0 } else if THERE.contains(&code) { 1.0 } else { a };
                let there = if THERE.contains(&code) {
                    place
                } else {
                    let (sin, cos) = me.facing.to_radians().sin_cos();
                    [me.at[0] + area * cos, me.at[1] + area * sin]
                };
                let all = if matches!(code, "AUin" | "ANin") { b } else { v("dur") };
                for _ in 0..(many as usize).clamp(1, 12) {
                    let w = self.summons(map, u, &id, there, all, matches!(code, "AUin" | "ANin"), line);
                    // (It's there as it's landed.)
                    if let Some(w) = w.filter(|w| matches!(code, "AUin" | "ANin") && map.always_burns(&self.units.all[*w])) {
                        self.burns_from(w, 1.03);
                    }
                }
                if matches!(code, "AUin" | "ANin") {
                    later(self, 1.02, What::Round(place, area, Does { hurts: a, ..on(Under { stuns: true, buff: "BPSE".into(), ..under(0) }, OWN) }));
                }
            }
            _ => return self.powers(map, u, of, at, place, line),
        }
        true
    }

    fn away(&self, w: usize, at: [f64; 2]) -> f64 {
        let p = self.units.all[w].at;
        (p[0] - at[0]).hypot(p[1] - at[1])
    }

    /// Those round a place an ability may be used on.
    fn round(&self, map: &Map, u: usize, of: &str, at: [f64; 2], far: f64) -> Vec<usize> {
        // (Their data says nothing of whose: the enemy's.)
        let foes = matches!(map.code_of(of), "AHtc" | "ACtc" | "AOws" | "Awrs");
        // (Death and Decay takes its caster too.)
        let own = |w: usize| w == u && map.code_of(of) == "AUdd";
        let side = |w: usize| !foes || !self.friends(self.units.all[u].owner, self.units.all[w].owner);
        let mut all: Vec<usize> = (0..self.units.all.len()).filter(|w| self.there_is(*w) && self.away(*w, at) <= far && side(*w) && (own(*w) || self.may(map, of, u, *w))).collect();
        self.in_place(&mut all);
        all
    }

    fn all_round(&mut self, map: &Map, u: usize, of: &str, at: [f64; 2], far: f64, does: &Does, line: usize) {
        for w in self.round(map, u, of, at, far) {
            self.does(map, u, of, w, does, line);
        }
    }

    /// Those a wave from one goes over: how far each is along its way.
    fn along(&self, map: &Map, u: usize, of: &str, to: [f64; 2], (long, wide, end): (f64, f64, f64)) -> Vec<(usize, f64)> {
        let from = self.units.all[u].at;
        let way = [to[0] - from[0], to[1] - from[1]];
        let far = way[0].hypot(way[1]);
        let dir = if far > 0.0 {
            [way[0] / far, way[1] / far]
        } else {
            let (sin, cos) = self.units.all[u].facing.to_radians().sin_cos();
            [cos, sin]
        };
        let mut all = Vec::new();
        for w in 0..self.units.all.len() {
            if w == u || !self.there_is(w) || !self.may(map, of, u, w) {
                continue;
            }
            let t = &self.units.all[w];
            let by = [t.at[0] - from[0], t.at[1] - from[1]];
            let along = by[0] * dir[0] + by[1] * dir[1];
            let aside = (by[0] * dir[1] - by[1] * dir[0]).abs() - map.collision(t);
            if along > -wide && along <= long + wide && aside <= wide + (end - wide) * (along / long.max(1.0)).clamp(0.0, 1.0) {
                all.push((w, along));
            }
        }
        all
    }

    /// Done to one: its damage, its healing, what's left on it.
    fn does(&mut self, map: &Map, u: usize, of: &str, w: usize, does: &Does, line: usize) {
        if !self.there_is(w) {
            return;
        }
        if does.heals != [0.0; 2] {
            let by = map.healed_by(&self.units.all[w]);
            self.units.all[w].mended([does.heals[0] * by, does.heals[1]]);
            self.limits(false, line);
        }
        if let Some(is) = &does.leaves {
            let lasts = if does.lasts < 0.0 { map.lasts(&self.units.all[u], of, &self.units.all[w]) } else { does.lasts };
            self.lays(map, u, w, is.clone(), does.each, lasts, line);
        }
        if does.hurts > 0.0 {
            let much = if does.part { does.hurts * self.units.all[w].max[0] } else { does.hurts };
            self.hit(w, Blow { by: u, much, attack: Some(0), damage: Some(if does.armored { 4 } else { 14 }) }, line);
        }
    }

    fn hurts(&mut self, u: usize, w: usize, much: f64, line: usize) {
        self.hit(w, Blow { by: u, much, attack: Some(0), damage: Some(14) }, line);
    }

    /// One killed outright by another.
    fn kills(&mut self, w: usize, by: usize, line: usize) {
        let was = self.eaten();
        self.units.all[w].life = 0.0;
        self.killed(w, by, line);
        self.eaten_since(was, line);
        self.limits(false, line);
    }

    /// A buff put on one: instead of the same ability's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lays(&mut self, map: &Map, by: usize, w: usize, is: Under, each: Option<[f64; 3]>, lasts: f64, line: usize) {
        if !self.there_is(w) || is.bad && (map.safe(&self.units.all[w]) || map.immune(&self.units.all[w])) {
            return;
        }
        let now = self.timers.clock;
        let (breaks, knocks, roots, ethereal) = (is.mutes, is.stuns || is.sleeps, is.roots, is.ethereal);
        let till = now + if lasts > 0.0 { lasts } else { f64::INFINITY };
        self.casts.lies.retain(|l| l.unit != w || l.is.of != is.of);
        self.casts.lies.push(Lies { unit: w, by, is, since: now, till, each: each.map(|[much, every, first]| [much, every, now + first]) });
        if self.casts.lies.last().is_some_and(|l| l.is.wears.is_some()) {
            self.casts.later.push(Later { at: now + 1.0, by, ability: self.casts.lies.last().map_or_else(String::new, |l| l.is.of.clone()), what: What::Fades(w, till) });
        }
        self.lie(w);
        // (What it casts is broken off; what it does else it goes on with.)
        if breaks && self.orders.doing.get(&w).is_some_and(|d| d.open) {
            self.cut(w, line);
            self.orders.doing.remove(&w);
        }
        if knocks {
            self.knocked(w, line);
        }
        if roots && self.orders.doing.get(&w).is_some_and(|d| d.stage == super::orders::Stage::Going) {
            self.orders.doing.remove(&w);
        }
        // (It fights no more, told to stop.)
        if ethereal && self.attacks(w) {
            self.put_at(w, line);
        }
    }

    /// What comes so long after.
    pub(super) fn casts_later(&mut self, after: f64, by: usize, of: &str, what: What) {
        self.casts.later.push(Later { at: self.timers.clock + after, by, ability: of.into(), what });
    }

    /// Nothing of an ability of one comes any more.
    pub(super) fn casts_never(&mut self, by: usize, of: &str) {
        self.casts.later.retain(|l| l.by != by || l.ability != of);
    }

    /// `UnitRemoveAbility`'s of a buff, `UnitRemoveBuffs`: those it says;
    /// was there any?
    pub(super) fn lifts(&mut self, u: usize, which: impl Fn(&Under) -> bool) -> bool {
        let had = self.casts.lies.len();
        // (The timed life itself, its buff gone.)
        if self.casts.lies.iter().any(|l| l.unit == u && l.is.of == TIMED && which(&l.is)) {
            self.casts.timed.retain(|t| t.0 != u);
        }
        self.casts.lies.retain(|l| l.unit != u || !which(&l.is));
        let does = self.casts.lies.len() != had;
        if does {
            self.lie(u);
            if let Some(map) = self.defs.map() {
                self.comes_to(map, u);
            }
            self.looks_at(u, 0.0);
        }
        does
    }

    /// Hurt: one asleep wakes.
    pub(super) fn wakes_up(&mut self, u: usize) {
        if self.casts.lies.iter().any(|l| l.unit == u && l.is.sleeps) {
            self.lifts(u, |b| b.sleeps);
        }
    }

    /// Seen, as it attacks or casts.
    pub(super) fn seen(&mut self, u: usize) {
        if self.casts.lies.iter().any(|l| l.unit == u && l.is.unseen) {
            self.lifts(u, |b| b.unseen);
        }
    }

    /// Till when what keeps one from doing anything (from attacking) is
    /// on it.
    pub(super) fn kept_till(&self, u: usize) -> f64 {
        let keeps = |l: &&Lies| l.unit == u && (l.is.stuns || l.is.sleeps || l.is.disarms || l.is.ethereal);
        self.casts.lies.iter().filter(keeps).map(|l| l.till).fold(self.timers.clock, f64::max)
    }

    /// Dead or gone: nothing's on it.
    pub(super) fn casts_over(&mut self, u: usize) {
        self.casts.lies.retain(|l| l.unit != u);
        self.casts.timed.retain(|t| t.0 != u);
        self.lie(u);
    }

    /// `UnitApplyTimedLife`: of several, the shortest. Its buff's id, if
    /// it has one.
    pub(super) fn lives_for(&mut self, u: usize, buff: &str, lasts: f64) {
        if lasts > 0.0 {
            if !buff.is_empty() {
                let is = Under { of: TIMED.into(), buff: buff.into(), ..Under::default() };
                self.casts.lies.push(Lies { unit: u, by: u, is, since: self.timers.clock, till: f64::INFINITY, each: None });
                self.lie(u);
            }
            self.casts.timed.push((u, self.timers.clock + lasts));
        }
    }

    /// A place near that no one's at.
    pub(super) fn free_by(&self, map: &Map, u: usize, at: [f64; 2]) -> [f64; 2] {
        let own = self.units.all.get(u).map_or(32.0, |m| map.collision(m));
        let is = |p: [f64; 2]| (0..self.units.all.len()).all(|w| w == u || !self.there_is(w) || map.is_type(&self.units.all[w], 3) || self.away(w, p) >= own + map.collision(&self.units.all[w]));
        let at = self.in_map(at);
        for r in 0..12 {
            for i in 0..if r == 0 { 1 } else { 8 * r } {
                let turn = f64::from(i) / f64::from(8 * r.max(1)) * std::f64::consts::TAU;
                let p = [at[0] + f64::from(r) * 32.0 * turn.cos(), at[1] + f64::from(r) * 32.0 * turn.sin()];
                if is(p) {
                    return p;
                }
            }
        }
        at
    }

    /// One summoned, told; which it is (`just`: just there, whoever's in
    /// its way).
    #[allow(clippy::too_many_arguments)]
    fn summons(&mut self, map: &Map, by: usize, id: &str, at: [f64; 2], lasts: f64, just: bool, line: usize) -> Option<usize> {
        let me = self.units.all[by].clone();
        let mut new = self.made_for(map, me.owner, crate::console::units::number_of(id), at, me.facing)?;
        map.summoned(&mut new, None);
        self.comes(map, by, new, at, lasts, just, line)
    }

    #[allow(clippy::too_many_arguments)]
    fn comes(&mut self, map: &Map, by: usize, new: Stands, at: [f64; 2], lasts: f64, just: bool, line: usize) -> Option<usize> {
        let was = self.eaten();
        let flies = map.is_type(&new, 3);
        self.units.all.push(new);
        let w = self.units.all.len() - 1;
        if !flies && !just {
            self.units.all[w].at = self.free_by(map, w, at);
        }
        self.eaten_since(was, line);
        self.lives_for(w, "", lasts);
        self.crossed();
        self.tell_summoned(by, w, line);
        Some(w)
    }

    /// One turned off that makes another shape of it.
    pub(super) fn shapes_back(&mut self, map: &Map, u: usize, of: &str) {
        if SHAPES.contains(&map.code_of(of)) {
            self.shapes(map, u, of);
        }
    }

    /// Another shape of it, so long; or back.
    fn shapes(&mut self, map: &Map, u: usize, of: &str) {
        let me = self.units.all[u].clone();
        let v = |key: &str| map.at_level(&me, of, key);
        let (own, other) = (map.said_at(&me, of, "dataa"), map.said_at(&me, of, "unitid"));
        let turns = if map.code_of(of) == "Astn" { v("datac") + v("datad") } else { v("dur") };
        let more = match map.code_of(of) {
            "AEme" => v("datae") as i64,
            // (Strength.)
            "ANrg" => (v("datae") * 25.0) as i64,
            _ => 0,
        };
        let now = self.timers.clock;
        let later = |run: &mut Self, after: f64, what: What| run.casts.later.push(Later { at: now + after, by: u, ability: of.into(), what });
        if *me.placed().kind_id() == other {
            return later(self, turns, What::Back(own, more));
        }
        later(self, turns, What::Back(other, -more));
        let lasts = v("herodur");
        if lasts > 0.0 {
            later(self, turns + lasts, What::Told);
            later(self, 2.0 * turns + lasts, What::Back(own, more));
        }
    }

    /// What comes next of it.
    pub(super) fn cast_on(&mut self, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let due = self.timers.clock + 1e-7;
        // (A second's before the end.)
        if let Some(i) = self.casts.lies.iter().position(|l| l.each.is_some_and(|e| e[2] <= due)) {
            let l = self.casts.lies[i].clone();
            let Some([much, every, at]) = l.each else { return };
            // (As many as fit in how long it is: a tick as it begins is the
            // first.)
            let next = at + every;
            let left = if (at - l.since).rem_euclid(every) < 1e-6 && l.is.wears.is_none() { next < l.till - 1e-6 } else { next <= l.till + 1e-6 };
            self.casts.lies[i].each = left.then_some([much, every, next]);
            if matches!(map.code_of(&l.is.of), "Alsh" | "ACls") {
                let (at, area) = (self.units.all[l.unit].at, map.at_level(&self.units.all[l.by], &l.is.of, "area"));
                for w in 0..self.units.all.len() {
                    if w != l.unit && self.there_is(w) && self.away(w, at) <= area && !map.built(&self.units.all[w]) {
                        self.hurts(l.by, w, much, line);
                    }
                }
                return;
            }
            self.hurts(l.by, l.unit, much, line);
            if !self.there_is(l.unit) && matches!(map.code_of(&l.is.of), "ANdo" | "ANpa" | "ACpa") {
                let (id, at) = (map.said_at(&self.units.all[l.by], &l.is.of, "unitid"), self.units.all[l.unit].at);
                let lasts = map.at_level(&self.units.all[l.by], &l.is.of, if map.code_of(&l.is.of) == "ANdo" { "datac" } else { "datad" });
                self.summons(map, l.by, &id, at, lasts, false, line);
            }
            return;
        }
        if let Some(i) = self.casts.lies.iter().position(|l| l.till <= due) {
            let l = self.casts.lies.remove(i);
            self.lie(l.unit);
            self.comes_to(map, l.unit);
            return self.looks_at(l.unit, 0.0);
        }
        if let Some(i) = self.casts.timed.iter().position(|t| t.1 <= due) {
            let (u, _) = self.casts.timed.remove(i);
            if self.there_is(u) {
                let was = self.eaten();
                self.units.all[u].life = 0.0;
                self.dies(u, line);
                self.eaten_since(was, line);
            }
            return;
        }
        let Some(i) = self.casts.later.iter().position(|l| l.at <= due) else { return };
        let l = self.casts.later.remove(i);
        let held = |run: &Self, n: usize| n == 0 || run.at_same(l.by, n) && run.there_is(l.by);
        let u = l.by;
        match l.what {
            What::One(w, does) => {
                // (The rocket's stun is once.)
                self.does(map, u, &l.ability, w, &does, line);
            }
            What::Round(at, far, does) => self.all_round(map, u, &l.ability, at, far, &does, line),
            What::Held { n, at, far, mut does, every, till } => {
                if !held(self, n) {
                    return;
                }
                let place = at.unwrap_or(self.units.all[u].at);
                let quake = map.code_of(&l.ability) == "AOeq";
                for w in self.round(map, u, &l.ability, place, far) {
                    // (It shakes what's built, slows who walks.)
                    if !quake {
                        self.does(map, u, &l.ability, w, &does, line);
                    } else if map.built(&self.units.all[w]) {
                        self.hurts(u, w, does.hurts, line);
                    }
                }
                if quake {
                    self.slows_round(map, u, place, far, &does, line);
                } else if map.code_of(&l.ability) == "ANcs" {
                    does.leaves = None;
                }
                let next = l.at + every;
                if next <= till + 1e-6 {
                    self.casts.later.push(Later { at: next, by: u, ability: l.ability, what: What::Held { n, at, far, does, every, till } });
                }
            }
            What::Jumps { to, does, less, left, mut been } => {
                self.does(map, u, &l.ability, to, &does, line);
                been.push(to);
                let area = map.at_level(&self.units.all[u], &l.ability, "area");
                let heals = does.heals[0] > 0.0;
                let from = self.units.all[to].at;
                let lost = |w: usize| self.units.all[w].max[0] - self.units.all[w].life;
                let own = |w: usize| heals && w == u;
                let next = (0..self.units.all.len())
                    .filter(|w| left > 1 && !been.contains(w) && self.there_is(*w) && self.away(*w, from) <= area && (own(*w) || self.may(map, &l.ability, u, *w)) && (!heals || lost(*w) > 0.0))
                    // (The most hurt; the nearest, the last of them.)
                    .min_by(|a, b| if heals { lost(*b).total_cmp(&lost(*a)) } else { self.away(*a, from).total_cmp(&self.away(*b, from)) }.then(b.cmp(a)));
                if let Some(to) = next {
                    let does = Does { hurts: does.hurts * (1.0 - less), heals: does.heals.map(|h| h * (1.0 - less)), ..does };
                    self.casts.later.push(Later { at: l.at + 0.25, by: u, ability: l.ability, what: What::Jumps { to, does, less, left: left - 1, been } });
                }
            }
            What::Drains { n, to, much, left } => {
                if !held(self, n) || !self.there_is(to) {
                    self.lifts(u, |b| b.of == l.ability);
                    self.lifts(to, |b| b.of == format!("{}+", l.ability));
                    return;
                }
                self.units.all[u].mended([much, 0.0]);
                self.hurts(u, to, much, line);
                if left > 1 {
                    let every = map.at_level(&self.units.all[u], &l.ability, "datac").max(0.1);
                    self.casts.later.push(Later { at: l.at + every, by: u, ability: l.ability, what: What::Drains { n, to, much, left: left - 1 } });
                }
            }
            What::Burns(w, much) => {
                if self.there_is(w) {
                    let much = much.min(self.units.all[w].mana);
                    self.units.all[w].mana -= much;
                    self.hurts(u, w, much, line);
                }
            }
            What::If(n, all) => {
                if held(self, n) {
                    self.casts.later.extend(all.into_iter().map(|(after, what)| Later { at: l.at + after, by: u, ability: l.ability.clone(), what }));
                }
            }
            What::Takes { n, to } => {
                if self.at_same(u, n) || self.there_is(u) && self.orders.doing.get(&u).is_none() {
                    let me = self.units.all[u].clone();
                    let (area, most) = (map.at_level(&me, &l.ability, "area"), map.at_level(&me, &l.ability, "dataa") as usize);
                    let at = self.units.all[to].at;
                    let mut all: Vec<usize> = (0..self.units.all.len()).filter(|w| *w != u && *w != to && self.there_is(*w) && self.units.all[*w].owner == me.owner && self.away(*w, me.at) <= area && map.goes(&self.units.all[*w])).collect();
                    all.truncate(most.saturating_sub(1));
                    for w in std::iter::once(u).chain(all) {
                        self.units.all[w].at = self.free_by(map, w, at);
                    }
                    self.crossed();
                }
            }
            What::Images => {
                if !self.there_is(u) {
                    return;
                }
                let me = self.units.all[u].clone();
                let v = |key: &str| map.at_level(&me, &l.ability, key);
                for _ in 0..v("dataa") as usize {
                    let mut new = me.clone();
                    map.summoned(&mut new, Some(v("datab")));
                    self.comes(map, u, new, me.at, v("dur"), false, line);
                }
            }
            What::Back(id, less) => {
                if self.units.all[u].gone || self.units.all[u].life <= 0.0 {
                    return;
                }
                if id.is_empty() {
                    return map.more_life(&mut self.units.all[u], -less);
                }
                let was = self.eaten();
                map.reshaped(&mut self.units.all[u], &id, -less);
                let lasts = map.at_level(&self.units.all[u], &l.ability, "herodur");
                let buff = map.buff(&l.ability, 0);
                if id == map.said_at(&self.units.all[u], &l.ability, "unitid") && lasts > 0.0 && !buff.is_empty() {
                    self.lays(map, u, u, Under { of: l.ability, buff, ..Under::default() }, None, lasts, line);
                }
                self.eaten_since(was, line);
                self.looks_at(u, 0.0);
            }
            What::Fades(w, till) => {
                // (Each second less: as a pyramid's layers go.)
                let Some(i) = self.casts.lies.iter().position(|b| b.unit == w && b.is.of == l.ability && b.till == till) else { return };
                let lies = &mut self.casts.lies[i];
                let whole = (till - lies.since).floor() - 1.0;
                let gone = (l.at - lies.since).round();
                let of = |n: f64| n * (n + 1.0) * (n + 2.0);
                lies.is.speed = lies.is.wears.unwrap_or(0.0) * of((whole - gone).max(0.0)) / of(whole.max(1.0));
                self.lie(w);
                if gone < whole {
                    self.casts.later.push(Later { at: l.at + 1.0, ..l });
                }
            }
            What::Egg => self.egg(map, u, &l.ability, line),
            What::Power(p) => self.power(map, u, &l.ability, p, line),
            What::Told => {
                if self.there_is(u) {
                    self.tell_spell(274, u, &l.ability, At::Nothing, line);
                }
            }
        }
    }

    /// Those that walk round a place it's slow at, though it hurts them not.
    #[allow(clippy::too_many_arguments)]
    fn slows_round(&mut self, map: &Map, u: usize, at: [f64; 2], far: f64, does: &Does, line: usize) {
        let Some(is) = &does.leaves else { return };
        for w in 0..self.units.all.len() {
            if w != u && self.there_is(w) && self.away(w, at) <= far && map.is_type(&self.units.all[w], 4) {
                self.lays(map, u, w, is.clone(), None, does.lasts, line);
            }
        }
    }
}
