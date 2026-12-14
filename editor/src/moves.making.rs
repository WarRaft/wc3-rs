//! What's made as its time comes, for the Console view: units trained,
//! upgrades researched, buildings made another, heroes alive again, what
//! workers build and mend. As 1.26a has it (wc3-run's
//! `tests/maps/code-making`): an order's told, paid, then the first of
//! what's asked starts, told, its food there (else it waits); the next as
//! it's done; seven at most. A building's put as its worker comes, with a
//! tenth of its life, the rest as it's built.

use std::collections::BTreeMap;

use super::events::Event;
use super::orders::{At, Doing, RALLY, Stage};
use super::*;
use crate::console::making::{Builds, Make, Makes};
use crate::console::units::number_of;
use crate::console::Map;

/// How many are asked at once.
const MOST: usize = 7;
const CONSTRUCT: [[i64; 2]; 3] = [[26, -1], [27, 64], [28, 65]];
const UPGRADE: [[i64; 2]; 3] = [[29, 66], [30, 67], [31, 68]];
const TRAIN: [[i64; 2]; 3] = [[32, 69], [33, 70], [34, 71]];
const RESEARCH: [[i64; 2]; 3] = [[35, 72], [36, 73], [37, 74]];
const REVIVABLE: i64 = 43;
const REVIVE: [i64; 3] = [44, 45, 46];
/// A trained one's order to where they go.
const GOES: i64 = 851970;
const REPAIR: i64 = 852024;
/// What of its life a building has at first.
const FIRST: f64 = 0.1;
/// A builder's as near, whatever it builds.
const BESIDE: f64 = 95.0;
const THERE: f64 = 1e-6;

#[derive(Debug, Clone)]
struct Job {
    make: Make,
    /// A hero.
    hero: Option<usize>,
    /// When it's done; None: it waits.
    due: Option<f64>,
    /// What the building was.
    was: Option<String>,
}

/// A building being built.
#[derive(Debug, Clone)]
struct Site {
    by: Vec<usize>,
    how: Builds,
    make: Make,
    done: f64,
    /// It becomes it.
    eats: bool,
    owed: [f64; 2],
    paid: [i64; 2],
}

/// Who mends what.
#[derive(Debug, Clone)]
struct Mend {
    to: usize,
    ability: String,
    owed: [f64; 2],
    paid: [i64; 2],
}

#[derive(Debug, Default)]
pub(super) struct Works {
    jobs: BTreeMap<usize, Vec<Job>>,
    sites: BTreeMap<usize, Site>,
    mends: BTreeMap<usize, Mend>,
    /// Paid for, its worker on its way.
    plans: HashMap<usize, Make>,
    /// Those that are what they build now.
    eaten: HashSet<usize>,
    /// Dead heroes: when they may be made alive.
    dead: Vec<(usize, f64)>,
    revivable: HashSet<usize>,
}

/// What a building's at, for the console.
#[derive(Debug, Clone, Default)]
pub(crate) struct AtWork {
    /// What's asked, the first first: ids.
    pub asked: Vec<String>,
    pub part: f64,
    /// The first's a hero made alive.
    pub revives: bool,
    /// Being built; made another.
    pub site: bool,
    pub into: bool,
}

impl Works {
    /// A building being built?
    pub(super) fn site(&self, u: usize) -> bool {
        self.sites.contains_key(&u)
    }

    /// Being built, or made another: it does nothing else.
    pub(super) fn busy(&self, u: usize) -> bool {
        self.site(u) || self.jobs.get(&u).is_some_and(|j| j.iter().any(|j| j.make.kind == Makes::Into))
    }

    /// In what it builds.
    pub(super) fn inside(&self, u: usize) -> bool {
        self.sites.values().any(|s| s.how == Builds::Inside && s.by.contains(&u))
    }

    /// What's trained there now, its food had.
    pub(super) fn trained(&self, u: usize) -> Option<&String> {
        self.jobs.get(&u).map(|j| &j[0]).filter(|j| j.due.is_some() && j.make.kind == Makes::Unit).map(|j| &j.make.id)
    }

    pub(super) fn eaten(&self, u: usize) -> bool {
        self.eaten.contains(&u)
    }

