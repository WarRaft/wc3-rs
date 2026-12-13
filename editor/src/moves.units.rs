//! The map's units, for the Console view: what the code asks of them (the
//! map's own, `gg_unit_...`, and those it makes), its groups, and those
//! selected: in the view or by the code. As 1.26a has it (wc3-run's
//! `tests/maps/code-units`, `tests/maps/code-group`): those selected before
//! are told deselected first; what the code selects is done and told in a
//! turn (`IsUnitSelected` knows at once, what's let go is till then);
//! twelve at most, of several only the player's and friends'; a dead one's
//! let go, not told; a group's heroes are
//! before the others, each before those put in earlier; a player's units
//! are put in the newest first, those in a range by their places, from
//! the bottom left. A unit's level, stats, skills, abilities, items,
//! owner, life are as the code sets them (`tests/maps/code-panel`), the
//! console shows it so; its orders: [`super::orders`].

use super::events::Event;
use super::*;
use crate::console::{Map, Placed, Stands, Thing};

const SELECTED: i64 = 24;
const DESELECTED: i64 = 25;
const UNIT_SELECTED: i64 = 57;
const UNIT_DESELECTED: i64 = 58;

/// The events one of these tells its unit by, too.
const SUBJECTS: [(&[i64], &str); 17] = [
    (&[19], "GetRescuer"),
    (&[20, 53], "GetDyingUnit"),
    (&[21, 54], "GetDecayingUnit"),
    (&[22], "GetDetectedUnit"),
    (&[26], "GetConstructingStructure"),
    (&[27], "GetCancelledStructure"),
    (&[28], "GetConstructedStructure"),
    (&[35, 36, 37], "GetResearchingUnit"),
    (&[38, 39, 40], "GetOrderedUnit"),
    (&[41], "GetLevelingUnit"),
    (&[42], "GetLearningUnit"),
    (&[43], "GetRevivableUnit"),
    (&[44, 45, 46], "GetRevivingUnit"),
    (&[48, 49, 50], "GetManipulatingUnit"),
    (&[51], "GetLoadedUnit"),
    (&[270], "GetChangingUnit"),
    (&[272, 273, 274, 275, 276], "GetSpellAbilityUnit"),
];

/// Asked in an event, of which unit it is.
pub(super) fn subject(name: &str) -> bool {
    matches!(name, "GetTriggerUnit" | "GetTriggerWidget" | "GetEnteringUnit" | "GetLeavingUnit" | "GetAttacker" | "GetKillingUnit" | "GetEventTargetUnit" | "GetSpellTargetUnit") || SUBJECTS.iter().any(|s| s.1 == name)
}

/// The same of a unit made to be told of.
pub(super) fn of_unit(event: Option<i64>, name: &str, u: usize) -> Vec<(&'static str, Val)> {
    let more = SUBJECTS.iter().filter(|s| event.is_some_and(|e| s.0.contains(&e))).map(|s| s.1);
    let region = match name {
        "EnterRegion" => Some("GetEnteringUnit"),
        "LeaveRegion" => Some("GetLeavingUnit"),
        "UnitInRange" => Some("GetEnteringUnit"),
        _ => None,
    };
    ["GetTriggerUnit", "GetTriggerWidget"].into_iter().chain(more).chain(region).map(|n| (n, Val::Unit(u))).collect()
}

/// What changes a unit, not followed here.
const CHANGES: [&str; 5] = ["UnitAddType", "UnitRemoveType", "UnitDamageTarget", "ShowUnit", "UnitApplyTimedLife"];

/// How many can be selected.
const MOST: usize = 12;

/// Asked by the code or the player, done in a turn.
#[derive(Debug, Clone, Copy)]
pub(super) enum Ask {
    Select(usize),
    Let(usize),
    Clear,
    /// Dead, or removed: nothing's told of it.
    Lost(usize),
}

impl Units {
    pub(super) fn has(&self, u: usize) -> bool {
        self.selected.contains(&u)
    }

    pub(super) fn item(&self, i: usize) -> &Thing {
        &self.items[i]
    }

    pub(super) fn selected(&self) -> &[usize] {
        &self.selected
    }

    /// The selected once all that's asked is done.
    fn to_be(&self) -> &Vec<usize> {
        self.ahead.as_ref().unwrap_or(&self.selected)
    }
}

