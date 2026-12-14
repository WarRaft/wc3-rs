//! What the script asks of a unit (`GetUnitState`, `IsUnitType` ...), for
//! the Console view's code ([`crate::moves`]): of what the game's tables
//! and the map say of it, as 1.26a answers (wc3-run's
//! `tests/maps/code-units`).

use super::*;
use parser_rs::Rawcode;

/// A unit as it stands: of the map's, or made by the code.
#[derive(Clone)]
pub(crate) struct Stands {
    pub(super) placed: Placed,
    pub owner: i64,
    pub at: [f64; 2],
    pub facing: f64,
    pub life: f64,
    pub mana: f64,
    pub max: [f64; 2],
    pub data: i64,
    /// Its speed, when the code has set it.
    pub speed: Option<f64>,
    /// `RemoveUnit`'d.
    pub gone: bool,
}

/// An item: on the ground, or a unit's.
#[derive(Debug, Clone)]
pub(crate) struct Thing {
    pub id: String,
    pub charges: i64,
    /// Whose, in which slot.
    pub by: Option<(usize, usize)>,
    pub at: [f64; 2],
    /// `RemoveItem`'d.
    pub gone: bool,
    /// A tome taken, being told of; what it does done (it lies there yet).
    pub taking: bool,
    pub spent: bool,
    /// Its last charge is used.
    pub last: bool,
    pub life: f64,
    pub player: i64,
    pub data: i64,
    pub visible: bool,
    /// Invulnerable.
    pub safe: bool,
    pub droppable: bool,
    pub pawnable: bool,
}

impl Stands {
    pub(crate) fn placed(&self) -> &Placed {
        &self.placed
    }

    /// Life and mana given back to it.
    pub(crate) fn mended(&mut self, by: [f64; 2]) {
        self.life = (self.life + by[0]).min(self.max[0]);
        self.mana = (self.mana + by[1]).min(self.max[1]);
    }
}

/// What the tables say a type has back a second.
#[derive(Debug)]
pub(crate) struct Healing {
    pub life: f64,
    /// `always`, `night`, `day`, `blight`.
    pub when: String,
    pub mana: f64,
    /// Its own abilities that heal, its auras.
    of: Vec<String>,
}

/// What heals: its own life, its mana by a part; auras.
const HEALS: [&str; 2] = ["Arel", "AIrm"];
const AURAS: [&str; 4] = ["AHab", "AUau", "Aoar", "Aarm"];

impl Thing {
    pub(crate) fn number(&self) -> i64 {
        number_of(&self.id)
    }
}

pub(crate) fn id_of(id: i64) -> String {
    (id as u32).to_be_bytes().iter().map(|b| *b as char).collect()
}

fn rawcode(id: i64) -> Rawcode {
    Rawcode((id as u32).to_be_bytes())
}

pub(crate) fn number_of(id: &str) -> i64 {
    id.bytes().fold(0, |n, b| n << 8 | i64::from(b))
}

impl Map {
    /// The map's units, by their places in `war3mapUnits.doo`.
    pub(crate) fn standing(&self) -> Vec<Stands> {
        self.units.iter().map(|p| self.stands(p.clone())).collect()
    }

    fn stands(&self, mut placed: Placed) -> Stands {
        // (Not whole, as the panel has it.)
        let hp = std::mem::replace(&mut placed.unit.hp, -1);
        let [life, mana] = self.life_and_mana(&placed).map(|m| m.map(|v| v as f64));
        let of = &placed.unit;
        let (owner, at) = (i64::from(of.player), [of.placement.x, of.placement.y].map(f64::from));
        let facing = f64::from(of.placement.angle).to_degrees();
        let now = if hp < 0 { life[0] } else { life[1] * f64::from(hp) / 100.0 };
        // What its stats were set to adds to its level's.
        if let Some(set) = self.stats(&placed) {
            placed.unit.stats = [0; 3];
            let own = self.stats(&placed).unwrap_or(set);
            placed.now.raised = std::array::from_fn(|i| set[i] - own[i]);
        }
        Stands { owner, at, facing, life: now, mana: mana[0], max: [life[1], mana[1]], data: 0, speed: None, gone: false, placed }
    }

