//! Items as a unit takes them, lets them go and uses them, for the Console
//! view. As 1.26a has it (wc3-run's `tests/maps/code-items`): what's told
//! (PICKUP_ITEM, DROP_ITEM, USE_ITEM) is told within the native, or as the
//! unit comes there; DROP_ITEM with the item its still, PICKUP_ITEM with it
//! its already. One used is an order (`useslot`: 852008 and its slot), then
//! all its spell's events at once, then USE_ITEM with the charge spent,
//! then DROP_ITEM of the last one. A tome is taken, let go, and does what
//! it does; it isn't told used. What an item's used with no table says:
//! measured (`item-orders.txt`, of `tests/maps/code-item-abilities`).

use super::events::Event;
use super::orders::{At, Doing, Stage};
use super::*;
use crate::console::Map;
use crate::console::units::Thing;

const DROP: i64 = 48;
const PICKUP: i64 = 49;
const USE: i64 = 50;
/// From a player's units' event to a unit's own.
const OWN: i64 = 37;

/// The orders: an item put down (or given), moved to a slot, used in one.
const PUT: i64 = 852001;
const TO_SLOT: i64 = 852002;
const IN_SLOT: i64 = 852008;

/// How much of the ground an item has: `EnumItemsInRect`'s rect has it all.
const WIDE: f64 = 16.0;
/// The ground's cells items lie in.
const CELL: f64 = 32.0;

#[derive(Debug, Default)]
pub(super) struct Items {
    pub(super) all: Vec<Thing>,
    /// When an item's ready again; when those of its group a unit's given
    /// later are.
    cooling: HashMap<usize, f64>,
    groups: HashMap<(usize, String), f64>,
    /// `GetFilterItem`, `GetEnumItem`.
    filtered: Vec<usize>,
    counted: Vec<usize>,
}

