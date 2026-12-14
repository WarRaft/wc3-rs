//! What shops sell ([`crate::moves`]'s shops).

use super::*;

impl Map {
    fn shop(&self, u: &Stands) -> Option<String> {
        self.abilities(u.placed()).into_iter().find(|a| matches!(self.code(a), "Aneu" | "Aall"))
    }

    /// What one sells: its own, to its player, what it needs there.
    pub(crate) fn goods(&self, u: &Stands) -> Vec<String> {
        if self.shop(u).is_none() {
            return Vec::new();
        }
        let id = &u.placed().id;
        let made = self.list(Kind::Unit, id, "makeitems").into_iter().filter(|i| self.number(Kind::Item, i, "checkdep") == 0.0 || self.wants(Kind::Item, i, 0).is_empty());
        self.list(Kind::Unit, id, "sellitems").into_iter().chain(self.list(Kind::Unit, id, "sellunits")).chain(made).collect()
    }

    /// Does it sell what the code adds?
    pub(crate) fn sells_added(&self, u: &Stands, items: bool) -> bool {
        self.shop(u).is_some() && self.abilities(u.placed()).iter().any(|a| self.code(a) == if items { "Asid" } else { "Asud" })
    }

    /// How near who buys is to be.
    pub(crate) fn sells_within(&self, u: &Stands) -> f64 {
        self.shop(u).map_or(0.0, |a| f64::from(self.number(Kind::Ability, &a, "dataa1")))
    }

    /// How many at most, how soon one more, when they first are.
    pub(crate) fn stock(&self, id: &str) -> [f64; 3] {
        let kind = self.kind_of(id).unwrap_or(Kind::Unit);
        ["stockmax", "stockregen", "stockstart"].map(|k| f64::from(self.number(kind, id, k)))
    }

    pub(crate) fn is_item(&self, id: &str) -> bool {
        self.types.has(Kind::Item, id)
    }

    pub(crate) fn price(&self, id: &str) -> [i64; 2] {
        let kind = self.kind_of(id).unwrap_or(Kind::Unit);
        ["goldcost", "lumbercost"].map(|k| self.number(kind, id, k) as i64)
    }

    /// Does it buy items back; for what part of their price?
    pub(crate) fn takes_back(&self, u: &Stands) -> bool {
        self.abilities(u.placed()).iter().any(|a| self.code(a) == "Apit")
    }

    pub(crate) fn pawned(&self) -> f64 {
        f64::from(self.constant("PawnItemRate", 0.5))
    }

    /// What's in a shop, for its card: how many, when there's more.
    pub(crate) fn stocked(p: &mut Placed, goods: Vec<(String, i64, f64)>) {
        p.now.goods = goods;
    }
}