    /// The units as the console has them after the code: not one gone, nor
    /// dead (a hero still is).
    pub(crate) fn after(&self, all: &[Stands], things: &[Thing]) -> Vec<Placed> {
        let there = |s: &&Stands| !s.gone && (s.life > 0.0 || is_hero(&s.placed.id));
        all.iter()
            .enumerate()
            .map(|(i, s)| {
                let mut p = s.placed.clone();
                p.index = i;
                p.unit.player = s.owner as u32;
                [p.unit.placement.x, p.unit.placement.y] = s.at.map(|v| v as f32);
                p.now.has = Some([s.life, s.mana]);
                p.now.charges = things.iter().filter_map(|t| t.by.filter(|b| b.0 == i).map(|b| (b.1 as u32, t.charges))).collect();
                (s, p)
            })
            .filter(|(s, _)| there(s))
            .map(|(_, p)| p)
            .collect()
    }

    /// The items the units are placed with.
    pub(crate) fn things(&self, all: &[Stands]) -> Vec<Thing> {
        let of = |(u, s): (usize, &Stands)| s.placed.unit.items.iter().map(|(slot, id)| self.thing(&id.to_string(), Some((u, *slot as usize)), s.at)).collect::<Vec<_>>();
        all.iter().enumerate().flat_map(of).collect()
    }

    fn thing(&self, id: &str, by: Option<(usize, usize)>, at: [f64; 2]) -> Thing {
        let n = |key: &str| self.number(Kind::Item, id, key);
        let is = |key: &str| n(key) == 1.0;
        Thing {
            id: id.into(),
            charges: n("uses") as i64,
            by,
            at,
            gone: false,
            taking: false,
            spent: false,
            last: false,
            life: f64::from(n("hp")),
            player: 15,
            data: 0,
            visible: true,
            safe: false,
            droppable: is("droppable"),
            pawnable: is("pawnable"),
        }
    }

    /// `CreateItem`'s; None: there's no such type.
    pub(crate) fn item_made(&self, id: i64, at: [f64; 2]) -> Option<Thing> {
        let id = id_of(id);
        self.types.has(Kind::Item, &id).then(|| self.thing(&id, None, at))
    }

    /// Is it used as it's taken (a tome, a rune)?
    pub(crate) fn used_at_once(&self, t: &Thing) -> bool {
        self.number(Kind::Item, &t.id, "powerup") == 1.0
    }

    /// What its table says of an item, by the column.
    pub(crate) fn item_is(&self, id: i64, key: &str) -> bool {
        self.number(Kind::Item, &id_of(id), key) == 1.0
    }

    pub(crate) fn item_text(&self, t: &Thing, key: &str) -> String {
        self.text(Kind::Item, &t.id, key).into()
    }

    pub(crate) fn item_level(&self, t: &Thing) -> i64 {
        self.number(Kind::Item, &t.id, "level") as i64
    }

    /// Its `itemtype`'s number.
    pub(crate) fn item_class(&self, t: &Thing) -> i64 {
        let all = ["Permanent", "Charged", "PowerUp", "Artifact", "Purchasable", "Campaign", "Miscellaneous"];
        let class = self.text(Kind::Item, &t.id, "class");
        all.iter().position(|c| c.eq_ignore_ascii_case(class)).unwrap_or(7) as i64
    }

    pub(crate) fn item_abilities(&self, id: &str) -> Vec<String> {
        self.list(Kind::Item, id, "abillist")
    }

    /// The ability an item's used for, and what with (`I` nothing, `P` a
    /// point, `T` a unit); None: none, or it isn't known.
    pub(crate) fn item_used(&self, id: &str) -> Option<(String, &'static str)> {
        if self.number(Kind::Item, id, "usable") != 1.0 {
            return None;
        }
        self.item_abilities(id).into_iter().find_map(|a| {
            let with = crate::moves::orders::of_item(self.code(&a))?.split(' ').next()?;
            Some((a, with))
        })
    }

    /// How near a unit comes to an item, or to put one down.
    pub(crate) fn near(&self, range: &str) -> f64 {
        f64::from(self.constant(range, if range == "DropItemRange" { 100.0 } else { 150.0 }))
    }

    /// The most life it can have, lastingly more.
    pub(crate) fn more_life(&self, s: &mut Stands, by: i64) {
        self.changed(s, true, |p| p.now.more_life += by);
    }

