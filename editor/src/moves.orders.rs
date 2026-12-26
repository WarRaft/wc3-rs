//! The orders the code gives units, or the player, for the Console view:
//! taken or not, told, done as the view's time goes on. As 1.26a has them
//! (wc3-run's `tests/maps/code-orders`): one taken is told where it's
//! given, the unit's own by then; one with nothing to go for is done as
//! it's told (`GetUnitCurrentOrder` is 0 after), another lasts till it
//! comes to what it's for; what an ability is ordered with (nothing, a
//! point, a unit) no table says: measured (`ability-orders.txt`, of
//! `tests/maps/code-abilities`). Units go at their speed at once ([`super::ways`]);
//! what an ability does: `super::casts`, `super::powers`.

use super::events::Event;
use super::meets::Goes;
use super::spells::{FACED, FINISH, How};
use super::*;
use crate::console::Map;

/// The game's own.
const STOP: i64 = 851972;
pub(super) const CANCEL: i64 = 851976;
pub(super) const RALLY: i64 = 851980;
pub(super) const SMART: i64 = 851971;
pub(super) const ATTACK: i64 = 851983;
pub(super) const MOVE: i64 = 851986;
pub(super) const PATROL: i64 = 851990;
/// What a paused one's at.
pub(super) const PAUSED: i64 = 851973;
/// What a patrol between two points goes on as.
pub(super) const PATROLLING: i64 = 851991;
const GROUND: i64 = 851984;
const REVIVE: i64 = 852039;
const HOLD: i64 = 851993;
const UNDEFEND: i64 = 852056;

/// The events: ordered with nothing, a point, a target; a player's units',
/// a unit's own.
const TOLD: [(i64, i64); 3] = [(38, 75), (39, 76), (40, 77)];

/// How soon a pause let go, a cooldown reset are so.
pub(super) const WAKES: f64 = 0.01;

/// A unit's death.
pub(super) const DEATH: i64 = 20;
pub(super) const OWN_DEATH: i64 = 53;

/// How near a unit comes to a building, and to an item to take it.
pub(super) const NEAR: f64 = 100.0;

/// The natives that give orders: to a unit (a group, `Group...`), by
/// name or number (`...ById`).
const GIVE: [&str; 5] = ["ImmediateOrder", "PointOrder", "TargetOrder", "BuildOrder", "TrainOrder"];

/// What an event says of its order, what it is of another event.
const SAID: [(&str, Val); 13] = [
    ("GetManipulatedItem", Val::Null),
    ("GetIssuedOrderId", Val::Int(0)),
    ("GetOrderPointX", Val::Real(0.0)),
    ("GetOrderPointY", Val::Real(0.0)),
    ("GetOrderTarget", Val::Null),
    ("GetOrderTargetUnit", Val::Null),
    ("GetOrderTargetItem", Val::Null),
    ("GetOrderTargetDestructable", Val::Null),
    ("GetSpellAbilityId", Val::Int(0)),
    ("GetSpellTargetX", Val::Real(0.0)),
    ("GetSpellTargetY", Val::Real(0.0)),
    ("GetSpellTargetItem", Val::Null),
    ("GetSpellTargetDestructable", Val::Null),
];

/// What an order's given with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum At {
    Nothing,
    Point([f64; 2]),
    Unit(usize),
    Item(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Going,
    /// Turning to it, till then.
    Turning(f64),
    /// There, at what takes no end here (a fight, work, following).
    There,
    /// Casting till then; after it, its arms let down till then.
    Casting(f64),
    Ending(f64),
}

/// What a unit's at.
#[derive(Debug, Clone)]
pub(super) struct Doing {
    pub(super) id: i64,
    pub(super) at: At,
    /// The card's button lit: a command's, an ability's.
    pub(super) lit: String,
    /// The ability cast, the building to be built.
    pub(super) of: Option<String>,
    /// The item used, or put down.
    pub(super) item: Option<usize>,
    /// That's used: told so as its spell ends.
    pub(super) used: bool,
    /// How near it goes.
    pub(super) near: f64,
    /// Where a patrol turns back to.
    pub(super) back: Option<[f64; 2]>,
    pub(super) stage: Stage,
    /// Which of all given it is.
    pub(super) n: usize,
    /// A spell's begun, its end not told; what it was for is let go.
    pub(super) open: bool,
    pub(super) let_go: bool,
    /// When it starts off.
    pub(super) from: f64,
}

impl Doing {
    /// One only told of: done as it is.
    pub(super) fn told(id: i64) -> Doing {
        Doing { id, at: At::Nothing, lit: String::new(), of: None, item: None, used: false, near: 0.0, back: None, stage: Stage::There, n: 0, open: false, let_go: false, from: 0.0 }
    }
}

