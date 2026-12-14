//! Shops, for the Console view. As 1.26a has it (wc3-run's
//! `tests/maps/code-shops`): what one sells is ordered of it by its number,
//! for a player with a unit near; the order's told of the shop, then
//! SELL_ITEM or SELL, then the item's the buyer's. Each kind's stock is full
//! from the start, or with a `stockstart` one then; one more each
//! `stockregen`, from the first sold.
//! What the code adds is sold only where the shop has the ability for it
//! (`Asid`, `Asud`). An item given to a shop is sold back, for a part.

use super::events::Event;
use super::orders::At;
use super::*;
use crate::console::Map;
use crate::console::units::number_of;

const SELL: i64 = 269;
const CHANGE_OWNER: i64 = 270;
const SELL_ITEM: i64 = 271;
const PAWN: i64 = 277;
/// From a player's units' event to a unit's own.
const OWN: i64 = 17;
/// How often shops look who's near, the first after so much more.
const LOOKS: [f64; 2] = [2.0, 0.05];
/// What's in stock again is so a little after its time.
const LATE: f64 = 0.05;

#[derive(Debug, Clone)]
struct Stock {
    has: i64,
    most: i64,
    every: f64,
    /// When one more comes.
    next: Option<f64>,
}

impl Stock {
    fn now(&mut self, clock: f64) {
        while let Some(at) = self.next.filter(|at| *at <= clock) {
            self.has = (self.has + 1).min(self.most);
            self.next = (self.has < self.most && self.every > 0.0).then_some(at + self.every);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Shops {
    stocks: HashMap<(usize, String), Stock>,
    /// What the code has shops sell besides; no more.
    added: Vec<(Option<usize>, String)>,
    /// Units the code put elsewhere, when.
    put: HashMap<usize, f64>,
}

impl Run<'_> {
    /// A native of these; None: it's none.
    pub(super) fn shops(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let stocks = name.ends_with("Stock") && (name.starts_with("Add") || name.starts_with("Remove"));
        if !stocks && !name.starts_with("IssueNeutral") && !name.ends_with("TypeSlots") {
            return None;
        }
        let map = self.defs.map()?;
        if name.ends_with("TypeSlots") {
            return Some(None);
        }
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        if stocks {
            let all = name.contains("All");
            let (shop, at) = match v.first() {
                _ if all => (None, 0),
                Some(Some(Val::Unit(u))) => (Some(*u), 1),
                _ => return Some(None),
            };
            let Some(id) = int(at).map(crate::console::units::id_of) else {
                self.note(line, "what's sold isn't known without the game: the shops stay as they were");
                return Some(None);
            };
            let shops: Vec<usize> = (0..self.units.all.len()).filter(|u| shop.is_none_or(|s| s == *u) && map.sells_added(&self.units.all[*u], name.contains("Item"))).collect();
            self.shops.added.retain(|a| a.0 != shop || a.1 != id);
            for u in shops {
                self.shops.stocks.remove(&(u, id.clone()));
                if name.starts_with("Add") {
                    let (has, most) = (int(at + 1).unwrap_or(1), int(at + 2).unwrap_or(1).max(0));
                    let every = map.stock(&id)[1];
                    let has = has.clamp(0, most);
                    self.shops.added.push((Some(u), id.clone()));
                    self.shops.stocks.insert((u, id.clone()), Stock { has, most, every, next: (has < most && every > 0.0).then_some(self.timers.clock + every) });
                }
            }
            return Some(None);
        }
        // (At a place or a unit it's false, always.)
        if !name.starts_with("IssueNeutralImmediateOrder") {
            return Some(Some(Val::Bool(false)));
        }
        let (Some(Some(Val::Player(p))), Some(Some(Val::Unit(u)))) = (v.first(), v.get(1)) else {
            return Some(Some(Val::Bool(false)));
        };
        let id = match v.get(2) {
            Some(Some(Val::Int(id))) => *id,
            Some(Some(Val::Text(t))) => map.unit_called(t).unwrap_or(0),
            _ => {
                self.note(line, "what's bought isn't known without the game: nothing here");
                return Some(None);
            }
        };
        Some(Some(Val::Bool(self.buys(*p, *u, id, line).is_ok())))
    }

    /// A unit's put elsewhere by the code.
    pub(super) fn put_there(&mut self, u: usize) {
        self.shops.put.insert(u, self.timers.clock);
    }

    /// What a shop sells now, how much of it there is, when there's more.
    pub(super) fn goods(&self, u: usize) -> Vec<(String, i64, f64)> {
        let Some(map) = self.defs.map() else { return Vec::new() };
        let own = map.goods(&self.units.all[u]);
        let added = self.shops.added.iter().filter(|a| a.0 == Some(u)).map(|a| a.1.clone()).filter(|a| !own.contains(a)).collect::<Vec<_>>();
        own.into_iter()
            .chain(added)
            .map(|id| {
                let s = self.stock(map, u, &id);
                (id, s.has, s.next.unwrap_or(0.0))
            })
            .collect()
    }

    fn stock(&self, map: &Map, u: usize, id: &str) -> Stock {
        let mut s = self.shops.stocks.get(&(u, id.to_string())).cloned().unwrap_or_else(|| {
            let [most, every, start] = map.stock(id);
            Stock { has: if start > 0.0 { 0 } else { most as i64 }, most: most as i64, every, next: (start > 0.0).then_some(start + LATE) }
        });
        s.now(self.timers.clock);
        s
    }

    /// Is it the order of something this one sells?
    pub(super) fn sold_at(&self, u: usize, id: i64) -> bool {
        id > 0xff_ffff && self.there_is(u) && self.goods(u).iter().any(|g| number_of(&g.0) == id)
    }

    /// Bought for a player; else why not.
    pub(super) fn buys(&mut self, player: i64, u: usize, id: i64, line: usize) -> Result<(), &'static str> {
        let Some(map) = self.defs.map() else { return Err("there's no map") };
        if !self.sold_at(u, id) || self.works.busy(u) {
            return Err("it isn't sold there");
        }
        let name = crate::console::units::id_of(id);
        let mut stock = self.stock(map, u, &name);
        if stock.has <= 0 {
            return Err("there's none in stock");
        }
        let item = map.is_item(&name);
        let near = map.sells_within(&self.units.all[u]);
        let shop = self.units.all[u].clone();
        // (Shops look who's near each 2 s: not yet at one put there since.)
        let looked = ((self.timers.clock - LOOKS[1]) / LOOKS[0]).floor() * LOOKS[0] + LOOKS[1];
        let by = (0..self.units.all.len())
            .filter(|w| {
                let t = &self.units.all[*w];
                let far = (t.at[0] - shop.at[0]).hypot(t.at[1] - shop.at[1]);
                *w != u && self.shops.put.get(w).is_none_or(|at| *at < looked) && self.there_is(*w) && t.owner == player && !map.built(t) && far <= near && (!item || map.number_asked(t, "UnitInventorySize").unwrap_or(0) > 0)
            })
            // (Not the nearest: the most to the north, then to the east.)
            .max_by(|a, b| {
                let [p, q] = [*a, *b].map(|u| self.units.all[u].at);
                p[1].total_cmp(&q[1]).then(p[0].total_cmp(&q[0]))
            });
        let Some(by) = by.filter(|_| looked > 1.0) else { return Err("no one who could buy is near") };
        let price = map.price(&name);
        let has = self.resources_of(player);
        if price[0] > has[0] || price[1] > has[1] {
            return Err("the player hasn't what it costs");
        }
        if item && !map.item_is(id, "powerup") && !self.has_room(map, by) {
            return Err("who'd buy it has no place for it");
        }
        let need = if item { 0 } else { map.food_of(&name) };
        let [cap, used] = self.food_of(player);
        if need > 0 && used + need > cap {
            return Err("there's no food for it");
        }
        self.tell_order(u, id, At::Nothing, line);
        if !self.there_is(u) {
            return Ok(());
        }
        stock.has -= 1;
        if stock.next.is_none() && stock.every > 0.0 {
            stock.next = Some(self.timers.clock + stock.every + LATE);
        }
        self.shops.stocks.insert((u, name.clone()), stock);
        self.pay(player, price, line);
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(if item { SELL_ITEM } else { SELL }), "", u);
        e.data.extend([("GetTriggerPlayer", Val::Player(shop.owner)), ("GetSellingUnit", Val::Unit(u)), ("GetBuyingUnit", Val::Unit(by))]);
        if item {
            let Some(t) = map.item_made(id, self.units.all[by].at) else { return Ok(()) };
            self.items.all.push(t);
            let i = self.items.all.len() - 1;
            e.data.push(("GetSoldItem", Val::Item(i)));
            self.tell_of_unit(SELL_ITEM, SELL_ITEM + OWN, u, e, line);
            if !self.item(i).gone && self.item(i).by.is_none() && self.there_is(by) {
                self.gets(map, by, i, None, line);
            }
        } else {
            let was = self.eaten();
            let at = self.exit(u, None);
            let Some(new) = self.made_for(map, player, id, at, 270.0) else { return Ok(()) };
            self.units.all.push(new);
            let w = self.units.all.len() - 1;
            self.eaten_since(was, line);
            self.crossed();
            e.data.push(("GetSoldUnit", Val::Unit(w)));
            self.tell_of_unit(SELL, SELL + OWN, u, e, line);
            self.looks_at(w, 0.0);
        }
        Ok(())
    }

