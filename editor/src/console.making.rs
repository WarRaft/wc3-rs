//! What making units, buildings, upgrades asks of the game's tables
//! ([`crate::moves`]'s making).

use super::units::number_of;
use super::*;

/// What's made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Makes {
    Unit,
    /// Another building of it.
    Into,
    Tech,
    /// A building, by one that builds.
    Built,
}

/// One made: what it costs, how long it takes.
#[derive(Debug, Clone)]
pub(crate) struct Make {
    pub kind: Makes,
    pub id: String,
    pub name: String,
    pub price: [i64; 2],
    pub time: f64,
}

/// How its race's workers build.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Builds {
    /// From beside it, others help.
    Beside,
    /// In it, out when it's done.
    Inside,
    /// It's built by itself.
    Alone,
}

/// How one mends: its ability's parts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mends {
    /// Of the price, the whole life; of the time.
    pub cost: f64,
    pub time: f64,
    /// Helping to build: of the price, how much faster.
    pub helps: Option<[f64; 2]>,
}

/// The sides of the buildings' and destructables' pathing textures, by
/// their names: in cells of 32.
pub(super) fn footprints(game: &Game, types: &Types) -> HashMap<String, [f64; 2]> {
    let mut all = HashMap::new();
    for (kind, id) in [Kind::Unit, Kind::Destructable].into_iter().flat_map(|k| types.ids(k).map(move |id| (k, id))) {
        let Some(path) = types.get(kind, id, "pathTex").map(str::trim).filter(|p| p.contains('.')) else { continue };
        all.entry(path.to_ascii_lowercase()).or_insert_with(|| {
            let side = |b: &[u8], i: usize| Some(f64::from(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?])));
            game.read(path).and_then(|(b, _)| Some([side(&b, 12)?, side(&b, 14)?])).unwrap_or([4.0; 2])
        });
    }
    all
}

/// Where one of so big a pathing stands put there: its sides on the grid
/// of 64.
pub(super) fn on_64(half: [f64; 2], at: [f64; 2]) -> [f64; 2] {
    if half == [0.0; 2] {
        return at;
    }
    std::array::from_fn(|i| {
        let on = (at[i] / 64.0).trunc() * 64.0;
        if half[i] % 64.0 == 0.0 { on } else { on + 32f64.copysign(at[i]) }
    })
}

impl Map {
    /// The map as another player has it.
    pub(crate) fn of_player(&self, units: Vec<Placed>, techs: &HashMap<(i64, String), i32>, player: i64) -> Map {
        let mine = techs.iter().filter(|t| t.0.0 == player).map(|(t, n)| (t.1.clone(), *n)).collect();
        Map { tables: self.tables.clone(), viewer: player as u32, units, seen: self.seen.clone(), techs: mine }
    }

    /// What a unit makes ordered by this id, as its player has the map;
    /// None: it can't.
    pub(crate) fn makes(&self, u: &Stands, id: i64) -> Option<Make> {
        let id = units::id_of(id);
        let of = &u.placed().id;
        let lists = [("trains", Makes::Unit), ("upgrade", Makes::Into), ("researches", Makes::Tech), ("builds", Makes::Built)];
        let kind = lists.iter().find(|k| self.list(Kind::Unit, of, k.0).contains(&id))?.1;
        if self.making(&id).is_none_or(|c| !c.wants.is_empty()) {
            return None;
        }
        Some(self.priced(kind, of, &id))
    }

    fn priced(&self, kind: Makes, of: &str, id: &str) -> Make {
        let table = if kind == Makes::Tech { Kind::Upgrade } else { Kind::Unit };
        let n = |key: &str| f64::from(self.number(table, id, key));
        let (price, time) = match kind {
            Makes::Tech => {
                let had = f64::from(self.level(id));
                let at = |base: &str, more: &str| (n(base) + n(more) * had) as i64;
                ([at("goldbase", "goldmod"), at("lumberbase", "lumbermod")], n("timebase") + n("timemod") * had)
            }
            _ => {
                // (An upgrade of a building costs what's over its own, but if
                // the constants say it's that already: a custom map's.)
                let was = if kind == Makes::Into && self.constant("RelativeUpgradeCost", 0.0) == 0.0 { ["goldcost", "lumbercost"].map(|k| self.number(Kind::Unit, of, k) as i64) } else { [0; 2] };
                ([n("goldcost") as i64 - was[0], n("lumbercost") as i64 - was[1]], n("bldtm"))
            }
        };
        Make { kind, id: id.into(), name: self.name_of(id), price, time }
    }

    /// A hero made alive again: by its level, in fives.
    pub(crate) fn revives(&self, u: &Stands) -> Make {
        let id = &u.placed().id;
        let n = |key: &str| f64::from(self.number(Kind::Unit, id, key));
        let c = |key: &str, or: f32| f64::from(self.constant(key, or));
        let level = u.placed().unit.level.max(1) as f64;
        let fives = |v: f64| ((v + 1e-4) / 5.0).floor() * 5.0;
        let price = |key: &str, base: f64, more: f64, most: f64| fives((n(key) * (base + more * (level - 1.0)).min(c("ReviveMaxFactor", 4.0))).min(most)) as i64;
        let gold = price("goldcost", c("ReviveBaseFactor", 0.4), c("ReviveLevelFactor", 0.1), c("HeroMaxReviveCostGold", 700.0));
        let lumber = price("lumbercost", c("ReviveBaseLumberFactor", 0.0), c("ReviveLumberLevelFactor", 0.0), c("HeroMaxReviveCostLumber", 0.0));
        let time = fives((n("bldtm") * (level * c("ReviveTimeFactor", 0.65)).min(c("ReviveMaxTimeFactor", 2.0))).min(c("HeroMaxReviveTime", 150.0)));
        Make { kind: Makes::Unit, id: id.clone(), name: u.placed().name.clone(), price: [gold, lumber], time }
    }

