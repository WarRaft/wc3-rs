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
        self.abilities(u.placed()).iter().any(|a| self.code(a) == "Avul") || u.placed().now.under.iter().any(|b| b.safe)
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
        n("def") + n("defup") * level as f64 + agility + self.bonus(p, "AIde") as f64 + self.added(u, |b| b.armor)
    }

    /// How much of damage done is taken: by the armor's kind, its amount.
    pub(crate) fn taken_of(&self, u: &Stands, attack: Option<i64>, damage: Option<i64>, level: i64) -> f64 {
        let attack = attack.and_then(|a| ATTACKS.get(a as usize)).copied().unwrap_or("chaos");
        let immune = self.abilities(u.placed()).iter().any(|a| matches!(self.code(a), "Amim" | "ACmi"));
        if immune && (attack == "magic" || damage.is_some_and(|d| MAGIC.contains(&d))) {
            return 0.0;
        }
        let kind = self.text(Kind::Unit, &u.placed().id, "deftype").to_ascii_lowercase();
        let by = ARMORS.iter().position(|k| *k == kind).and_then(|i| self.one_of(&format!("DamageBonus{attack}"), i)).unwrap_or(1.0) * self.through(u, attack);
        if damage != Some(4) {
            return by;
        }
        let armor = self.armor(u, level);
        let each = f64::from(self.constant("DefenseArmor", 0.06));
        by * if armor >= 0.0 { 1.0 / (1.0 + each * armor) } else { 2.0 - (1.0 - each).powf(-armor) }
    }

    /// Which of its attacks is for this one; None: none is.
    pub(crate) fn weapon(&self, u: &Stands, to: &Stands) -> Option<u32> {
        if self.ethereal(to) && !self.attack_kind(u, 1).is_some_and(|k| k == 4) {
            return None;
        }
        let kind = self.aimed_as(to);
        self.attacks(&u.placed().id).into_iter().find(|n| self.list(Kind::Unit, &u.placed().id, &format!("targs{n}")).iter().any(|t| t == kind))
    }

    fn aimed_as(&self, to: &Stands) -> &'static str {
        if self.built(to) { "structure" } else if self.is_type(to, 3) { "air" } else { "ground" }
    }

    fn weapons(&self, u: &Stands, key: &str, n: u32) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, &format!("{key}{n}")))
    }

    pub(crate) fn range_of(&self, u: &Stands, n: u32) -> f64 {
        self.weapons(u, "rangen", n)
    }

    /// How much farther one may be gone as it hits.
    pub(crate) fn keeps(&self, u: &Stands, n: u32) -> f64 {
        self.weapons(u, "rngbuff", n)
    }

    /// How far it sees whom to attack.
    pub(crate) fn acquires(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, "acquire"))
    }

    /// Till it hits, after it, from one to another.
    pub(crate) fn swing(&self, u: &Stands, n: u32) -> [f64; 3] {
        ["dmgpt", "backsw", "cool"].map(|k| self.weapons(u, k, n))
    }

    /// How many times as fast it attacks: a hero's agility, its items.
    pub(crate) fn haste(&self, u: &Stands) -> f64 {
        let p = u.placed();
        let agility = self.stats(p).map_or(0.0, |s| (s[1] + self.more(p, 1)) as f64 * f64::from(self.constant("AgiAttackSpeedBonus", 0.02)));
        let items: f64 = self.adding(p).filter(|a| self.code(a) == "AIas").map(|a| f64::from(self.number(Kind::Ability, &a, "dataa1"))).sum();
        (1.0 + agility + items + self.added(u, |b| b.haste)).clamp(0.2, 5.0)
    }

    /// The upgrade its attack's of.
    pub(crate) fn arms(&self, u: &Stands) -> Option<String> {
        self.list(Kind::Unit, &u.placed().id, "upgrades").into_iter().find(|u| matches!(self.get(Kind::Upgrade, u, "class"), Some("melee" | "ranged" | "artillery")))
    }

    /// Is its damage of dice?
    pub(crate) fn rolls(&self, u: &Stands, n: u32) -> bool {
        self.weapons(u, "dice", n) > 0.0 && self.weapons(u, "sides", n) > 1.0
    }

    /// How much an attack does, the dice in the middle, with so many levels
    /// of the upgrade (a die each).
    pub(crate) fn blow(&self, u: &Stands, n: u32, level: i64) -> f64 {
        let p = u.placed();
        let main = ["STR", "AGI", "INT"].iter().position(|m| self.text(Kind::Unit, &p.id, "primary").eq_ignore_ascii_case(m));
        let stat = self.stats(p).zip(main).map_or(0.0, |(s, i)| (s[i] + self.more(p, i)) as f64 * f64::from(self.constant("StrAttackBonus", 1.0)));
        let own = self.weapons(u, "dmgplus", n) + (self.weapons(u, "dice", n) + level as f64) * (self.weapons(u, "sides", n) + 1.0) / 2.0 + stat;
        let all = own * (1.0 + self.added(u, |b| b.much)).max(0.0) + self.bonus(p, "AIat") as f64 + self.added(u, |b| b.flat);
        all * self.image(u).unwrap_or(1.0)
    }

    /// `ATTACK_TYPE_...` of it.
    pub(crate) fn attack_kind(&self, u: &Stands, n: u32) -> Option<i64> {
        let kind = self.text(Kind::Unit, &u.placed().id, &format!("atktype{n}")).to_ascii_lowercase();
        ATTACKS.iter().position(|a| *a == kind).map(|i| i as i64)
    }

    /// How fast what it shoots flies; 0: nothing's shot.
    pub(crate) fn missile(&self, u: &Stands, n: u32) -> f64 {
        if matches!(self.text(Kind::Unit, &u.placed().id, &format!("weaptp{n}")), "normal" | "instant") {
            return 0.0;
        }
        let all = self.list(Kind::Unit, &u.placed().id, "missilespeed");
        all.get(n as usize - 1).or(all.last()).and_then(|v| v.parse().ok()).unwrap_or(900.0)
    }

    /// Does it burst over where it falls?
    pub(crate) fn bursts(&self, u: &Stands, n: u32) -> bool {
        matches!(self.text(Kind::Unit, &u.placed().id, &format!("weaptp{n}")), "artillery" | "aline" | "msplash")
    }

    /// Over this one?
    pub(crate) fn bursts_on(&self, u: &Stands, n: u32, to: &Stands, friend: bool) -> bool {
        let all = self.list(Kind::Unit, &u.placed().id, &format!("splashtargs{n}"));
        let has = |k: &str| all.iter().any(|t| t == k);
        has(self.aimed_as(to)) && !(friend && has("enemy") || friend && has("enemies"))
    }

    /// How much of it one so far has.
    pub(crate) fn burst_part(&self, u: &Stands, n: u32, far: f64) -> f64 {
        [("farea", None), ("harea", Some("hfact")), ("qarea", Some("qfact"))].into_iter().find(|(a, _)| far <= self.weapons(u, a, n)).map_or(0.0, |(_, p)| p.map_or(1.0, |p| self.weapons(u, p, n)))
    }

    /// How far one hit calls those of its side.
    pub(crate) fn calls(&self, creep: bool) -> f64 {
        f64::from(self.constant(if creep { "CreepCallForHelp" } else { "CallForHelp" }, 600.0))
    }

    /// The immolation it's lit: which, its damage and mana a second, how far.
    pub(crate) fn burning(&self, u: &Stands) -> Option<(String, [f64; 3])> {
        let p = u.placed();
        let learned = self.list(Kind::Unit, &p.id, "heroabillist").into_iter().filter(|a| self.learned(p, a) > 0);
        let a = self.abilities(p).into_iter().chain(learned).find(|a| self.code(a) == "AEim" && self.is_on(u, a) || matches!(self.code(a), "Apig" | "ANpi"))?;
        let mut of = ["dataa", "datab", "area"].map(|k| self.at_level(u, &a, k));
        if self.code(&a) != "AEim" {
            of[1] = 0.0;
        }
        Some((a, of))
    }

    /// Does it burn all the time (an infernal)?
    pub(crate) fn always_burns(&self, u: &Stands) -> bool {
        self.list(Kind::Unit, u.placed().kind_id(), "abillist").iter().any(|a| matches!(self.code(a), "Apig" | "ANpi"))
    }

    /// It's out, its mana spent.
    pub(crate) fn douse(&self, u: &mut Stands) {
        if let Some((a, _)) = self.burning(u) {
            self.turn(u, &a, false);
        }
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