#[derive(Default)]
pub(super) struct Units {
    pub(super) all: Vec<Stands>,
    items: Vec<Thing>,
    /// How many of them are the map's.
    own: usize,
    /// Each a group's units; None: not known.
    groups: Vec<Option<Vec<usize>>>,
    /// The selected, as the game keeps them: each hero before the others
    /// put in earlier, the rest after.
    selected: Vec<usize>,
    /// The view's one, shown while no one's been selected.
    first: Option<usize>,
    /// Whose turn it is in the panel (one of those).
    turn: Option<usize>,
    /// They, once what's asked is done; that.
    ahead: Option<Vec<usize>>,
    asked: Vec<Ask>,
    /// Selected by the player, or the code.
    changed: bool,
    /// `GetFilterUnit`, `GetEnumUnit`.
    filtered: Vec<usize>,
    counted: Vec<usize>,
}

impl<'a> Run<'a> {
    fn map(&self) -> Option<&'a Map> {
        self.defs.map()
    }

    /// The map's units put; `shown`: the view's one (no one's selected, as
    /// the code has it, till it or the player does).
    pub(super) fn units_stand(&mut self, shown: Option<usize>) {
        let Some(map) = self.map() else { return };
        let all = map.standing();
        self.units = Units { own: all.len(), items: map.things(&all), all, first: map.shown(shown), ..Units::default() };
    }

    /// A unit's variable World Editor makes.
    pub(super) fn editors(&self, name: &str) -> Option<Val> {
        self.map()?.named(name).map(Val::Unit)
    }

    /// Who are selected, if it's others than the view has.
    pub(super) fn shown(&self) -> Option<(Vec<usize>, Option<usize>)> {
        self.units.changed.then(|| (self.units.selected.clone(), self.focused()))
    }

    /// The units, for the console.
    pub(super) fn units_after(&self) -> Option<Vec<Placed>> {
        let mut all = self.map()?.after(&self.units.all, &self.units.items);
        all.iter_mut().for_each(|p| Map::at_it(p, self.at_it(p.place())));
        Some(all)
    }

    /// A group's, if they're known.
    pub(super) fn group_of(&self, g: usize) -> Option<Vec<usize>> {
        self.units.groups[g].clone()
    }

    /// Selected no more, dead or removed: nothing's told of it.
    fn lost(&mut self, u: usize) {
        if self.units.to_be().contains(&u) || self.units.has(u) {
            let mut ahead = self.units.to_be().clone();
            ahead.retain(|w| *w != u);
            self.units.ahead = Some(ahead);
            self.queue(Ask::Lost(u));
        }
    }

    pub(super) fn unit_name(&self, u: usize) -> String {
        self.map().zip(self.units.all.get(u)).map_or_else(|| "a unit".into(), |(m, u)| m.unit_name(u))
    }

    pub(super) fn owner(&self, u: usize) -> Option<i64> {
        self.units.all.get(u).map(|u| u.owner)
    }

    /// A unit's native, a group's; None: it's none.
    pub(super) fn unit(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        // (What may change the food there is.)
        if !matches!(name, "CreateUnit" | "RemoveUnit" | "KillUnit" | "SetUnitOwner" | "SetWidgetLife" | "SetUnitState" | "ReviveHero") {
            return self.unit_does(name, v, line);
        }
        let was = self.eaten();
        let out = self.unit_does(name, v, line);
        self.eaten_since(was, line);
        out
    }

    fn unit_does(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        let konst = |i: usize| if let Some(Some(Val::Const(n))) = v.get(i) { Some(*n) } else { None };
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let player = |i: usize| if let Some(Some(Val::Player(p))) = v.get(i) { Some(*p) } else { None };
        let unit = |i: usize| if let Some(Some(Val::Unit(u))) = v.get(i) { Some(*u) } else { None };
        if let Some(out) = self.group(name, v, line) {
            return Some(out);
        }
        match name {
            "ConvertUnitState" | "ConvertUnitType" | "ConvertRace" => return Some(int(0).map(Val::Const)),
            "GetFilterUnit" => return Some(self.units.filtered.last().map(|u| Val::Unit(*u))),
            "GetEnumUnit" => return Some(self.units.counted.last().map(|u| Val::Unit(*u))),
            _ => {}
        }
        let map = self.map()?;
        match name {
            "CreateUnit" => {
                let (Some(p), Some(id)) = (player(0), int(1)) else { return Some(None) };
                if real(2).is_none() || real(3).is_none() {
                    self.note(line, "where it's made isn't known without the game: in the map's middle here");
                }
                let (x, y, a) = (real(2).unwrap_or(0.0), real(3).unwrap_or(0.0), real(4).unwrap_or(270.0));
                return Some(Some(match map.made(p, id, [x, y], a) {
                    Some(u) => {
                        self.units.all.push(u);
                        let made = self.units.all.len() - 1;
                        self.crossed();
                        Val::Unit(made)
                    }
                    None => Val::Null,
                }));
            }
            "GetObjectName" => return Some(int(0).map(|i| Val::Text(map.object_name(i)))),
            "IsHeroUnitId" => return Some(int(0).map(|i| Val::Bool(map.is_hero_id(i)))),
            "GetItemTypeId" | "GetItemCharges" | "GetItemName" => {
                let is = match first? {
                    Val::Item(i) => Some(&self.units.items[i]).filter(|t| !t.gone),
                    Val::Null => None,
                    _ => return Some(None),
                };
                return Some(Some(match name {
                    "GetItemTypeId" => Val::Int(is.map_or(0, Thing::number)),
                    "GetItemCharges" => Val::Int(is.map_or(0, |t| t.charges)),
                    _ => Val::Text(is.map_or(String::new(), |t| map.object_name(t.number()))),
                }));
            }
            "CreateItem" => {
                let (Some(id), Some(x), Some(y)) = (int(0), real(1), real(2)) else { return Some(None) };
                return Some(Some(map.item_made(id, [x, y]).map_or(Val::Null, |t| {
                    self.units.items.push(t);
                    Val::Item(self.units.items.len() - 1)
                })));
            }
            "GetItemX" | "GetItemY" => {
                let at = match first? {
                    Val::Item(i) if !self.units.items[i].gone => self.units.items[i].at,
                    Val::Item(_) | Val::Null => [0.0; 2],
                    _ => return Some(None),
                };
                return Some(Some(Val::Real(at[usize::from(name == "GetItemY")])));
            }
            "RemoveItem" | "SetItemCharges" => {
                let Some(Val::Item(i)) = first else { return Some(None) };
                if name == "SetItemCharges" {
                    self.units.items[i].charges = int(1)?.max(0);
                } else {
                    let by = self.units.items[i].by.take();
                    self.units.items[i].gone = true;
                    self.held_again(by.map(|b| b.0));
                }
                return Some(None);
            }
            "ClearSelection" => {
                self.clear();
                return Some(None);
            }
            _ => {}
        }
        let u = match first? {
            Val::Unit(u) => u,
            Val::Null => return none(name, v),
            _ => return None,
        };
        let has = &mut self.units.all[u];
        if has.gone {
            return none(name, v);
        }
        Some(match name {
            "GetUnitName" => Some(Val::Text(map.unit_name(has))),
            "GetHeroProperName" => {
                let name = map.proper_name(has);
                if name.is_some() {
                    self.note(line, "a hero's own name is the game's pick: the first of them here");
                }
                Some(Val::Text(name.unwrap_or_default()))
            }
            "GetOwningPlayer" => Some(Val::Player(has.owner)),
            "SetUnitOwner" => {
                has.owner = player(1)?;
                None
            }
            "GetUnitX" | "GetWidgetX" => Some(Val::Real(has.at[0])),
            "GetUnitY" | "GetWidgetY" => Some(Val::Real(has.at[1])),
            "GetUnitFacing" => Some(Val::Real(has.facing)),
            "SetUnitX" | "SetUnitY" => {
                has.at[usize::from(name == "SetUnitY")] = real(1)?;
                self.crossed();
                None
            }
            "SetUnitPosition" => {
                has.at = [real(1)?, real(2)?];
                self.put_at(u, line);
                self.crossed();
                None
            }
            "GetUnitMoveSpeed" => Some(Val::Real(map.speed(has))),
            "GetUnitDefaultMoveSpeed" => Some(Val::Real(map.default_speed(has))),
            "SetUnitMoveSpeed" => {
                has.speed = Some(real(1)?);
                None
            }
            "SetHeroLevel" => {
                map.set_level(has, int(1)?);
                None
            }
            "AddHeroXP" | "SetHeroXP" => {
                let had = if name == "AddHeroXP" { map.number_asked(has, "GetHeroXP")? } else { 0 };
                map.set_xp(has, had + int(1)?);
                None
            }
            "UnitStripHeroLevel" => Some(Val::Bool(map.strip_level(has, int(1)?))),
            "UnitModifySkillPoints" => Some(Val::Bool(map.add_points(has, int(1)?))),
            "SetHeroStr" | "SetHeroAgi" | "SetHeroInt" => {
                let which = ["SetHeroStr", "SetHeroAgi", "SetHeroInt"].iter().position(|n| *n == name)?;
                map.set_stat(has, which, int(1)?, v.get(2) != Some(&Some(Val::Bool(false))));
                None
            }
            "SelectHeroSkill" => {
                map.learn(has, int(1)?);
                None
            }
            "UnitAddAbility" => Some(Val::Bool(map.give(has, int(1)?))),
            "UnitRemoveAbility" => {
                let took = map.take(has, int(1)?);
                if took {
                    self.taken(u, int(1)?, line);
                }
                Some(Val::Bool(took))
            }
            "SetUnitAbilityLevel" | "IncUnitAbilityLevel" | "DecUnitAbilityLevel" => {
                let to = int(2);
                Some(Val::Int(match name {
                    "IncUnitAbilityLevel" => map.set_ability_level(has, int(1)?, |l| l + 1),
                    "DecUnitAbilityLevel" => map.set_ability_level(has, int(1)?, |l| l - 1),
                    _ => map.set_ability_level(has, int(1)?, |_| to.unwrap_or(1)),
                }))
            }
            "ReviveHero" => {
                let dead = has.life <= 0.0 && map.is_type(has, 0);
                if dead {
                    (has.at, has.life) = ([real(1)?, real(2)?], has.max[0]);
                    self.crossed();
                }
                Some(Val::Bool(dead))
            }
            "UnitAddItem" | "UnitAddItemById" | "UnitAddItemToSlotById" => return Some(self.take_item(map, u, name, v, line)),
            "UnitRemoveItem" | "UnitRemoveItemFromSlot" => {
                let which = match v.get(1)? {
                    Some(Val::Item(i)) => Some(*i),
                    Some(Val::Int(slot)) => self.in_slot(u, *slot),
                    _ => None,
                };
                let at = has_at(&self.units.all[u]);
                if let Some(i) = which.filter(|i| self.units.items[*i].by.is_some_and(|b| b.0 == u)) {
                    (self.units.items[i].by, self.units.items[i].at) = (None, at);
                    self.held_again(Some(u));
                }
                if name == "UnitRemoveItem" { None } else { Some(which.map_or(Val::Null, Val::Item)) }
            }
            "UnitHasItem" => match v.get(1)? {
                Some(Val::Item(i)) => Some(Val::Bool(self.units.items[*i].by.is_some_and(|b| b.0 == u))),
                Some(Val::Null) => Some(Val::Bool(false)),
                _ => None,
            },
            "GetWidgetLife" => Some(Val::Real(has.life)),
            "GetUnitState" => Some(Val::Real(match konst(1) {
                Some(0) => has.life,
                Some(1) => has.max[0],
                Some(2) => has.mana,
                Some(3) => has.max[1],
                _ => return Some(None),
            })),
            "SetWidgetLife" | "KillUnit" | "SetUnitState" => {
                let (which, to) = match name {
                    "SetWidgetLife" => (Some(0), real(1)),
                    "KillUnit" => (Some(0), Some(0.0)),
                    _ => (konst(1), real(2)),
                };
                match (which, to) {
                    (Some(0), Some(v)) => {
                        let was = has.life;
                        has.life = v.clamp(0.0, has.max[0]);
                        if has.life <= 0.0 {
                            self.lost(u);
                            if was > 0.0 {
                                self.fell(u, line);
                            }
                        }
                    }
                    (Some(2), Some(v)) => has.mana = v.clamp(0.0, has.max[1]),
                    _ => self.note(line, "what its state is set to isn't known without the game"),
                }
                None
            }
            "RemoveUnit" => {
                self.idle(u, line);
                self.units.all[u].gone = true;
                self.lost(u);
                None
            }
            "GetUnitUserData" => Some(Val::Int(has.data)),
            "SetUnitUserData" => {
                has.data = int(1)?;
                None
            }
            "GetHeroStr" | "GetHeroAgi" | "GetHeroInt" => {
                let which = ["GetHeroStr", "GetHeroAgi", "GetHeroInt"].iter().position(|n| *n == name)?;
                let Some(Some(Val::Bool(more))) = v.get(1) else { return Some(None) };
                Some(Val::Int(map.stat(has, which, *more)))
            }
            "GetUnitAbilityLevel" => int(1).map(|a| Val::Int(map.ability_level(has, a))),
            "GetUnitRace" => map.number_asked(has, name).map(Val::Const),
            "IsUnitType" => konst(1).map(|t| Val::Bool(map.is_type(has, t))),
            "IsUnitOwnedByPlayer" => player(1).map(|p| Val::Bool(has.owner == p)),
            "IsUnitAlly" | "IsUnitEnemy" => {
                let owner = has.owner;
                player(1).map(|p| Val::Bool(self.friends(owner, p) == (name == "IsUnitAlly")))
            },
            "IsUnitHidden" | "IsUnitIllusion" => Some(Val::Bool(false)),
            "IsUnit" => unit(1).map(|w| Val::Bool(u == w)),
            "IsUnitSelected" => {
                // (One let go is till its turn comes, and as it's told.)
                let told = self.events.now().is_some_and(|e| e.picked == Some((u, false)) && !e.waited);
                Some(Val::Bool(player(1) == self.defs.viewer() && (told || self.units.has(u) || self.units.to_be().contains(&u))))
            }
            "UnitItemInSlot" => int(1).map(|i| self.in_slot(u, i).map_or(Val::Null, Val::Item)),
            "SelectUnit" => {
                if let Some(Some(Val::Bool(on))) = v.get(1) {
                    self.ask(u, *on);
                }
                None
            }
            _ if CHANGES.contains(&name) => {
                self.note(line, &format!("{name} isn't followed here: the unit stays as it was"));
                None
            }
            _ => return map.number_asked(has, name).map(|n| Some(Val::Int(n))),
        })
    }

    /// The item in a unit's slot (from 0).
    fn in_slot(&self, u: usize, slot: i64) -> Option<usize> {
        self.units.items.iter().position(|t| t.by.is_some_and(|b| b.0 == u && b.1 as i64 == slot))
    }

    /// A unit's items are others now.
    fn held_again(&mut self, u: Option<usize>) {
        if let (Some(map), Some(u)) = (self.map(), u) {
            map.holds(&mut self.units.all[u], u, &self.units.items);
        }
    }

    /// An item given: what the native gives back. With no place left one
    /// made is on the ground.
    pub(super) fn take_item(&mut self, map: &Map, u: usize, name: &str, v: &[Option<Val>], line: usize) -> Option<Val> {
        let size = map.number_asked(&self.units.all[u], "UnitInventorySize")?;
        let place = match v.get(2) {
            Some(slot) => {
                let Some(Val::Int(slot)) = slot else { return None };
                Some(*slot).filter(|s| (0..size).contains(s) && self.in_slot(u, *s).is_none())
            }
            None => (0..size).find(|s| self.in_slot(u, *s).is_none()),
        };
        let (item, made) = match v.get(1)? {
            Some(Val::Item(i)) if !self.units.items[*i].gone => (*i, false),
            Some(Val::Item(_) | Val::Null) => return Some(Val::Bool(false)),
            Some(Val::Int(id)) => {
                let none = if name == "UnitAddItemById" { Val::Null } else { Val::Bool(false) };
                let Some(t) = map.item_made(*id, has_at(&self.units.all[u])).filter(|_| size > 0) else { return Some(none) };
                self.units.items.push(t);
                (self.units.items.len() - 1, true)
            }
            _ => return None,
        };
        let was = self.units.items[item].by;
        let does = if map.used_at_once(&self.units.items[item]) && size > 0 {
            self.note(line, "it's used as it's taken: what it does isn't followed here");
            self.units.items[item].gone = true;
            true
        } else if was.is_some_and(|w| w.0 == u) {
            true
        } else if let Some(slot) = place {
            self.units.items[item].by = Some((u, slot as usize));
            self.held_again(was.map(|w| w.0));
            self.held_again(Some(u));
            true
        } else {
            false
        };
        Some(if made && name == "UnitAddItemById" { if does { Val::Item(item) } else { Val::Null } } else { Val::Bool(does) })
    }

    /// What's told of one selected or let go: its triggers run.
    fn picked(&mut self, u: usize, on: bool) {
        let me = self.defs.viewer().unwrap_or(0);
        let id = if on { SELECTED } else { DESELECTED };
        let mut e = Event::default();
        e.data = of_unit(None, "", u);
        e.data.push(("GetTriggerPlayer", Val::Player(me)));
        e.data.push(("GetTriggerEventId", Val::Const(id)));
        e.picked = Some((u, on));
        self.tell_picked((u, on), &e);
    }

    /// Is it the viewer's to command (or a friend's, who's with theirs)?
    fn ours(&self, u: usize) -> bool {
        self.defs.viewer().is_some_and(|me| self.owner(u).is_some_and(|o| o == me || self.friends(o, me) && o < 12))
    }

    /// One more: a hero before all, another after; of several only those
    /// of the player's and friends stay.
    fn with(&self, all: &mut Vec<usize>, u: usize) {
        if self.map().is_some_and(|m| m.is_type(&self.units.all[u], 0)) { all.insert(0, u) } else { all.push(u) }
        if all.len() > 1 {
            all.retain(|u| self.ours(*u));
        }
    }

    fn queue(&mut self, ask: Ask) {
        self.units.asked.push(ask);
        if self.units.asked.len() == 1 {
            let mut e = Event::default();
            e.asks = true;
            self.events.tell_other(e);
        }
    }

    /// One to be selected, or let go, in its turn. Is it?
    pub(super) fn ask(&mut self, u: usize, on: bool) -> bool {
        let mut ahead = self.units.to_be().clone();
        if on && !ahead.contains(&u) {
            if ahead.len() >= MOST || !self.there_is(u) {
                return false;
            }
            self.with(&mut ahead, u);
        } else if !on {
            ahead.retain(|w| *w != u);
        }
        let does = on == ahead.contains(&u);
        self.units.ahead = Some(ahead);
        if does {
            self.queue(if on { Ask::Select(u) } else { Ask::Let(u) });
        }
        does
    }

    /// The player's click on a unit: it alone (again: it's told again).
    pub(super) fn click_unit(&mut self, u: usize) {
        if self.units.selected != [u] {
            self.clear();
        }
        self.ask(u, true);
    }

    /// All to be let go.
    pub(super) fn clear(&mut self) {
        self.units.ahead = Some(Vec::new());
        self.queue(Ask::Clear);
    }

    /// It's come to them: all done, then each told (one let go is selected
    /// still as that's told, `IsUnitSelected`).
    pub(super) fn asked_of(&mut self) {
        let mut tells = Vec::new();
        for ask in std::mem::take(&mut self.units.asked) {
            match ask {
                Ask::Select(u) => {
                    // (With another's after it neither's there: not told.)
                    let kept = self.ours(u) || self.units.to_be().contains(&u);
                    if self.there_is(u) && kept {
                        if !self.units.has(u) {
                            let mut all = self.units.selected.clone();
                            self.with(&mut all, u);
                            self.units.selected = all;
                            self.units.changed = true;
                            self.turn_stays();
                            if self.units.turn.is_none() {
                                self.units.turn = Some(u);
                            }
                        }
                        tells.push((u, true));
                    }
                }
                Ask::Let(u) if self.units.has(u) => {
                    self.without(u);
                    tells.push((u, false));
                }
                Ask::Let(_) => {}
                Ask::Clear => {
                    tells.extend(std::mem::take(&mut self.units.selected).into_iter().map(|u| (u, false)));
                    (self.units.turn, self.units.changed) = (None, true);
                }
                Ask::Lost(u) => self.without(u),
            }
        }
        self.units.ahead = None;
        for (u, on) in tells {
            self.picked(u, on);
        }
    }

    fn without(&mut self, u: usize) {
        self.units.selected.retain(|w| *w != u);
        self.units.changed = true;
        self.turn_stays();
    }

    /// Whose turn it was may be gone: the first's of the panel then.
    fn turn_stays(&mut self) {
        let Some(u) = self.units.turn.filter(|u| !self.units.selected.contains(u)) else { return };
        let panel = self.panel();
        self.units.turn = panel.iter().find(|w| self.alike(**w, u)).or(panel.first()).copied();
    }

    /// Are the two of one button's turn: the same type, not heroes?
    pub(super) fn alike(&self, a: usize, b: usize) -> bool {
        a == b || self.map().is_some_and(|m| m.one_turn(self.units.all[a].placed(), self.units.all[b].placed()))
    }

    /// The selected, as the panel has them.
    fn panel(&self) -> Vec<usize> {
        let mut all = self.units.selected.clone();
        if let Some(map) = self.map() {
            map.panel_sort(&mut all, |u| self.units.all[*u].placed());
        }
        all
    }

    /// Whose panel is shown: the first of those whose turn it is.
    pub(super) fn focused(&self) -> Option<usize> {
        if !self.units.changed {
            return self.units.first;
        }
        let turn = self.units.turn?;
        self.panel().into_iter().find(|u| self.alike(*u, turn))
    }

    /// The turn given to a unit's kind; false: it has it.
    pub(super) fn turn_to(&mut self, u: usize) -> bool {
        let had = self.units.turn.is_some_and(|t| self.alike(t, u));
        if !had {
            self.units.turn = Some(u);
            self.units.changed = true;
        }
        !had
    }

    /// The view's one selected, when another is with it.
    pub(super) fn first_too(&mut self) {
        if let Some(u) = self.units.first.filter(|_| !self.units.changed && self.units.ahead.is_none()) {
            (self.units.selected, self.units.turn) = (vec![u], Some(u));
        }
    }

    /// The next kind's turn.
    pub(super) fn next_turn(&mut self) {
        let panel = self.panel();
        let Some(turn) = self.units.turn else { return };
        let last = panel.iter().rposition(|u| self.alike(*u, turn)).unwrap_or(0);
        if let Some(u) = panel.get((last + 1) % panel.len().max(1)) {
            self.turn_to(*u);
        }
    }

    /// Is there a unit of the view's?
    pub(super) fn there_is(&self, u: usize) -> bool {
        self.units.all.get(u).is_some_and(|u| !u.gone && u.life > 0.0)
    }

    /// Which of an event's is one selected or let go: the player's units',
    /// the unit's own.
    pub(super) fn selects((u, on): (usize, bool), event: Option<i64>, unit: Option<usize>) -> Option<i64> {
        let (any, own) = if on { (SELECTED, UNIT_SELECTED) } else { (DESELECTED, UNIT_DESELECTED) };
        event.filter(|e| *e == any || *e == own && unit == Some(u))
    }

    fn group(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let null = v.first() == Some(&Some(Val::Null));
        if name == "CreateGroup" {
            self.units.groups.push(Some(Vec::new()));
            return Some(Some(Val::Group(self.units.groups.len() - 1)));
        }
        if name == "IsUnitInGroup" {
            let (Some(Some(u)), Some(Some(Val::Group(g)))) = (v.first(), v.get(1)) else { return Some(None) };
            return Some(self.units.groups[*g].as_ref().map(|all| Val::Bool(matches!(u, Val::Unit(u) if all.contains(u)))));
        }
        let known = ["DestroyGroup", "GroupAddUnit", "GroupRemoveUnit", "GroupClear", "ForGroup", "FirstOfGroup"].contains(&name) || name.starts_with("GroupEnumUnits");
        if !known {
            return None;
        }
        let g = match v.first() {
            Some(Some(Val::Group(g))) => *g,
            _ if null => return Some((name == "FirstOfGroup").then_some(Val::Null)),
            _ => return Some(None),
        };
        match name {
            "DestroyGroup" | "GroupClear" => self.units.groups[g] = Some(Vec::new()),
            "GroupAddUnit" | "GroupRemoveUnit" => match v.get(1) {
                Some(Some(Val::Unit(u))) if name == "GroupAddUnit" => self.join(g, *u),
                Some(Some(Val::Unit(u))) => self.units.groups[g].iter_mut().for_each(|all| all.retain(|w| w != u)),
                Some(Some(Val::Null)) => {}
                _ => self.units.groups[g] = None,
            },
            "FirstOfGroup" => {
                let all = self.units.groups[g].as_ref();
                return Some(all.map(|all| all.first().map_or(Val::Null, |u| Val::Unit(*u))));
            }
            "ForGroup" => {
                let Some(all) = self.units.groups[g].clone() else {
                    self.note(line, "which units are in the group isn't known without the game: not run here");
                    return Some(None);
                };
                if let Some(Some(Val::Code(f))) = v.get(1) {
                    for u in all {
                        self.units.counted.push(u);
                        self.apart(Some("a group's function"), |run| run.run(*f, Vec::new(), Vec::new(), line, None));
                        self.units.counted.pop();
                    }
                }
            }
            _ => {
                self.units.groups[g] = self.enumerated(name, v, line);
                if self.units.groups[g].is_none() {
                    self.note(line, "which units are there isn't known without the game");
                }
            }
        }
        Some(None)
    }

    /// In the order the game finds them: the map's own by where they are,
    /// the code's always as they were made, each among the map's by where
    /// it is. (Moved since, where among them isn't always so: how isn't
    /// known.)
    fn in_place(&self, all: &mut Vec<usize>) {
        let before = |a: usize, b: usize| {
            let [p, q] = [a, b].map(|u| self.units.all[u].at);
            p[1].total_cmp(&q[1]).then(p[0].total_cmp(&q[0]))
        };
        let (mut out, mut made): (Vec<usize>, Vec<usize>) = all.iter().partition(|u| **u < self.units.own);
        out.sort_by(|a, b| before(*a, *b));
        made.sort_unstable();
        let mut from = 0;
        for u in made {
            from += out[from..].iter().take_while(|o| before(**o, u).is_lt()).count();
            out.insert(from, u);
            from += 1;
        }
        *all = out;
    }

    pub(super) fn group_cleared(&mut self, g: Option<&Option<Val>>) {
        if let Some(Some(Val::Group(g))) = g {
            self.units.groups[*g] = Some(Vec::new());
        }
    }

    /// Put in a group: a hero before all, another after.
    fn join(&mut self, g: usize, u: usize) {
        let hero = self.map().is_some_and(|m| m.is_type(&self.units.all[u], 0));
        let Some(all) = &mut self.units.groups[g] else { return };
        if self.units.all[u].gone || all.contains(&u) {
            return;
        }
        if hero { all.insert(0, u) } else { all.push(u) }
    }

    /// What a filter says of a unit.
    pub(super) fn filtered(&mut self, f: usize, u: usize, line: usize) -> Option<Val> {
        self.units.filtered.push(u);
        let is = self.condition(f, line);
        self.units.filtered.pop();
        is
    }

    /// The units a `GroupEnumUnits...` puts in its group; None: not known.
    fn enumerated(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Vec<usize>> {
        let map = self.map()?;
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let mut all: Vec<usize> = (0..self.units.all.len()).filter(|u| !self.units.all[*u].gone).collect();
        let units = &self.units;
        match name {
            "GroupEnumUnitsOfPlayer" | "GroupEnumUnitsSelected" => {
                let Some(Some(Val::Player(p))) = v.get(1) else { return None };
                if name == "GroupEnumUnitsSelected" {
                    // (Whom the others select isn't known.)
                    if Some(*p) != self.defs.viewer() {
                        return None;
                    }
                    all = units.selected.clone();
                } else {
                    all.retain(|u| units.all[*u].owner == *p);
                    all.sort_by_key(|u| *u >= units.own || !map.built(&units.all[*u]));
                    all.reverse();
                }
            }
            "GroupEnumUnitsInRect" => {
                if matches!(v.get(1), Some(Some(Val::Null))) {
                    return Some(Vec::new());
                }
                let r = self.sides(v.get(1))?;
                all.retain(|u| super::places::within(r, units.all[*u].at));
                self.in_place(&mut all);
            }
            "GroupEnumUnitsInRange" => {
                let (x, y, r) = (real(1)?, real(2)?, real(3)?);
                all.retain(|u| (units.all[*u].at[0] - x).hypot(units.all[*u].at[1] - y) <= r);
                self.in_place(&mut all);
            }
            _ => return None,
        }
        let filter = match v.last() {
            Some(Some(Val::Code(f))) => Some(*f),
            Some(Some(Val::Null)) => None,
            _ => return None,
        };
        self.units.groups.push(Some(Vec::new()));
        let g = self.units.groups.len() - 1;
        let mut known = true;
        for u in all {
            if let Some(f) = filter {
                match self.filtered(f, u, line) {
                    Some(Val::Bool(true)) => {}
                    Some(Val::Bool(false)) => continue,
                    _ => known = false,
                }
            }
            self.join(g, u);
        }
        let out = std::mem::take(&mut self.units.groups[g]);
        out.filter(|_| known)
    }
}