    /// Does the time change anything here?
    pub(super) fn go_on(&self) -> bool {
        !self.mends.is_empty() || !self.dead.is_empty() || self.jobs.values().any(|j| j[0].due.is_some()) || self.sites.values().any(|s| s.rate(0.0) > 0.0)
    }

    pub(super) fn at_work(&self, u: usize, now: f64) -> AtWork {
        if let Some(s) = self.sites.get(&u) {
            return AtWork { part: (s.done / s.make.time.max(THERE)).min(1.0), site: true, ..AtWork::default() };
        }
        let Some(all) = self.jobs.get(&u) else { return AtWork::default() };
        let part = all[0].due.map_or(0.0, |d| 1.0 - (d - now).max(0.0) / all[0].make.time.max(THERE));
        AtWork { asked: all.iter().map(|j| j.make.id.clone()).collect(), part, site: false, revives: all[0].hero.is_some(), into: all[0].make.kind == Makes::Into }
    }
}

impl Site {
    /// How much is built a second, each that helps adding so much.
    fn rate(&self, helps: f64) -> f64 {
        match self.how {
            Builds::Beside if self.by.is_empty() => 0.0,
            Builds::Beside => 1.0 + helps * (self.by.len() - 1) as f64,
            _ => 1.0,
        }
    }
}

