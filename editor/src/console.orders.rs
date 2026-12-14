//! What the units' orders ask of the game's tables ([`crate::moves`]'s
//! orders): which ability takes one, whom it may be cast on, what it
//! costs, what a unit makes.

use super::*;
use crate::moves::orders::Way;

/// The buttons of the game's own commands, and the orders they give.
const COMMANDS: [(&str, &str); 9] = [
    ("CmdMove", "move"),
    ("CmdStop", "stop"),
    ("CmdHoldPos", "holdposition"),
    ("CmdAttack", "attack"),
    ("CmdAttackGround", "attackground"),
    ("CmdPatrol", "patrol"),
    ("CmdRally", "setrally"),
    ("CmdCancel", "cancel"),
    ("CmdSmart", "smart"),
];

impl Map {
    /// The map with these units, these techs of the viewer's over its own.
    pub(crate) fn with(&self, units: Vec<Placed>, techs: &HashMap<(i64, String), i32>) -> Map {
        let mine = techs.iter().filter(|t| t.0.0 == i64::from(self.viewer)).map(|(t, n)| (t.1.clone(), *n)).collect();
        Map { tables: self.tables.clone(), viewer: self.viewer, units, seen: self.seen.clone(), techs: mine }
    }

    /// Does it walk (or fly)?
    pub(crate) fn goes(&self, u: &Stands) -> bool {
        !self.built(u) && self.default_speed(u) > 0.0
    }

    pub(crate) fn fights(&self, u: &Stands) -> bool {
        // (What carries others in it doesn't by itself.)
        !self.attacks(&u.placed().id).is_empty() && !self.abilities(u.placed()).iter().any(|a| self.code(a) == "Abun")
    }

    /// How far it hits.
    pub(crate) fn range(&self, u: &Stands) -> f64 {
        let id = &u.placed().id;
        self.attacks(id).first().map_or(0.0, |n| f64::from(self.number(Kind::Unit, id, &format!("rangen{n}"))))
    }

    pub(crate) fn collision(&self, u: &Stands) -> f64 {
        f64::from(self.number(Kind::Unit, &u.placed().id, "collision"))
    }

    /// Its rank in a group that goes together: 0 goes first.
    pub(crate) fn formation(&self, u: &Stands) -> usize {
        (self.number(Kind::Unit, &u.placed().id, "formation") as usize).min(15)
    }

    /// Has it a rally point?
    pub(crate) fn rallies(&self, u: &Stands) -> bool {
        let id = &u.placed().id;
        self.built(u) && (!self.list(Kind::Unit, id, "trains").is_empty() || self.number(Kind::Unit, id, "revive") == 1.0)
    }

    /// The ability it'd work at the other with: gold, at a mine.
    pub(crate) fn harvests(&self, u: &Stands, at: &Stands) -> Option<String> {
        let of = |u: &Stands| self.abilities(u.placed());
        let mine = of(at).iter().any(|a| matches!(self.code(a), "Agld" | "Abgm" | "Aegm"));
        of(u).into_iter().find(|a| mine && matches!(self.code(a), "Ahar" | "Ahrl" | "Aaha" | "Awha"))
    }

    /// An ability's order (`order`, `orderon` ...): a made one of Channel's
    /// is of its data.
    fn order_text(&self, ability: &str, key: &str) -> &str {
        let own = if key == "order" && self.code(ability) == "ANcl" { self.text(Kind::Ability, ability, "dataf1") } else { "" };
        // (What the game goes by; the file's are the editor's, and were
        // given others.)
        let own = match self.code(ability) {
            "ANlm" if key == "order" => "lavamonster",
            "AUin" if key == "order" => "dreadlordinferno",
            "AHdr" if key == "order" => "drain",
            "Ambt" if key == "order" => "recharge",
            _ => own,
        };
        if own.is_empty() { self.text(Kind::Ability, ability, key) } else { own }
    }

