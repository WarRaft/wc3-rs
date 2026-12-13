//! What the script asks of a unit (`GetUnitState`, `IsUnitType` ...), for
//! the Console view's code ([`crate::moves`]): of what the game's tables
//! and the map say of it, as 1.26a answers (wc3-run's
//! `tests/maps/code-units`).

use super::*;

/// A unit as it stands: of the map's, or made by the code.
#[derive(Clone)]
pub(crate) struct Stands {
    placed: Placed,
    pub owner: i64,
    pub at: [f64; 2],
    pub facing: f64,
    pub life: f64,
    pub mana: f64,
    pub max: [f64; 2],
    pub data: i64,
    /// `RemoveUnit`'d.
    pub gone: bool,
}

fn id_of(id: i64) -> String {
    (id as u32).to_be_bytes().iter().map(|b| *b as char).collect()
}

fn number_of(id: &str) -> i64 {
    id.bytes().fold(0, |n, b| n << 8 | i64::from(b))
}

impl Map {
    /// The map's units, by their places in `war3mapUnits.doo`.
    pub(crate) fn standing(&self) -> Vec<Stands> {
        self.units.iter().map(|p| self.stands(p.clone())).collect()
    }

    fn stands(&self, placed: Placed) -> Stands {
        let [life, mana] = self.life_and_mana(&placed).map(|m| m.map(|v| v as f64));
        let of = &placed.unit;
        let (owner, at) = (i64::from(of.player), [of.placement.x, of.placement.y].map(f64::from));
        let facing = f64::from(of.placement.angle).to_degrees();
        // (Not whole, as the panel has it.)
        let now = if of.hp < 0 { life[0] } else { life[1] * f64::from(of.hp) / 100.0 };
        Stands { owner, at, facing, life: now, mana: mana[0], max: [life[1], mana[1]], data: 0, gone: false, placed }
    }

    /// `CreateUnit`'s; None: there's no such type.
    pub(crate) fn made(&self, owner: i64, id: i64, at: [f64; 2], facing: f64) -> Option<Stands> {
        let code = parser_rs::Rawcode((id as u32).to_be_bytes());
        let id = id_of(id);
        if !self.types.has(Kind::Unit, &id) {
            return None;
        }
        let mut unit = doo_rs::Unit::new(code, at[0] as f32, at[1] as f32, owner as u32);
        unit.placement.angle = facing.to_radians() as f32;
        let name = self.text(Kind::Unit, &id, "name").to_string();
        let mut s = self.stands(Placed { unit, id, name });
        (s.at, s.facing) = (at, facing);
        Some(s)
    }

    /// The one shown: `want`, else the viewer's first, else any.
    pub(crate) fn shown(&self, want: Option<usize>) -> Option<usize> {
        want.filter(|i| *i < self.units.len()).or_else(|| self.units.iter().position(|u| u.unit.player == self.viewer)).or((!self.units.is_empty()).then_some(0))
    }

    /// The one World Editor named so (`gg_unit_hfoo_0012`).
    pub(crate) fn named(&self, name: &str) -> Option<usize> {
        let (id, number) = name.strip_prefix("gg_unit_")?.rsplit_once('_')?;
        let number: i32 = number.parse().ok()?;
        self.units.iter().position(|u| u.unit.number == number && u.id == id)
    }

    /// Is it built (the map's script makes those first)?
    pub(crate) fn built(&self, u: &Stands) -> bool {
        self.number(Kind::Unit, &u.placed.id, "isbldg") == 1.0
    }

    pub(crate) fn object_name(&self, id: i64) -> String {
        self.name_of(&id_of(id))
    }

    /// Is a player the viewer's friend (None: not a player's)?
    pub(crate) fn friends(&self, a: i64, b: i64) -> bool {
        // (Neutral Passive is everyone's.)
        a == b || a == 15 || b == 15 || a < 12 && b < 12 && self.forces.iter().any(|f| f & 1 << a != 0 && f & 1 << b != 0)
    }

    fn item(&self, u: &Stands, slot: usize) -> Option<String> {
        u.placed.unit.items.iter().find(|i| i.0 as usize == slot).map(|i| i.1.to_string())
    }

    /// Has it anything in the slot?
    pub(crate) fn has_item(&self, u: &Stands, slot: usize) -> bool {
        self.item(u, slot).is_some()
    }

    /// An item's id, its charges, its name.
    pub(crate) fn item_is(&self, u: &Stands, slot: usize) -> Option<(i64, i64, String)> {
        let id = self.item(u, slot)?;
        Some((number_of(&id), self.number(Kind::Item, &id, "uses") as i64, self.name_of(&id)))
    }

