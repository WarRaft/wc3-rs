//! What's left on a unit by what's cast on it ([`crate::moves`]'s casts),
//! and what it changes there.

use super::units::number_of;
use super::*;

/// What a spell leaves on a unit: its buff, what that changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Under {
    /// The buff's id, what `GetUnitAbilityLevel` answers to.
    pub buff: String,
    /// The ability's id: of one there's one on a unit.
    pub of: String,
    /// Parts added to its speed, its attacks' speed, its damage.
    pub speed: f64,
    pub haste: f64,
    pub much: f64,
    /// Damage added to its attacks, armor.
    pub flat: f64,
    pub armor: f64,
    /// A slow that wears off: what it is at first.
    pub wears: Option<f64>,
    /// It does nothing at all; stays; casts nothing; attacks no one.
    pub stuns: bool,
    pub roots: bool,
    pub mutes: bool,
    pub disarms: bool,
    /// Asleep till it's hurt.
    pub sleeps: bool,
    pub ethereal: bool,
    pub safe: bool,
    pub unseen: bool,
    /// No magic takes it.
    pub immune: bool,
    /// So much more damage (a part) is done to it.
    pub takes: f64,
    /// What it looks, and goes, as.
    pub shape: Option<String>,
    /// One that's bad for it.
    pub bad: bool,
}