#[derive(Debug, Default)]
pub(super) struct Orders {
    pub(super) doing: HashMap<usize, Doing>,
    /// Those told to hold their position.
    pub(super) held: HashSet<usize>,
    /// What a paused one goes on with: what it was at, or is told to stop.
    pub(super) paused: HashMap<usize, Option<(i64, At)>>,
    /// The same of those stunned, asleep: what they're ordered then too.
    pub(super) stuns: HashMap<usize, Option<(i64, At)>>,
    /// Those let go: ordered it again then.
    pub(super) wakes: Vec<(usize, f64, Option<(i64, At)>)>,
    /// Spells stopped as they began: told finished then.
    pub(super) late: Vec<(usize, f64, String)>,
    pub(super) given: usize,
    /// Where buildings' units go: a place, a unit.
    rallies: HashMap<usize, Result<[f64; 2], usize>>,
    /// When an ability's ready again.
    cooling: HashMap<(usize, String), f64>,
    /// The player's, not the code's.
    pub(super) by_hand: bool,
}

impl Orders {
    pub(super) fn rallied(&self, u: usize) -> Option<Result<[f64; 2], usize>> {
        self.rallies.get(&u).copied()
    }
}

/// The orders by number and name.
fn names() -> &'static [(i64, &'static str)] {
    static ALL: std::sync::LazyLock<Vec<(i64, &str)>> = std::sync::LazyLock::new(|| include_str!("orders.txt").lines().filter_map(|l| l.split_once(' ')).filter_map(|(n, name)| Some((n.parse().ok()?, name))).collect());
    &ALL
}

pub(crate) fn number(name: &str) -> i64 {
    names().iter().find(|o| o.1.eq_ignore_ascii_case(name)).map_or(0, |o| o.0)
}

fn name_of(id: i64) -> &'static str {
    names().iter().find(|o| o.0 == id).map_or("", |o| o.1)
}

/// What an ability is ordered with, by the code it works by: `I` nothing,
/// `P` a point (a unit's its place), `T` a unit; done at once (`!`); then
/// how it's cast
/// ([`super::spells`]). None: not measured.
pub(crate) fn measured(code: &str) -> Option<&'static str> {
    static ALL: std::sync::LazyLock<HashMap<&str, &str>> = std::sync::LazyLock::new(|| include_str!("ability-orders.txt").lines().filter(|l| !l.starts_with("//")).filter_map(|l| l.split_once(' ')).collect());
    ALL.get(code).copied().or_else(|| of_item(code))
}

/// The same of an item's ability, as the item's used: `self` after, if
/// `GetSpellTargetUnit` is the one that uses it.
pub(crate) fn of_item(code: &str) -> Option<&'static str> {
    static ALL: std::sync::LazyLock<HashMap<&str, &str>> = std::sync::LazyLock::new(|| include_str!("item-orders.txt").lines().filter(|l| !l.starts_with("//")).filter_map(|l| l.split_once(' ')).collect());
    ALL.get(code).copied()
}

/// What an order is to a unit's ability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Way {
    Cast,
    /// Turned on, or off; cast by itself, or not.
    On,
    Off,
}

