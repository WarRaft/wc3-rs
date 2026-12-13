//! The map's units, for the Console view: what the code asks of them (the
//! map's own, `gg_unit_...`, and those it makes), its groups, and the one
//! selected: in the view or by the code. As 1.26a has it (wc3-run's
//! `tests/maps/code-units`): the one selected before is told deselected
//! first; what the code selects is told in a turn; a group's heroes are
//! before the others, each before those put in earlier; a player's units
//! are put in the newest first, those in a range by their places, from
//! the bottom left. A unit stands as the map has it: what else the code
//! does to it isn't followed, said.

use super::events::Event;
use super::*;
use crate::console::{Map, Stands};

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
        _ => None,
    };
    ["GetTriggerUnit", "GetTriggerWidget"].into_iter().chain(more).chain(region).map(|n| (n, Val::Unit(u))).collect()
}

/// What changes a unit, not followed here.
const CHANGES: [&str; 27] = [
    "SetHeroLevel",
    "AddHeroXP",
    "SetHeroXP",
    "SetHeroStr",
    "SetHeroAgi",
    "SetHeroInt",
    "UnitStripHeroLevel",
    "UnitModifySkillPoints",
    "SelectHeroSkill",
    "UnitAddItem",
    "UnitAddItemById",
    "UnitAddItemToSlotById",
    "UnitRemoveItem",
    "UnitRemoveItemFromSlot",
    "UnitAddAbility",
    "UnitRemoveAbility",
    "SetUnitAbilityLevel",
    "IncUnitAbilityLevel",
    "DecUnitAbilityLevel",
    "UnitAddType",
    "UnitRemoveType",
    "SetUnitMoveSpeed",
    "UnitDamageTarget",
    "ShowUnit",
    "ReviveHero",
    "IssuePointOrder",
    "IssueTargetOrder",
];

#[derive(Default)]
pub(super) struct Units {
    all: Vec<Stands>,
    /// How many of them are the map's.
    own: usize,
    /// Each a group's units; None: not known.
    groups: Vec<Option<Vec<usize>>>,
    pub(super) selected: Option<usize>,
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

    /// The map's units put; `shown`: the view's one.
    pub(super) fn units_stand(&mut self, shown: Option<usize>) {
        let Some(map) = self.map() else { return };
        let all = map.standing();
        self.units = Units { own: all.len(), all, selected: map.shown(shown), ..Units::default() };
    }

    /// A unit's variable World Editor makes.
    pub(super) fn editors(&self, name: &str) -> Option<Val> {
        self.map()?.named(name).map(Val::Unit)
    }

    /// Who's selected, if it's another than the view has.
    pub(super) fn shown(&self) -> Option<usize> {
        self.units.selected.filter(|s| self.units.changed && *s < self.units.own)
    }

    pub(super) fn unit_name(&self, u: usize) -> String {
        self.map().zip(self.units.all.get(u)).map_or_else(|| "a unit".into(), |(m, u)| m.unit_name(u))
    }

    pub(super) fn owner(&self, u: usize) -> Option<i64> {
        self.units.all.get(u).map(|u| u.owner)
    }