impl Run<'_> {
    pub(super) fn item(&self, i: usize) -> &Thing {
        &self.items.all[i]
    }

    /// A native of these; None: it's none.
    pub(super) fn thing(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        if !name.contains("Item") && !name.contains("Widget") {
            return None;
        }
        let map = self.defs.map()?;
        let first = v.first().cloned().flatten();
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let item = |i: usize| if let Some(Some(Val::Item(n))) = v.get(i) { Some(*n) } else { None };
        match name {
            "ConvertItemType" => return Some(int(0).map(Val::Const)),
            "GetFilterItem" => return Some(self.items.filtered.last().map(|i| Val::Item(*i))),
            "GetEnumItem" => return Some(self.items.counted.last().map(|i| Val::Item(*i))),
            "IsItemIdPowerup" | "IsItemIdSellable" | "IsItemIdPawnable" => return Some(int(0).map(|id| Val::Bool(map.item_is(id, &name["IsItemId".len()..].to_lowercase())))),
            "CreateItem" => {
                let (Some(id), Some(x), Some(y)) = (int(0), real(1), real(2)) else { return Some(None) };
                return Some(Some(map.item_made(id, [x, y]).map_or(Val::Null, |t| {
                    self.items.all.push(t);
                    Val::Item(self.items.all.len() - 1)
                })));
            }
            "EnumItemsInRect" => {
                self.each_item(v, line);
                return Some(None);
            }
            _ => {}
        }
        // (A widget's, which may be a unit.)
        if name.contains("Widget") && !matches!(first, Some(Val::Item(_))) {
            return None;
        }
        if name.starts_with("Unit") || name == "GetManipulatedItem" {
            return match first {
                Some(Val::Unit(u)) => self.holder(map, u, name, v, line),
                _ => None,
            };
        }
        if let "RemoveItem" | "SetItemPosition" = name {
            let Some(i) = item(0).filter(|i| !self.item(*i).gone) else { return Some(None) };
            let to = if name == "RemoveItem" { None } else {
                let (Some(x), Some(y)) = (real(1), real(2)) else {
                    self.note(line, "where it's put isn't known without the game: it stays here");
                    return Some(None);
                };
                Some(self.free([x, y], Some(i)))
            };
            self.let_go(i, to, line);
            match to {
                Some(to) => self.items.all[i].at = to,
                None => self.items.all[i].gone = true,
            }
            return Some(None);
        }
        if let Some(what) = name.strip_prefix("SetItem").or((name == "SetWidgetLife").then_some("Life")) {
            let Some(t) = item(0).map(|i| &mut self.items.all[i]) else { return Some(None) };
            let is = if let Some(Some(Val::Bool(b))) = v.get(1) { Some(*b) } else { None };
            match (what, is) {
                ("Charges", _) => t.charges = int(1)?.max(0),
                ("UserData", _) => t.data = int(1)?,
                ("Life", _) => {
                    t.life = real(1)?;
                    t.gone |= t.life <= 0.0;
                }
                ("Player", _) => {
                    if let Some(Some(Val::Player(p))) = v.get(1) {
                        t.player = *p;
                    }
                }
                ("Visible", Some(is)) => t.visible = is,
                ("Invulnerable", Some(is)) => t.safe = is,
                ("Droppable", Some(is)) => t.droppable = is,
                ("Pawnable", Some(is)) => t.pawnable = is,
                // (`SetItemDropID`, `SetItemDropOnDeath`: nothing here's of them.)
                _ => {}
            }
            return Some(None);
        }
        // What's asked of one; of none, and of one that's gone, nothing.
        let is = match first {
            Some(Val::Item(i)) => Some(self.item(i)).filter(|t| !t.gone),
            Some(Val::Null) => None,
            _ => return (name.starts_with("GetItem") || name.starts_with("IsItem")).then_some(None),
        };
        let of = |f: &dyn Fn(&Thing) -> bool| Val::Bool(is.is_some_and(f));
        Some(Some(match name {
            "GetItemTypeId" => Val::Int(is.map_or(0, Thing::number)),
            "GetItemCharges" => Val::Int(is.map_or(0, |t| t.charges)),
            "GetItemUserData" => Val::Int(is.map_or(0, |t| t.data)),
            "GetItemLevel" => Val::Int(is.map_or(0, |t| map.item_level(t))),
            "GetItemType" => Val::Const(is.map_or(7, |t| map.item_class(t))),
            "GetItemName" => Val::Text(is.map_or(String::new(), |t| map.object_name(t.number()))),
            "GetItemPlayer" => is.map_or(Val::Null, |t| Val::Player(t.player)),
            "GetItemX" | "GetItemY" => Val::Real(is.map_or(0.0, |t| t.at[usize::from(name == "GetItemY")])),
            "GetWidgetX" | "GetWidgetY" => Val::Real(is.map_or(0.0, |t| t.at[usize::from(name == "GetWidgetY")])),
            "GetWidgetLife" => Val::Real(is.map_or(0.0, |t| t.life)),
            "IsItemOwned" => of(&|t| t.by.is_some() || t.taking),
            "IsItemVisible" => of(&|t| t.visible),
            "IsItemInvulnerable" => of(&|t| t.safe),
            "IsItemPawnable" => of(&|t| t.pawnable),
            "IsItemPowerup" => of(&|t| map.item_is(t.number(), "powerup")),
            "IsItemSellable" => of(&|t| map.item_is(t.number(), "sellable")),
            _ => return None,
        }))
    }

    /// What a unit does with its items.
    fn holder(&mut self, map: &Map, u: usize, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        let place = || v.get(2).and_then(|v| v.as_ref()?.real()).zip(v.get(3).and_then(|v| v.as_ref()?.real())).map(|(x, y)| At::Point([x, y]));
        let target = |v: Option<&Option<Val>>| match v {
            Some(Some(Val::Unit(w))) => Some(At::Unit(*w)),
            Some(Some(Val::Item(i))) => Some(At::Item(*i)),
            Some(Some(Val::Null)) => Some(At::Nothing),
            _ => None,
        };
        let what = match v.get(1) {
            Some(Some(Val::Item(i))) => Some(*i),
            _ => None,
        };
        let held = what.filter(|i| self.item(*i).by.is_some_and(|b| b.0 == u));
        Some(Some(match name {
            "UnitAddItem" | "UnitAddItemById" | "UnitAddItemToSlotById" => return Some(self.take_item(map, u, name, v, line)),
            "UnitRemoveItem" => {
                if let Some(i) = held {
                    self.let_go(i, None, line);
                }
                return Some(None);
            }
            "UnitRemoveItemFromSlot" => match int(1).map(|slot| self.in_slot(u, slot)) {
                Some(Some(i)) => {
                    self.let_go(i, None, line);
                    Val::Item(i)
                }
                Some(None) => Val::Null,
                None => return Some(None),
            },
            "UnitHasItem" => match v.get(1)? {
                Some(Val::Item(_)) => Val::Bool(held.is_some()),
                Some(Val::Null) => Val::Bool(false),
                _ => return Some(None),
            },
            "UnitItemInSlot" => return Some(int(1).map(|i| self.in_slot(u, i).map_or(Val::Null, Val::Item))),
            "UnitUseItem" => Val::Bool(held.is_some_and(|i| self.use_item(map, u, i, At::Nothing, line).is_ok())),
            // (Done or on its way, the game says it isn't.)
            "UnitUseItemPoint" => {
                let Some(at) = place() else {
                    self.note(line, "where it's used isn't known without the game: not used here");
                    return Some(None);
                };
                if let Some(i) = held {
                    _ = self.use_item(map, u, i, at, line);
                }
                Val::Bool(false)
            }
            "UnitUseItemTarget" => {
                let Some(at) = target(v.get(2)) else {
                    self.note(line, "what it's used on isn't known without the game: not used here");
                    return Some(None);
                };
                Val::Bool(at != At::Nothing && held.is_some_and(|i| self.use_item(map, u, i, at, line).is_ok()))
            }
            "UnitDropItemPoint" | "UnitDropItemTarget" => {
                let Some(at) = (if name == "UnitDropItemPoint" { place() } else { target(v.get(2)) }) else {
                    self.note(line, "where it's dropped isn't known without the game: not dropped here");
                    return Some(None);
                };
                Val::Bool(held.is_some_and(|i| self.put_down(map, u, i, at, line)))
            }
            "UnitDropItemSlot" => Val::Bool(held.zip(int(2)).is_some_and(|(i, slot)| self.moved_to(map, u, i, slot, line))),
            _ => return None,
        }))
    }

    /// The item in a unit's slot (from 0).
    pub(super) fn in_slot(&self, u: usize, slot: i64) -> Option<usize> {
        self.items.all.iter().position(|t| !t.gone && t.by.is_some_and(|b| b.0 == u && b.1 as i64 == slot))
    }

    /// A unit's items are others now.
    fn held_again(&mut self, u: usize) {
        if let Some(map) = self.defs.map() {
            map.holds(&mut self.units.all[u], u, &self.items.all);
        }
    }

    fn slots(&self, map: &Map, u: usize) -> i64 {
        map.number_asked(&self.units.all[u], "UnitInventorySize").unwrap_or(0)
    }

    /// Has it a place for this one (a tome needs none, but what would hold it)?
    pub(super) fn may_take(&self, map: &Map, u: usize, i: usize) -> bool {
        let size = self.slots(map, u);
        size > 0 && (map.used_at_once(self.item(i)) || (0..size).any(|s| self.in_slot(u, s).is_none()))
    }

    /// An item's triggers run.
    fn tell_item(&mut self, which: i64, u: usize, i: usize, line: usize) {
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(which), "", u);
        e.data.extend([("GetManipulatedItem", Val::Item(i)), ("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0)))]);
        self.tell_of_unit(which, which + OWN, u, e, line);
    }

    /// An item's no one's, told with it theirs still: there, or by them.
    pub(super) fn let_go(&mut self, i: usize, at: Option<[f64; 2]>, line: usize) {
        let Some((u, _)) = self.item(i).by else { return };
        self.tell_item(DROP, u, i, line);
        // (Let go already, where it was told.)
        if self.item(i).gone || self.item(i).by.is_none_or(|b| b.0 != u) {
            return;
        }
        let at = at.unwrap_or_else(|| self.free(self.units.all[u].at, Some(i)));
        let t = &mut self.items.all[i];
        (t.by, t.at) = (None, at);
        self.held_again(u);
    }

    /// Is an item in that cell?
    fn lies(&self, at: [f64; 2], but: Option<usize>) -> bool {
        let cell = |p: [f64; 2]| p.map(|v| (v / CELL).floor() as i64);
        self.items.all.iter().enumerate().any(|(i, t)| Some(i) != but && !t.gone && !t.spent && t.by.is_none() && cell(t.at) == cell(at))
    }

    /// Where one put there falls: there, or with one in that cell of the
    /// ground the next round it that's free.
    fn free(&self, at: [f64; 2], but: Option<usize>) -> [f64; 2] {
        const ROUND: [[f64; 2]; 8] = [[0.0, -1.0], [1.0, -1.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [-1.0, 1.0], [-1.0, 0.0], [-1.0, -1.0]];
        if !self.lies(at, but) {
            return at;
        }
        let [x, y] = at.map(|v| (v / CELL).floor());
        ROUND.map(|[a, b]| [x + a + 0.5, y + b + 0.5].map(|v| v * CELL)).into_iter().find(|c| !self.lies(*c, but)).unwrap_or(at)
    }

    /// An item given: what the native gives back. With no place left one
    /// made is on the ground.
    pub(super) fn take_item(&mut self, map: &Map, u: usize, name: &str, v: &[Option<Val>], line: usize) -> Option<Val> {
        let size = self.slots(map, u);
        let wants = match v.get(2) {
            Some(Some(Val::Int(slot))) => Some(*slot),
            Some(_) => return None,
            None => None,
        };
        let (item, made) = match v.get(1)? {
            Some(Val::Item(i)) if !self.item(*i).gone && !self.item(*i).spent => (*i, false),
            Some(Val::Item(_) | Val::Null) => return Some(Val::Bool(false)),
            Some(Val::Int(id)) => {
                let none = if name == "UnitAddItemById" { Val::Null } else { Val::Bool(false) };
                let Some(t) = map.item_made(*id, self.free(self.units.all[u].at, None)).filter(|_| size > 0) else { return Some(none) };
                self.items.all.push(t);
                (self.items.all.len() - 1, true)
            }
            _ => return None,
        };
        let does = self.there_is(u) && self.gets(map, u, item, wants, line);
        Some(if made && name == "UnitAddItemById" { if does && !self.item(item).gone { Val::Item(item) } else { Val::Null } } else { Val::Bool(does) })
    }

    /// An item put in a unit's hands, told; false: there's no place.
    pub(super) fn gets(&mut self, map: &Map, u: usize, i: usize, wants: Option<i64>, line: usize) -> bool {
        if self.item(i).gone || self.item(i).spent || !self.may_take(map, u, i) && self.item(i).by.is_none_or(|b| b.0 != u) {
            return false;
        }
        if map.used_at_once(self.item(i)) {
            self.let_go(i, None, line);
            self.items.all[i].taking = true;
            self.tell_item(PICKUP, u, i, line);
            self.tell_item(DROP, u, i, line);
            let t = &mut self.items.all[i];
            (t.taking, t.spent) = (false, true);
            for a in map.item_abilities(&self.item(i).id.clone()) {
                self.item_does(map, u, &a, At::Nothing, line);
            }
            return true;
        }
        // (Its own again: let go and taken.)
        self.let_go(i, None, line);
        let size = self.slots(map, u);
        let slot = match wants {
            Some(s) => Some(s).filter(|s| (0..size).contains(s) && self.in_slot(u, *s).is_none()),
            None => (0..size).find(|s| self.in_slot(u, *s).is_none()),
        };
        let Some(slot) = slot.filter(|_| !self.item(i).gone) else { return false };
        self.items.all[i].by = Some((u, slot as usize));
        self.items.cooling.remove(&i);
        if let Some(till) = self.items.groups.get(&(u, map.item_text(self.item(i), "cooldownid"))) {
            self.items.cooling.insert(i, *till);
        }
        self.held_again(u);
        self.tell_item(PICKUP, u, i, line);
        true
    }

    /// An item put down, or given to one: gone with there; is it?
    pub(super) fn put_down(&mut self, map: &Map, u: usize, i: usize, at: At, line: usize) -> bool {
        let to = match at {
            At::Point(_) => "DropItemRange",
            At::Unit(w) if w != u && self.there_is(w) => if map.takes_back(&self.units.all[w]) { "PawnItemRange" } else { "GiveItemRange" },
            _ => return false,
        };
        if !self.item(i).droppable || !self.there_is(u) || self.orders.paused.contains_key(&u) || self.locked(map, u) {
            return false;
        }
        // (No order's told of.)
        self.take_up(u, Doing { at, item: Some(i), near: map.near(to), stage: Stage::Going, ..Doing::told(PUT) }, line);
        true
    }

    /// There with what it puts down, gives or uses; false: it's none.
    pub(super) fn there_with(&mut self, map: &Map, u: usize, d: &Doing, line: usize) {
        self.orders.doing.remove(&u);
        let Some(i) = d.item.filter(|i| self.item(*i).by.is_some_and(|b| b.0 == u)) else { return };
        // (The order's its still as it's told.)
        self.orders.doing.insert(u, Doing { stage: Stage::There, ..d.clone() });
        match d.at {
            At::Point(p) => self.let_go(i, Some(p), line),
            At::Unit(w) if self.pawns(map, u, i, w, line) => {}
            At::Unit(w) => {
                let at = self.units.all[w].at;
                self.let_go(i, Some(at), line);
                if self.item(i).by.is_none() && self.there_is(w) {
                    self.gets(map, w, i, None, line);
                }
            }
            _ => {}
        }
        if self.at_same(u, d.n) {
            self.orders.doing.remove(&u);
        }
    }

    /// An item to another slot, what's there to its.
    pub(super) fn moved_to(&mut self, map: &Map, u: usize, i: usize, slot: i64, line: usize) -> bool {
        if !(0..self.slots(map, u)).contains(&slot) || !self.there_is(u) || self.orders.paused.contains_key(&u) {
            return false;
        }
        self.tell_order(u, TO_SLOT + slot, At::Item(i), line);
        let Some((_, was)) = self.item(i).by.filter(|b| b.0 == u) else { return true };
        if let Some(other) = self.in_slot(u, slot).filter(|o| *o != i) {
            self.items.all[other].by = Some((u, was));
        }
        self.items.all[i].by = Some((u, slot as usize));
        self.held_again(u);
        true
    }

    /// An item used: its order taken; else why not.
    pub(super) fn use_item(&mut self, map: &Map, u: usize, i: usize, at: At, line: usize) -> Result<(), &'static str> {
        let Some((_, slot)) = self.item(i).by.filter(|b| b.0 == u) else { return Err("it isn't the unit's") };
        if !self.there_is(u) || self.orders.paused.contains_key(&u) || self.locked(map, u) {
            return Err("the unit takes no orders now");
        }
        let id = self.item(i).id.clone();
        let Some((ability, with)) = map.item_used(&id) else {
            if map.item_is(self.item(i).number(), "usable") {
                self.note(line, &format!("{}: what it's used with isn't known here (a corpse, what a map of the game's had none of): not used", map.object_name(self.item(i).number())));
                return Err("what it's used with isn't known here");
            }
            return Err("it has nothing to be used for");
        };
        if self.items.cooling.get(&i).is_some_and(|t| *t > self.timers.clock) {
            return Err("it isn't ready again yet");
        }
        let me = &self.units.all[u];
        if me.mana < map.at_level(me, &ability, "cost") {
            return Err("the unit hasn't the mana");
        }
        let whole = [me.life >= me.max[0], me.mana >= me.max[1]];
        let fits = match at {
            At::Nothing => match map.code_of(&ability) {
                "AIhe" if whole[0] => return Err("its life is whole"),
                "AIma" if whole[1] => return Err("its mana is whole"),
                "AIre" if whole == [true; 2] => return Err("its life and mana are whole"),
                _ => true,
            },
            At::Point(_) => with.contains('P'),
            At::Unit(w) => with.contains('T') && (self.there_is(w) || map.takes_dead(&ability) && !self.units.all[w].gone) && self.may(map, &ability, u, w),
            At::Item(_) => false,
        };
        if !fits {
            return Err("it isn't for that");
        }
        if !self.any_dead(map, u, &ability) {
            return Err("there's no one dead near");
        }
        let order = IN_SLOT + slot as i64;
        let d = Doing { of: Some(ability.clone()), item: Some(i), near: map.cast_range(&ability), at, stage: Stage::Going, ..Doing::told(order) };
        let n = self.take_up(u, d, line);
        self.tell_order(u, order, at, line);
        if !self.at_same(u, n) {
            return Ok(());
        }
        if !with.contains('I') && at == At::Nothing {
            // (Taken with nothing, it does nothing.)
            self.orders.doing.remove(&u);
            return Ok(());
        }
        if at == At::Nothing || self.orders.doing.get(&u).is_some_and(|d| self.way_left(u, d) <= 0.0 && self.turn_left(u, d).abs() < super::spells::FACED) {
            self.cast_now(map, u, line);
        }
        Ok(())
    }

    /// Its effect: a charge less, it and its like not ready for a while.
    pub(super) fn spend_item(&mut self, map: &Map, u: usize, i: usize, ability: &str) {
        let me = &mut self.units.all[u];
        me.mana = (me.mana - map.at_level(me, ability, "cost")).max(0.0);
        let cools = map.at_level(me, ability, "cool");
        let t = &mut self.items.all[i];
        // (One that had none is never at its last.)
        t.last = t.charges == 1 && map.item_is(t.number(), "perishable");
        t.charges = (t.charges - 1).max(0);
        self.held_again(u);
        if cools <= 0.0 || map.item_is(self.item(i).number(), "ignorecd") {
            return;
        }
        let till = self.timers.clock + cools;
        let group = map.item_text(self.item(i), "cooldownid");
        for (k, t) in self.items.all.iter().enumerate() {
            if t.by.is_some_and(|b| b.0 == u) && map.item_text(t, "cooldownid") == group {
                self.items.cooling.insert(k, till);
            }
        }
        self.items.groups.insert((u, group), till);
    }

    /// Used: told once its spell is over; gone with its last charge.
    pub(super) fn used(&mut self, u: usize, i: usize, line: usize) {
        self.tell_item(USE, u, i, line);
        if self.item(i).last && !self.item(i).gone {
            self.let_go(i, None, line);
            self.items.all[i].gone = true;
        }
    }

    /// Those it holds are ready; not what it's given later of their kinds.
    pub(super) fn items_ready(&mut self, u: usize, soon: f64) {
        let all = &self.items.all;
        self.items.cooling.iter_mut().filter(|(i, _)| all[**i].by.is_some_and(|b| b.0 == u)).for_each(|(_, t)| *t = t.min(soon));
    }

    /// What an item's ability does, where the game's tables say it all.
    pub(super) fn item_does(&mut self, map: &Map, u: usize, ability: &str, at: At, line: usize) {
        let code = map.code_of(ability).to_string();
        let [a, b, c] = ["dataa", "datab", "datac"].map(|f| map.at_level(&self.units.all[u], ability, f));
        let mends = match code.as_str() {
            "AIhe" | "AIha" => [a, 0.0],
            "AIma" | "AImr" => [0.0, a],
            "AIre" | "AIra" => [a, b],
            _ => [0.0; 2],
        };
        let me = &mut self.units.all[u];
        let owner = me.owner;
        match code.as_str() {
            "AIhe" | "AIma" | "AIre" => me.mended(mends),
            // (Those round it too.)
            "AIha" | "AImr" | "AIra" => {
                let (at, area) = (me.at, map.at_level(me, ability, "area"));
                for w in 0..self.units.all.len() {
                    let t = &self.units.all[w];
                    let near = (t.at[0] - at[0]).hypot(t.at[1] - at[1]) <= area;
                    if near && self.there_is(w) && self.may(map, ability, u, w) {
                        self.units.all[w].mended(mends);
                    }
                }
            }
            // (Over a while; a scroll's to those round it too.)
            "AIrg" => {
                let (at, area) = (me.at, map.at_level(me, ability, "area"));
                for w in 0..self.units.all.len() {
                    let t = &self.units.all[w];
                    let near = w == u || area > 0.0 && (t.at[0] - at[0]).hypot(t.at[1] - at[1]) <= area && self.may(map, ability, u, w);
                    if near && self.there_is(w) {
                        let lasts = map.at_level(t, ability, if map.is_type(t, 0) { "herodur" } else { "dur" });
                        self.pours(w, [a, b], lasts);
                    }
                }
            }
            // (Agility, intelligence, strength.)
            "AIam" | "AIim" | "AIsm" | "AIxm" => {
                for (stat, by) in [(1, a), (2, b), (0, c)].into_iter().filter(|s| s.1 != 0.0) {
                    let to = map.stat(me, stat, false) + by as i64;
                    map.set_stat(me, stat, to, false);
                }
            }
            "AIem" => {
                let xp = map.number_asked(me, "GetHeroXP").unwrap_or(0) + a as i64;
                self.learns(u, line, |map, t| map.set_xp(t, xp));
            }
            "AIlm" => {
                let level = map.number_asked(me, "GetHeroLevel").unwrap_or(0) + a as i64;
                self.learns(u, line, |map, t| map.set_level(t, level));
            }
            "AImi" => map.more_life(me, a as i64),
            "AIgo" => self.pay(owner, [-(a as i64), 0], line),
            "AIlu" => self.pay(owner, [0, -(a as i64)], line),
            _ if self.casts(map, u, ability, at, line) => {}
            _ => self.note(line, &format!("{}: what it does isn't followed here, but its events, its charges and its cooldown", map.ability_name(ability))),
        }
    }

    /// `EnumItemsInRect`.
    fn each_item(&mut self, v: &[Option<Val>], line: usize) {
        let sides = self.sides(v.first());
        let Some(r) = sides else {
            if !matches!(v.first(), Some(Some(Val::Null))) {
                self.note(line, "which items are there isn't known without the game: none here");
            }
            return;
        };
        // (One that's hidden is a point.)
        let within = |t: &Thing| {
            let wide = if t.visible { WIDE } else { 0.0 };
            t.at[0] - wide > r[0] && t.at[1] - wide > r[1] && t.at[0] + wide < r[2] && t.at[1] + wide < r[3]
        };
        let mut all: Vec<usize> = (0..self.items.all.len()).filter(|i| !self.item(*i).gone && !self.item(*i).spent && self.item(*i).by.is_none() && within(self.item(*i))).collect();
        // (By the ground's columns, up each: of the few seen, so.)
        all.sort_by(|a, b| {
            let [a, b] = [a, b].map(|i| self.item(*i).at);
            (a[0] / 128.0).floor().total_cmp(&(b[0] / 128.0).floor()).then(a[1].total_cmp(&b[1]))
        });
        let Some(Some(Val::Code(does))) = v.get(2) else { return };
        for i in all {
            if let Some(Some(Val::Code(f))) = v.get(1) {
                self.items.filtered.push(i);
                let is = self.condition(*f, line);
                self.items.filtered.pop();
                if !matches!(is, Some(Val::Bool(true))) {
                    continue;
                }
            }
            self.items.counted.push(i);
            self.apart(Some("an item's function"), |run| run.run(*does, Vec::new(), Vec::new(), line, None));
            self.items.counted.pop();
        }
    }

    /// The player's: a button of the inventory, its item used, dropped,
    /// moved (`use 2 u5`, `drop 2 100 200`, `drop 2 s4`: the slots from 0);
    /// why not.
    pub(super) fn handled(&mut self, text: &str) -> Option<&'static str> {
        let mut words = text.split(' ');
        let (does, slot) = (words.next().unwrap_or(""), words.next().and_then(|s| s.parse::<i64>().ok()).unwrap_or(-1));
        let to: Vec<&str> = words.collect();
        self.first_too();
        let Some(u) = self.focused() else { return Some("no one is selected") };
        if self.owner(u) != self.defs.viewer() {
            return Some("it isn't the player's");
        }
        let Some(i) = self.in_slot(u, slot) else { return Some("there's no item in it") };
        let map = self.defs.map()?;
        let at = match to[..] {
            [w] if w.starts_with('u') => w[1..].parse().map_or(At::Nothing, At::Unit),
            [x, y] => x.parse().ok().zip(y.parse().ok()).map_or(At::Nothing, |(x, y)| At::Point([x, y])),
            _ => At::Nothing,
        };
        if does == "use" {
            return self.use_item(map, u, i, at, 0).err();
        }
        let done = match to[..] {
            [s] if s.starts_with('s') => s[1..].parse().is_ok_and(|s| self.moved_to(map, u, i, s, 0)),
            _ => self.put_down(map, u, i, at, 0),
        };
        (!done).then_some("it can't be put there")
    }
}