impl Run<'_> {
    /// The map with its units and techs as they are now.
    pub(super) fn now(&self) -> Option<Map> {
        Some(self.defs.map()?.with(self.units_after()?, &self.players.techs))
    }

    /// A native of these; None: it's none.
    pub(super) fn order(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        // (A new one each time.)
        if let "GetOrderPointLoc" | "GetSpellTargetLoc" = name {
            let Some(e) = self.events.now() else { return Some(self.events.playing.then_some(Val::Null)) };
            let of = if name == "GetOrderPointLoc" { ["GetOrderPointX", "GetOrderPointY"] } else { ["GetSpellTargetX", "GetSpellTargetY"] };
            let at = of.map(|n| e.data.iter().find(|d| d.0 == n).and_then(|d| d.1.real()));
            return Some(match at {
                [None, None] => (!e.made).then_some(Val::Null),
                at => Some(self.location(at)),
            });
        }
        if let Some((_, none)) = SAID.iter().find(|s| s.0 == name) {
            return Some(match self.events.now() {
                Some(e) => e.data.iter().find(|d| d.0 == name).map(|d| d.1.clone()).or_else(|| (!e.made).then(|| none.clone())),
                None => self.events.playing.then(|| none.clone()),
            });
        }
        match (name, &first) {
            ("OrderId", Some(Val::Text(t))) => return Some(Some(Val::Int(number(t)))),
            ("OrderId2String", Some(Val::Int(i))) => return Some(Some(Val::Text(name_of(*i).into()))),
            ("OrderId" | "OrderId2String", _) => return Some(None),
            ("GetUnitCurrentOrder", Some(Val::Unit(u))) => return Some(Some(Val::Int(self.current(*u)))),
            ("GetUnitCurrentOrder", Some(Val::Null)) => return Some(Some(Val::Int(0))),
            ("IsUnitPaused", Some(Val::Unit(u))) => return Some(Some(Val::Bool(self.orders.paused.contains_key(u)))),
            ("PauseUnit", Some(Val::Unit(u))) => {
                let u = *u;
                match v.get(1) {
                    // (Told as an order to a point, 0,0.)
                    Some(Some(Val::Bool(true))) if self.there_is(u) && !self.orders.paused.contains_key(&u) => {
                        let was = self.orders.stuns.get(&u).copied().unwrap_or_else(|| self.orders.doing.get(&u).map(|d| (d.id, d.at)));
                        self.take_up(u, Doing::told(PAUSED), line);
                        self.orders.paused.insert(u, was);
                        self.tell_order(u, PAUSED, At::Point([0.0; 2]), line);
                    }
                    Some(Some(Val::Bool(false))) => {
                        if let Some(was) = self.orders.paused.remove(&u)
                            && !self.orders.stuns.contains_key(&u)
                        {
                            self.orders.wakes.push((u, self.timers.clock + WAKES, was));
                        }
                    }
                    _ => {}
                }
                return Some(None);
            }
            ("UnitResetCooldown", Some(Val::Unit(u))) => {
                // (Not for what's ordered at once after it.)
                let soon = self.timers.clock + WAKES;
                self.orders.cooling.iter_mut().filter(|c| c.0.0 == *u).for_each(|c| *c.1 = c.1.min(soon));
                self.items_ready(*u, soon);
                return Some(None);
            }
            _ => {}
        }
        let (of, group) = name.strip_prefix("Issue").map(|n| (n, false)).or(name.strip_prefix("Group").map(|n| (n, true)))?;
        let (of, by_number) = of.strip_suffix("ById").map_or((of.to_string(), false), |of| (of.to_string(), true));
        if !GIVE.contains(&of.as_str()) {
            if !name.ends_with("Order") && !name.ends_with("ById") {
                return None;
            }
            self.note(line, &format!("{name} isn't followed here: the units stay as they were"));
            return Some(None);
        }
        let mut all = match first {
            Some(Val::Unit(u)) => vec![u],
            Some(Val::Null) => return Some(Some(Val::Bool(false))),
            Some(Val::Group(g)) if group && self.group_of(g).is_some() => self.group_of(g)?,
            _ => {
                self.note(line, "who's ordered isn't known without the game: no one here");
                return Some(None);
            }
        };
        let id = match v.get(1) {
            Some(Some(Val::Int(i))) if by_number => *i,
            // (A unit's name too: what's trained, built.)
            Some(Some(Val::Text(t))) => Some(number(t)).filter(|n| *n != 0).or_else(|| self.defs.map()?.unit_called(t)).unwrap_or(0),
            _ => {
                self.note(line, "which order isn't known without the game: not given here");
                return Some(None);
            }
        };
        let at = match (of.as_str(), v.get(2)) {
            ("ImmediateOrder" | "TrainOrder", _) => At::Nothing,
            ("PointOrder" | "BuildOrder", _) => match (real(2), real(3)) {
                (Some(x), Some(y)) => At::Point([x, y]),
                _ => {
                    self.note(line, "where to isn't known without the game: not ordered here");
                    return Some(None);
                }
            },
            ("TargetOrder", Some(Some(Val::Unit(u)))) => At::Unit(*u),
            ("TargetOrder", Some(Some(Val::Item(i)))) => At::Item(*i),
            ("TargetOrder", Some(Some(Val::Null))) => return Some(Some(Val::Bool(false))),
            _ => {
                self.note(line, "what it's ordered to isn't known without the game: not ordered here");
                return Some(None);
            }
        };
        if group {
            // (The game tells no more of it.)
            all.truncate(super::groups::MOST);
        }
        let (mut any, given) = (false, self.orders.given);
        for u in &all {
            any |= self.give(*u, id, at, line);
        }
        if group {
            self.forms(&all, given);
        }
        // (The game's own answer, though it's done.)
        Some(Some(Val::Bool(any && !(id == SMART && matches!(at, At::Point(_))))))
    }

    /// The order a unit's at; 0: none.
    pub(super) fn current(&self, u: usize) -> i64 {
        self.orders.doing.get(&u).map_or(0, |d| d.id)
    }

    /// An order given; is it taken?
    pub(super) fn give(&mut self, u: usize, id: i64, at: At, line: usize) -> bool {
        let Some(map) = self.now() else { return false };
        if !self.there_is(u) {
            return false;
        }
        if self.orders.paused.contains_key(&u) {
            let stops = id == STOP && at == At::Nothing;
            if stops {
                self.orders.paused.insert(u, Some((STOP, at)));
            }
            return stops;
        }
        // (Done as it comes to: the last of them.)
        if let Some(then) = self.orders.stuns.get_mut(&u) {
            *then = Some((id, at));
            return true;
        }
        // (Let go just now: it's told, and done, in a moment.)
        if let Some(w) = self.orders.wakes.iter_mut().find(|w| w.0 == u && w.1 > self.timers.clock) {
            w.2 = Some((id, at));
            return true;
        }
        if self.works.inside(u) || self.works.site(u) && id != CANCEL || self.works.busy(u) && !super::making::while_busy(id) {
            return false;
        }
        if self.locked(&map, u) {
            return id == STOP && at == At::Nothing;
        }
        let name = name_of(id);
        let me = self.units.all[u].clone();
        let goes = map.goes(&me);
        let seen = match at {
            At::Unit(w) if self.units.all.get(w).is_none_or(|t| t.gone) => return false,
            At::Unit(w) => self.there_is(w),
            At::Item(i) => !self.item(i).gone && !self.item(i).spent && self.item(i).by.is_none() && (id != SMART || self.may_take(&map, u, i)),
            At::Point(_) | At::Nothing => true,
        };
        let go = |lit: &str, near: f64| Some(Doing { at, lit: lit.into(), near, stage: Stage::Going, ..Doing::told(id) });
        // What it's at then (None: what it was at, over).
        let then = match (id, at) {
            (STOP, At::Nothing) => None,
            (HOLD, At::Nothing) if goes => None,
            (MOVE | ATTACK | PATROL, At::Nothing) if goes && (id != ATTACK || map.fights(&me)) => None,
            (MOVE | ATTACK | PATROL | SMART, _) if at != At::Nothing && goes && seen => {
                if id == ATTACK && !map.fights(&me) {
                    return false;
                }
                if let (ATTACK, At::Unit(w)) = (id, at)
                    && w != u
                {
                    let to = &self.units.all[w];
                    // (To one that can't be: to where it is.)
                    if map.safe(to) {
                        return self.give(u, id, At::Point(to.at), line);
                    }
                    if map.weapon(&me, to).is_none() {
                        return false;
                    }
                }
                let lit = match id {
                    MOVE => "CmdMove".into(),
                    ATTACK => "CmdAttack".into(),
                    PATROL => "CmdPatrol".into(),
                    _ => match at {
                        At::Unit(w) => self.right_clicked(&map, u, w),
                        _ => "CmdMove".into(),
                    },
                };
                let range = if id == ATTACK || lit == "CmdAttack" { map.range(&me) } else { 0.0 };
                match at {
                    // (To itself: to where it is.)
                    At::Unit(w) if w == u => return self.give(u, id, At::Point(me.at), line),
                    At::Unit(w) if range == 0.0 => go(&lit, map.follows(&me, &self.units.all[w])),
                    At::Unit(_) => go(&lit, NEAR + range),
                    At::Item(_) => go(&lit, if id == SMART { map.near("PickupItemRange") } else { NEAR }),
                    _ => go(&lit, 0.0).map(|d| Doing { back: (id == PATROL).then_some(me.at), ..d }),
                }
            }
            (GROUND, At::Point(_)) if map.bursts(&me, 1) => go("CmdAttackGround", 0.0),
            (RALLY | SMART, At::Point(_) | At::Unit(_)) if map.rallies(&me) && seen => {
                match at {
                    At::Unit(w) if w == u => _ = self.orders.rallies.remove(&u),
                    At::Unit(w) => _ = self.orders.rallies.insert(u, Err(w)),
                    At::Point(p) => _ = self.orders.rallies.insert(u, Ok(p)),
                    _ => {}
                }
                None
            }
            (CANCEL, At::Nothing) => return self.lets_make_go(u, id, line),
            (REVIVE, At::Unit(w)) if map.altar(&me) => return self.revive(u, id, w, line),
            _ if name.is_empty() && at == At::Nothing && self.sold_at(u, id) => return self.buys(me.owner, u, id, line).is_ok(),
            _ if name.is_empty() => return self.make(u, id, at, line),
            _ => return self.cast(&map, u, id, name, at, seen, line),
        };
        self.orders.held.remove(&u);
        if id == HOLD {
            self.orders.held.insert(u);
        }
        let place = matches!(at, At::Point(_)) && id == PATROL;
        // (While it's told of it's at it, whatever it is.)
        let lasts = then.is_some();
        let d = then.unwrap_or_else(|| Doing::told(id));
        self.take_up(u, d, line);
        if lasts {
            self.steps_out(&map, u);
        }
        self.tell_order(u, id, at, line);
        if self.current(u) == id {
            let lit = self.orders.doing.get(&u).map_or("", |d| d.lit.as_str());
            match at {
                At::Unit(w) if lit == "CmdAttack" && map.weapon(&me, &self.units.all[w]).is_some() => self.set_on(u, at),
                At::Point(_) if id == GROUND => self.set_on(u, at),
                _ => {}
            }
            // (Told to stop, it looks round at once.)
            if matches!(id, STOP | HOLD) {
                self.looks_at(u, 0.02);
            }
        }
        // (Another given as it was told: that one's, but no hold.)
        if self.current(u) != id && lasts {
            self.orders.held.remove(&u);
        }
        match self.orders.doing.get_mut(&u).filter(|d| d.id == id) {
            Some(_) if !lasts => _ = self.orders.doing.remove(&u),
            Some(d) if place => d.id = PATROLLING,
            _ => {}
        }
        true
    }

    /// The button lit by a right click on a unit.
    fn right_clicked(&self, map: &Map, u: usize, w: usize) -> String {
        let [a, b] = [u, w].map(|u| &self.units.all[u]);
        if let Some(harvests) = map.harvests(a, b) {
            return harvests;
        }
        if !self.friends(a.owner, b.owner) && b.owner < 13 && map.fights(a) {
            return "CmdAttack".into();
        }
        if map.built(b) { "CmdMove" } else { "CmdPatrol" }.into()
    }

    /// An ability's order.
    #[allow(clippy::too_many_arguments)]
    fn cast(&mut self, map: &Map, u: usize, id: i64, name: &str, at: At, seen: bool, line: usize) -> bool {
        let me = self.units.all[u].clone();
        if at == At::Nothing && map.builds_by(&me, name) {
            // (It stays so, for others selected too, till Cancel.)
            self.note(line, "the game opens the building menu by it, whoever's selected then: not here");
            self.orders.held.remove(&u);
            self.take_up(u, Doing::told(id), line);
            self.tell_order(u, id, at, line);
            if self.current(u) == id {
                self.orders.doing.remove(&u);
            }
            return true;
        }
        let Some((ability, way)) = map.ordered(&me, name) else { return false };
        if map.muted(&me) {
            return false;
        }
        if let Some(took) = self.militia(map, u, id, name, &ability, line) {
            return took;
        }
        let on = map.is_on(&me, &ability);
        let toggles = map.toggles(&ability);
        if at != At::Nothing && (way != Way::Cast || toggles) {
            return false;
        }
        if way != Way::Cast || toggles {
            // Turned on or off: what it was at is over, but it holds its
            // position still.
            if (way != Way::Off) == on || way == Way::Cast && !self.can(map, u, &ability) {
                return false;
            }
            self.cut(u, line);
            self.orders.doing.remove(&u);
            // (One whose spell is told of: its mana's spent then.)
            // (An arrow's is each attack's.)
            let arrow = super::casts::ARROWS.contains(&map.code_of(&ability));
            let spell = way == Way::Cast && !arrow && !How::of(map, &ability).quiet;
            if way == Way::Cast && !spell && !arrow {
                self.spend(map, u, &ability);
            }
            map.turn(&mut self.units.all[u], &ability, way != Way::Off);
            if way == Way::On {
                self.auto_set(u);
            }
            if map.code_of(&ability) == "AEim" {
                self.burns(u, way != Way::Off);
            }
            if !self.orders.by_hand {
                self.take_up(u, Doing::told(id), line);
            }
            self.tell_order(u, id, at, line);
            if spell && matches!(self.current(u), c if c == id || c == 0) {
                self.take_up(u, Doing { of: Some(ability.clone()), ..Doing::told(id) }, line);
                self.cast_now(map, u, line);
            }
            // (Back to its own shape.)
            if way == Way::Off {
                self.shapes_back(map, u, &ability);
            }
            if self.current(u) == id && !self.orders.doing.get(&u).is_some_and(|d| d.open) {
                self.orders.doing.remove(&u);
            }
            return true;
        }
        let Some(with) = map.takes(&ability) else {
            self.note(line, &format!("what {name} is ordered with isn't known here: not ordered"));
            return false;
        };
        // (One for a place: where the unit is.)
        let at = match at {
            At::Unit(w) if with == "P" => At::Point(self.units.all[w].at),
            at => at,
        };
        // (The same again before its effect: taken, it goes on.)
        if self.orders.doing.get(&u).is_some_and(|d| d.id == id && d.at == at && matches!(d.stage, Stage::Casting(_))) {
            return true;
        }
        let aimed = !with.contains('I');
        let fits = match at {
            At::Nothing => true,
            At::Point(_) => with.contains('P'),
            At::Unit(w) => (seen || map.takes_dead(&ability)) && (with.contains('T') && self.may(map, &ability, u, w) || with.contains('P')),
            At::Item(_) => false,
        };
        if !fits || !self.can(map, u, &ability) {
            return false;
        }
        self.orders.held.remove(&u);
        let d = Doing { of: Some(ability.clone()), lit: ability.clone(), near: self.cast_near(map, u, &ability, at), at, stage: Stage::Going, ..Doing::told(id) };
        let n = self.take_up(u, d, line);
        if at != At::Nothing {
            self.steps_out(map, u);
        }
        self.tell_order(u, id, at, line);
        if !self.at_same(u, n) {
            return true;
        }
        if aimed && at == At::Nothing {
            // (Taken with nothing, it does nothing.)
            self.orders.doing.remove(&u);
            return true;
        }
        // (There, faced already: cast where it's ordered.)
        if at == At::Nothing || self.orders.doing.get(&u).is_some_and(|d| self.way_left(u, d) <= 0.0 && self.turn_left(u, d).abs() < FACED) {
            self.cast_now(map, u, line);
        }
        true
    }

    /// How near it casts: one that mends from edge to edge.
    fn cast_near(&self, map: &Map, u: usize, ability: &str, at: At) -> f64 {
        let bodies = match at {
            At::Unit(w) if map.mending(ability).is_some() || map.code_of(ability) == "Ahea" => [u, w].iter().map(|u| map.collision(&self.units.all[*u])).sum(),
            _ => 0.0,
        };
        map.cast_range(ability) + bodies
    }

    /// May an ability be cast on a unit?
    pub(super) fn may(&self, map: &Map, ability: &str, u: usize, w: usize) -> bool {
        let [a, b] = [u, w].map(|u| &self.units.all[u]);
        // (Gold's dug at a mine whatever it may be used on; what's whole
        // isn't mended.)
        if map.harvests(a, b).as_deref() == Some(ability) {
            return true;
        }
        if matches!(map.code_of(ability), "Arep" | "Aren" | "Arst") && (b.life >= b.max[0] && !self.works.site(w) || !self.may_mend(map, ability, w)) {
            return false;
        }
        // (Only what's summoned is taken by it.)
        if map.code_of(ability) == "Acmg" && !map.is_type(b, 10) || map.code_of(ability) == "ANsl" {
            return false;
        }
        map.may_target(ability, b, u == w, a.owner == b.owner, self.friends(a.owner, b.owner))
    }

    /// Has it the mana, what the ability needs, is it ready?
    pub(super) fn can(&self, map: &Map, u: usize, ability: &str) -> bool {
        let me = &self.units.all[u];
        let ready = self.orders.cooling.get(&(u, ability.to_string())).is_none_or(|t| *t <= self.timers.clock);
        ready && me.mana >= map.at_level(me, ability, "cost") && (me.owner != i64::from(map.viewer) || map.allows(ability))
    }

    pub(super) fn spend(&mut self, map: &Map, u: usize, ability: &str) {
        let me = &mut self.units.all[u];
        me.mana = (me.mana - map.at_level(me, ability, "cost")).max(0.0);
        let cools = map.at_level(me, ability, "cool");
        if cools > 0.0 {
            self.orders.cooling.insert((u, ability.into()), self.timers.clock + cools);
        }
    }

    /// An order's triggers run, where it's given.
    pub(super) fn tell_order(&mut self, u: usize, id: i64, at: At, line: usize) {
        let which = match at {
            At::Nothing => 0,
            At::Point(_) => 1,
            _ => 2,
        };
        let mut data = vec![("GetIssuedOrderId", Val::Int(id))];
        match at {
            At::Nothing => {}
            At::Point([x, y]) => data.extend([("GetOrderPointX", Val::Real(x)), ("GetOrderPointY", Val::Real(y))]),
            At::Unit(w) => data.extend([("GetOrderTarget", Val::Unit(w)), ("GetOrderTargetUnit", Val::Unit(w))]),
            At::Item(i) => data.extend([("GetOrderTarget", Val::Item(i)), ("GetOrderTargetItem", Val::Item(i))]),
        }
        let owner = self.owner(u).unwrap_or(0);
        data.push(("GetTriggerPlayer", Val::Player(owner)));
        data.push(("GetOrderedUnit", Val::Unit(u)));
        data.extend(super::units::of_unit(None, "", u));
        let mut e = Event::default();
        e.data = data;
        let (any, own) = TOLD[which];
        self.tell_of_unit(any, own, u, e, line);
    }

    /// A unit's dead: what it was at is over; a footman's shield is put
    /// down, told.
    pub(super) fn fell(&mut self, u: usize, by: Option<usize>, line: usize) {
        self.cut(u, line);
        self.lets_be(u);
        self.orders.doing.remove(&u);
        self.orders.held.remove(&u);
        self.work_over(u, line);
        self.burns(u, false);
        self.rises(u, line);
        self.casts_over(u);
        self.orders.stuns.remove(&u);
        self.no_more(u);
        if self.defs.map().is_some_and(|m| m.defends(&self.units.all[u])) {
            self.tell_order(u, UNDEFEND, At::Nothing, line);
        }
        self.tell_death(u, by, line);
    }

    /// What it was at is over: its spell's end told, if one's cast.
    pub(super) fn idle(&mut self, u: usize, line: usize) {
        self.cut(u, line);
        self.lets_be(u);
        self.orders.doing.remove(&u);
        self.orders.held.remove(&u);
    }

    /// Put elsewhere by the code: it stops, told.
    pub(super) fn put_at(&mut self, u: usize, line: usize) {
        self.idle(u, line);
        if self.there_is(u) {
            self.take_up(u, Doing::told(STOP), line);
            self.tell_order(u, STOP, At::Nothing, line);
            if self.current(u) == STOP {
                self.orders.doing.remove(&u);
            }
        }
    }

    /// When something a unit's at comes next: whose, when.
    pub(super) fn next_done(&self) -> Option<(usize, f64)> {
        let now = self.timers.clock;
        let map = self.defs.map()?;
        let going = self.orders.doing.iter().filter(|(u, _)| !self.attacks(**u) && !map.stunned(&self.units.all[**u])).filter_map(|(u, d)| {
            Some((*u, match d.stage {
                Stage::There => return None,
                Stage::Turning(t) | Stage::Casting(t) | Stage::Ending(t) => t,
                Stage::Going => {
                    let speed = self.pace(map, *u);
                    let left = self.way_left(*u, d);
                    if left <= 0.0 { if d.of.is_none() && d.item.is_some() { now.max(d.from) } else { now } } else if speed > 0.0 { now.max(d.from) + left / speed } else { return None }
                }
            }))
        });
        let late = self.orders.late.iter().map(|(u, t, _)| (*u, *t));
        going.chain(late).chain(self.orders.wakes.iter().map(|w| (w.0, w.1))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
    }

    pub(super) fn goal(&self, u: usize, d: &Doing) -> [f64; 2] {
        match d.at {
            At::Point(p) => self.slot(u).filter(|s| s.n == d.n).map_or_else(|| self.on_map(p), |s| s.at),
            At::Unit(w) => self.units.all[w].at,
            At::Item(i) => self.item(i).at,
            At::Nothing => self.units.all[u].at,
        }
    }

    /// Does anyone go anywhere?
    pub(super) fn walks(&self) -> bool {
        self.anyone_seeks() || self.orders.doing.values().any(|d| matches!(d.stage, Stage::Going) || matches!(d.stage, Stage::There) && matches!(d.at, At::Unit(_)))
    }

    /// How far it has to go.
    pub(super) fn way_left(&self, u: usize, d: &Doing) -> f64 {
        self.way_of(u, d).0
    }

    /// The time's `to` now: those on their way are further.
    pub(super) fn go_to(&mut self, to: f64) {
        // (What's seen is looked at on the way.)
        while let Some(at) = self.next_sight().filter(|at| *at <= to + 1e-7) {
            self.moves_on(at.max(self.timers.clock));
            self.looks_again();
        }
        self.moves_on(to.max(self.timers.clock));
    }

    fn moves_on(&mut self, to: f64) {
        let (was, then) = (self.timers.clock, to);
        let by = to - was;
        self.work(by);
        self.heal(to);
        let Some(map) = self.defs.map().filter(|_| by > 0.0) else { return };
        if !(self.orders.doing.is_empty() && !self.anyone_seeks()) {
            self.all_go(map, was, then);
        }
        self.bodies_turn(map, by);
    }

    fn all_go(&mut self, map: &Map, was: f64, then: f64) {
        let going: Vec<(usize, Doing)> = self.orders.doing.iter().filter(|(u, _)| !self.attacks(**u)).filter(|(_, d)| matches!(d.stage, Stage::Going) || matches!(d.stage, Stage::There) && matches!(d.at, At::Unit(_))).map(|(u, d)| (*u, d.clone())).collect();
        // (Those after one they attack too.)
        let speed = |u: usize| self.pace(map, u);
        let mut all: Vec<Goes> = self.chased(map).into_iter().map(|(u, goal, near, from, to)| Goes { u, goal, near, to, from, speed: speed(u) }).collect();
        all.extend(going.iter().map(|(u, d)| Goes { u: *u, goal: self.goal(*u, d), near: d.near, to: if let At::Unit(w) = d.at { Some(w) } else { None }, from: d.from, speed: speed(*u) }));
        self.go_all(map, all, was, then);
    }

    /// What a unit's at has come to its next.
    pub(super) fn done(&mut self, u: usize, line: usize) {
        let now = self.timers.clock;
        if let Some(i) = self.orders.wakes.iter().position(|w| w.0 == u && w.1 <= now + 1e-7) {
            let (_, _, was) = self.orders.wakes.remove(i);
            if self.orders.doing.get(&u).is_some_and(|d| d.id == PAUSED) && !self.orders.paused.contains_key(&u) {
                self.orders.doing.remove(&u);
                if let Some((id, at)) = was {
                    self.give(u, if id == PATROLLING { PATROL } else { id }, at, line);
                }
                self.looks_at(u, 0.0);
            }
            return;
        }
        if let Some(i) = self.orders.late.iter().position(|l| l.0 == u && l.1 <= now + 1e-7) {
            let (_, _, ability) = self.orders.late.remove(i);
            self.tell_spell(FINISH, u, &ability, At::Nothing, line);
            return;
        }
        let Some(d) = self.orders.doing.get(&u).cloned() else { return };
        let Some(map) = self.now() else { return };
        // (It had to go another way: it isn't there yet.)
        if d.stage == Stage::Going && self.way_of(u, &d).0 > 1e-3 {
            return;
        }
        // (There's no way to what it's for: it's let go.)
        if d.stage == Stage::Going && d.near > 0.0 && !self.way_of(u, &d).1 {
            self.orders.doing.remove(&u);
            return self.arrived(u, line);
        }
        let stage = match (d.stage, &d.of) {
            (Stage::Going, Some(of)) if map.code_of(of) == "Amil" => return self.called(&map, u, of, line),
            (Stage::Going, Some(of)) if map.is_ability(of) => {
                let turn = self.turn_left(u, &d);
                if turn.abs() < FACED {
                    return self.cast_now(&map, u, line);
                }
                let me = &mut self.units.all[u];
                me.facing = (me.facing + turn).rem_euclid(360.0);
                Some(Stage::Turning(now + map.turning(me, turn.abs())))
            }
            (Stage::Turning(_), _) => return self.cast_now(&map, u, line),
            (Stage::Going, Some(_)) => {
                let At::Point(p) = d.at else { return };
                return self.raises(u, p, line);
            }
            (Stage::Casting(_), _) => return self.effect(&map, u, line),
            (Stage::Ending(_), _) => return self.finish(&map, u, line),
            (Stage::Going, None) if d.item.is_some() => return self.there_with(&map, u, &d, line),
            (Stage::Going, None) => match (d.at, d.back) {
                (At::Point(p), Some(back)) => {
                    self.orders.given += 1;
                    let n = self.orders.given;
                    if let Some(d) = self.orders.doing.get_mut(&u) {
                        // (Back the tick after, as if told anew; one that gave up: once
                        // that tick's over.)
                        (d.at, d.back, d.n) = (At::Point(back), Some(p), n);
                        d.from = super::meets::sets_off(self.timers.clock + 0.999 * super::meets::TICK);
                    }
                    return;
                }
                (At::Unit(_), _) => Some(Stage::There),
                (At::Item(i), _) => {
                    // (The order's its still as it's told.)
                    if let Some(d) = self.orders.doing.get_mut(&u) {
                        d.stage = Stage::There;
                    }
                    self.gets(&map, u, i, None, line);
                    if self.at_same(u, d.n) {
                        self.orders.doing.remove(&u);
                    }
                    return;
                }
                _ => None,
            },
            _ => None,
        };
        match (stage, self.orders.doing.get_mut(&u)) {
            (Some(s), Some(d)) => d.stage = s,
            _ => {
                self.orders.doing.remove(&u);
                self.arrived(u, line);
            }
        }
    }

    /// The card's button lit, what's being made, for the console.
    pub(super) fn at_it(&self, u: usize) -> (String, super::making::AtWork) {
        let lit = match self.orders.doing.get(&u) {
            Some(d) => d.lit.clone(),
            None => if self.orders.held.contains(&u) { "CmdHoldPos" } else { "CmdStop" }.into(),
        };
        (lit, self.works.at_work(u, self.timers.clock))
    }

    /// The player's: a button of the card by its id, and what it's
    /// pointed at (`u5`: a unit, `100 200`: a place), given to those
    /// selected; why not.
    pub(super) fn commanded(&mut self, text: &str) -> Option<&'static str> {
        let mut words = text.split(' ');
        let button = words.next().unwrap_or("");
        let at = match (words.next(), words.next()) {
            (Some(u), None) => u.strip_prefix('u').and_then(|u| u.parse().ok()).map_or(At::Nothing, At::Unit),
            (Some(x), Some(y)) => match (x.parse(), y.parse()) {
                (Ok(x), Ok(y)) => At::Point([x, y]),
                _ => At::Nothing,
            },
            _ => At::Nothing,
        };
        self.first_too();
        let me = self.defs.viewer();
        let Some(turn) = self.focused() else { return Some("no one is selected") };
        if let Some(map) = self.now()
            && let Some(id) = map.order_of(&self.units.all[turn], button).and_then(|o| o.parse().ok())
            && self.sold_at(turn, id)
        {
            return self.buys(me.unwrap_or(0), turn, id, 0).err();
        }
        if self.owner(turn) != me {
            return Some("it isn't the player's");
        }
        let map = self.now()?;
        let id = map.order_of(&self.units.all[turn], button).map_or_else(|| number(button), |o| o.parse().unwrap_or_else(|_| number(&o)));
        if id == 0 {
            return Some("its order isn't known here");
        }
        // The game's own are to all selected, an ability's to one kind.
        let all: Vec<usize> = self.units.selected().iter().copied().filter(|u| self.owner(*u) == me && (button.starts_with("Cmd") || self.alike(*u, turn))).collect();
        self.orders.by_hand = true;
        let (mut any, given) = (false, self.orders.given);
        for u in all.iter().copied() {
            any |= self.give(u, id, at, 0);
            // (One caster, but what's turned on and off is all theirs.)
            if any && !button.starts_with("Cmd") && !map.toggled(button) {
                break;
            }
        }
        self.orders.by_hand = false;
        self.forms(&all, given);
        (!any).then_some("it can't: its mana, its cooldown, its target or its price")
    }
}