    /// What's given back of a price let go: a building's being built, a
    /// building's made another, the rest.
    pub(crate) fn given_back(&self, what: Option<Makes>, price: [i64; 2]) -> [i64; 2] {
        let part = match what {
            Some(Makes::Built) => self.constant("ConstructionRefundRate", 0.75),
            Some(Makes::Into) => self.constant("UpgradeRefundRate", 0.75),
            Some(Makes::Tech) => self.constant("ResearchRefundRate", 1.0),
            Some(Makes::Unit) => self.constant("TrainRefundRate", 1.0),
            None => self.constant("ReviveRefundRate", 1.0),
        };
        price.map(|p| (p as f64 * f64::from(part)) as i64)
    }

    pub(crate) fn food_of(&self, id: &str) -> i64 {
        self.number(Kind::Unit, id, "fused") as i64
    }

    /// Does it make heroes alive?
    pub(crate) fn altar(&self, u: &Stands) -> bool {
        self.number(Kind::Unit, &u.placed().id, "revive") == 1.0
    }

    /// How long after its death a hero's gone, to be made alive.
    pub(crate) fn dissipates(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, "death") + self.constant("DissipateTime", 3.0))
    }

    /// Half a building's ground, each way.
    pub(crate) fn ground_of(&self, id: &str) -> [f64; 2] {
        self.half(&self.text(Kind::Unit, id, "pathtex").to_ascii_lowercase())
    }

    /// The same of a pathing texture.
    pub(super) fn half(&self, path: &str) -> [f64; 2] {
        self.footprints.get(path).map_or([0.0; 2], |c| c.map(|n| n * 16.0))
    }

    /// Where a building stands put there: its sides on the grid of 64.
    pub(crate) fn on_grid(&self, id: &str, at: [f64; 2]) -> [f64; 2] {
        let half = self.ground_of(id);
        if self.number(Kind::Unit, id, "isbldg") != 1.0 { at } else { on_64(half, at) }
    }

    /// How a worker builds; whether it's the building then.
    pub(crate) fn builds(&self, u: &Stands, what: &str) -> (Builds, bool) {
        match self.text(Kind::Unit, &u.placed().id, "race") {
            "orc" => (Builds::Inside, false),
            "nightelf" => (Builds::Inside, self.list(Kind::Unit, what, "type").iter().any(|t| t.eq_ignore_ascii_case("ancient"))),
            "undead" => (Builds::Alone, false),
            _ => (Builds::Beside, false),
        }
    }

    /// Is it built on blight alone?
    pub(crate) fn needs_blight(&self, id: &str) -> bool {
        self.list(Kind::Unit, id, "requireplace").iter().any(|r| r == "blighted")
    }

    /// Is it built over a gold mine?
    pub(crate) fn on_mine(&self, id: &str) -> bool {
        self.list(Kind::Unit, id, "abillist").iter().any(|a| matches!(self.code(a), "Abgm" | "Aegm"))
    }

    /// How far blight goes from it.
    pub(crate) fn spreads(&self, id: &str) -> Option<f64> {
        let a = self.list(Kind::Unit, id, "abillist").into_iter().find(|a| self.code(a) == "Abli" && self.number(Kind::Ability, a, "datab1") == 1.0)?;
        Some(f64::from(self.number(Kind::Ability, &a, "area1")))
    }

    /// How an ability mends, if it does.
    pub(crate) fn mending(&self, ability: &str) -> Option<Mends> {
        let n = |key: &str| f64::from(self.number(Kind::Ability, ability, key));
        matches!(self.code(ability), "Arep" | "Aren" | "Arst").then(|| Mends { cost: n("dataa1"), time: n("datab1"), helps: (n("datad1") > 0.0).then(|| [n("datac1"), n("datad1")]) })
    }

    pub(crate) fn has_abilities(&self, u: &Stands) -> Vec<String> {
        self.abilities(u.placed())
    }

    /// The whole price and time of mending a unit.
    pub(crate) fn mended_for(&self, u: &Stands) -> ([f64; 2], f64) {
        let n = |key: &str| f64::from(self.number(Kind::Unit, &u.placed().id, key));
        ([n("goldrep"), n("lumberrep")], n("reptm"))
    }

    /// One made another is whole of its own now, by the part it had.
    pub(crate) fn turned(&self, u: &mut Stands) {
        let Some(new) = self.made(u.owner, number_of(&u.placed.id), u.at, u.facing) else { return };
        let part = |i: usize| if u.max[i] > 0.0 { new.max[i] / u.max[i] } else { 1.0 };
        (u.life, u.mana) = (u.life * part(0), u.mana * part(1));
        u.max = new.max;
        u.placed.now.more_life = 0;
    }

    /// One's another type now: its life what it was, till it's done.
    pub(crate) fn turns(&self, u: &mut Stands, id: &str) {
        let Some(new) = self.made(u.owner, number_of(id), u.at, u.facing) else { return };
        u.placed.now.more_life = (u.max[0] - new.max[0]) as i64;
        (u.placed.id, u.placed.name) = (new.placed.id, new.placed.name);
    }
}