    /// A unit's native, a group's; None: it's none.
    pub(super) fn unit(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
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
                let (Some(p), Some(id), Some(x), Some(y), Some(a)) = (player(0), int(1), real(2), real(3), real(4)) else { return Some(None) };
                return Some(Some(match map.made(p, id, [x, y], a) {
                    Some(u) => {
                        self.units.all.push(u);
                        Val::Unit(self.units.all.len() - 1)
                    }
                    None => Val::Null,
                }));
            }
            "GetObjectName" => return Some(int(0).map(|i| Val::Text(map.object_name(i)))),
            "IsHeroUnitId" => return Some(int(0).map(|i| Val::Bool(map.is_hero_id(i)))),
            "GetItemTypeId" | "GetItemCharges" | "GetItemName" => {
                let is = match first? {
                    Val::Item(u, slot) => map.item_is(&self.units.all[u], slot)?,
                    Val::Null => (0, 0, String::new()),
                    _ => return Some(None),
                };
                return Some(Some(match name {
                    "GetItemTypeId" => Val::Int(is.0),
                    "GetItemCharges" => Val::Int(is.1),
                    _ => Val::Text(is.2),
                }));
            }
            "ClearSelection" => {
                self.select(None);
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
                None
            }
            "SetUnitPosition" => {
                has.at = [real(1)?, real(2)?];
                None
            }
            "GetUnitMoveSpeed" | "GetUnitDefaultMoveSpeed" => Some(Val::Real(map.speed(has))),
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
                    (Some(0), Some(v)) => has.life = v.clamp(0.0, has.max[0]),
                    (Some(2), Some(v)) => has.mana = v.clamp(0.0, has.max[1]),
                    _ => self.note(line, "what its state is set to isn't known without the game"),
                }
                None
            }
            "RemoveUnit" => {
                has.gone = true;
                if self.units.selected == Some(u) {
                    self.units.selected = None;
                }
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
            "IsUnitAlly" | "IsUnitEnemy" => player(1).map(|p| Val::Bool(map.friends(has.owner, p) == (name == "IsUnitAlly"))),
            "IsUnitHidden" | "IsUnitPaused" | "IsUnitIllusion" => Some(Val::Bool(false)),
            "IsUnit" => unit(1).map(|w| Val::Bool(u == w)),
            "IsUnitSelected" => {
                // (One told deselected is still.)
                let told = self.events.now().is_some_and(|e| e.picked == Some((u, false)) && !e.waited);
                Some(Val::Bool(player(1) == self.defs.viewer() && (told || self.units.selected == Some(u))))
            }
            "UnitItemInSlot" => int(1).map(|i| if i >= 0 && map.has_item(has, i as usize) { Val::Item(u, i as usize) } else { Val::Null }),
            "SelectUnit" => {
                match v.get(1) {
                    Some(Some(Val::Bool(true))) => {
                        // (More may be in the game: here the last.)
                        if self.units.selected != Some(u) {
                            self.units.selected = Some(u);
                            self.units.changed = true;
                            self.picked(u, true);
                        }
                    }
                    Some(Some(Val::Bool(false))) if self.units.selected == Some(u) => self.select(None),
                    _ => {}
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

    /// What's told of one selected or let go, in a turn.
    fn picked(&mut self, u: usize, on: bool) {
        let me = self.defs.viewer().unwrap_or(0);
        let id = if on { SELECTED } else { DESELECTED };
        let mut e = Event::default();
        e.data = of_unit(None, "", u);
        e.data.push(("GetTriggerPlayer", Val::Player(me)));
        e.data.push(("GetTriggerEventId", Val::Const(id)));
        e.picked = Some((u, on));
        self.events.tell_other(e);
    }

    /// The player's: the one before let go first.
    pub(super) fn select(&mut self, u: Option<usize>) {
        if let Some(was) = self.units.selected.filter(|w| Some(*w) != u) {
            self.picked(was, false);
        }
        self.units.selected = u;
        self.units.changed = true;
        if let Some(u) = u {
            self.picked(u, true);
        }
    }

    /// Is there a unit of the view's?
    pub(super) fn there_is(&self, u: usize) -> bool {
        u < self.units.own && !self.units.all[u].gone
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

    /// Put in a group: a hero before all, another after.
    fn join(&mut self, g: usize, u: usize) {
        let hero = self.map().is_some_and(|m| m.is_type(&self.units.all[u], 0));
        let Some(all) = &mut self.units.groups[g] else { return };
        if self.units.all[u].gone || all.contains(&u) {
            return;
        }
        if hero { all.insert(0, u) } else { all.push(u) }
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
                    all.retain(|u| units.selected == Some(*u));
                } else {
                    all.retain(|u| units.all[*u].owner == *p);
                    all.sort_by_key(|u| *u >= units.own || !map.built(&units.all[*u]));
                    all.reverse();
                }
            }
            "GroupEnumUnitsInRange" => {
                let (x, y, r) = (real(1)?, real(2)?, real(3)?);
                all.retain(|u| (units.all[*u].at[0] - x).hypot(units.all[*u].at[1] - y) <= r);
                all.sort_by(|a, b| {
                    let [a, b] = [a, b].map(|u| units.all[*u].at);
                    a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0]))
                });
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
                self.units.filtered.push(u);
                let is = self.condition(f, line);
                self.units.filtered.pop();
                match is {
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

/// What's asked of no unit.
fn none(name: &str, v: &[Option<Val>]) -> Option<Option<Val>> {
    Some(match name {
        "GetUnitName" | "GetHeroProperName" => Some(Val::Text(String::new())),
        "GetUnitX" | "GetUnitY" | "GetUnitFacing" | "GetUnitState" | "GetWidgetLife" | "GetUnitMoveSpeed" | "GetUnitDefaultMoveSpeed" => Some(Val::Real(0.0)),
        "GetUnitTypeId" | "GetHeroLevel" | "GetUnitLevel" | "GetHeroXP" | "GetHeroSkillPoints" | "GetUnitFoodUsed" | "GetUnitFoodMade" | "GetUnitPointValue" | "UnitInventorySize" | "GetUnitUserData" | "GetHeroStr" | "GetHeroAgi" | "GetHeroInt" | "GetUnitAbilityLevel" => {
            Some(Val::Int(0))
        }
        "GetUnitRace" => Some(Val::Const(0)),
        "UnitItemInSlot" => Some(Val::Null),
        "IsUnitType" | "IsUnitAlly" | "IsUnitOwnedByPlayer" | "IsUnitHidden" | "IsUnitPaused" | "IsUnitIllusion" | "IsUnitSelected" => Some(Val::Bool(false)),
        "IsUnit" => v.get(1).map(|w| Val::Bool(*w == Some(Val::Null))),
        _ => return None,
    })
}