    fn has_room(&self, map: &Map, u: usize) -> bool {
        let size = map.number_asked(&self.units.all[u], "UnitInventorySize").unwrap_or(0);
        (0..size).any(|s| self.in_slot(u, s).is_none())
    }

    /// An item given to a shop: sold back, gone; false: it isn't taken so.
    pub(super) fn pawns(&mut self, map: &Map, u: usize, i: usize, shop: usize, line: usize) -> bool {
        if !map.takes_back(&self.units.all[shop]) || !self.item(i).pawnable {
            return false;
        }
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(PAWN), "", u);
        e.data.extend([("GetTriggerPlayer", Val::Player(self.owner(u).unwrap_or(0))), ("GetSellingUnit", Val::Unit(u)), ("GetBuyingUnit", Val::Unit(shop)), ("GetSoldItem", Val::Item(i))]);
        self.tell_of_unit(PAWN, PAWN + OWN, u, e, line);
        if self.item(i).gone || self.item(i).by.is_none_or(|b| b.0 != u) {
            return true;
        }
        let back = map.price(&self.item(i).id).map(|p| (p as f64 * map.pawned()) as i64);
        self.let_go(i, None, line);
        self.items.all[i].gone = true;
        self.pay(self.units.all[u].owner, back.map(|p| -p), line);
        true
    }

    /// Another player's now: told, if it is.
    pub(super) fn given_to(&mut self, u: usize, player: i64, line: usize) {
        let was = std::mem::replace(&mut self.units.all[u].owner, player);
        if was == player {
            return;
        }
        let mut e = Event::default();
        e.data = super::units::of_unit(Some(CHANGE_OWNER), "", u);
        e.data.extend([("GetTriggerPlayer", Val::Player(player)), ("GetChangingUnitPrevOwner", Val::Player(was))]);
        self.tell_of_unit(CHANGE_OWNER, CHANGE_OWNER + OWN, u, e, line);
    }
}