impl Map {
    fn under<'a>(&self, u: &'a Stands) -> &'a [Under] {
        &u.placed().now.under
    }

    /// What's on it now.
    pub(crate) fn lies(&self, u: &mut Stands, all: Vec<Under>) {
        u.placed.now.under = all;
    }

    /// It does nothing: stunned, asleep.
    pub(crate) fn stunned(&self, u: &Stands) -> bool {
        self.under(u).iter().any(|b| b.stuns || b.sleeps)
    }

    /// It can't cast, or attack.
    pub(crate) fn muted(&self, u: &Stands) -> bool {
        self.under(u).iter().any(|b| b.mutes)
    }

    pub(crate) fn disarmed(&self, u: &Stands) -> bool {
        self.under(u).iter().any(|b| b.disarms || b.ethereal)
    }

    pub(crate) fn ethereal(&self, u: &Stands) -> bool {
        self.under(u).iter().any(|b| b.ethereal)
    }

    pub(crate) fn unseen(&self, u: &Stands) -> bool {
        let under_ground = |a: &String| self.code(a) == "Abur" && self.said_at(u, a, "unitid") == u.placed().id;
        self.under(u).iter().any(|b| b.unseen) || self.abilities(u.placed()).iter().any(under_ground)
    }

    /// How many are, of the good, of the bad.
    pub(crate) fn many_buffs(&self, u: &Stands, good: bool, bad: bool) -> i64 {
        self.under(u).iter().filter(|b| b.of != "timed").filter(|b| if b.bad { bad } else { good }).count() as i64
    }

    pub(crate) fn buffed(&self, u: &Stands, id: &str) -> bool {
        self.has_buff(u.placed(), id)
    }

    /// The icons of what's on it, as the panel has them: by their ids, the
    /// last first.
    pub(super) fn buff_icons(&self, u: &Placed) -> Vec<String> {
        let mut all: Vec<&str> = u.now.under.iter().filter(|b| b.of != "timed").map(|b| b.buff.as_str()).collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.dedup();
        all.into_iter().filter_map(|b| self.get(Kind::Buff, b, "buffart")).map(str::to_string).collect()
    }

    /// Is a buff on it?
    pub(super) fn has_buff(&self, u: &Placed, id: &str) -> bool {
        u.now.under.iter().any(|b| b.buff == id)
    }

    /// Of its buffs: the sum of one of the parts they add.
    pub(super) fn added(&self, u: &Stands, of: impl Fn(&Under) -> f64) -> f64 {
        self.under(u).iter().map(of).sum()
    }

    /// Its speed with what's on it: as a critter's, none, quicker or slower.
    pub(super) fn slowed(&self, u: &Stands, own: f64) -> f64 {
        let all = self.under(u);
        if all.iter().any(|b| b.roots) {
            return 0.0;
        }
        if let Some(shape) = all.iter().find_map(|b| b.shape.as_ref()) {
            return f64::from(self.number(Kind::Unit, shape, "spd"));
        }
        let by = self.added(u, |b| b.speed);
        if by == 0.0 || own <= 0.0 {
            return own;
        }
        let [least, most] = [("MinUnitSpeed", 150.0), ("MaxUnitSpeed", 400.0)].map(|(k, or)| f64::from(self.constant(k, or)));
        (own * (1.0 + by)).clamp(least.min(own), most.max(own))
    }

    /// How fast it walks now: one stunned doesn't.
    pub(crate) fn walks(&self, u: &Stands) -> f64 {
        if self.stunned(u) { 0.0 } else { self.speed(u) }
    }

    /// How much more (or none) of damage, of healing one ethereal has.
    pub(super) fn through(&self, u: &Stands, attack: &str) -> f64 {
        if !self.ethereal(u) {
            return 1.0;
        }
        const KINDS: [&str; 7] = ["normal", "pierce", "siege", "magic", "chaos", "spells", "hero"];
        let all = self.lists.get("etherealdamagebonus").map_or(&[0.0, 0.0, 0.0, 1.66, 0.0, 1.66, 0.0][..], |l| l);
        KINDS.iter().position(|k| *k == attack).and_then(|i| all.get(i)).map_or(1.0, |v| f64::from(*v))
    }

    pub(crate) fn healed_by(&self, u: &Stands) -> f64 {
        if self.ethereal(u) { f64::from(self.constant("EtherealHealBonus", 1.66)) } else { 1.0 }
    }

    /// The list of one of its fields at its level.
    pub(crate) fn said_all(&self, by: &Stands, ability: &str, key: &str) -> Vec<String> {
        let level = self.ability_level(by, number_of(ability)).max(1);
        self.list(Kind::Ability, ability, &format!("{key}{level}"))
    }

    pub(crate) fn number_of_unit(&self, u: &Stands, key: &str) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, key))
    }

    pub(crate) fn unit_level(&self, u: &Stands) -> i64 {
        self.number_of_unit(u, "level") as i64
    }

    /// Does no magic take it?
    pub(crate) fn immune(&self, u: &Stands) -> bool {
        self.abilities(u.placed()).iter().any(|a| matches!(self.code(a), "Amim" | "ACmi")) || self.under(u).iter().any(|b| b.immune)
    }

    /// An ability's buff: the first (or that) of its list.
    pub(crate) fn buff(&self, ability: &str, which: usize) -> String {
        let all = self.list(Kind::Ability, ability, "buffid1");
        all.get(which).or(all.first()).cloned().unwrap_or_else(|| format!("B{}", ability.get(1..).unwrap_or("")))
    }

    /// How long it lasts on one: a hero's less.
    pub(crate) fn lasts(&self, by: &Stands, ability: &str, on: &Stands) -> f64 {
        self.at_level(by, ability, if is_hero(on.placed().kind_id()) { "herodur" } else { "dur" })
    }

    /// The text of one of its fields at its level (a unit's id, a list's
    /// first).
    pub(crate) fn said_at(&self, by: &Stands, ability: &str, key: &str) -> String {
        let level = self.ability_level(by, number_of(ability)).max(1);
        self.list(Kind::Ability, ability, &format!("{key}{level}")).into_iter().next().unwrap_or_default()
    }

    /// How fast what it throws flies.
    pub(crate) fn thrown(&self, ability: &str) -> f64 {
        self.list(Kind::Ability, ability, "missilespeed").first().and_then(|s| s.parse().ok()).unwrap_or(0.0)
    }

    /// `FrostMoveSpeedDecrease`, `FrostAttackSpeedDecrease`.
    pub(crate) fn frost(&self) -> [f64; 2] {
        [("FrostMoveSpeedDecrease", 0.5), ("FrostAttackSpeedDecrease", 0.25)].map(|(k, or)| f64::from(self.constant(k, or)))
    }

    /// Another shape of it: its type; a hero's life is its own still, so
    /// much more.
    pub(crate) fn reshaped(&self, u: &mut Stands, id: &str, more: i64) {
        if !self.types.has(Kind::Unit, id) {
            return;
        }
        let name = self.text(Kind::Unit, id, "name").to_string();
        let keeps = is_hero(id).then_some(u.max[0] as i64 + more);
        let mut new = u.placed.clone();
        (new.id, new.name) = (id.to_string(), name);
        let now = self.life_and_mana(&new)[0][1];
        self.changed(u, keeps.is_some(), |p| {
            *p = new;
            p.now.more_life += keeps.map_or(0, |k| k - now);
        });
    }

    /// One summoned, one that's only its image.
    pub(crate) fn summoned(&self, u: &mut Stands, image: Option<f64>) {
        (u.placed.now.summoned, u.placed.now.image) = (true, image);
    }

    pub(crate) fn image(&self, u: &Stands) -> Option<f64> {
        u.placed().now.image
    }

    /// What turns it, dead, to an egg: not one that is one.
    pub(crate) fn egg_of(&self, u: &Stands) -> Option<String> {
        self.abilities(u.placed()).into_iter().find(|a| self.code(a) == "Aphx" && self.said_at(u, a, "dataa") == u.placed().id)
    }

    /// What makes a worker militia, and back.
    pub(crate) fn called_up(&self, u: &Stands) -> Option<String> {
        self.abilities(u.placed()).into_iter().find(|a| self.code(a) == "Amil")
    }

    /// One of these works turned on.
    pub(crate) fn lit(&self, u: &Stands, codes: &[&str]) -> Option<String> {
        self.orderable(u.placed()).into_iter().find(|a| codes.contains(&self.code(a)) && self.is_on(u, a))
    }

    /// What it casts by itself now.
    pub(crate) fn by_itself(&self, u: &Stands) -> Vec<String> {
        self.orderable(u.placed()).into_iter().filter(|a| self.auto(a) && self.is_on(u, a) && !self.toggles(a)).collect()
    }
}