    /// What its player's upgrades give it of life (`rhpx`, a part of its
    /// own: `rhpo`), of mana (`rmnx`).
    pub(crate) fn rises_by(&self, s: &mut Stands, techs: &HashMap<(i64, String), i32>) {
        let id = s.placed.id.clone();
        let mut by = [0.0; 2];
        for u in self.list(Kind::Unit, &id, "upgrades") {
            let level = self.tech(s.owner, number_of(&u), techs).1;
            for i in 1..=4 {
                let n = |key: &str| f64::from(self.number(Kind::Upgrade, &u, &format!("{key}{i}")));
                let much = n("base") + n("mod") * (level - 1) as f64;
                match self.text(Kind::Upgrade, &u, &format!("effect{i}")) {
                    _ if level <= 0 => {}
                    "rhpx" => by[0] += much,
                    "rhpo" => by[0] += much * f64::from(self.number(Kind::Unit, &id, "hp")),
                    "rmnx" if s.max[1] > 0.0 => by[1] += much,
                    _ => {}
                }
            }
        }
        let by = by.map(|n| n.round() as i64);
        if by != s.placed.now.risen {
            self.changed(s, false, |p| p.now.risen = by);
        }
    }

    pub(crate) fn healing(&self, id: &str) -> Healing {
        let n = |key: &str| f64::from(self.number(Kind::Unit, id, key));
        let heals = |a: &String| HEALS.contains(&self.code(a)) || AURAS.contains(&self.code(a));
        let of = ["abillist", "heroabillist"].iter().flat_map(|k| self.list(Kind::Unit, id, k)).filter(heals).collect();
        Healing { life: n("regenhp"), when: self.text(Kind::Unit, id, "regentype").to_ascii_lowercase(), mana: n("regenmana"), of }
    }

    /// Those of a unit's abilities that heal: its type's, its items', given.
    fn healers(&self, u: &Stands, own: &Healing) -> Vec<String> {
        let placed = &u.placed;
        let had = own.of.iter().filter(|a| !placed.now.taken.contains(a) && (!is_hero(&placed.id) || !self.list(Kind::Unit, &placed.id, "heroabillist").contains(a) || self.learned(placed, a) > 0)).cloned();
        let more: Vec<String> = if placed.unit.items.is_empty() && placed.now.given.is_empty() { Vec::new() } else { self.adding(placed).filter(|a| HEALS.contains(&self.code(a)) || AURAS.contains(&self.code(a))).collect() };
        had.chain(more).collect()
    }

    pub(crate) fn auras(&self, u: &Stands, own: &Healing) -> Vec<String> {
        if own.of.is_empty() && u.placed.unit.items.is_empty() && u.placed.now.given.is_empty() {
            return Vec::new();
        }
        let mut all = self.healers(u, own);
        all.retain(|a| AURAS.contains(&self.code(a)));
        all.sort();
        all.dedup();
        all
    }

    /// The life and mana a unit has back a second by itself (`when`: its
    /// kind's time or place is now). A paused hero has none of its
    /// strength's and intelligence's.
    pub(crate) fn heals(&self, u: &Stands, own: &Healing, when: bool, paused: bool) -> [f64; 2] {
        let hero = is_hero(&u.placed.id);
        let [strong, clever] = [(0, "StrRegenBonus"), (2, "IntRegenBonus")].map(|(i, k)| if hero { self.stat(u, i, true) as f64 * f64::from(self.constant(k, 0.05)) } else { 0.0 });
        let mut life = if when { own.life } else { 0.0 };
        // (The 0.01 most heroes have isn't there, but in what's a part of it.)
        let mut mana = if own.mana > 0.0101 { own.mana } else { 0.0 };
        if !paused {
            (life, mana) = (life + strong, mana + clever);
        }
        for a in self.healers(u, own) {
            let n = |key: &str| self.at_level(u, &a, key);
            match self.code(&a) {
                "Arel" => life += n("dataa"),
                "AIrm" => mana += n("dataa") * (own.mana + clever),
                // (Its own aura's at once.)
                _ => {}
            }
        }
        [life, mana]
    }