    /// `IsUnitType`, by `unittype`'s number.
    pub(crate) fn is_type(&self, u: &Stands, kind: i64) -> bool {
        let id = &u.placed.id;
        let of = |t: &str| self.list(Kind::Unit, id, "type").iter().any(|k| k.eq_ignore_ascii_case(t));
        let fights = |yes: &dyn Fn(&str) -> bool| self.attacks(id).iter().any(|n| yes(&n.to_string()));
        let at = |t: &'static str| move |n: &str| self.list(Kind::Unit, id, &format!("targs{n}")).iter().any(|k| k == t);
        let melee = |n: &str| self.text(Kind::Unit, id, &format!("weaptp{n}")) == "normal";
        let built = self.built(u);
        let flies = self.text(Kind::Unit, id, "movetp") == "fly";
        match kind {
            0 => is_hero(id),
            1 => u.life <= 0.0,
            2 => built,
            3 => flies,
            4 => !built && !flies,
            5 => fights(&at("air")),
            6 => fights(&at("ground")),
            7 => fights(&melee),
            8 => fights(&|n| !melee(n)),
            9 => of("giant"),
            10 => of("summoned"),
            14 => of("undead"),
            15 => of("mechanical"),
            16 => of("peon"),
            17 => of("sapper"),
            18 => of("townhall"),
            19 => of("ancient"),
            20 => of("tauren"),
            26 => self.list(Kind::Unit, id, "abillist").iter().any(|a| matches!(self.code(a), "Amim" | "ACmi")),
            _ => false,
        }
    }

    /// A unit's number the script asks for by this native.
    pub(crate) fn number_asked(&self, u: &Stands, name: &str) -> Option<i64> {
        let id = &u.placed.id;
        let n = |key: &str| self.number(Kind::Unit, id, key) as i64;
        let level = i64::from(u.placed.unit.level.max(1));
        Some(match name {
            "GetUnitTypeId" => number_of(id),
            "GetHeroLevel" => if is_hero(id) { level } else { 0 },
            "GetUnitLevel" => if is_hero(id) { level } else { n("level") },
            "GetHeroXP" => {
                if !is_hero(id) {
                    return Some(0);
                }
                let of = |k: &str, or: f32| f64::from(self.constant(k, or));
                let (a, b, c) = (of("NeedHeroXPFormulaA", 1.0), of("NeedHeroXPFormulaB", 100.0), of("NeedHeroXPFormulaC", 0.0));
                let first = of("NeedHeroXP", 200.0);
                (2..=level).fold(0.0, |had, l| if l == 2 { first } else { had * a + l as f64 * b + c }) as i64
            }
            "GetHeroSkillPoints" => {
                let learnt: i64 = self.list(Kind::Unit, id, "heroabillist").iter().map(|a| self.level_of(u, a)).sum();
                if is_hero(id) { (level - learnt).max(0) } else { 0 }
            }
            "GetUnitFoodUsed" => n("fused"),
            "GetUnitFoodMade" => n("fmade"),
            "GetUnitPointValue" => n("points"),
            "UnitInventorySize" => {
                let all = self.list(Kind::Unit, id, "abillist");
                let has = all.iter().find(|a| self.code(a) == "AInv" && self.missing(&self.list(Kind::Ability, a, "requires"), &[]).is_empty());
                has.map_or(0, |a| self.number(Kind::Ability, a, "dataa1") as i64)
            }
            "GetUnitRace" => match self.text(Kind::Unit, id, "race") {
                "human" => 1,
                "orc" => 2,
                "undead" => 3,
                "nightelf" => 4,
                "demon" => 5,
                _ => 7,
            },
            _ => return None,
        })
    }

    /// A hero's strength, agility, intelligence; with its items'.
    pub(crate) fn stat(&self, u: &Stands, which: usize, more: bool) -> i64 {
        self.stats(&u.placed).map_or(0, |s| s[which] + if more { self.more(&u.placed, which) } else { 0 })
    }

    /// An ability's level, by its id or what it works by; 0: it has none.
    fn level_of(&self, u: &Stands, id: &str) -> i64 {
        if let Some(a) = u.placed.unit.abilities.iter().find(|a| a.0.to_string() == id) {
            return i64::from(a.2);
        }
        i64::from(self.list(Kind::Unit, &u.placed.id, "abillist").iter().any(|a| a == id || self.code(a) == id))
    }

    pub(crate) fn ability_level(&self, u: &Stands, id: i64) -> i64 {
        self.level_of(u, &id_of(id))
    }

    pub(crate) fn speed(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed.id, "spd"))
    }

    pub(crate) fn unit_name(&self, u: &Stands) -> String {
        u.placed.name.clone()
    }

    /// A hero's own name: the first of those the game picks of.
    pub(crate) fn proper_name(&self, u: &Stands) -> Option<String> {
        is_hero(&u.placed.id).then(|| self.list(Kind::Unit, &u.placed.id, "propernames").into_iter().next().unwrap_or_default())
    }

    #[cfg(test)]
    pub(crate) fn proper_names(&self, id: &str) -> Vec<String> {
        self.list(Kind::Unit, id, "propernames")
    }

    pub(crate) fn is_hero_id(&self, id: i64) -> bool {
        is_hero(&id_of(id))
    }
}
