//! What fighting asks of the game's tables ([`crate::moves`]'s fights):
//! what damage is done of an attack's, what one killed is worth.

use super::*;

/// The attacks' kinds by `ATTACK_TYPE_...`, as `DamageBonus...` has them;
/// the armor's, as those lists do.
const ATTACKS: [&str; 7] = ["spells", "normal", "pierce", "siege", "magic", "chaos", "hero"];
const ARMORS: [&str; 8] = ["small", "medium", "large", "fort", "normal", "hero", "divine", "none"];
/// The kinds of damage nothing's done of to one immune to magic.
const MAGIC: [i64; 13] = [8, 9, 10, 13, 14, 15, 17, 18, 19, 20, 21, 24, 25];

impl Map {
    /// One of a constant's list, the last for those after it.
    fn one_of(&self, key: &str, i: usize) -> Option<f64> {
        let list = self.lists.get(&key.to_ascii_lowercase())?;
        list.get(i).or(list.last()).map(|v| f64::from(*v))
    }

    /// Is it invulnerable?
    pub(crate) fn safe(&self, u: &Stands) -> bool {
        self.abilities(u.placed()).iter().any(|a| self.code(a) == "Avul")
    }

    /// The upgrade its armor's of.
    pub(crate) fn armored(&self, u: &Stands) -> Option<String> {
        self.list(Kind::Unit, &u.placed().id, "upgrades").into_iter().find(|u| self.get(Kind::Upgrade, u, "class") == Some("armor"))
    }

    /// Its armor, with so many levels of the upgrade.
    pub(crate) fn armor(&self, u: &Stands, level: i64) -> f64 {
        let p = u.placed();
        let n = |key: &str| f64::from(self.number(Kind::Unit, &p.id, key));
        let agility = self.stats(p).map_or(0.0, |s| f64::from(self.constant("AgiDefenseBase", -2.0)) + (s[1] + self.more(p, 1)) as f64 * f64::from(self.constant("AgiDefenseBonus", 0.3)));
        n("def") + n("defup") * level as f64 + agility + self.bonus(p, "AIde") as f64
    }

    /// How much of damage done is taken: by the armor's kind, its amount.
    pub(crate) fn taken_of(&self, u: &Stands, attack: Option<i64>, damage: Option<i64>, level: i64) -> f64 {
        let attack = attack.and_then(|a| ATTACKS.get(a as usize)).copied().unwrap_or("chaos");
        let immune = self.abilities(u.placed()).iter().any(|a| matches!(self.code(a), "Amim" | "ACmi"));
        if immune && (attack == "magic" || damage.is_some_and(|d| MAGIC.contains(&d))) {
            return 0.0;
        }
        let kind = self.text(Kind::Unit, &u.placed().id, "deftype").to_ascii_lowercase();
        let by = ARMORS.iter().position(|k| *k == kind).and_then(|i| self.one_of(&format!("DamageBonus{attack}"), i)).unwrap_or(1.0);
        if damage != Some(4) {
            return by;
        }
        let armor = self.armor(u, level);
        let each = f64::from(self.constant("DefenseArmor", 0.06));
        by * if armor >= 0.0 { 1.0 / (1.0 + each * armor) } else { 2.0 - (1.0 - each).powf(-armor) }
    }

    /// The experience there is for one killed.
    pub(crate) fn worth(&self, u: &Stands) -> f64 {
        let id = &u.placed().id;
        let hero = is_hero(id);
        let level = if hero { i64::from(u.placed().unit.level.max(1)) } else { self.number(Kind::Unit, id, "level") as i64 };
        if level <= 0 || self.built(u) && !self.fights(u) && self.constant("BuildingKillsGiveExp", 0.0) == 0.0 {
            return 0.0;
        }
        let (name, or, a, b, c) = if hero { ("GrantHeroXP", 100.0, 1.0, 0.0, 100.0) } else { ("GrantNormalXP", 25.0, 1.0, 5.0, 5.0) };
        let n = |k: &str, or: f32| f64::from(self.constant(&format!("{name}Formula{k}"), or));
        let (a, b, c) = (n("A", a), n("B", b), n("C", c));
        let of = self.lists.get(&name.to_ascii_lowercase()).cloned().unwrap_or(vec![or]);
        let worth = (1..=level as usize).fold(0.0, |had, l| of.get(l - 1).map_or(had * a + l as f64 * b + c, |v| f64::from(*v)));
        worth * if self.is_type(u, 10) { f64::from(self.constant("SummonedKillFactor", 0.5)) } else { 1.0 }
    }

    /// How far its heroes have it; have those farther, if none's nearer?
    pub(crate) fn reach_of_xp(&self) -> f64 {
        f64::from(self.constant("HeroExpRange", 1200.0))
    }

    pub(crate) fn xp_anywhere(&self) -> bool {
        self.constant("GlobalExperience", 1.0) != 0.0
    }

    /// The part a hero of its level has of a creep's, of another's.
    pub(crate) fn xp_rate(&self, u: &Stands, creep: bool) -> f64 {
        let level = u.placed().unit.level.max(1) as usize;
        if creep { self.one_of("HeroFactorXP", level - 1).unwrap_or(100.0) / 100.0 } else { 1.0 }
    }

    /// The gold and lumber for killing it, the dice in the middle.
    pub(crate) fn bounty(&self, u: &Stands) -> [i64; 2] {
        ["", "lumber"].map(|of| {
            let n = |k: &str| f64::from(self.number(Kind::Unit, &u.placed().id, &format!("{of}bounty{k}")));
            (n("plus") + n("dice") * (n("sides") + 1.0) / 2.0) as i64
        })
    }
}