    /// What an ability's ordered with: `I` nothing, `P` a point, `T` a
    /// unit; None: not measured.
    pub(crate) fn takes(&self, ability: &str) -> Option<&'static str> {
        match self.code(ability) {
            "ANcl" => ["I", "T", "P", "PT"].get(self.number(Kind::Ability, ability, "datab1") as usize).copied(),
            code => crate::moves::orders::measured(code).and_then(|m| m.split(' ').next()),
        }
    }

    /// How long a unit turns so far (in degrees): `turnrate` is of 0.03 s.
    pub(crate) fn turning(&self, u: &Stands, by: f64) -> f64 {
        let rate = f64::from(self.number(Kind::Unit, &u.placed().id, "turnrate"));
        0.03 + 0.03 * by.to_radians() / if rate > 0.0 { rate } else { 0.6 }
    }

    /// How far a unit on its way turns in a tick, and the most it goes while
    /// it has to turn (else it turns where it stands), in degrees.
    pub(crate) fn steers(&self, u: &Stands) -> (f64, f64) {
        let of = |key| f64::from(self.number(Kind::Unit, &u.placed().id, key));
        let rate = of("turnrate");
        (if rate > 0.0 { rate } else { 0.6 }.to_degrees(), of("propwin"))
    }

    /// How its body turns after it: which of the game's ways.
    pub(crate) fn turns_as(&self, u: &Stands) -> usize {
        self.number(Kind::Unit, &u.placed().id, "orientinterp") as usize
    }

    /// Those of a unit that take orders, its hero's learnt.
    pub(super) fn orderable(&self, u: &Placed) -> Vec<String> {
        let learned = self.list(Kind::Unit, &u.id, "heroabillist").into_iter().filter(|a| self.learned(u, a) > 0);
        self.abilities(u).into_iter().chain(learned).filter(|a| !self.unavailable.contains(a)).collect()
    }

    pub(crate) fn order_is(&self, ability: &str, key: &str, order: &str) -> bool {
        self.order_text(ability, key).eq_ignore_ascii_case(order)
    }

    pub(crate) fn order_number(&self, ability: &str) -> Option<i64> {
        Some(crate::moves::orders::number(self.order_text(ability, "order"))).filter(|n| *n != 0)
    }

    /// The ability an order is of, and what it does of it.
    pub(crate) fn ordered(&self, u: &Stands, order: &str) -> Option<(String, Way)> {
        let keys = [("order", Way::Cast), ("orderon", Way::On), ("orderoff", Way::Off), ("unorder", Way::Off)];
        // (Of two with one order, the one given last.)
        self.orderable(u.placed()).into_iter().rev().find_map(|a| {
            let (_, way) = keys.iter().find(|(k, _)| self.order_text(&a, k).eq_ignore_ascii_case(order))?;
            Some((a, *way))
        })
    }

    /// Is it the order its building menu is opened by?
    pub(crate) fn builds_by(&self, u: &Stands, order: &str) -> bool {
        let id = &u.placed().id;
        let race = self.text(Kind::Unit, id, "race");
        let own = if matches!(race, "human" | "orc" | "nightelf" | "undead") { format!("{race}build") } else { "build".into() };
        order == own && !self.list(Kind::Unit, id, "builds").is_empty()
    }

    /// Is it turned on and off, its button its other then?
    pub(crate) fn toggles(&self, ability: &str) -> bool {
        let has = |k: &str| !self.text(Kind::Ability, ability, k).is_empty();
        let code = self.code(ability);
        // (The divine shield's, if its data says so; what makes another
        // unit of it isn't followed.)
        has("unorder") && has("unart") && !matches!(code, "Amil" | "Aroo" | "Amic") && (code != "AHds" || self.number(Kind::Ability, ability, "dataa1") == 1.0)
    }

    /// Cast by itself, or turned on.
    pub(super) fn active(&self, u: &Placed, ability: &str) -> bool {
        let set = u.unit.abilities.iter().find(|s| s.0.to_string() == ability);
        set.map_or_else(|| self.get(Kind::Unit, &u.id, "auto") == Some(ability), |s| s.1 == 1)
    }

    pub(crate) fn is_on(&self, u: &Stands, ability: &str) -> bool {
        self.active(u.placed(), ability)
    }

    /// Is a button's ability one all selected turn on and off?
    pub(crate) fn toggled(&self, button: &str) -> bool {
        button.ends_with('!') || self.toggles(button)
    }

    pub(crate) fn code_of<'a>(&'a self, ability: &'a str) -> &'a str {
        self.code(ability)
    }

    pub(crate) fn ability_name(&self, ability: &str) -> String {
        self.name_of(ability)
    }

    pub(crate) fn is_ability(&self, id: &str) -> bool {
        self.types.has(Kind::Ability, id)
    }

    /// How long it casts, then how long till it's done.
    pub(crate) fn casting(&self, u: &Stands) -> [f64; 2] {
        ["castpt", "castbsw"].map(|k| f64::from(self.number(Kind::Unit, &u.placed().id, k)))
    }

    pub(crate) fn cast_range(&self, ability: &str) -> f64 {
        f64::from(self.number(Kind::Ability, ability, "rng1"))
    }

    /// An ability's field at the level the unit has it.
    pub(crate) fn at_level(&self, u: &Stands, ability: &str, key: &str) -> f64 {
        let level = self.level_of(u, ability).max(1);
        f64::from(self.number(Kind::Ability, ability, &format!("{key}{level}")))
    }

    /// An upgrade's level a player has, as the code set it or the map's.
    pub(crate) fn tech(&self, player: i64, id: i64, set: &HashMap<(i64, String), i32>) -> (String, i64) {
        let key = (player, units::id_of(id));
        let own = if player == i64::from(self.viewer) { self.researched.get(&key.1) } else { None };
        let has = set.get(&key).or(own).copied().unwrap_or(0);
        (key.1, i64::from(has))
    }

    pub(crate) fn tech_most(&self, id: &str, to: i64) -> i32 {
        to.clamp(0, (self.number(Kind::Upgrade, id, "maxlevel") as i64).max(1)) as i32
    }

    /// Has the viewer what it needs?
    pub(crate) fn allows(&self, ability: &str) -> bool {
        self.ability_allowed(ability)
    }

    pub(crate) fn takes_dead(&self, ability: &str) -> bool {
        self.list(Kind::Ability, ability, "targs1").iter().any(|t| t == "dead")
    }

    /// May it be cast on this one (`targs`)? Of what says nothing of a
    /// kind, any of it may.
    pub(crate) fn may_target(&self, ability: &str, to: &Stands, own_self: bool, owned: bool, friend: bool) -> bool {
        let all = self.list(Kind::Ability, ability, "targs1");
        let has = |names: &[&str]| all.iter().any(|t| names.contains(&t.as_str()));
        let of = |groups: &[(bool, &[&str])]| !groups.iter().any(|g| has(g.1)) || groups.iter().any(|g| g.0 && has(g.1));
        if own_self {
            return has(&["self"]);
        }
        let types = self.list(Kind::Unit, &to.placed().id, "type");
        let is = |t: &str| types.iter().any(|k| k.eq_ignore_ascii_case(t));
        let (built, flies) = (self.built(to), self.is_type(to, 3));
        let hero = is_hero(&to.placed().id);
        (to.life > 0.0 || has(&["dead"]))
            && of(&[(owned, &["player"]), (friend, &["friend", "allies"]), (!friend, &["enemies", "enemy"]), (!friend && !has(&["enemies", "enemy"]) || neutral(to.owner as u32), &["neutral"])])
            && of(&[(built, &["structure"]), (flies, &["air"]), (!built && !flies, &["ground"]), (false, &["tree", "debris", "item", "wall", "ward"])])
            && of(&[(hero, &["hero"]), (!hero, &["nonhero"])])
            && of(&[(is("mechanical"), &["mechanical"]), (!is("mechanical") && !built, &["organic"])])
            && !(is("ancient") && has(&["nonancient"]) || is("sapper") && has(&["nonsapper"]))
    }

    /// The order a button of a unit's card gives: its name, or an object's
    /// number.
    pub(crate) fn order_of(&self, u: &Stands, button: &str) -> Option<String> {
        if let Some(c) = COMMANDS.iter().find(|c| c.0 == button) {
            return Some(c.1.into());
        }
        // (A right click: cast by itself, or not.)
        let (ability, auto) = button.strip_suffix('!').map_or((button, false), |a| (a, true));
        if !self.is_ability(ability) {
            return self.kind_of(button).map(|_| units::number_of(button).to_string());
        }
        let key = match (auto, self.is_on(u, ability)) {
            (true, on) => if on { "orderoff" } else { "orderon" },
            (_, true) if self.toggles(ability) => "unorder",
            _ if self.code(ability) == "Amil" && self.said_at(u, ability, "datab") == u.placed().id => "unorder",
            _ => "order",
        };
        Some(self.order_text(ability, key).to_string()).filter(|o| !o.is_empty())
    }

    /// What was done by a button, for the page.
    pub(crate) fn said_of(&self, text: &str) -> String {
        // (An item's, by its slot.)
        let item = text.strip_prefix("use ").map(|t| (t, "used")).or(text.strip_prefix("drop ").map(|t| (t, "put")));
        let (button, at) = item.map_or(text, |i| i.0).split_once(' ').unwrap_or((item.map_or(text, |i| i.0), ""));
        let item = item.and_then(|i| Some(format!("item {} {}", button.parse::<usize>().ok()? + 1, i.1)));
        let id = button.trim_end_matches('!');
        let name = item.unwrap_or_else(|| COMMANDS.iter().find(|c| c.0 == id).map_or_else(|| self.name_of(id), |c| c.1.into()));
        let at = match at.strip_prefix('u').and_then(|u| u.parse::<usize>().ok()) {
            Some(u) => self.units.get(u).map_or("a unit".into(), |u| u.name.clone()),
            None => at.strip_prefix('s').and_then(|s| s.parse::<usize>().ok()).map_or_else(|| at.replace(' ', ", "), |s| format!("slot {}", s + 1)),
        };
        if at.is_empty() { name } else { format!("{name}: {at}") }
    }

    /// The unit's number the game's tables name so (`peasant`).
    pub(crate) fn unit_called(&self, name: &str) -> Option<i64> {
        self.types.standard(Kind::Unit, "uiname", name).map(units::number_of)
    }

    /// Has it a shield to put down (`Adef`)?
    pub(crate) fn defends(&self, u: &Stands) -> bool {
        self.abilities(u.placed()).iter().any(|a| self.code(a) == "Adef")
    }

    /// May it be cast by itself (a right click on its button)?
    pub(super) fn auto(&self, id: &str) -> bool {
        self.is_ability(id) && !self.text(Kind::Ability, id, "orderon").is_empty()
    }

    /// What a button asks to be pointed at, for the page: a place (`P`),
    /// a unit (`T`).
    pub(super) fn asks(&self, u: &Placed, c: &Command) -> &'static str {
        match c.id.as_str() {
            "CmdMove" | "CmdAttack" | "CmdPatrol" | "CmdRally" => "PT",
            "CmdAttackGround" => "P",
            id if c.kind == "ability" && !self.toggles(id) => match self.takes(id).unwrap_or("") {
                w if w.contains('I') => "",
                w if w.contains('P') && w.contains('T') => "PT",
                w if w.contains('P') => "PT",
                w if w.contains('T') => "T",
                _ => "",
            },
            id if c.kind == "unit" && self.list(Kind::Unit, &u.id, "builds").iter().any(|b| b == id) => "P",
            _ => "",
        }
    }
}