fn has_at(u: &Stands) -> [f64; 2] {
    u.at
}

/// What's asked of no unit.
fn none(name: &str, v: &[Option<Val>]) -> Option<Option<Val>> {
    Some(match name {
        "GetUnitName" | "GetHeroProperName" => Some(Val::Text(String::new())),
        "GetUnitX" | "GetUnitY" | "GetUnitFacing" | "GetUnitState" | "GetWidgetLife" | "GetUnitMoveSpeed" | "GetUnitDefaultMoveSpeed" => Some(Val::Real(0.0)),
        "GetUnitTypeId" | "GetHeroLevel" | "GetUnitLevel" | "GetHeroXP" | "GetHeroSkillPoints" | "GetUnitFoodUsed" | "GetUnitFoodMade" | "GetUnitPointValue" | "UnitInventorySize" | "GetUnitUserData" | "GetHeroStr" | "GetHeroAgi" | "GetHeroInt" | "GetUnitAbilityLevel" => {
            Some(Val::Int(0))
        }
        "GetUnitRace" => Some(Val::Const(0)),
        "UnitItemInSlot" | "UnitAddItemById" | "UnitRemoveItemFromSlot" => Some(Val::Null),
        "SetUnitAbilityLevel" | "IncUnitAbilityLevel" | "DecUnitAbilityLevel" => Some(Val::Int(0)),
        "UnitAddItem" | "UnitAddItemToSlotById" | "UnitHasItem" | "UnitAddAbility" | "UnitRemoveAbility" | "UnitStripHeroLevel" | "UnitModifySkillPoints" | "ReviveHero" => Some(Val::Bool(false)),
        "IsUnitType" | "IsUnitAlly" | "IsUnitOwnedByPlayer" | "IsUnitHidden" | "IsUnitPaused" | "IsUnitIllusion" | "IsUnitSelected" => Some(Val::Bool(false)),
        "IsUnit" => v.get(1).map(|w| Val::Bool(*w == Some(Val::Null))),
        _ => return None,
    })
}
