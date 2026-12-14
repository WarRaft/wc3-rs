//! Units entering and leaving regions, coming in a unit's range, told to
//! their triggers, for the Console view. As 1.26a has it (wc3-run's
//! `tests/maps/code-regions`): a unit come to another cell leaves the
//! regions that had the one and not the other, enters those the other way,
//! the region last given its cells first; the filter is asked there, the
//! trigger run once what runs is done. A region's cells changed under a
//! unit, its death, its removal tell nothing. A unit's range is looked at
//! each 0.125 s since it's registered, to the other's edge.

use super::events::Event;
use super::*;

const ENTER: i64 = 5;
const LEAVE: i64 = 6;
const IN_RANGE: i64 = 61;

/// A game's turn: those that walk are moved in them, the first one after
/// they're told to.
pub(super) const TURN: f64 = 0.03;
const LOOK: f64 = 0.125;

/// What's registered: which of the told's, its filter.
#[derive(Debug, Clone)]
struct Region {
    of: usize,
    region: usize,
    event: i64,
    filter: Option<usize>,
}

#[derive(Debug, Clone)]
struct Range {
    of: usize,
    unit: usize,
    range: f64,
    filter: Option<usize>,
    /// Those in it as it was last looked at.
    inside: Vec<usize>,
    next: f64,
}

#[derive(Debug, Default)]
pub(super) struct Regions {
    regions: Vec<Region>,
    ranges: Vec<Range>,
    /// The units' cells, since a region's event is registered.
    cells: Vec<[i64; 2]>,
}

/// The next of `every` after `now`.
fn after(now: f64, every: f64) -> f64 {
    ((now / every + 1e-6).floor() + 1.0) * every
}

fn told_of(of: usize, event: i64, u: usize, region: Option<usize>) -> Event {
    let mut e = Event::default();
    e.to = Some(of);
    e.data = super::units::of_unit(None, if event == LEAVE { "LeaveRegion" } else { "EnterRegion" }, u);
    e.data.extend([
        ("GetTriggerEventId", Val::Const(event)),
        ("GetTriggerPlayer", Val::Null),
        ("GetTriggeringRegion", region.map_or(Val::Null, Val::Region)),
    ]);
    e
}

impl Run<'_> {
    /// A region's event, a range's registered, by what's given; its
    /// number. None: it's none, or of nothing known.
    pub(super) fn region_heard(&mut self, name: &str, v: &[Option<Val>]) -> Option<i64> {
        let of = self.told.count();
        let filter = if let Some(Some(Val::Code(f))) = v.last() { Some(*f) } else { None };
        match (name, v) {
            ("TriggerRegisterEnterRegion" | "TriggerRegisterLeaveRegion", [_, region, _]) => {
                let event = if name == "TriggerRegisterEnterRegion" { ENTER } else { LEAVE };
                if let Some(Val::Region(region)) = region {
                    if self.regions.regions.is_empty() {
                        self.regions.cells = self.cells_now();
                    }
                    self.regions.regions.push(Region { of, region: *region, event, filter });
                }
                Some(event)
            }
            ("TriggerRegisterUnitInRange", [_, unit, range, _]) => {
                if let (Some(Val::Unit(unit)), Some(range)) = (unit, range.as_ref().and_then(Val::real)) {
                    self.regions.ranges.push(Range { of, unit: *unit, range, filter, inside: Vec::new(), next: self.timers.clock + LOOK });
                }
                Some(IN_RANGE)
            }
            _ => None,
        }
    }

    /// The region one's registered of, for what's made to come.
    pub(super) fn region_of(&self, of: usize) -> Option<Val> {
        self.regions.regions.iter().find(|r| r.of == of).map(|r| Val::Region(r.region))
    }

    fn cells_now(&self) -> Vec<[i64; 2]> {
        self.units.all.iter().map(|u| super::places::cell(u.at[0], u.at[1])).collect()
    }

    /// Is it one the filter lets by? Asked where it is.
    fn let_by(&mut self, filter: Option<usize>, u: usize, line: usize) -> bool {
        let Some(f) = filter else { return true };
        match self.filtered(f, u, line) {
            Some(Val::Bool(is)) => is,
            _ => {
                self.note(line, "its filter isn't known without the game: not told here");
                false
            }
        }
    }

    /// Units may be elsewhere now: what they left, entered is told, in its
    /// turn.
    pub(super) fn crossed(&mut self) {
        if self.regions.regions.is_empty() {
            return;
        }
        let now = self.cells_now();
        for (u, to) in now.into_iter().enumerate() {
            let from = self.regions.cells.get(u).copied();
            match self.regions.cells.get_mut(u) {
                Some(c) => *c = to,
                // (One made since: from nowhere.)
                None => self.regions.cells.push(to),
            }
            if from == Some(to) || !self.there_is(u) {
                continue;
            }
            for (event, has, not) in [(LEAVE, from, Some(to)), (ENTER, Some(to), from)] {
                let Some(has) = has else { continue };
                for region in self.places.regions_at(has, not) {
                    for r in self.regions.regions.clone() {
                        let line = self.told.line_of(r.of);
                        if r.region == region && r.event == event && self.hears_still(r.of) && self.let_by(r.filter, u, line) {
                            self.events.tell_other(told_of(r.of, event, u, Some(region)));
                        }
                    }
                }
            }
        }
    }

    pub(super) fn hears_still(&self, of: usize) -> bool {
        !self.events.gone(self.told.trigger_of(of))
    }

    /// When those that walk are next looked at, and the ranges; none: no
    /// one waits for it.
    pub(super) fn next_look(&self) -> Option<f64> {
        let now = self.timers.clock;
        let turn = (!self.regions.regions.is_empty() && self.walks()).then(|| after(now, TURN));
        let look = self.regions.ranges.iter().filter(|r| self.hears_still(r.of)).map(|r| r.next);
        look.chain(turn).min_by(f64::total_cmp)
    }

    /// Looked at: who came in a range since the last time.
    pub(super) fn look(&mut self, line: usize) {
        self.crossed();
        let Some(map) = self.defs.map() else { return };
        let now = self.timers.clock;
        // (The last registered first.)
        for i in (0..self.regions.ranges.len()).rev() {
            let r = self.regions.ranges[i].clone();
            if r.next > now + 1e-7 || !self.hears_still(r.of) {
                continue;
            }
            let mut inside = Vec::new();
            if self.there_is(r.unit) {
                let to = self.units.all[r.unit].at;
                let near = |u: &usize| {
                    let w = &self.units.all[*u];
                    *u != r.unit && self.there_is(*u) && (w.at[0] - to[0]).hypot(w.at[1] - to[1]) - map.collision(w) <= r.range
                };
                inside = (0..self.units.all.len()).filter(near).collect();
            }
            for u in inside.iter().copied().filter(|u| !r.inside.contains(u)) {
                // (The filter's told already, a region's isn't.)
                let e = told_of(r.of, IN_RANGE, u, None);
                self.events.tell_now(Some(e.clone()));
                if self.let_by(r.filter, u, self.told.line_of(r.of)) {
                    self.events.tell_other(e);
                }
                self.events.tell_now(None);
            }
            let r = &mut self.regions.ranges[i];
            r.inside = inside;
            r.next += LOOK;
        }
        self.turns(line);
    }
}