impl Run<'_> {
    /// The map as a player has it.
    fn as_of(&self, player: i64) -> Option<Map> {
        Some(self.defs.map()?.of_player(self.units_after()?, &self.players.techs, player))
    }

    /// A unit's type or an upgrade as an order: trained, researched, built.
    pub(super) fn make(&mut self, u: usize, id: i64, at: At, line: usize) -> bool {
        let me = self.units.all[u].clone();
        let Some(map) = self.as_of(me.owner) else { return false };
        let Some(make) = map.makes(&me, id) else { return false };
        let has = self.resources_of(me.owner);
        if make.price[0] > has[0] || make.price[1] > has[1] || matches!(at, At::Point(_)) == map.built(&me) || self.works.busy(u) {
            return false;
        }
        match at {
            At::Nothing => {
                let asked = self.works.jobs.get(&u).map_or(0, Vec::len);
                // (The same isn't researched twice.)
                let twice = make.kind == Makes::Tech && self.works.jobs.iter().any(|(w, all)| self.units.all[*w].owner == me.owner && all.iter().any(|j| j.make.id == make.id));
                if asked >= MOST || twice || make.kind == Makes::Into && asked > 0 {
                    return false;
                }
                self.asks(u, id, at, Job { make, hero: None, due: None, was: None }, line);
            }
            At::Point(p) => {
                let p = map.on_grid(&make.id, p);
                if !self.fits(&map, &make.id, p) || map.needs_blight(&make.id) && !self.blighted(p) {
                    return false;
                }
                self.orders.held.remove(&u);
                let d = Doing { at: At::Point(p), of: Some(make.name.clone()), near: BESIDE, stage: Stage::Going, ..Doing::told(id) };
                let n = self.take_up(u, d, line);
                self.tell_order(u, id, at, line);
                if self.at_same(u, n) {
                    self.pay(me.owner, make.price, line);
                    self.works.plans.insert(u, make);
                }
            }
            _ => return false,
        }
        true
    }

    /// Is its ground free of other buildings, on the map?
    fn fits(&self, map: &Map, id: &str, at: [f64; 2]) -> bool {
        let half = map.ground_of(id);
        self.on_map(at) == at && !(0..self.units.all.len()).any(|w| {
            let t = &self.units.all[w];
            let other = map.ground_of(t.placed().kind_id());
            self.there_is(w) && map.built(t) && (0..2).all(|i| (t.at[i] - at[i]).abs() < half[i] + other[i] - THERE) && !map.on_mine(id)
        })
    }

    /// A hero ordered alive at an altar.
    pub(super) fn revive(&mut self, u: usize, id: i64, hero: usize, line: usize) -> bool {
        let Some(map) = self.defs.map() else { return false };
        let [me, dead] = [u, hero].map(|u| &self.units.all[u]);
        let asked = self.works.jobs.get(&u).map_or(0, Vec::len);
        let taken = self.works.jobs.values().flatten().any(|j| j.hero == Some(hero));
        if !map.altar(me) || me.owner != dead.owner || !self.works.revivable.contains(&hero) || taken || asked >= MOST || self.works.busy(u) {
            return false;
        }
        let make = map.revives(dead);
        let has = self.resources_of(me.owner);
        if make.price[0] > has[0] || make.price[1] > has[1] {
            return false;
        }
        self.asks(u, id, At::Unit(hero), Job { make, hero: Some(hero), due: None, was: None }, line);
        true
    }

    /// Told, paid, put after the others.
    fn asks(&mut self, u: usize, id: i64, at: At, job: Job, line: usize) {
        let owner = self.units.all[u].owner;
        if !self.orders.by_hand {
            self.take_up(u, Doing::told(id), line);
        }
        self.tell_order(u, id, at, line);
        if !self.there_is(u) {
            return;
        }
        self.pay(owner, job.make.price, line);
        self.works.jobs.entry(u).or_default().push(job);
        self.starts(u, line);
        self.orders.doing.remove(&u);
    }

    /// Is there food for the first of what's asked?
    fn fed(&self, u: usize, job: &Job) -> bool {
        let Some(map) = self.defs.map().filter(|_| job.make.kind == Makes::Unit) else { return true };
        let need = map.food_of(&job.make.id);
        let [cap, used] = self.food_of(self.units.all[u].owner);
        need == 0 || used + need <= cap
    }

    /// The first starts, if it may, told.
    fn starts(&mut self, u: usize, line: usize) {
        let Some(job) = self.works.jobs.get(&u).map(|j| j[0].clone()).filter(|j| j.due.is_none() && self.fed(u, j)) else { return };
        let was = self.eaten();
        let due = self.timers.clock + job.make.time;
        let before = self.units.all[u].placed().kind_id().clone();
        if let Some(j) = self.works.jobs.get_mut(&u) {
            (j[0].due, j[0].was) = (Some(due), Some(before));
        }
        if job.make.kind == Makes::Into
            && let Some(map) = self.defs.map()
        {
            map.turns(&mut self.units.all[u], &job.make.id);
        }
        self.eaten_since(was, line);
        self.tell_job(0, u, &job, None, line);
    }

    /// What's told of one as it starts, is let go, is done.
    fn tell_job(&mut self, when: usize, u: usize, job: &Job, made: Option<usize>, line: usize) {
        let id = Val::Int(number_of(&job.make.id));
        let (ids, of, more) = match (job.hero, job.make.kind) {
            (Some(h), _) => ([REVIVE[when], -1], h, vec![]),
            (_, Makes::Unit) => (TRAIN[when], u, vec![("GetTrainedUnitType", id), ("GetTrainedUnit", made.map_or(Val::Null, Val::Unit))]),
            (_, Makes::Tech) => (RESEARCH[when], u, vec![("GetResearched", id)]),
            _ => (UPGRADE[when], u, vec![]),
        };
        self.tell_work(ids, of, more, line);
    }

    fn tell_work(&mut self, [any, own]: [i64; 2], u: usize, more: Vec<(&'static str, Val)>, line: usize) {
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(any), "", u);
        e.data.push(("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))));
        e.data.extend(more);
        self.tell_of_unit(any, own, u, e, line);
    }

    /// The last let go, or what's being built; is there one?
    pub(super) fn lets_make_go(&mut self, u: usize, id: i64, line: usize) -> bool {
        let Some(map) = self.defs.map() else { return false };
        let owner = self.units.all[u].owner;
        if !self.works.site(u) && !self.works.jobs.contains_key(&u) {
            return false;
        }
        self.take_up(u, Doing::told(id), line);
        self.tell_order(u, id, At::Nothing, line);
        if let Some(site) = self.works.sites.get(&u).cloned() {
            self.orders.doing.remove(&u);
            self.pay(owner, map.given_back(Some(Makes::Built), site.make.price).map(|n| -n), line);
            self.units.all[u].life = 0.0;
            self.dies(u, line);
            self.tell_work(CONSTRUCT[1], u, vec![], line);
            return true;
        }
        let Some(all) = self.works.jobs.get_mut(&u) else { return true };
        let Some(job) = all.pop() else { return true };
        if all.is_empty() {
            self.works.jobs.remove(&u);
        }
        let back = map.given_back(job.hero.is_none().then_some(job.make.kind), job.make.price).map(|n| -n);
        let was = self.eaten();
        // (A building's what it was, its price given back, then it's
        // told; the rest are told first.)
        if job.make.kind == Makes::Into {
            map.turns(&mut self.units.all[u], job.was.as_deref().unwrap_or(""));
            self.pay(owner, back, line);
        }
        self.eaten_since(was, line);
        self.tell_job(1, u, &job, None, line);
        if job.make.kind != Makes::Into {
            self.pay(owner, back, line);
        }
        self.orders.doing.remove(&u);
        true
    }

    /// A unit's dead: all that's asked of it is given back; what it was to
    /// build too; those that built it are let go. A hero's to be gone.
    pub(super) fn work_over(&mut self, u: usize, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let owner = self.units.all[u].owner;
        let was = self.eaten();
        let jobs = self.works.jobs.remove(&u).unwrap_or_default();
        self.eaten_since(was, line);
        for job in jobs {
            self.pay(owner, map.given_back(job.hero.is_none().then_some(job.make.kind), job.make.price).map(|n| -n), line);
        }
        self.quits(u, line);
        if let Some(site) = self.works.sites.remove(&u) {
            self.let_out(&site, u, line);
        }
        self.works.mends.retain(|_, m| m.to != u);
        if map.is_type(&self.units.all[u], 0) {
            self.works.dead.push((u, self.timers.clock + map.dissipates(&self.units.all[u])));
        }
    }

    /// A hero's alive, or gone for good.
    pub(super) fn lives(&mut self, u: usize) {
        self.works.revivable.remove(&u);
        self.works.dead.retain(|d| d.0 != u);
    }

    /// It goes from what it builds, mends, was to build.
    pub(super) fn quits(&mut self, u: usize, line: usize) {
        if let Some(plan) = self.works.plans.remove(&u) {
            self.pay(self.units.all[u].owner, plan.price.map(|n| -n), line);
        }
        self.works.mends.remove(&u);
        self.works.sites.values_mut().for_each(|s| s.by.retain(|b| *b != u));
    }

    /// Its builders are free: one in it at its corner.
    fn let_out(&mut self, site: &Site, at: usize, line: usize) {
        for b in &site.by {
            if site.how == Builds::Inside {
                self.units.all[*b].at = self.exit(at, None);
            }
            self.orders.doing.remove(b);
            if self.works.eaten.remove(b) {
                self.units.all[*b].gone = true;
                self.lost(*b);
            } else {
                self.arrived(*b, line);
            }
        }
        self.crossed();
    }

    /// Where one comes out: by its left bottom corner, or the side it's to
    /// go to.
    pub(super) fn exit(&self, u: usize, to: Option<[f64; 2]>) -> [f64; 2] {
        let me = &self.units.all[u];
        let half = self.defs.map().map_or([0.0; 2], |m| m.ground_of(me.placed().kind_id()));
        let by = match to {
            None => [16.0 - half[0], -half[1] - 16.0],
            Some(p) => std::array::from_fn(|i| (p[i] - me.at[i]).clamp(-half[i] - 32.0, half[i] + 32.0)),
        };
        [me.at[0] + by[0], me.at[1] + by[1]]
    }

    /// A worker's come where it builds: the building's there, told.
    pub(super) fn raises(&mut self, u: usize, p: [f64; 2], line: usize) {
        let Some(make) = self.works.plans.remove(&u) else { return };
        let Some(map) = self.defs.map() else { return };
        let me = self.units.all[u].clone();
        if !self.fits(map, &make.id, p) {
            self.pay(me.owner, make.price.map(|n| -n), line);
            _ = self.orders.doing.remove(&u);
            return self.arrived(u, line);
        }
        let Some(new) = self.made_for(map, me.owner, number_of(&make.id), p, 270.0) else { return };
        let (how, eats) = map.builds(&me, &make.id);
        let was = self.eaten();
        let alone = how == Builds::Alone;
        self.units.all.push(new);
        let b = self.units.all.len() - 1;
        let id = self.orders.doing.get(&u).map_or(0, |d| d.id);
        self.works.sites.insert(b, Site { by: if alone { vec![] } else { vec![u] }, how, make, done: 0.0, eats, owed: [0.0; 2], paid: [0; 2] });
        self.eaten_since(was, line);
        self.crossed();
        self.tell_work(CONSTRUCT[0], b, vec![], line);
        if !self.there_is(b) {
            return;
        }
        let t = &mut self.units.all[b];
        t.life = t.life.min(t.max[0] * FIRST);
        if !self.there_is(u) || self.current(u) != id {
            return;
        }
        match how {
            Builds::Alone => {
                self.orders.doing.remove(&u);
                self.arrived(u, line);
            }
            Builds::Inside => {
                self.units.all[u].at = self.units.all[b].at;
                if let Some(d) = self.orders.doing.get_mut(&u) {
                    d.stage = Stage::There;
                }
                if eats {
                    let was = self.eaten();
                    self.works.eaten.insert(u);
                    self.eaten_since(was, line);
                }
            }
            Builds::Beside => {
                let lit = self.mends_by(map, u).unwrap_or_default();
                self.take_up(u, Doing { at: At::Unit(b), lit, stage: Stage::There, ..Doing::told(REPAIR) }, line);
                self.joins(u, b);
                self.tell_order(u, REPAIR, At::Unit(b), line);
            }
        }
    }

    fn mends_by(&self, map: &Map, u: usize) -> Option<String> {
        map.has_abilities(&self.units.all[u]).into_iter().find(|a| map.mending(a).is_some())
    }

    fn joins(&mut self, u: usize, b: usize) {
        if let Some(s) = self.works.sites.get_mut(&b)
            && !s.by.contains(&u)
        {
            s.by.push(u);
        }
    }

    /// May it mend that one: what's built, if it's one to help?
    pub(super) fn may_mend(&self, map: &Map, ability: &str, w: usize) -> bool {
        self.works.sites.get(&w).is_none_or(|s| s.how == Builds::Beside && map.mending(ability).is_some_and(|m| m.helps.is_some()))
    }

    /// One that mends has come to what it's to.
    pub(super) fn mends_now(&mut self, u: usize, ability: &str, w: usize, line: usize) {
        if let Some(d) = self.orders.doing.get_mut(&u) {
            d.stage = Stage::There;
        }
        if self.works.site(w) {
            self.joins(u, w);
        } else {
            self.works.mends.insert(u, Mend { to: w, ability: ability.into(), owed: [0.0; 2], paid: [0; 2] });
        }
        self.charges(line);
    }

    /// What a second of mending does and costs: life, gold, lumber.
    fn mend_rate(&self, map: &Map, m: &Mend) -> [f64; 3] {
        let to = &self.units.all[m.to];
        let (Some(how), (price, time)) = (map.mending(&m.ability), map.mended_for(to)) else { return [0.0; 3] };
        let all = (time * how.time).max(THERE);
        [to.max[0] / all, price[0] * how.cost / all, price[1] * how.cost / all]
    }

    /// What of a building's made a second, what those who help cost.
    fn site_rate(&self, map: &Map, s: &Site) -> [f64; 3] {
        let helper = s.by.get(1).and_then(|u| map.mending(&self.mends_by(map, *u)?)?.helps);
        let rate = s.rate(helper.map_or(0.0, |h| h[1]));
        let cost = helper.map_or(0.0, |h| h[0] * (s.by.len() - 1) as f64) * rate / s.make.time.max(THERE);
        [rate, s.make.price[0] as f64 * cost, s.make.price[1] as f64 * cost]
    }

    /// The time's so much further: what's built and mended by then.
    pub(super) fn work(&mut self, by: f64) {
        let Some(map) = self.defs.map().filter(|_| by > 0.0) else { return };
        for (b, s) in self.works.sites.clone() {
            let [rate, gold, lumber] = self.site_rate(map, &s);
            let part = (rate * by).min(s.make.time - s.done).max(0.0);
            if let Some(s) = self.works.sites.get_mut(&b) {
                s.done += part;
                (s.owed[0], s.owed[1]) = (s.owed[0] + gold * by, s.owed[1] + lumber * by);
            }
            let t = &mut self.units.all[b];
            t.life = (t.life + t.max[0] * (1.0 - FIRST) * part / s.make.time.max(THERE)).min(t.max[0]);
        }
        for (u, m) in self.works.mends.clone() {
            let [life, gold, lumber] = self.mend_rate(map, &m);
            let t = &mut self.units.all[m.to];
            t.life = (t.life + life * by).min(t.max[0]);
            if let Some(m) = self.works.mends.get_mut(&u) {
                (m.owed[0], m.owed[1]) = (m.owed[0] + gold * by, m.owed[1] + lumber * by);
            }
        }
    }

    /// When something of it's next: done, paid for, gone.
    pub(super) fn next_work(&self) -> Option<f64> {
        let (now, map) = (self.timers.clock, self.defs.map()?);
        let next = |owed: [f64; 2], paid: [i64; 2], rates: [f64; 2]| (0..2).filter(|i| rates[*i] > 0.0).map(|i| now + (paid[i] as f64 - owed[i]).max(0.0) / rates[i]).fold(f64::INFINITY, f64::min);
        let jobs = self.works.jobs.iter().filter_map(|(u, j)| j[0].due.or_else(|| self.fed(*u, &j[0]).then_some(now)));
        let sites = self.works.sites.values().filter_map(|s| {
            let [rate, gold, lumber] = self.site_rate(map, s);
            (rate > 0.0).then(|| (now + (s.make.time - s.done).max(0.0) / rate).min(next(s.owed, s.paid, [gold, lumber])))
        });
        let mends = self.works.mends.values().map(|m| {
            let [life, gold, lumber] = self.mend_rate(map, m);
            let t = &self.units.all[m.to];
            (now + (t.max[0] - t.life).max(0.0) / life.max(THERE)).min(next(m.owed, m.paid, [gold, lumber]))
        });
        jobs.chain(sites).chain(mends).chain(self.works.dead.iter().map(|d| d.1)).min_by(f64::total_cmp)
    }

    /// What's owed paid, a piece of gold as it's begun.
    fn charges(&mut self, line: usize) {
        let due = |owed: [f64; 2], paid: [i64; 2], rates: [f64; 2]| std::array::from_fn::<i64, 2, _>(|i| if rates[i] > 0.0 { ((owed[i] + 1e-5).floor() as i64 + 1 - paid[i]).max(0) } else { 0 });
        let Some(map) = self.defs.map() else { return };
        for (b, s) in self.works.sites.clone() {
            let [_, gold, lumber] = self.site_rate(map, &s);
            let more = due(s.owed, s.paid, [gold, lumber]);
            if more != [0; 2] {
                if let Some(s) = self.works.sites.get_mut(&b) { s.paid = [s.paid[0] + more[0], s.paid[1] + more[1]] }
                self.pay(self.units.all[b].owner, more, line);
            }
        }
        for (u, m) in self.works.mends.clone() {
            let [_, gold, lumber] = self.mend_rate(map, &m);
            let t = &self.units.all[m.to];
            let more = due(m.owed, m.paid, [gold, lumber]);
            if more != [0; 2] && t.life < t.max[0] {
                let owner = self.units.all[u].owner;
                let has = self.resources_of(owner);
                if more[0] > has[0] || more[1] > has[1] {
                    self.mended_all(u, line);
                    continue;
                }
                if let Some(m) = self.works.mends.get_mut(&u) { m.paid = [m.paid[0] + more[0], m.paid[1] + more[1]] }
                self.pay(owner, more, line);
            }
        }
    }

    fn mended_all(&mut self, u: usize, line: usize) {
        self.works.mends.remove(&u);
        self.orders.doing.remove(&u);
        self.arrived(u, line);
    }

    /// What's due now done.
    pub(super) fn works(&mut self, line: usize) {
        let now = self.timers.clock + THERE;
        self.charges(line);
        let whole: Vec<usize> = self.works.mends.iter().filter(|(_, m)| self.units.all[m.to].life >= self.units.all[m.to].max[0] - 1e-4).map(|(u, _)| *u).collect();
        for u in whole {
            if let Some(m) = self.works.mends.get(&u) {
                let t = &mut self.units.all[m.to];
                t.life = t.max[0];
                self.mended_all(u, line);
            }
        }
        while let Some(i) = self.works.dead.iter().position(|d| d.1 <= now) {
            let (u, _) = self.works.dead.remove(i);
            self.works.revivable.insert(u);
            self.tell_work([REVIVABLE, -1], u, vec![], line);
        }
        let built: Vec<usize> = self.works.sites.iter().filter(|(_, s)| s.done >= s.make.time - THERE).map(|s| *s.0).collect();
        for b in built {
            self.is_built(b, line);
        }
        let due: Vec<usize> = self.works.jobs.iter().filter(|(_, j)| j[0].due.is_none_or(|d| d <= now)).map(|j| *j.0).collect();
        for u in due {
            let Some(job) = self.works.jobs.get(&u).map(|j| j[0].clone()) else { continue };
            if job.due.is_some() { self.is_made(u, job, line) } else { self.starts(u, line) }
        }
    }

    fn is_built(&mut self, b: usize, line: usize) {
        let was = self.eaten();
        let Some(site) = self.works.sites.remove(&b) else { return };
        self.eaten_since(was, line);
        self.spreads(b);
        self.tell_work(CONSTRUCT[2], b, vec![], line);
        if let Some(by) = Some(&site).filter(|s| s.eats).and_then(|s| s.by.first()) {
            self.works.eaten.insert(*by);
        }
        self.let_out(&site, b, line);
        self.looks_at(b, 0.0);
    }

    /// Blight from a building that has it.
    pub(super) fn spreads(&mut self, b: usize) {
        let me = &self.units.all[b];
        if let Some(far) = self.defs.map().and_then(|m| m.spreads(me.placed().kind_id())) {
            let at = me.at;
            self.blights(at, far);
        }
    }

    /// The first asked is done: there, told, the next starts.
    fn is_made(&mut self, u: usize, job: Job, line: usize) {
        let Some(map) = self.defs.map() else { return };
        let was = self.eaten();
        if let Some(all) = self.works.jobs.get_mut(&u) {
            all.remove(0);
            if all.is_empty() {
                self.works.jobs.remove(&u);
            }
        }
        let owner = self.units.all[u].owner;
        let rally = self.orders.rallied(u);
        let to = rally.map(|r| r.unwrap_or_else(|w| self.units.all[w].at));
        let mut out = None;
        match (job.hero, job.make.kind) {
            (Some(h), _) => {
                let at = self.exit(u, to);
                let t = &mut self.units.all[h];
                (t.at, t.life, t.facing) = (at, t.max[0], 270.0);
                t.mana = map.mana_at_first(t);
                self.lives(h);
                out = Some(h);
            }
            (_, Makes::Unit) => {
                if let Some(new) = self.made_for(map, owner, number_of(&job.make.id), self.exit(u, to), 270.0) {
                    self.units.all.push(new);
                    out = Some(self.units.all.len() - 1);
                }
            }
            (_, Makes::Tech) => {
                let id = number_of(&job.make.id);
                let (name, has) = map.tech(owner, id, &self.players.techs);
                let most = map.tech_most(&name, has + 1);
                self.players.techs.insert((owner, name), most);
                self.risen(map, owner);
            }
            _ => {
                map.turned(&mut self.units.all[u]);
                self.spreads(u);
            }
        }
        self.eaten_since(was, line);
        self.crossed();
        self.tell_job(2, u, &job, out, line);
        if let Some(w) = out.filter(|w| self.there_is(*w)) {
            if let Some(to) = rally.map(|r| r.map_or_else(At::Unit, At::Point)) {
                let d = Doing { at: to, lit: "CmdMove".into(), near: if let At::Unit(w) = to { map.follows(&self.units.all[u], &self.units.all[w]) } else { 0.0 }, stage: Stage::Going, ..Doing::told(GOES) };
                self.take_up(w, d, line);
                self.tell_order(w, GOES, to, line);
            } else {
                self.looks_at(w, 0.0);
            }
        }
        self.starts(u, line);
    }
}

/// Is an order one a building takes while it's busy?
pub(super) fn while_busy(id: i64) -> bool {
    matches!(id, super::orders::CANCEL | RALLY | super::orders::SMART)
}