    /// A hero come back has the mana it's made with.
    pub(crate) fn mana_at_first(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed.id, "mana0")).min(u.max[1])
    }

    /// A day's length in seconds, in hours; its dawn, its dusk.
    pub(crate) fn day(&self) -> (f64, f64, f64, f64) {
        let n = |key: &str, or: f32| f64::from(self.constant(key, or));
        (n("DayLength", 480.0), n("DayHours", 24.0), n("Dawn", 6.0), n("Dusk", 18.0))
    }

    /// A unit's items are now these.
    pub(crate) fn holds(&self, s: &mut Stands, u: usize, things: &[Thing]) {
        let all: Vec<(u32, Rawcode)> = things.iter().filter_map(|t| t.by.filter(|b| b.0 == u).map(|b| (b.1 as u32, rawcode(t.number())))).collect();
        self.changed(s, false, |p| p.unit.items = all);
    }

    /// Something of a unit changed: its life and mana stay as great a part
    /// of what they can be, whole, or (`grows`: a level, a lasting bonus) have as
    /// much added as that has.
    pub(super) fn changed(&self, s: &mut Stands, grows: bool, change: impl FnOnce(&mut Placed)) {
        change(&mut s.placed);
        let most = self.life_and_mana(&s.placed).map(|m| m[1] as f64);
        let dead = s.life <= 0.0;
        for (i, (now, least)) in [(&mut s.life, 1.0), (&mut s.mana, 0.0)].into_iter().enumerate() {
            let was = s.max[i];
            *now = if grows { (*now + most[i] - was).max(least) } else if was > 0.0 && most[i] != was { (*now * most[i] / was).round() } else { *now };
        }
        if dead {
            s.life = 0.0;
        }
        s.max = most;
    }

    /// The experience a level starts at.
    fn xp_at(&self, level: i64) -> i64 {
        let of = |k: &str, or: f32| f64::from(self.constant(k, or));
        let (a, b, c) = (of("NeedHeroXPFormulaA", 1.0), of("NeedHeroXPFormulaB", 100.0), of("NeedHeroXPFormulaC", 0.0));
        let first = of("NeedHeroXP", 200.0);
        (2..=level).fold(0.0, |had, l| if l == 2 { first } else { had * a + l as f64 * b + c }) as i64
    }

    fn xp(&self, u: &Placed) -> i64 {
        u.now.xp.unwrap_or_else(|| self.xp_at(i64::from(u.unit.level.max(1))))
    }

    /// How much of its level a hero has gone through.
    pub(super) fn risen(&self, u: &Placed) -> f32 {
        let level = i64::from(u.unit.level.max(1));
        let (from, to) = (self.xp_at(level), self.xp_at(level + 1));
        (self.xp(u) - from) as f32 / (to - from).max(1) as f32
    }

    fn levelled(&self, s: &mut Stands, level: i64) {
        let points = self.points(&s.placed) + level - i64::from(s.placed.unit.level.max(1));
        let xp = self.xp_at(level);
        self.changed(s, true, |p| {
            p.unit.level = level as u32;
            p.now.points = Some(points.max(0));
            p.now.xp = Some(xp);
        });
    }

    /// `SetHeroLevel`: only up.
    pub(crate) fn set_level(&self, s: &mut Stands, level: i64) {
        // (The first level's experience is the second's there.)
        let level = if level <= 1 && self.xp(&s.placed) < self.xp_at(2) { 2 } else { level };
        let level = level.min(self.constant("MaxHeroLevel", 10.0) as i64);
        if is_hero(&s.placed.id) && level > i64::from(s.placed.unit.level.max(1)) {
            self.levelled(s, level);
        }
    }

    /// `UnitStripHeroLevel`; had it any to take?
    pub(crate) fn strip_level(&self, s: &mut Stands, by: i64) -> bool {
        let level = i64::from(s.placed.unit.level.max(1));
        let to = (level - by).max(1);
        let does = is_hero(&s.placed.id) && by > 0 && to < level;
        if does {
            self.levelled(s, to);
        }
        does
    }

    /// `SetHeroXP`: only up.
    pub(crate) fn set_xp(&self, s: &mut Stands, xp: i64) {
        let now = i64::from(s.placed.unit.level.max(1));
        let most = (self.constant("MaxHeroLevel", 10.0) as i64).max(now);
        if !is_hero(&s.placed.id) || xp <= self.xp(&s.placed) || now == most {
            return;
        }
        let level = (now..=most).take_while(|l| *l == now || self.xp_at(*l) <= xp).last().unwrap_or(now);
        if level > now {
            self.levelled(s, level);
        }
        s.placed.now.xp = Some(xp);
    }

    pub(crate) fn add_points(&self, s: &mut Stands, by: i64) -> bool {
        let hero = is_hero(&s.placed.id);
        if hero {
            s.placed.now.points = Some((self.points(&s.placed) + by).max(0));
        }
        hero
    }

    /// `SetHeroStr` (0), `...Agi` (1), `...Int` (2).
    pub(crate) fn set_stat(&self, s: &mut Stands, which: usize, to: i64, lasts: bool) {
        if let Some(now) = self.stats(&s.placed) {
            self.changed(s, lasts, |p| p.now.raised[which] += to - now[which]);
        }
    }

    /// The hero's level an ability's next asks for.
    pub(super) fn level_for(&self, ability: &str, learned: i64) -> f32 {
        let skip = Some(self.number(Kind::Ability, ability, "levelskip")).filter(|s| *s > 0.0).unwrap_or(self.constant("HeroAbilityLevelSkip", 2.0));
        self.number(Kind::Ability, ability, "reqlevel").max(1.0) + learned as f32 * skip
    }

    /// `SelectHeroSkill`: learnt if it may be.
    pub(crate) fn learn(&self, s: &mut Stands, id: i64) {
        let id = id_of(id);
        let learned = i64::from(self.learned(&s.placed, &id));
        let points = self.points(&s.placed);
        let has = self.list(Kind::Unit, &s.placed.id, "heroabillist").contains(&id);
        if has && points > 0 && (learned as f32) < self.number(Kind::Ability, &id, "levels") && s.placed.unit.level.max(1) as f32 >= self.level_for(&id, learned) {
            self.put_level(s, &id, learned + 1);
            s.placed.now.points = Some(points - 1);
        }
    }

    /// An ability turned on, or off.
    pub(crate) fn turn(&self, s: &mut Stands, id: &str, on: bool) {
        let level = self.level_of(s, id).max(1);
        self.put_level(s, id, level);
        s.placed.unit.abilities.iter_mut().filter(|a| a.0.to_string() == id).for_each(|a| a.1 = u32::from(on) as _);
    }

    /// What it's at, as the console shows it: the button lit, what it
    /// makes.
    pub(crate) fn at_it(p: &mut Placed, (lit, work): (String, crate::moves::making::AtWork)) {
        (p.now.lit, p.now.work) = (Some(lit), work);
    }

    fn put_level(&self, s: &mut Stands, id: &str, level: i64) {
        // (A hero's points are what they were.)
        let points = self.points(&s.placed);
        if is_hero(&s.placed.id) {
            s.placed.now.points = Some(points);
        }
        let all = &mut s.placed.unit.abilities;
        match all.iter_mut().find(|a| a.0.to_string() == id) {
            Some(a) => a.2 = level as u32,
            None => all.push((rawcode(number_of(id)), 0, level as u32)),
        }
    }

    /// `SetUnitAbilityLevel`: the level it has after.
    pub(crate) fn set_ability_level(&self, s: &mut Stands, id: i64, to: impl Fn(i64) -> i64) -> i64 {
        let now = self.ability_level(s, id);
        if now == 0 {
            return 0;
        }
        let id = id_of(id);
        let to = to(now).clamp(1, (self.number(Kind::Ability, &id, "levels") as i64).max(1));
        self.put_level(s, &id, to);
        to
    }

    /// `UnitAddAbility`; false: it has it, or there's none such.
    pub(crate) fn give(&self, s: &mut Stands, id: i64) -> bool {
        let does = self.ability_level(s, id) == 0 && self.types.has(Kind::Ability, &id_of(id));
        if does {
            let id = id_of(id);
            self.changed(s, false, |p| {
                p.now.taken.retain(|a| *a != id);
                p.now.given.push(id);
            });
        }
        does
    }

    /// `UnitRemoveAbility`; had it it?
    pub(crate) fn take(&self, s: &mut Stands, id: i64) -> bool {
        let does = self.ability_level(s, id) > 0;
        if does {
            let id = id_of(id);
            let points = self.points(&s.placed);
            self.changed(s, false, |p| {
                if is_hero(&p.id) {
                    p.now.points = Some(points);
                }
                p.unit.abilities.retain(|a| a.0.to_string() != id);
                p.now.given.retain(|a| *a != id);
                p.now.taken.push(id);
            });
        }
        does
    }

    /// `CreateUnit`'s; None: there's no such type.
    pub(crate) fn made(&self, owner: i64, id: i64, at: [f64; 2], facing: f64) -> Option<Stands> {
        let code = rawcode(id);
        let id = id_of(id);
        if !self.types.has(Kind::Unit, &id) {
            return None;
        }
        let mut unit = doo_rs::Unit::new(code, at[0] as f32, at[1] as f32, owner as u32);
        unit.placement.angle = facing.to_radians() as f32;
        let name = self.text(Kind::Unit, &id, "name").to_string();
        let mut s = self.stands(Placed { unit, id, name, index: 0, now: Now::default() });
        (s.at, s.facing) = (at, facing);
        Some(s)
    }

    /// The one shown: `want`, else the viewer's first, else any.
    pub(crate) fn shown(&self, want: Option<usize>) -> Option<usize> {
        want.and_then(|i| self.units.iter().position(|u| u.index == i)).or_else(|| self.units.iter().position(|u| u.unit.player == self.viewer)).or((!self.units.is_empty()).then_some(0))
    }

    /// The selected in the panel's order: the greater priority (`prio`)
    /// first, then by type, the same as they're selected.
    pub(crate) fn panel_sort<'a, T>(&self, all: &mut [T], of: impl Fn(&T) -> &'a Placed) {
        all.sort_by(|a, b| {
            let [a, b] = [a, b].map(|u| (self.number(Kind::Unit, &of(u).id, "prio"), &of(u).id));
            b.0.total_cmp(&a.0).then(a.1.cmp(b.1))
        });
    }

    /// Have two that aren't one their turn in the panel together? (A hero
    /// has its own.)
    pub(crate) fn one_turn(&self, a: &Placed, b: &Placed) -> bool {
        a.id == b.id && !is_hero(&a.id)
    }

    /// Is a player in the game?
    pub(crate) fn plays(&self, player: i64) -> bool {
        self.players.contains(&player)
    }

    /// The most food the units can give.
    pub(crate) fn food_ceiling(&self) -> i64 {
        self.constant("FoodCeiling", 100.0) as i64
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
            10 => of("summoned") || u.placed.now.summoned,
            11 => u.placed.now.under.iter().any(|b| b.stuns),
            13 => u.placed.now.under.iter().any(|b| b.roots),
            22 => u.placed.now.under.iter().any(|b| b.shape.is_some()),
            23 => u.placed.now.under.iter().any(|b| b.sleeps),
            25 => self.ethereal(u),
            14 => of("undead"),
            15 => of("mechanical"),
            16 => of("peon"),
            17 => of("sapper"),
            18 => of("townhall"),
            19 => of("ancient"),
            20 => of("tauren"),
            26 => self.abilities(&u.placed).iter().any(|a| matches!(self.code(a), "Amim" | "ACmi")),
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
            "GetHeroXP" => if is_hero(id) { self.xp(&u.placed) } else { 0 },
            "GetHeroSkillPoints" => self.points(&u.placed),
            "GetUnitFoodUsed" => n("fused"),
            "GetUnitFoodMade" => n("fmade"),
            "GetUnitPointValue" => n("points"),
            "UnitInventorySize" => self.inventory(&u.placed).map_or(0, |a| self.number(Kind::Ability, &a, "dataa1") as i64),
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
    pub(super) fn level_of(&self, u: &Stands, id: &str) -> i64 {
        if let Some(a) = u.placed.unit.abilities.iter().find(|a| a.0.to_string() == id) {
            return i64::from(a.2);
        }
        i64::from(self.has_buff(&u.placed, id) || self.abilities(&u.placed).iter().any(|a| a == id || self.code(a) == id))
    }

    pub(crate) fn ability_level(&self, u: &Stands, id: i64) -> i64 {
        self.level_of(u, &id_of(id))
    }

    pub(crate) fn speed(&self, u: &Stands) -> f64 {
        // (Of several boots, the best.)
        let boots = self.adding(&u.placed).filter(|a| self.code(a) == "AIms").map(|a| self.number(Kind::Ability, &a, "dataa1")).fold(0.0, f32::max);
        let own = u.speed.unwrap_or_else(|| f64::from(self.number(Kind::Unit, &u.placed.id, "spd")));
        self.slowed(u, if own > 0.0 { own + f64::from(boots) } else { own })
    }

    pub(crate) fn default_speed(&self, u: &Stands) -> f64 {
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
