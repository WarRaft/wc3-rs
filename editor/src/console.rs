//! The game's console as a unit of the map picked has it, without the
//! game: what the Console view shows (`extension/console-view.js`). The
//! frames the game makes of its FDF files (`ConsoleUI`, the resource bar,
//! the info panel ...) are laid out by fdf-rs; those its code makes (the
//! command buttons, the hero bar, the life under the portrait) are put
//! where 1.26a's code puts them, taken from its live tree (the UI repo's
//! `tests/consoles.sh`, what `console.test.rs` checks this against); what
//! they show comes from the object data the game reads for the map
//! ([`Lookup::open`](wc3_server::game::Lookup::open)).
//!
//! The moment shown is the map's start: what's placed is there, nothing
//! trained, researched or bought.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use fdf_rs::defs::{Art, Frame, Library, Prop};
use fdf_rs::layout::{self, Node, POINTS, To, What};
use serde_json::{Value, json};
use w3abdhqtu_rs::Kind;
use wc3_server::game::Game;

use crate::frames::{Fonts, Skin, drawn, measure};
use crate::made::Made;
use crate::moves::Moves;
use crate::types::Types;

#[path = "console.orders.rs"]
mod orders;
#[path = "console.fights.rs"]
mod fights;
#[path = "console.sight.rs"]
mod sight;
#[path = "console.ground.rs"]
mod ground;
#[path = "console.trees.rs"]
pub(crate) mod trees;
#[path = "console.shops.rs"]
mod shops;
#[path = "console.casts.rs"]
pub(crate) mod casts;
#[path = "console.making.rs"]
pub(crate) mod making;
#[path = "console.units.rs"]
pub(crate) mod units;
pub(crate) use units::Stands;

const TOPLEFT: u8 = 0;
const TOP: u8 = 1;
const TOPRIGHT: u8 = 2;
const CENTER: u8 = 4;
const RIGHT: u8 = 5;
const LEFT: u8 = 3;
const BOTTOMLEFT: u8 = 6;
const BOTTOM: u8 = 7;
const BOTTOMRIGHT: u8 = 8;

/// The kinds whose objects the console shows.
const KINDS: [Kind; 6] = [Kind::Unit, Kind::Item, Kind::Ability, Kind::Upgrade, Kind::Buff, Kind::Destructable];

/// The profile's texts: one with commas is one text (levels apart).
const TEXTS: [&str; 10] = ["name", "tip", "ubertip", "untip", "unubertip", "researchtip", "researchubertip", "description", "revivetip", "awakentip"];

/// A command button's side, and what's between two.
const BUTTON: f32 = 0.038;
const COLUMN: f32 = 0.043625;
const ROW: f32 = 0.043;

/// Why a shop sells nothing.
const NOBODY_NEAR: &str = "a unit of yours near the shop";

/// The neutral players (`Player(15)` in 1.26a, 27 since 1.29).
fn neutral(player: u32) -> bool {
    matches!(player, 12..=15 | 24..=27)
}

/// A map read for its console: kept while its files don't change.
pub struct Map {
    tables: Rc<Tables>,
    /// Whose it is here.
    pub(crate) viewer: u32,
    units: Vec<Placed>,
    /// The buttons shown before, the first first.
    seen: Vec<String>,
    /// The viewer's upgrades' levels, as the code set them.
    techs: HashMap<String, i32>,
}

impl std::ops::Deref for Map {
    type Target = Tables;
    fn deref(&self) -> &Tables {
        &self.tables
    }
}

/// What of it its units don't change.
pub struct Tables {
    types: Types,
    profile: HashMap<String, HashMap<String, String>>,
    /// The game's constants (`Units\MiscGame.txt`, the map's
    /// `war3mapMisc.txt` over it), by key in lower case.
    misc: HashMap<String, f32>,
    /// Those that are lists (`DamageBonusNormal` ...).
    lists: HashMap<String, Vec<f32>>,
    /// The food used over which upkeep's low, high (`UpkeepUsage`).
    upkeep: Vec<f32>,
    pub(crate) lib: Library,
    /// Its terrain, regions, bounds.
    pub(crate) grounds: crate::moves::places::Grounds,
    footprints: HashMap<String, ground::Print>,
    /// Its destructables.
    trees: Vec<trees::Tree>,
    /// Whose console it is: the first player a person plays.
    pub(crate) viewer: u32,
    /// Who play, by the map: a person's or a computer's.
    players: HashSet<i64>,
    /// Its `common.j` and `Blizzard.j`, for what its code does.
    pub(crate) scripts: Vec<crate::moves::Code>,
    /// Its race's skin.
    race: &'static str,
    /// The viewer's techs the map makes unavailable, and its upgrades'
    /// levels researched at the start.
    unavailable: HashSet<String>,
    researched: HashMap<String, i32>,
    /// The allied forces' players, a bit each.
    forces: Vec<u32>,
}

/// A unit of the map, its type's name with it; of those the code has
/// changed, what else there is now.
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    unit: doo_rs::Unit,
    id: String,
    name: String,
    /// Its place among the map's, then those the code made.
    index: usize,
    now: Now,
}

/// What the map's file says nothing of.
#[derive(Debug, Clone, Default)]
struct Now {
    /// Life and mana, when they're other than placed.
    has: Option<[f64; 2]>,
    /// What's added to a hero's strength, agility, intelligence.
    raised: [i64; 3],
    /// What's lastingly added to its life.
    more_life: i64,
    /// Life and mana its player's upgrades give it.
    risen: [i64; 2],
    /// A hero's skill points, when they're other than its level's.
    points: Option<i64>,
    /// A hero's experience, when it's other than its level's least.
    xp: Option<i64>,
    /// The abilities given it, those taken.
    given: Vec<String>,
    taken: Vec<String>,
    /// Its items' charges, by their slots.
    charges: Vec<(u32, i64)>,
    /// The button of what it's doing; None: nothing's known, it stands.
    lit: Option<String>,
    /// What's made in it.
    work: crate::moves::making::AtWork,
    /// What it sells: how many, when there's more.
    goods: Vec<(String, i64, f64)>,
    /// What spells have left on it.
    under: Vec<casts::Under>,
    /// Summoned; an image: the part of its damage it does.
    summoned: bool,
    image: Option<f64>,
}

impl Placed {
    /// Its place among the map's, then those the code made.
    pub(crate) fn place(&self) -> usize {
        self.index
    }

    /// Its type.
    pub(crate) fn kind_id(&self) -> &String {
        &self.id
    }

    /// (Of the dead only heroes are here.)
    fn dead(&self) -> bool {
        self.now.has.is_some_and(|h| h[0] <= 0.0)
    }
}

/// A command button (or a place for one).
#[derive(Clone)]
struct Command {
    /// Column and row.
    place: (i32, i32),
    art: String,
    /// The object it's for (`hfoo`, `CmdMove`), and its kind.
    id: String,
    kind: &'static str,
    name: String,
    tip: String,
    uber: String,
    /// What's on its corner (a shop's stock, skill points).
    count: Option<i64>,
    /// Why it's disabled; empty: it isn't.
    wants: Vec<String>,
    /// The card it opens.
    opens: Option<&'static str>,
    passive: bool,
}

/// A text file's values by their keys, whatever section they're in.
fn strings_of(text: &str) -> HashMap<String, String> {
    let all = bni_rs::parse(text).sections.into_iter().flat_map(|s| s.items);
    all.filter_map(|i| Some((i.key.as_ref()?.text.trim().to_string(), i.value_text().trim().trim_matches('"').to_string()))).collect()
}

impl Map {
    pub fn read(game: &Game) -> Map {
        let mut profile = crate::objdata::Standard::profile_of(game, |k| TEXTS.contains(&k));
        let types_said = game.read("Units\\UnitGlobalStrings.txt").map(|(b, _)| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        for item in bni_rs::parse(&types_said).section("Categories").map_or(&[][..], |s| &s.items) {
            if let Some(k) = &item.key {
                profile.entry("Categories".into()).or_default().insert(k.text.trim().to_ascii_lowercase(), item.value_text().trim().trim_matches('"').to_string());
            }
        }
        let types = Types::whole(game, &KINDS, &profile);
        let mut misc = HashMap::new();
        let mut lists = HashMap::new();
        let mut upkeep = vec![50.0, 80.0];
        for name in ["UI\\MiscData.txt", "Units\\MiscData.txt", "Units\\MiscGame.txt", "war3mapMisc.txt"] {
            let Some((bytes, _)) = game.read(name) else { continue };
            for item in bni_rs::parse(&String::from_utf8_lossy(&bytes)).sections.iter().flat_map(|s| &s.items) {
                if item.key.as_ref().is_some_and(|k| k.text.trim().eq_ignore_ascii_case("UpkeepUsage")) {
                    // (To its first 0, as the game.)
                    upkeep = item.value_text().split(',').map_while(|v| v.trim().parse().ok()).take_while(|v| *v != 0.0).collect();
                }
                let list: Vec<f32> = item.value_text().split(',').map_while(|v| v.trim().parse().ok()).collect();
                if let Some(k) = item.key.as_ref().filter(|_| !list.is_empty()) {
                    lists.insert(k.text.trim().to_ascii_lowercase(), list);
                }
                if let (Some(k), Ok(v)) = (&item.key, item.value_text().trim().parse()) {
                    misc.insert(k.text.trim().to_ascii_lowercase(), v);
                }
            }
        }
        let mut lib = Library::default();
        if let Some((toc, _)) = game.read(wc3_server::game::FRAME_FILES) {
            lib.read_toc(&wc3_server::document::decode(toc), &mut |p| game.read(p).map(|(b, _)| wc3_server::document::decode(b)));
        }
        let strings = game.read("war3map.wts").map(|(b, _)| wts_rs::parse(&String::from_utf8_lossy(&b)));
        let info = game.read("war3map.w3i").and_then(|(b, _)| w3i_rs::parse(&b).ok());
        let viewer = info.as_ref().and_then(|i| i.players.iter().filter(|p| p.kind == 1).map(|p| p.number as u32).min()).unwrap_or(0);
        // As the map says (`Random`, as the player picks: the first).
        let race = match info.as_ref().and_then(|i| i.players.iter().find(|p| p.number as u32 == viewer)).map_or(0, |p| p.race) {
            2 => "Orc",
            3 => "Undead",
            4 => "NightElf",
            _ => "Human",
        };
        let players = info.iter().flat_map(|i| &i.players).filter(|p| matches!(p.kind, 1 | 2)).map(|p| p.number as i64).collect();
        let mine = |players: u32| players & 1 << viewer != 0;
        let unavailable = info.iter().flat_map(|i| &i.techs).filter(|t| mine(t.players)).map(|t| t.id.to_string()).collect();
        let forces = info.iter().flat_map(|i| &i.forces).filter(|f| f.flags & 1 != 0).map(|f| f.players).collect();
        let mut researched: HashMap<String, i32> = HashMap::new();
        for u in info.iter().flat_map(|i| &i.upgrades).filter(|u| mine(u.players) && u.availability == 2) {
            let level = researched.entry(u.id.to_string()).or_default();
            *level = (*level).max(u.level + 1);
        }
        let footprints = ground::prints(game, &types);
        let mut tables = Tables { types, footprints, trees: Vec::new(), profile, misc, lists, upkeep, lib, viewer, players, scripts: crate::moves::Code::games(game), race, unavailable, researched, forces, grounds: crate::moves::places::Grounds::read(game, info.as_ref()) };
        // The map's strings in its object data's texts.
        if let Some(strings) = &strings {
            tables.types.each_text(|t| if t.contains("TRIGSTR_") { *t = strings.resolve(t) });
        }
        // The destructables' names are the editor's strings.
        if let Some((b, _)) = game.read("UI\\WorldEditGameStrings.txt") {
            let said = strings_of(&wc3_server::document::decode(b));
            tables.types.each_text(|t| if let Some(is) = t.starts_with("WESTRING_").then(|| said.get(t.as_str())).flatten() { t.clone_from(is) });
        }
        let mut out = Map { tables: Rc::new(tables), viewer, units: Vec::new(), seen: Vec::new(), techs: HashMap::new() };
        let trees = out.planted(game);
        if let Some(tables) = Rc::get_mut(&mut out.tables) {
            tables.trees = trees;
        }
        let placed = game.read("war3mapUnits.doo").and_then(|(b, _)| doo_rs::parse_units_any(&b).ok());
        out.units = placed
            .into_iter()
            .flat_map(|u| u.units)
            .map(|unit| {
                let id = unit.placement.id.to_string();
                let name = out.text(Kind::Unit, &id, "name").to_string();
                Placed { unit, id, name, index: 0, now: Now::default() }
            })
            .filter(|p| out.types.has(Kind::Unit, &p.id) && p.id != "sloc")
            .enumerate()
            .map(|(index, p)| Placed { index, ..p })
            .collect();
        out
    }

    /// Has it the game's frames (its folder is found)?
    pub fn has_frames(&self) -> bool {
        self.lib.frame("ConsoleUI").is_some()
    }

    /// A field's value; none for the tables' `-`, `_`.
    fn get(&self, kind: Kind, id: &str, key: &str) -> Option<&str> {
        self.types.get(kind, id, key).map(str::trim).filter(|v| !matches!(*v, "" | "-" | "_"))
    }

    fn number(&self, kind: Kind, id: &str, key: &str) -> f32 {
        self.get(kind, id, key).and_then(|v| v.parse().ok()).unwrap_or(0.0)
    }

    fn text(&self, kind: Kind, id: &str, key: &str) -> &str {
        self.get(kind, id, key).unwrap_or("")
    }

    fn list(&self, kind: Kind, id: &str, key: &str) -> Vec<String> {
        self.get(kind, id, key).unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s != "_").collect()
    }

    fn constant(&self, key: &str, or: f32) -> f32 {
        self.misc.get(&key.to_ascii_lowercase()).copied().unwrap_or(or)
    }

    /// A field of `Units\CommandFunc.txt`'s and the other profile files'
    /// section.
    fn said(&self, section: &str, key: &str) -> &str {
        self.profile.get(section).and_then(|s| s.get(key)).map_or("", String::as_str)
    }

    /// An ability by the code it works by (`AIt6` is an `AIat`).
    fn code<'a>(&'a self, ability: &'a str) -> &'a str {
        self.get(Kind::Ability, ability, "code").unwrap_or(ability)
    }

    fn kind_of(&self, id: &str) -> Option<Kind> {
        KINDS.into_iter().find(|k| self.types.has(*k, id))
    }

    fn name_of(&self, id: &str) -> String {
        match self.kind_of(id).map(|k| self.text(k, id, "name")) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => Some(self.said(id, "name")).filter(|n| !n.is_empty()).unwrap_or(id).to_string(),
        }
    }

    /// An upgrade's level the viewer has.
    fn level(&self, id: &str) -> i32 {
        self.techs.get(id).or(self.researched.get(id).filter(|_| self.viewer == self.tables.viewer)).copied().unwrap_or(0)
    }

    /// What of `needs` (a `Requires` list, each at `amounts`' level) the
    /// viewer hasn't got, by name.
    fn missing(&self, needs: &[String], amounts: &[String]) -> Vec<String> {
        let has = |id: &str| self.units.iter().any(|u| u.unit.player == self.viewer && u.id == id && !u.dead() && !u.now.work.site);
        needs
            .iter()
            .enumerate()
            .filter(|(i, id)| {
                if self.types.has(Kind::Upgrade, id) {
                    let level = amounts.get(*i).and_then(|a| a.parse().ok()).unwrap_or(1);
                    return self.level(id) < level;
                }
                // `[htow]` `DependencyOr=hkee,hcas`: either will do.
                !has(id) && !self.said(id, "dependencyor").split(',').any(|o| has(o.trim()))
            })
            .map(|(_, id)| self.name_of(id))
            .collect()
    }

    /// What's missing for object `id` made the `nth` time (from 0): a
    /// hero by the heroes there are, an upgrade by its level.
    fn wants(&self, kind: Kind, id: &str, nth: usize) -> Vec<String> {
        let tiers = self.number(kind, id, "requirescount").max(1.0) as usize;
        let key = match nth.min(tiers - 1) {
            0 => "requires".to_string(),
            n => format!("requires{n}"),
        };
        self.missing(&self.list(kind, id, &key), &self.list(kind, id, "requiresamount"))
    }

    /// Is an upgrade being researched already?
    fn asked(&self, id: &String) -> bool {
        self.kind_of(id) == Some(Kind::Upgrade) && self.units.iter().any(|u| u.unit.player == self.viewer && u.now.work.asked.contains(id))
    }

    fn place(&self, kind: Kind, id: &str, key: &str) -> (i32, i32) {
        let at = |n| self.types.item(kind, id, key, n).unwrap_or(0.0) as i32;
        (at(0), at(1))
    }

    /// The button an object is made by: a unit trained, an upgrade
    /// researched, a building built, an item bought.
    fn making(&self, id: &str) -> Option<Command> {
        let kind = self.kind_of(id)?;
        let nth = match kind {
            Kind::Upgrade => self.level(id) as usize,
            Kind::Unit if is_hero(id) => self.units.iter().filter(|u| u.unit.player == self.viewer && is_hero(&u.id)).count(),
            _ => 0,
        };
        if kind == Kind::Upgrade && nth >= self.number(kind, id, "maxlevel").max(1.0) as usize || self.viewer == self.tables.viewer && self.unavailable.contains(id) {
            return None;
        }
        let art = self.list(kind, id, "art");
        Some(Command {
            place: self.place(kind, id, "buttonpos"),
            art: art.get(if kind == Kind::Upgrade { nth } else { 0 }).or(art.first()).cloned().unwrap_or_default(),
            id: id.into(),
            kind: kind_name(kind),
            name: self.name_of(id),
            tip: self.text(kind, id, "tip").into(),
            uber: self.text(kind, id, "ubertip").into(),
            count: None,
            wants: self.wants(kind, id, nth),
            opens: None,
            passive: false,
        })
    }

    /// One of the game's own commands (`Units\CommandFunc.txt`).
    fn command(&self, skin: &Skin, id: &str) -> Command {
        let mut at = self.said(id, "buttonpos").split(',').map(|n| n.trim().parse().unwrap_or(0));
        Command {
            place: (at.next().unwrap_or(0), at.next().unwrap_or(0)),
            art: skin.named(self.said(id, "art")),
            id: id.into(),
            kind: "command",
            name: id.into(),
            tip: self.said(id, "tip").into(),
            uber: self.said(id, "ubertip").into(),
            count: None,
            wants: Vec::new(),
            opens: None,
            passive: false,
        }
    }

    /// An ability's button; `un` its second state's (`Unart`).
    fn ability(&self, id: &str, un: bool) -> Option<Command> {
        let k = Kind::Ability;
        let (art, place, tip, uber) = if un { ("unart", "unbuttonpos", "untip", "unubertip") } else { ("art", "buttonpos", "tip", "ubertip") };
        let art = self.get(k, id, art)?.to_string();
        Some(Command {
            place: self.place(k, id, place),
            passive: art.to_ascii_lowercase().contains("\\passivebuttons\\"),
            art,
            id: id.into(),
            kind: "ability",
            name: self.name_of(id),
            tip: self.text(k, id, tip).into(),
            uber: self.text(k, id, uber).into(),
            count: None,
            wants: if self.number(k, id, "checkdep") == 0.0 { Vec::new() } else { self.wants(k, id, 0) },
            opens: None,
        })
    }

    /// The command card of `u` (its `card`: the building menu `build`, the
    /// hero's skills `skills`, else its own); `mine`: the viewer's to
    /// command.
    fn card(&self, skin: &Skin, u: &Placed, card: &str, mine: bool) -> Vec<Command> {
        let id = u.id.as_str();
        let k = Kind::Unit;
        let mut out = Vec::new();
        let abilities = self.abilities(u);
        // A shop's goods, to anyone with a unit at it.
        let shop = abilities.iter().find(|a| matches!(self.code(a), "Aneu" | "Aall"));
        let buyer = shop.is_some_and(|a| self.buyer(u, self.number(Kind::Ability, a, "dataa1")));
        let mut sells = |key: &str| {
            for id in self.list(k, id, key) {
                if let Some(mut c) = self.making(&id) {
                    let kind = self.kind_of(&id).unwrap_or(k);
                    let start = self.number(kind, &id, "stockstart");
                    let now = u.now.goods.iter().find(|g| g.0 == id);
                    let count = now.map_or_else(|| if start > 0.0 { 0 } else { self.number(kind, &id, "stockmax") as i64 }, |g| g.1);
                    let start = now.map_or(start, |g| g.2 as f32);
                    // The unit's own shop counts no stock of what it can't
                    // sell yet.
                    c.count = (c.wants.is_empty() || key != "makeitems").then_some(count);
                    if !buyer {
                        c.wants.insert(0, NOBODY_NEAR.into());
                    }
                    if count == 0 {
                        c.wants.push(format!("in stock from the {start} second"));
                    }
                    out.push(c);
                }
            }
        };
        if mine || neutral(u.unit.player) {
            sells("sellitems");
            sells("sellunits");
        }
        if mine {
            sells("makeitems");
        }
        // Whose unit buys: a shop that asks has `Anei`'s button.
        let mut asks = None;
        if (mine || neutral(u.unit.player)) && shop.is_some_and(|a| self.number(Kind::Ability, a, "datac1") == 1.0) {
            // (A button with no ability: `Anei` is in no table.)
            asks = Some(self.command(skin, "Anei"));
            if let Some(c) = asks.as_mut().filter(|_| !buyer) {
                c.wants = vec![NOBODY_NEAR.into()];
            }
        }
        if !mine {
            out.extend(asks);
            // What a neutral building does for who comes to it.
            if neutral(u.unit.player) {
                out.extend(abilities.iter().filter(|a| self.code(a) == "Andt").filter_map(|a| self.ability(a, false)).map(|mut c| {
                    if !buyer {
                        c.wants = vec![NOBODY_NEAR.into()];
                    }
                    c
                }));
            }
            return out;
        }
        let points = self.points(u);
        match card {
            "build" => {
                out.clear();
                out.extend(self.list(k, id, "builds").iter().filter_map(|b| self.making(b)));
                out.push(Command { opens: Some(""), ..self.command(skin, "CmdCancel") });
                return out;
            }
            "skills" => {
                out.clear();
                for a in self.list(k, id, "heroabillist") {
                    let learned = self.learned(u, &a);
                    if learned as f32 >= self.number(Kind::Ability, &a, "levels") {
                        continue;
                    }
                    let Some(art) = self.get(Kind::Ability, &a, "researchart").or(self.get(Kind::Ability, &a, "art")) else { continue };
                    let from = self.level_for(&a, i64::from(learned));
                    out.push(Command {
                        place: self.place(Kind::Ability, &a, "researchbuttonpos"),
                        art: art.into(),
                        kind: "ability",
                        name: self.name_of(&a),
                        tip: self.text(Kind::Ability, &a, "researchtip").into(),
                        uber: self.text(Kind::Ability, &a, "researchubertip").into(),
                        count: Some(i64::from(learned) + 1),
                        wants: if (u.unit.level as f32) < from { vec![format!("the hero's level {from}")] } else { Vec::new() },
                        id: a,
                        opens: None,
                        passive: false,
                    });
                }
                out.push(Command { opens: Some(""), ..self.command(skin, "CmdCancel") });
                return out;
            }
            _ => {}
        }
        out.extend(asks);
        let building = self.number(k, id, "isbldg") == 1.0;
        let attacks = self.attacks(id).iter().any(|n| self.get(k, id, &format!("showui{n}")) != Some("0"));
        let moves = self.number(k, id, "spd") > 0.0 && !building;
        let mut own = |id: &str| out.push(self.command(skin, id));
        if moves {
            own("CmdMove");
        }
        if moves || attacks {
            own("CmdStop");
        }
        if moves {
            own("CmdHoldPos");
        }
        if attacks {
            own("CmdAttack");
        }
        if self.attacks(id).iter().any(|n| matches!(self.text(k, id, &format!("weaptp{n}")), "artillery" | "aline")) {
            own("CmdAttackGround");
        }
        if moves {
            own("CmdPatrol");
        }
        let trains = self.list(k, id, "trains");
        if building && (!trains.is_empty() || self.number(k, id, "revive") == 1.0) {
            own("CmdRally");
        }
        if !self.list(k, id, "builds").is_empty() {
            // Its race's button; any other's the plain one.
            let race = self.text(k, id, "race");
            let command = ["Human", "Orc", "NightElf", "Undead"].iter().find(|r| r.eq_ignore_ascii_case(race)).map(|r| format!("CmdBuild{r}"));
            out.push(Command { opens: Some("build"), ..self.command(skin, command.as_deref().unwrap_or("CmdBuild")) });
        }
        if points > 0 {
            out.push(Command { count: Some(points), opens: Some("skills"), ..self.command(skin, "CmdSelectSkill") });
        }
        // (While it's made another building, nothing else.)
        let upgrades = self.list(k, id, "upgrade");
        let another = u.now.work.into || u.now.work.site;
        for made in trains.iter().chain(&upgrades).chain(&self.list(k, id, "researches")).filter(|_| !another).filter(|m| !self.asked(m)) {
            out.extend(self.making(made));
        }
        if another || !u.now.work.asked.is_empty() {
            out.push(self.command(skin, "CmdCancel"));
        }
        let rooted = building && abilities.iter().any(|a| self.code(a) == "Aroo");
        // (A friend's has its commands alone.)
        if u.unit.player != self.viewer {
            return out;
        }
        let learned = self.list(k, id, "heroabillist").into_iter().filter(|a| self.learned(u, a) > 0);
        for a in abilities.iter().cloned().chain(learned) {
            // An inventory's art is no button's.
            if self.unavailable.contains(&a) || self.code(&a) == "AInv" {
                continue;
            }
            // Who buys at it is asked by `Anei`'s button, nothing is eaten
            // by what stands on its roots.
            if matches!(self.code(&a), "Aneu" | "Aall") || self.code(&a) == "Aeat" && rooted {
                continue;
            }
            let on = self.active(u, &a);
            // Cast by itself: its button turns that off. A building that
            // stands on its roots: the button pulls them up.
            let un = on && !self.text(Kind::Ability, &a, "orderoff").is_empty() && self.ability_allowed(&a) || on && self.toggles(&a) || self.code(&a) == "Aroo" && building;
            out.extend(self.ability(&a, un));
            // The town hall's bell: both at once.
            if self.code(&a) == "Amic" {
                out.extend(self.ability(&a, true));
            }
        }
        out
    }

    /// What the info panel says a unit is (`Units\\UnitGlobalStrings.txt`);
    /// nothing said: a space.
    fn class(&self, id: &str) -> String {
        if self.number(Kind::Unit, id, "isbldg") == 1.0 {
            return " ".into();
        }
        let types = self.list(Kind::Unit, id, "type");
        let said = types.iter().map(|t| self.said("Categories", &format!("{}class", t.to_ascii_lowercase()))).find(|t| !t.is_empty());
        said.unwrap_or(" ").to_string()
    }

    /// A unit's abilities, its hero's own aside: its type's, those given.
    fn abilities(&self, u: &Placed) -> Vec<String> {
        let own = self.list(Kind::Unit, &u.id, "abillist").into_iter().filter(|a| !u.now.taken.contains(a));
        own.chain(u.now.given.iter().cloned()).collect()
    }

    /// Its inventory's ability, if it has what that needs.
    fn inventory(&self, u: &Placed) -> Option<String> {
        self.abilities(u).into_iter().find(|a| self.code(a) == "AInv" && self.ability_allowed(a))
    }

    /// A hero's ability's level, as it's placed.
    fn learned(&self, u: &Placed, ability: &str) -> u32 {
        u.unit.abilities.iter().find(|a| a.0.to_string() == ability).map_or(0, |a| a.2)
    }

    /// A hero's skill points to spend.
    fn points(&self, u: &Placed) -> i64 {
        if !is_hero(&u.id) {
            return 0;
        }
        if let Some(points) = u.now.points {
            return points;
        }
        let all = self.list(Kind::Unit, &u.id, "heroabillist");
        let learned: u32 = all.iter().map(|a| self.learned(u, a)).sum();
        if all.is_empty() { 0 } else { i64::from(u.unit.level.max(1)) - i64::from(learned) }
    }

    /// The attacks a unit has: 1, 2; what stands on its roots, those its
    /// `Aroo` says.
    fn attacks(&self, id: &str) -> Vec<u32> {
        let k = Kind::Unit;
        let roots = self.list(k, id, "abillist").into_iter().find(|a| self.code(a) == "Aroo").filter(|_| self.number(k, id, "isbldg") == 1.0);
        let on = roots.map_or(self.number(k, id, "weapson"), |a| self.number(Kind::Ability, &a, "dataa1")) as u32;
        (1..=2).filter(|n| on & n != 0).collect()
    }

    /// Those the info panel shows: not one for trees only, nor a second
    /// like the first.
    fn damages(&self, id: &str) -> Vec<u32> {
        let k = Kind::Unit;
        let of = |n: u32| ["dmgplus", "dice", "sides", "atktype"].map(|f| self.get(k, id, &format!("{f}{n}")));
        let mut out: Vec<u32> = self.attacks(id).into_iter().filter(|n| self.get(k, id, &format!("targs{n}")) != Some("tree")).collect();
        out.dedup_by(|b, a| of(*a) == of(*b));
        out
    }

    /// Is there a unit of the viewer's as near as `range`?
    fn buyer(&self, shop: &Placed, range: f32) -> bool {
        let at = |u: &Placed| (u.unit.placement.x, u.unit.placement.y);
        let (x, y) = at(shop);
        self.units.iter().filter(|u| u.unit.player == self.viewer && self.number(Kind::Unit, &u.id, "isbldg") != 1.0).any(|u| (at(u).0 - x).hypot(at(u).1 - y) <= range)
    }

    /// The abilities that add to it: its items', those given it.
    fn adding<'a>(&'a self, u: &'a Placed) -> impl Iterator<Item = String> + 'a {
        u.unit.items.iter().flat_map(|(_, item)| self.list(Kind::Item, &item.to_string(), "abillist")).chain(u.now.given.iter().cloned())
    }

    /// The items' bonuses of one kind (`AIat`'s attack ...): the sum of
    /// their first data.
    fn bonus(&self, u: &Placed, code: &str) -> i64 {
        self.adding(u).filter(|a| self.code(a) == code).map(|a| self.number(Kind::Ability, &a, "dataa1") as i64).sum()
    }

    /// A hero's strength, agility, intelligence; None: not a hero.
    fn stats(&self, u: &Placed) -> Option<[i64; 3]> {
        is_hero(&u.id).then(|| {
            let up = u.unit.level.max(1) - 1;
            std::array::from_fn(|i| match u.unit.stats[i] {
                0 => {
                    let key = ["str", "agi", "int"][i];
                    (self.number(Kind::Unit, &u.id, key) + self.number(Kind::Unit, &u.id, &format!("{key}plus")) * up as f32 + 1e-4) as i64 + u.now.raised[i]
                }
                set => i64::from(set),
            })
        })
    }

    /// What a hero's items add to its strength, agility, intelligence
    /// (`AIab`: agility, intelligence, strength).
    fn more(&self, u: &Placed, which: usize) -> i64 {
        self.adding(u).filter(|a| self.code(a) == "AIab").map(|a| self.number(Kind::Ability, &a, ["datac1", "dataa1", "datab1"][which]) as i64).sum()
    }

    /// Life and mana: now and at most (0 at most: it has none).
    fn life_and_mana(&self, u: &Placed) -> [[i64; 2]; 2] {
        let k = Kind::Unit;
        let stats = self.stats(u).map_or([0; 3], |s| std::array::from_fn(|i| s[i] + self.more(u, i)));
        let life = self.number(k, &u.id, "hp") as i64 + (stats[0] as f32 * self.constant("StrHitPointBonus", 25.0)) as i64 + u.now.more_life + u.now.risen[0] + self.bonus(u, "AIml");
        let mana = self.number(k, &u.id, "manan") as i64 + (stats[2] as f32 * self.constant("IntManaBonus", 15.0)) as i64 + u.now.risen[1] + self.bonus(u, "AImm");
        if let Some(has) = u.now.has {
            return [[has[0] as i64, life], [has[1] as i64, mana]];
        }
        let now = if u.unit.hp < 0 { life } else { life * i64::from(u.unit.hp) / 100 };
        let has = match u.unit.mana {
            // A hero is placed with all of it.
            m if m < 0 => if is_hero(&u.id) { mana } else { self.number(k, &u.id, "mana0") as i64 },
            m => i64::from(m),
        };
        [[now, life], [has.min(mana), mana]]
    }

    /// The level of the first of the unit's upgrades of these classes;
    /// None: it has none.
    fn upgraded(&self, id: &str, classes: &[&str]) -> Option<i32> {
        self.list(Kind::Unit, id, "upgrades").iter().find(|u| self.get(Kind::Upgrade, u, "class").is_some_and(|c| classes.contains(&c))).map(|u| self.level(u))
    }
}

/// A hero's id starts with a capital.
fn is_hero(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_uppercase())
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Unit => "unit",
        Kind::Item => "item",
        Kind::Upgrade => "upgrade",
        _ => "ability",
    }
}

/// What an item of the inventory is used with: `""` nothing, `T` a unit,
/// `P` a place; null: it isn't used.
fn uses_of(map: &Map, id: &str) -> Option<&'static str> {
    map.item_used(id).map(|(_, with)| if with.contains('I') { "" } else { with })
}

/// An icon's disabled picture, as the game names it.
fn disabled(art: &str) -> String {
    format!("ReplaceableTextures\\CommandButtonsDisabled\\DIS{}", art.rsplit(['\\', '/']).next().unwrap_or(art))
}

type Points<'a> = &'a [(u8, usize, u8, f32, f32)];

/// The console's frames as they're put together.
struct Screen<'a> {
    map: &'a Map,
    skin: Skin,
    /// The skin of the unit's race: its commands' icons.
    own: Skin,
    fonts: Fonts,
    textures: BTreeSet<String>,
    nodes: Vec<Value>,
    rects: Vec<Option<[f32; 4]>>,
}

impl Screen<'_> {
    /// A frame the game's code makes: where its points say.
    fn add(&mut self, parent: Option<usize>, kind: &str, name: &str, points: Points, size: [f32; 2], draw: Value) -> usize {
        // The known sides along an axis: low, middle, high.
        let side = |along: usize| {
            let at = |p: u8| if along == 0 { usize::from(p % 3) } else { usize::from(2 - p / 3) };
            let mut s = [None; 3];
            for &(p, to, tp, x, y) in points {
                if let Some(r) = self.rects[to] {
                    let (lo, hi) = (r[along], r[along + 2]);
                    s[at(p)] = Some([lo, (lo + hi) / 2.0, hi][at(tp)] + if along == 0 { x } else { y });
                }
            }
            let w = size[along];
            match s {
                [Some(a), _, Some(b)] => Some([a, b]),
                [Some(a), ..] => Some([a, a + w]),
                [_, Some(m), _] => Some([m - w / 2.0, m + w / 2.0]),
                [.., Some(b)] => Some([b - w, b]),
                _ => None,
            }
        };
        let rect = if points.is_empty() { Some([0.0, 0.0, size[0], size[1]]) } else { side(0).zip(side(1)).map(|(x, y)| [x[0], y[0], x[1], y[1]]) };
        let points = self.points(points);
        self.nodes.push(json!({
            "parent": parent, "name": Some(name).filter(|n| !n.is_empty()), "kind": kind, "part": null, "shown": true, "rect": rect, "size": size, "points": points,
            "own": false, "span": [0, 0, 0, 0], "chain": [], "layer": null, "draw": draw, "code": null,
        }));
        self.rects.push(rect);
        self.nodes.len() - 1
    }

    fn points(&self, points: Points) -> Vec<Value> {
        points
            .iter()
            .map(|&(p, to, tp, x, y)| json!({"point": POINTS[p as usize], "to": self.label(to), "node": to, "toPoint": POINTS[tp as usize], "x": x, "y": y, "own": false, "said": false}))
            .collect()
    }

    fn label(&self, node: usize) -> String {
        let n = &self.nodes[node];
        n["name"].as_str().or(n["kind"].as_str()).unwrap_or("").to_string()
    }

    /// How code reaches the last node made.
    fn origin(&mut self, node: usize, kind: &str, index: usize) {
        self.nodes[node]["code"] = json!(format!("BlzGetOriginFrame(ORIGIN_FRAME_{kind}, {index})"));
    }

    /// What of a node the game sets again itself whenever a unit's
    /// selected (its `points`, whether it's `shown`; measured: the UI
    /// repo's `tests/moved.sh`): code's stays only held.
    fn own_again(&mut self, node: usize, what: &[&str]) {
        self.nodes[node]["game"] = json!(what);
    }

    fn texture(&mut self, file: &str) -> Value {
        let file = self.skin.named(file);
        self.textures.insert(file.clone());
        json!({"kind": "texture", "file": file})
    }

    /// A text of the code's own: its size its text's.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, parent: usize, points: Points, text: &str, font: &str, height: f32, color: [f32; 3], size: Option<[f32; 2]>, h: &str) -> usize {
        let font = self.skin.named(font);
        let size = size.unwrap_or_else(|| self.fonts.size(&font, text, height, 0.0));
        let draw = json!({"kind": "text", "text": text, "font": font, "height": height, "color": [color[0], color[1], color[2], 1.0], "shadow": [0.0, 0.0, 0.0, 0.9], "shadowOffset": [0.001, -0.001], "h": h, "v": "JUSTIFYMIDDLE", "offset": []});
        self.add(Some(parent), "String", "", points, size, draw)
    }

    /// A frame of the game's FDF files made by its code: `context` the one
    /// it's made with, `texts` its strings' texts, `files` its textures'
    /// names, `hidden` its frames the code hides. Gives its nodes by name.
    #[allow(clippy::too_many_arguments)]
    fn template(&mut self, parent: usize, name: &str, context: u32, points: Points, size: [Option<f32>; 2], set: &[(&str, &str, String)], hidden: &[&str]) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        let Some(def) = self.map.lib.frame(name) else { return out };
        let mut def = (**def).clone();
        let value = |frame: &Frame, key: &str| frame.prop(key).and_then(|p| p.numbers().first().copied()).unwrap_or(0.0);
        let mut want = [size[0].unwrap_or(value(&def, "Width")), size[1].unwrap_or(value(&def, "Height"))];
        change(&mut def, set);
        // The place first, by a frame of no drawing.
        let at = self.add(Some(parent), &def.kind.clone(), name, points, want, Value::Null);
        let Some(r) = self.rects[at] else { return out };
        want = [r[2] - r[0], r[3] - r[1]];
        for (key, v) in [("Width", want[0]), ("Height", want[1])] {
            let p = Prop { name: key.into(), values: vec![fdf_rs::ast::ValueKind::Number(f64::from(v))], file: def.file, span: def.span, inherited: false };
            def.props.push(p);
        }
        // `SetAllPoints` is over its parent: it has been.
        def.props.retain(|p| p.name != "SetAllPoints");
        let nodes = layout::layout(&self.map.lib, &Rc::new(def), Some([r[0], r[3]]), &measure(&self.skin, &self.fonts, &crate::frames::Models::default()));
        let of = |i: usize| at + i;
        for (i, n) in nodes.iter().enumerate() {
            let decorated = matches!(&n.what, What::Art(_)) && n.parent.is_some_and(|p| nodes[p].prop("DecorateFileNames").is_some());
            let draw = drawn(&self.map.lib, &self.skin, n, decorated, &mut self.textures);
            if let Some(n) = n.name() {
                out.insert(n.to_string(), of(i));
            }
            let shown = n.shown && !n.name().is_some_and(|n| hidden.contains(&n));
            let code = n.name().map(|n| format!("BlzGetFrameByName(\"{n}\", {context})"));
            if i == 0 {
                self.nodes[at]["draw"] = draw;
                self.nodes[at]["code"] = json!(code);
                continue;
            }
            self.nodes.push(node(n, &nodes, at, shown, draw, code));
            self.rects.push(n.rect);
        }
        out
    }

    /// A button with an icon, as the game makes one: the icon over all of
    /// it, a number in its corner.
    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, parent: usize, kind: &str, points: Points, side: f32, icon: Option<&str>, count: Option<i64>) -> usize {
        let at = self.add(Some(parent), kind, "", points, [side; 2], Value::Null);
        if let Some(icon) = icon {
            let draw = self.texture(icon);
            self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
        }
        if let Some(n) = count {
            let draw = self.texture("CommandButtonNumberOverlay");
            let box_ = self.add(Some(at), "SIMPLEFRAME", "", &[(BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.015625; 2], Value::Null);
            self.add(Some(box_), "Texture", "", &[(TOPLEFT, box_, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, box_, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
            self.text(box_, &[(CENTER, box_, CENTER, 0.0, -0.0006)], &n.to_string(), "MasterFont", 0.009, [1.0; 3], None, "JUSTIFYCENTER");
        }
        at
    }

    /// A bar filled as far as `part`, black under it.
    fn bar(&mut self, parent: usize, points: Points, size: [f32; 2], file: &str, color: [f32; 3], part: f32) -> usize {
        let at = self.add(Some(parent), "SIMPLESTATUSBAR", "", points, size, Value::Null);
        self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, -0.001, 0.001), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.001, -0.001)], [0.0; 2], json!({"kind": "fill", "color": [0.0, 0.0, 0.0, 1.0]}));
        let mut draw = self.texture(file);
        draw["color"] = json!([color[0], color[1], color[2], 1.0]);
        draw["part"] = json!(part.clamp(0.0, 1.0));
        self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
        at
    }
}

/// Strings' texts and textures' names changed (`(the art's name, the
/// statement, the value)`), in the frame and all it has.
fn change(frame: &mut Frame, set: &[(&str, &str, String)]) {
    let art = |a: &mut Art| {
        for (name, statement, value) in set {
            if a.name.as_deref() == Some(name) {
                a.props.push(Prop { name: statement.to_string(), values: vec![fdf_rs::ast::ValueKind::Str(value.clone())], file: a.file, span: a.span, inherited: false });
            }
        }
    };
    frame.art.iter_mut().for_each(art);
    for c in &mut frame.children {
        let mut own = (**c).clone();
        change(&mut own, set);
        *c = Rc::new(own);
    }
}

/// Whether a node is a simple frame or its art: not one of the game's
/// own `CFrame`s, nor an FDF's (`cut`).
fn is_simple(n: &Value) -> bool {
    n["cut"] != true && !["CGameUI", "CWorldFrameWar3", "CMinimap", "CPortraitButton", "CTimeOfDayIndicator", "CTimeCover"].iter().any(|k| n["kind"] == *k)
}

/// A frame shown or hidden, as the game does. A simple one in a hidden one
/// is hidden, and stays as it is (false); shown, all the simple frames in
/// it are, those hidden by themselves too.
pub(crate) fn show(nodes: &mut [Value], i: usize, shown: bool) -> bool {
    let simple = |n: &Value| is_simple(n) && !matches!(n["kind"].as_str(), Some("String" | "Texture"));
    if simple(&nodes[i]) {
        let up = |i: usize| nodes[i]["parent"].as_u64().map(|p| p as usize).filter(|p| simple(&nodes[*p]));
        if std::iter::successors(up(i), |p| up(*p)).any(|p| nodes[p]["shown"] == false) {
            return false;
        }
        if shown && nodes[i]["shown"] == false {
            let mut of = vec![i];
            while let Some(p) = of.pop() {
                let within: Vec<usize> = (0..nodes.len()).filter(|k| nodes[*k]["parent"].as_u64() == Some(p as u64) && simple(&nodes[*k])).collect();
                within.iter().for_each(|k| nodes[*k]["shown"] = json!(true));
                of.extend(within);
            }
        }
    }
    nodes[i]["shown"] = json!(shown);
    true
}

/// The simple frames' levels, of those that have none yet, as the game
/// gives them: one more than the parent's, the console's 1, a String's and
/// a Texture's their frame's. All of a screen's are drawn by them, under
/// what isn't simple.
pub(crate) fn levels(nodes: &mut [Value]) {
    for i in 0..nodes.len() {
        if !nodes[i]["level"].is_null() || !is_simple(&nodes[i]) {
            continue;
        }
        let of = nodes[i]["parent"].as_u64().map(|p| &nodes[p as usize]).filter(|p| p["simple"] == true);
        let up = of.map_or(1, |p| p["level"].as_i64().unwrap_or(1));
        let art = matches!(nodes[i]["kind"].as_str(), Some("String" | "Texture"));
        nodes[i]["level"] = json!(if art || nodes[i]["name"] == "ConsoleUI" { up } else { up + 1 });
        nodes[i]["simple"] = json!(true);
    }
}

/// One of an FDF frame's nodes for the page, `at` where the frame's first
/// is.
pub(crate) fn node(n: &Node, nodes: &[Node], at: usize, shown: bool, draw: Value, code: Option<String>) -> Value {
    let points: Vec<Value> = n
        .points
        .iter()
        .map(|p| {
            let (to, tp, node) = match &p.to {
                To::Screen => (None, 0, None),
                To::Node(t, tp) => (Some(nodes[*t].name().unwrap_or("").to_string()), *tp, Some(at + t)),
                To::Missing(t, tp) => (Some(t.clone()), *tp, None),
            };
            json!({"point": POINTS[p.point as usize], "to": to, "node": node, "toPoint": POINTS[tp as usize], "x": p.x, "y": p.y, "own": false, "said": p.said.is_some()})
        })
        .collect();
    let (kind, chain, layer) = match &n.what {
        What::Frame(f) => (f.kind.as_str(), f.chain.clone(), None),
        What::Art(a) => (if a.string { "String" } else { "Texture" }, Vec::new(), a.layer.clone()),
    };
    json!({
        "parent": n.parent.map(|p| p + at), "name": n.name(), "kind": kind, "part": n.part, "shown": shown, "rect": n.rect, "size": n.size, "points": points,
        "own": false, "span": [0, 0, 0, 0], "chain": chain, "layer": layer, "draw": draw, "code": code,
    })
}

/// The console with unit `want` (its place in `war3mapUnits.doo`'s list;
/// none: the viewer's first) picked, its command card `card`, in the skin
/// of `race` (empty: the viewer's), its frames where the map's code puts
/// them (`moves`). JSON, `frames::view`'s with the map's units.
pub fn view(game: &Game, map: &Map, want: Option<usize>, card: &str, race: &str, moves: Option<&Moves>) -> Value {
    // With the units as the code leaves them.
    let after = moves.and_then(|m| m.units.clone()).zip(moves).map(|(units, m)| map.with(units, &m.techs));
    let from = map.shown(want).map(|i| map.units[i].index);
    let map = after.as_ref().unwrap_or(map);
    // (Selected by what's done with the code, or by it; none, by it.)
    let place = |i: &usize| map.units.iter().position(|u| u.index == *i);
    let (mut group, picked): (Vec<usize>, _) = match moves.and_then(|m| m.selected.as_ref()) {
        Some((all, turn)) => (all.iter().filter_map(place).collect(), turn.as_ref().and_then(place)),
        None => (map.shown(want).into_iter().collect(), map.shown(want)),
    };
    map.panel_sort(&mut group, |u| &map.units[*u]);
    let race = if race.is_empty() { map.race } else { race };
    let mut fonts = Fonts::default();
    let skin = Skin::read(game, race);
    for font in ["MasterFont", "InfoPanelTextFont"] {
        fonts.read(game, &skin.named(font));
    }
    let own = picked.map_or("", |i| map.text(Kind::Unit, &map.units[i].id, "race"));
    let own = ["Human", "Orc", "NightElf", "Undead"].into_iter().find(|r| r.eq_ignore_ascii_case(own)).unwrap_or("Default");
    let own = Skin::read(game, own);
    let mut s = Screen { map, skin, own, fonts, textures: BTreeSet::new(), nodes: Vec::new(), rects: Vec::new() };
    let ui = s.add(None, "CGameUI", "", &[], [0.8, 0.6], Value::Null);
    s.origin(ui, "GAME_UI", 0);
    let world = s.add(Some(ui), "CWorldFrameWar3", "", &[(TOPRIGHT, ui, TOPRIGHT, 0.0, -0.02), (BOTTOMLEFT, ui, BOTTOMLEFT, 0.0, 0.13)], [0.0; 2], Value::Null);
    s.origin(world, "WORLD_FRAME", 0);
    let console = s.template(ui, "ConsoleUI", 0, &[(TOPLEFT, ui, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, ui, BOTTOMRIGHT, 0.0, 0.0)], [None; 2], &[], &[]).get("ConsoleUI").copied().unwrap_or(ui);

    s.minimap(ui, console);
    let mut problems = Vec::new();
    if let Some(u) = picked.map(|i| &map.units[i]) {
        s.portrait(ui, console, u);
        s.info(console, u, &group);
        // (A friend's beside one's own has its commands.)
        let mine = group.iter().any(|g| map.units[*g].unit.player == map.viewer);
        problems = s.commands(console, u, card, mine);
    } else if !map.units.is_empty() {
        s.nobody(ui, console);
    }
    s.bars(ui, moves.and_then(|m| m.resources));
    s.heroes(ui);
    levels(&mut s.nodes);
    let moved = moves.map(|m| {
        let mut made = Made::new(game, &map.lib, m.typed.clone(), &s.skin, &mut s.fonts, &mut s.textures);
        let calls = m.apply(&mut s.nodes, Some(&mut made));
        let mut notes: Vec<_> = m.notes.iter().chain(&made.notes).collect();
        notes.sort_by_key(|n| n.0);
        json!({"hold": m.has_hold(), "calls": calls, "played": m.played, "timers": m.timers, "time": m.time, "hour": m.hour, "mends": m.mends, "events": m.events, "dialogs": m.dialogs, "notes": notes.iter().map(|(line, message)| json!({"line": line, "message": message})).collect::<Vec<_>>()})
    });

    let units: Vec<Value> = map
        .units
        .iter()
        .map(|u| json!({"index": u.index, "id": u.id, "name": u.name, "player": u.unit.player, "x": u.unit.placement.x, "y": u.unit.placement.y, "building": map.number(Kind::Unit, &u.id, "isbldg") == 1.0, "hero": is_hero(&u.id)}))
        .collect();
    json!({
        "frames": [], "shown": "", "problems": problems, "nodes": s.nodes, "textures": s.textures, "fonts": s.fonts.files(),
        "units": units, "picked": picked.map(|i| map.units[i].index), "group": group.iter().map(|i| map.units[*i].index).collect::<Vec<_>>(), "from": from, "card": card, "race": race, "viewer": map.viewer, "moves": moved,
    })
}

impl Screen<'_> {
    fn minimap(&mut self, ui: usize, console: usize) {
        let picture = self.texture("war3mapMap.blp");
        let at = self.add(Some(ui), "CMinimap", "", &[(TOPRIGHT, ui, BOTTOMLEFT, 0.14875, 0.145), (BOTTOMLEFT, ui, BOTTOMLEFT, 0.00938, 0.00687)], [0.0; 2], picture);
        self.origin(at, "MINIMAP", 0);
        let buttons = [("MiniMapSignalButtonEnabled", 0.15438, 0.14375), ("MiniMapTerrainButtonActiveEnabled", 0.15438, 0.12188), ("MiniMapAllyButtonInactiveEnabled", 0.15438, 0.1), ("MiniMapCreepButtonActiveEnabled", 0.15438, 0.0775), ("MiniMapFormationOnButtonEnabled", 0.155, 0.05)];
        for (i, (file, x, y)) in buttons.into_iter().enumerate() {
            let at = self.add(Some(console), "SIMPLEBUTTON", "", &[(TOPLEFT, console, BOTTOMLEFT, x, y)], [0.023125, 0.020625], Value::Null);
            self.origin(at, "MINIMAP_BUTTON", i);
            // (In a frame of the game's with nothing in it else.)
            self.nodes[at]["level"] = json!(3);
            self.nodes[at]["simple"] = json!(true);
            let draw = self.texture(file);
            self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
        }
    }

    /// What there is with no one selected.
    fn nobody(&mut self, ui: usize, console: usize) {
        let face = self.add(Some(ui), "CPortraitButton", "", &[(BOTTOMLEFT, ui, BOTTOMLEFT, 0.2075, 0.03063)], [0.09, 0.085625], Value::Null);
        self.origin(face, "PORTRAIT", 0);
        let info = self.add(Some(console), "CInfoBar", "", &[(BOTTOMLEFT, console, BOTTOMLEFT, 0.30937, 0.0)], [0.188125, 0.114063], Value::Null);
        self.origin(info, "INFO_BAR", 0);
        self.no_items(info);
        self.command_bar(console);
    }

    /// The unit's face, its life and mana under it.
    fn portrait(&mut self, ui: usize, console: usize, u: &Placed) {
        let file = self.map.text(Kind::Unit, &u.id, "file").to_string();
        let at = self.add(Some(ui), "CPortraitButton", "", &[(BOTTOMLEFT, ui, BOTTOMLEFT, 0.2075, 0.03063)], [0.09, 0.085625], json!({"kind": "model", "sprite": "portrait", "file": file, "props": self.map.list(Kind::Unit, &u.id, "animprops"), "player": u.unit.player}));
        // Drawn before all of the console, whose art covers its corners.
        self.nodes[at]["under"] = json!(true);
        self.origin(at, "PORTRAIT", 0);
        let [life, mana] = self.map.life_and_mana(u);
        let part = life[0] as f32 / life[1].max(1) as f32;
        let size = Some([0.078125, 0.011875]);
        if life[1] > 0 && !self.invulnerable(u) {
            let text = format!("{} / {}", life[0], life[1]);
            self.text(console, &[(TOPLEFT, console, BOTTOMLEFT, 0.21438, 0.0283)], &text, "MasterFont", 0.0108, health(part), size, "JUSTIFYCENTER");
        }
        if mana[1] > 0 {
            let text = format!("{} / {}", mana[0], mana[1]);
            self.text(console, &[(TOPLEFT, console, BOTTOMLEFT, 0.21438, 0.01375)], &text, "MasterFont", 0.0108, [0.75, 0.75, 1.0], size, "JUSTIFYCENTER");
        }
    }

    fn invulnerable(&self, u: &Placed) -> bool {
        self.map.abilities(u).iter().any(|a| self.map.code(a) == "Avul") || u.now.under.iter().any(|b| b.safe)
    }

    /// The info panel: the unit's name, its damage, armor, what else it
    /// has; the items.
    fn info(&mut self, console: usize, u: &Placed, group: &[usize]) {
        let map = self.map;
        let k = Kind::Unit;
        let bar = self.add(Some(console), "CInfoBar", "", &[(BOTTOMLEFT, console, BOTTOMLEFT, 0.30937, 0.0)], [0.188125, 0.114063], Value::Null);
        self.origin(bar, "INFO_BAR", 0);
        if group.len() <= 1 && u.unit.player == map.viewer && (u.now.work.site || !u.now.work.asked.is_empty()) {
            self.at_work(bar, u);
            return self.items(bar, u);
        }
        let stats = map.stats(u);
        let name = match &stats {
            Some(_) => map.list(k, &u.id, "propernames").into_iter().next().unwrap_or_else(|| u.name.clone()),
            None => u.name.clone(),
        };
        let class = match &stats {
            Some(_) => map.lib.text("INFOPANEL_LEVEL_CLASS").replacen("%u", &u.unit.level.max(1).to_string(), 1).replacen("%s", &u.name, 1),
            None => map.class(&u.id),
        };
        let mut hidden = vec!["SimpleProgressIndicator", "SimpleBuildTimeIndicator", "SimpleBuildingActionLabel"];
        if stats.is_none() {
            hidden.push("SimpleHeroLevelBar");
        }
        let nodes = self.template(bar, "SimpleInfoPanelUnitDetail", 0, &[(TOPLEFT, bar, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, bar, BOTTOMRIGHT, 0.0, 0.0)], [None; 2], &[("SimpleNameValue", "Text", name), ("SimpleClassValue", "Text", class)], &hidden);
        let (Some(&panel), Some(&title)) = (nodes.get("SimpleInfoPanelUnitDetail"), nodes.get("SimpleNameValue")) else { return };
        self.own_again(panel, &["shown"]);
        if stats.is_some()
            && let Some(&level) = nodes.get("SimpleHeroLevelBar")
        {
            // The level's bar: the code says how wide, what's on it.
            let filled = self.bar(panel, &[(TOP, title, BOTTOM, 0.0, -0.0015)], [0.18, 0.015625], "SimpleXpBarConsole", [0.5, 0.0, 0.5], map.risen(u));
            let border = self.texture("SimpleXpBarBorder");
            self.add(Some(filled), "Texture", "", &[(TOPLEFT, filled, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, filled, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], border);
            self.own_again(filled, &["shown"]);
            for key in ["name", "code", "points"] {
                self.nodes[filled][key] = self.nodes[level][key].take();
            }
            self.nodes[level]["shown"] = json!(false);
        }

        // The icons: two at the left, one or a hero's at the right.
        let icon = |kind: &str, of: &str, upgraded: bool| format!("InfoPanelIcon{kind}{}{}", capital(of), if upgraded { "" } else { "Neutral" });
        let level = |l: Option<i32>| l.map_or(" ".to_string(), |l| l.to_string());
        let mut left: Vec<(&str, u32, Vec<(&str, &str, String)>)> = Vec::new();
        let texts = |file: String, level: String, value: String| vec![("InfoPanelIconBackdrop", "File", file), ("InfoPanelIconLevel", "Text", level), ("InfoPanelIconValue", "Text", value)];
        let gold = map.list(k, &u.id, "abillist").iter().any(|a| map.code(a) == "Agld");
        // What its items add to a hero's own stat, to its attack too.
        let main = ["STR", "AGI", "INT"].iter().position(|m| map.text(k, &u.id, "primary").eq_ignore_ascii_case(m));
        let more = main.filter(|_| stats.is_some()).map_or(0, |i| (map.more(u, i) as f32 * map.constant("StrAttackBonus", 1.0)) as i64);
        for (i, n) in map.damages(&u.id).into_iter().enumerate() {
            let of = |key: &str| map.number(k, &u.id, &format!("{key}{n}")) as i64;
            let main = stats.map_or(0, |s| (s[match map.text(k, &u.id, "primary") { "STR" => 0, "AGI" => 1, _ => 2 }] as f32 * map.constant("StrAttackBonus", 1.0)) as i64);
            let (least, most) = (of("dmgplus") + of("dice") + main, of("dmgplus") + of("dice") * of("sides") + main);
            let up = map.upgraded(&u.id, &["melee", "ranged", "artillery"]);
            let value = format!("{least} - {most}{}", plus(map.bonus(u, "AIat") + more));
            left.push(("SimpleInfoPanelIconDamage", i as u32, texts(icon("Damage", map.text(k, &u.id, &format!("atktype{n}")), up.is_some()), level(up), value)));
        }
        if gold {
            left.insert(0, ("SimpleInfoPanelIconGold", 5, vec![("InfoPanelIconLevel", "Text", String::new()), ("InfoPanelIconValue", "Text", u.unit.gold.to_string())]));
        }
        let up = map.upgraded(&u.id, &["armor"]);
        let armor = map.number(k, &u.id, "def") + stats.map_or(0.0, |s| map.constant("AgiDefenseBase", -2.0) + s[1] as f32 * map.constant("AgiDefenseBonus", 0.3));
        let value = if self.invulnerable(u) { map.lib.text("INVULNERABLE").to_string() } else { format!("{}{}", armor.round() as i64, plus(map.bonus(u, "AIde"))) };
        left.push(("SimpleInfoPanelIconArmor", 2, texts(icon("Armor", map.text(k, &u.id, "deftype"), up.is_some() || stats.is_some()), level(up), value)));
        let half = [Some(0.0940625), None];
        let mut under = (panel, TOPLEFT, -0.03125);
        let mut first = None;
        for (name, context, set) in left {
            // The second damage is beside the first.
            let beside = first.filter(|_| (name, context) == ("SimpleInfoPanelIconDamage", 1));
            let points = beside.map_or((TOPLEFT, under.0, under.1, 0.0, under.2), |f| (TOPLEFT, f, TOPRIGHT, 0.0, 0.0));
            let nodes = self.template(panel, name, context, &[points], half, &set, &[]);
            let Some(&at) = nodes.get(name) else { continue };
            if beside.is_some() {
                continue;
            }
            first.get_or_insert(at);
            under = (at, BOTTOMLEFT, 0.0);
        }
        let Some(first) = first else { return };
        // The icons this unit hasn't: there, hidden, where they were last.
        for (name, context) in [("SimpleInfoPanelIconDamage", 0), ("SimpleInfoPanelIconDamage", 1), ("SimpleInfoPanelIconGold", 5)] {
            self.absent(panel, name, context, if context == 1 { (TOPLEFT, first, TOPRIGHT, 0.0, 0.0) } else { (TOPLEFT, panel, TOPLEFT, 0.0, -0.03125) });
        }
        let right = &[(TOPLEFT, first, TOPRIGHT, 0.0, 0.0)];
        let food = map.number(k, &u.id, "fmade") as i64;
        if let Some(stats) = stats {
            let main = map.text(k, &u.id, "primary").to_ascii_uppercase();
            let mut set = vec![("InfoPanelIconHeroIcon", "File", format!("InfoPanelIconHeroIcon{main}"))];
            for (i, name) in ["InfoPanelIconHeroStrengthValue", "InfoPanelIconHeroAgilityValue", "InfoPanelIconHeroIntellectValue"].into_iter().enumerate() {
                set.push((name, "Text", format!("{}{}", stats[i], plus(map.more(u, i)))));
            }
            self.template(panel, "SimpleInfoPanelIconHero", 6, right, half, &set, &[]);
        } else if food > 0 {
            self.template(panel, "SimpleInfoPanelIconFood", 4, right, half, &[("InfoPanelIconLevel", "Text", String::new()), ("InfoPanelIconValue", "Text", food.to_string())], &[]);
        } else if let (Some(rank), Some(art)) = (map.upgraded(&u.id, &["caster"]), map.get(k, &u.id, "casterupgradeart")) {
            let names = map.list(k, &u.id, "casterupgradename");
            let set = texts(art.into(), rank.to_string(), names.get(rank.max(0) as usize).cloned().unwrap_or_default());
            self.template(panel, "SimpleInfoPanelIconRank", 3, right, half, &set, &[]);
        }
        for (name, context) in [("SimpleInfoPanelIconRank", 3), ("SimpleInfoPanelIconFood", 4), ("SimpleInfoPanelIconHero", 6)] {
            self.absent(panel, name, context, (TOPLEFT, first, TOPRIGHT, 0.0, 0.0));
        }
        let icons: Vec<usize> = (0..self.nodes.len()).filter(|i| self.nodes[*i]["parent"] == panel && self.nodes[*i]["name"].as_str().is_some_and(|n| n.starts_with("SimpleInfoPanelIcon"))).collect();
        for i in icons {
            self.own_again(i, &["points", "shown"]);
        }
        if map.number(k, &u.id, "isbldg") != 1.0 {
            let buffs = self.add(Some(panel), "CBuffBar", "", &[(BOTTOMRIGHT, panel, BOTTOMRIGHT, -0.003, 0.00569)], [0.12, 0.015], Value::Null);
            let text = map.lib.text("COLON_STATUS").to_string();
            self.text(buffs, &[(RIGHT, buffs, LEFT, -0.01, 0.0)], &text, "InfoPanelTextFont", 0.0085, [0.99, 0.827, 0.0705], None, "JUSTIFYLEFT");
            for (i, art) in map.buff_icons(u).iter().take(8).enumerate() {
                let at = self.add(Some(buffs), "CBuffIndicator", "", &[(TOPLEFT, buffs, TOPLEFT, 0.015 * i as f32, 0.0)], [0.015; 2], Value::Null);
                let draw = self.texture(art);
                self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
            }
        }
        if group.len() > 1 {
            self.nodes[panel]["shown"] = json!(false);
            self.group(bar, u, group);
        }
        self.items(bar, u);
    }

    /// The panel of a building at work: what it does, how far it is, the
    /// first of what's asked big, the rest in a row.
    fn at_work(&mut self, bar: usize, u: &Placed) {
        let map = self.map;
        let work = &u.now.work;
        let queue = !work.site && !work.into;
        let first = work.asked.first().unwrap_or(&u.id);
        let label = match map.kind_of(first) {
            _ if !queue => "CONSTRUCTING",
            _ if work.revives => "REVIVING",
            Some(Kind::Upgrade) => "RESEARCHING",
            _ => "TRAINING",
        };
        let label = map.lib.text(label).to_string();
        let mut hidden = vec!["SimpleBuildTimeIndicator", "SimpleBuildingDescriptionValue"];
        if !queue {
            hidden.push("SimpleBuildQueueBackdrop");
        }
        let nodes = self.template(bar, "SimpleInfoPanelBuildingDetail", 1, &[(TOPLEFT, bar, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, bar, BOTTOMRIGHT, 0.0, 0.0)], [None; 2], &[("SimpleBuildingNameValue", "Text", u.name.clone()), ("SimpleBuildingActionLabel", "Text", label)], &hidden);
        let Some(&panel) = nodes.get("SimpleInfoPanelBuildingDetail") else { return };
        self.own_again(panel, &["shown"]);
        let whole = |at: usize| [(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)];
        if let Some(&was) = nodes.get("SimpleBuildTimeIndicator") {
            let filled = self.add(Some(panel), "SIMPLESTATUSBAR", "", &[(TOPLEFT, panel, TOPLEFT, 0.06125, -0.038125)], [0.105, 0.01], Value::Null);
            let mut draw = self.texture("SimpleBuildTimeIndicator");
            draw["part"] = json!((work.part as f32).clamp(0.0, 1.0));
            self.add(Some(filled), "Texture", "", &whole(filled), [0.0; 2], draw);
            let over = self.add(Some(filled), "SIMPLEFRAME", "", &whole(filled), [0.0; 2], Value::Null);
            let border = self.texture("SimpleBuildTimeIndicatorBorder");
            self.add(Some(over), "Texture", "", &whole(over), [0.0; 2], border);
            self.own_again(filled, &["shown"]);
            for key in ["name", "code", "points"] {
                self.nodes[filled][key] = self.nodes[was][key].take();
            }
            self.nodes[was]["shown"] = json!(false);
        }
        let art = |id: &String| map.kind_of(id).and_then(|k| {
            let all = map.list(k, id, "art");
            all.get(if k == Kind::Upgrade { map.level(id) as usize } else { 0 }).or(all.first()).cloned()
        });
        let put = |s: &mut Self, on: usize, point, size: [f32; 2], id: &String| {
            let at = s.add(Some(on), "CTrainableButton", "", &[point], size, Value::Null);
            if let Some(art) = art(id) {
                let draw = s.texture(&art);
                s.add(Some(at), "Texture", "", &whole(at), [0.0; 2], draw);
            }
        };
        put(self, panel, (TOPLEFT, panel, BOTTOMLEFT, 0.0105, 0.08134), [0.02888, 0.03116], first);
        let grid = self.add(Some(panel), "SIMPLEGRID", "", &[(TOPLEFT, panel, BOTTOMLEFT, 0.0095, 0.04044)], [0.1772, 0.02301], Value::Null);
        for (i, id) in work.asked.iter().skip(1).enumerate() {
            put(self, grid, (TOPLEFT, grid, TOPLEFT, 0.029533 * i as f32, 0.0), [0.0209, 0.02242], id);
        }
    }

    /// Several selected: a button each, six in a row, its life and mana
    /// under it; those whose turn it is (`u`'s) are bigger, lit.
    fn group(&mut self, bar: usize, u: &Placed, group: &[usize]) {
        let map = self.map;
        let all = self.add(Some(bar), "CInfoPanelGroup", "", &[(TOPLEFT, bar, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, bar, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], Value::Null);
        let grid = self.add(Some(all), "CSimpleGrid", "", &[(BOTTOM, all, BOTTOM, -0.00156, 0.0)], [0.185938, 0.101563], Value::Null);
        for (i, w) in group.iter().map(|g| &map.units[*g]).enumerate() {
            let (column, row) = (i % 6, i / 6);
            let [life, mana] = map.life_and_mana(w);
            let turn = u.index == w.index || map.one_turn(u, w);
            let at = self.add(Some(grid), "CInfoPanelGroupButton", "", &[(TOPLEFT, grid, TOPLEFT, 0.03099 * column as f32, -0.05078 * row as f32)], [0.03125, 0.046], Value::Null);
            self.nodes[at]["unit"] = json!(w.index);
            if turn {
                let lit = self.add(Some(at), "SIMPLEFRAME", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], Value::Null);
                let mut draw = self.texture("SelectedSubgroupHighlight");
                draw["blend"] = json!("ADD");
                draw["color"] = json!([1.0, 0.894, 0.0, 1.0]);
                // (Under all the buttons' faces, its neighbours' too.)
                self.nodes[lit]["level"] = json!(5);
                self.nodes[lit]["simple"] = json!(true);
                let (y, tall) = if mana[1] > 0 { (0.0, 0.05225) } else { (0.0025, 0.046625) };
                self.add(Some(lit), "Texture", "", &[(CENTER, lit, CENTER, 0.0, y)], [0.0375, tall], draw);
            }
            let (side, tall) = if turn { (0.028, 0.00375) } else { (0.021875, 0.0025) };
            let icon = map.get(Kind::Unit, &w.id, "art").map(str::to_string);
            let face = self.button(at, "CTrainableButton", &[(CENTER, at, TOP, 0.0, -0.016875)], side, icon.as_deref(), None);
            let part = |v: [i64; 2]| v[0] as f32 / v[1].max(1) as f32;
            let hp = self.bar(at, &[(TOP, face, BOTTOM, 0.0, -0.0025)], [side, tall], "SimpleHpBarConsole", health(part(life)), part(life));
            if mana[1] > 0 {
                self.bar(at, &[(TOP, hp, BOTTOM, 0.0, -0.0025)], [side, tall], "SimpleManaBarConsole", MANA, part(mana));
            }
        }
    }

    /// An icon of the info panel this unit has none of: hidden, so that
    /// what's put by it has a place.
    fn absent(&mut self, panel: usize, name: &str, context: u32, point: (u8, usize, u8, f32, f32)) {
        let code = json!(format!("BlzGetFrameByName(\"{name}\", {context})"));
        if self.nodes.iter().any(|n| n["code"] == code) {
            return;
        }
        let at = self.add(Some(panel), "SIMPLEFRAME", name, &[point], [0.0940625, 0.03125], Value::Null);
        self.nodes[at]["code"] = code;
        self.nodes[at]["shown"] = json!(false);
    }

    /// What covers the inventory.
    fn no_items(&mut self, bar: usize) {
        let cover = self.add(Some(bar), "SIMPLEFRAME", "", &[(BOTTOMRIGHT, 0, BOTTOMLEFT, 0.6, 0.0)], [0.128, 0.175], Value::Null);
        let mut draw = self.texture("ConsoleInventoryCoverTexture");
        // (Its sheet's lower part, as big as the console's: 512 of it are
        // 0.256, the rest over the frame is empty.)
        draw["coords"] = json!([0.0, 1.0, 1.0 - 0.175 / 0.256, 1.0]);
        self.add(Some(cover), "Texture", "", &[(TOPLEFT, cover, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, cover, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], draw);
    }

    /// The inventory, or what covers it.
    fn items(&mut self, bar: usize, u: &Placed) {
        let map = self.map;
        let k = Kind::Ability;
        let Some(has) = map.inventory(u) else {
            return self.no_items(bar);
        };
        let text = map.lib.text("INVENTORY").to_string();
        self.text(bar, &[(TOPLEFT, bar, TOPRIGHT, 0.01563, 0.01656)], &text, "MasterFont", 0.01125, [0.99, 0.827, 0.0705], Some([0.076875, 0.01125]), "JUSTIFYCENTER");
        let slots = map.number(k, &has, "dataa1") as usize;
        for i in 0..6 {
            let points = [(TOPLEFT, bar, TOPRIGHT, 0.01875 + 0.04 * (i % 2) as f32, -0.00219 - 0.038125 * (i / 2) as f32)];
            let item = u.unit.items.iter().find(|s| s.0 as usize == i).map(|s| s.1.to_string());
            let uses = item.as_ref().map(|id| u.now.charges.iter().find(|c| c.0 as usize == i).map_or_else(|| map.number(Kind::Item, id, "uses") as i64, |c| c.1)).filter(|n| *n > 0);
            let icon = match &item {
                Some(id) => map.get(Kind::Item, id, "art").map(str::to_string),
                None => (i >= slots).then(|| "ConsoleInventoryNoCapacity".to_string()),
            };
            let at = self.button(bar, "CCommandButton", &points, 0.03125, icon.as_deref(), uses);
            self.origin(at, "ITEM_BUTTON", i);
            // (In the items' own frame.)
            self.nodes[at]["level"] = json!(4);
            self.nodes[at]["simple"] = json!(true);
            self.own_again(at, &["shown"]);
            if let Some(id) = item {
                self.nodes[at]["about"] = json!({"id": id, "kind": "item", "slot": i, "used": uses_of(map, &id), "name": map.name_of(&id), "tip": map.text(Kind::Item, &id, "tip"), "uber": map.text(Kind::Item, &id, "ubertip"), "wants": []});
            }
        }
    }

    fn command_bar(&mut self, console: usize) -> usize {
        let bar = self.add(Some(console), "CCommandBar", "", &[(BOTTOMRIGHT, console, BOTTOMRIGHT, -0.00738, 0.002)], [0.1745, 0.129], Value::Null);
        self.origin(bar, "COMMAND_BAR", 0);
        bar
    }

    /// The command card; what's wrong with it.
    fn commands(&mut self, console: usize, u: &Placed, card: &str, mine: bool) -> Vec<Value> {
        let bar = self.command_bar(console);
        let moves = self.map.number(Kind::Unit, &u.id, "isbldg") != 1.0;
        let mut problems = Vec::new();
        let mut taken: [Option<String>; 12] = Default::default();
        // The game keeps its buttons in the order they were first shown in
        // all the game: of two that want one place, the one seen first has
        // it. With nothing seen yet, the card's own order.
        let mut cards = self.map.card(&self.own, u, card, mine);
        cards.sort_by_key(|c| self.map.seen.iter().position(|s| *s == c.id).unwrap_or(usize::MAX));
        for c in cards {
            let (x, y) = c.place;
            let what = format!("{} ({})", c.name, c.id);
            let wanted = ((0..4).contains(&x) && (0..3).contains(&y)).then_some((y * 4 + x) as usize);
            let place = free_place(wanted.unwrap_or(0), |i| taken[i].is_none());
            if place != wanted {
                let why = wanted.map_or("off the card (0,0 to 3,2)".to_string(), |i| format!("{}'s", taken[i].as_deref().unwrap_or_default()));
                let then = place.map_or("no place is left".to_string(), |i| format!("the game puts it at {},{} (of two that want one place, the one it showed first has it)", i % 4, i / 4));
                problems.push(json!({"message": format!("{what}: its place, {x},{y}, is {why}: {then}")}));
            }
            let Some(place) = place else { continue };
            taken[place] = Some(what);
            let (column, row) = (place % 4, place / 4);
            let art = if c.wants.is_empty() { c.art.clone() } else { disabled(&c.art) };
            let at = self.button(bar, "CCommandButton", &[(TOPLEFT, bar, TOPLEFT, COLUMN * column as f32, -ROW * row as f32)], BUTTON, Some(&art), c.count);
            self.origin(at, "COMMAND_BUTTON", place);
            self.own_again(at, &["points", "shown"]);
            // What it's doing.
            if c.id == u.now.lit.as_deref().unwrap_or("CmdStop") && moves {
                let mut lit = self.texture("CommandButtonActiveHighlight");
                lit["blend"] = json!("ADD");
                self.add(Some(at), "Texture", "", &[(TOPLEFT, at, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, at, BOTTOMRIGHT, 0.0, 0.0)], [0.0; 2], lit);
            }
            self.nodes[at]["about"] = json!({"id": c.id, "kind": c.kind, "name": c.name, "tip": c.tip, "uber": c.uber, "place": [x, y], "wants": c.wants, "opens": c.opens, "passive": c.passive, "asks": self.map.asks(u, &c), "auto": self.map.auto(&c.id)});
        }
        // The places with nothing on them: there, hidden.
        for place in (0..12).filter(|i| taken[*i].is_none()) {
            let at = self.button(bar, "CCommandButton", &[(TOPLEFT, bar, TOPLEFT, COLUMN * (place % 4) as f32, -ROW * (place / 4) as f32)], BUTTON, None, None);
            self.origin(at, "COMMAND_BUTTON", place);
            self.own_again(at, &["points", "shown"]);
            self.nodes[at]["shown"] = json!(false);
        }
        problems
    }

    /// The time of day, the upper buttons, the resources.
    fn bars(&mut self, ui: usize, has: Option<crate::moves::players::Resources>) {
        let map = self.map;
        let clock = self.add(Some(ui), "CTimeOfDayIndicator", "", &[(BOTTOMLEFT, ui, BOTTOMLEFT, 0.0, 0.0)], [0.128, 0.0793], Value::Null);
        self.origin(clock, "TIME_OF_DAY_INDICATOR", 0);
        // What's drawn of it (its model's) is under the middle of the top.
        let model = self.skin.named("TimeOfDayIndicator");
        self.add(Some(clock), "CTimeCover", "", &[(TOP, ui, TOP, 0.0, 0.0)], [0.04125, 0.04125], json!({"kind": "model", "sprite": "clock", "file": model}));
        let mine = map.units.iter().filter(|u| u.unit.player == map.viewer);
        let (mut used, mut made) = (0, 0);
        for u in mine.filter(|u| !u.dead()) {
            used += map.number(Kind::Unit, &u.id, "fused") as i64;
            made += map.number(Kind::Unit, &u.id, "fmade") as i64;
        }
        let has = has.unwrap_or(crate::moves::players::Resources { gold: 0, lumber: 0, used, made: made.min(map.food_ceiling()) });
        let upkeep = match map.upkeep.iter().take_while(|most| has.used as f32 > **most).count() {
            0 => "UPKEEP_NONE",
            1 => "UPKEEP_LOW",
            _ => "UPKEEP_HIGH",
        };
        let nodes = self.template(ui, "UpperButtonBarFrame", 0, &[(TOPLEFT, ui, TOPLEFT, 0.0, 0.0)], [None; 2], &[], &[]);
        if let Some(&n) = nodes.get("UpperButtonBarFrame") {
            self.origin(n, "UPPERBUTTON_BAR", 0);
        }
        // With no quests made and no one to ally with (one player's game)
        // the two are disabled, the chat's is the log's.
        for (i, (name, off)) in [("UpperButtonBarQuestsButton", true), ("UpperButtonBarMenuButton", false), ("UpperButtonBarAlliesButton", true), ("UpperButtonBarChatButton", false)].into_iter().enumerate() {
            let Some(&n) = nodes.get(name) else { continue };
            self.origin(n, "SYSTEM_BUTTON", i);
            for part in self.nodes.iter_mut().filter(|p| p["parent"] == n) {
                let shown = match part["part"].as_str() {
                    Some("NormalTexture" | "NormalText") => !off,
                    Some("DisabledTexture" | "DisabledText") => off,
                    _ => continue,
                };
                part["shown"] = json!(shown);
            }
        }
        if let Some(&n) = nodes.get("UpperButtonBarChatButton")
            && let Some(i) = self.nodes.iter().position(|p| p["parent"] == n && p["part"] == "NormalText")
        {
            let font = self.nodes[i]["draw"]["font"].as_str().unwrap_or_default().to_string();
            let text = map.lib.text("KEY_LOG");
            let size = self.fonts.size(&font, text, 0.01, 0.0);
            self.nodes[i]["draw"]["text"] = json!(text);
            if let Some([l, b, r, t]) = self.rects[i] {
                let rect = [(l + r - size[0]) / 2.0, b, (l + r + size[0]) / 2.0, t];
                self.rects[i] = Some(rect);
                self.nodes[i]["rect"] = json!(rect);
                self.nodes[i]["size"][0] = json!(size[0]);
            }
        }
        // Gold and lumber are the script's to give.
        let set = [("ResourceBarGoldText", "Text", has.gold.to_string()), ("ResourceBarLumberText", "Text", has.lumber.to_string()), ("ResourceBarSupplyText", "Text", format!("{}/{}", has.used, has.made)), ("ResourceBarUpkeepText", "Text", map.lib.text(upkeep).to_string())];
        let nodes = self.template(ui, "ResourceBarFrame", 0, &[(TOPRIGHT, ui, TOPRIGHT, 0.0, 0.0)], [None; 2], &set, &[]);
        if let Some(&n) = nodes.get("ResourceBarFrame") {
            self.origin(n, "RESOURCE_BAR", 0);
        }
        if let Some(&n) = nodes.get("ResourceBarSupplyText").filter(|_| has.used > has.made) {
            self.nodes[n]["draw"]["color"] = json!([1.0, 0.0, 0.0, 1.0]);
        }
    }

    /// The viewer's heroes at the left, the workers with nothing to do.
    fn heroes(&mut self, ui: usize) {
        let map = self.map;
        let mine: Vec<&Placed> = map.units.iter().filter(|u| u.unit.player == map.viewer).collect();
        let bar = self.add(Some(ui), "CHeroBar", "", &[(TOPLEFT, ui, TOPLEFT, 0.00375, -0.02625)], [BUTTON, 0.35826], Value::Null);
        self.origin(bar, "HERO_BAR", 0);
        for (i, u) in mine.iter().filter(|u| is_hero(&u.id)).take(7).enumerate() {
            let points = map.points(u);
            let icon = map.get(Kind::Unit, &u.id, "art").map(str::to_string);
            let icon = if u.dead() { icon.map(|i| disabled(&i)) } else { icon };
            let at = self.button(bar, "CHeroBarButton", &[(TOPLEFT, bar, TOPLEFT, 0.0, -0.05118 * i as f32)], BUTTON, icon.as_deref(), (points > 0 && !u.dead()).then_some(points));
            self.origin(at, "HERO_BUTTON", i);
            self.own_again(at, &["points", "shown"]);
            let [life, mana] = map.life_and_mana(u);
            let part = |v: [i64; 2]| v[0] as f32 / v[1].max(1) as f32;
            let hp = self.bar(at, &[(TOP, at, BOTTOM, 0.0, -0.00125)], [0.0379, 0.003125], "SimpleHpBarConsoleSmall", health(part(life)), part(life));
            self.origin(hp, "HERO_HP_BAR", i);
            self.own_again(hp, &["shown"]);
            let mp = self.bar(at, &[(TOP, hp, BOTTOM, 0.0, -0.00125)], [0.0379, 0.003125], "SimpleManaBarConsoleSmall", MANA, part(mana));
            self.origin(mp, "HERO_MANA_BAR", i);
            self.own_again(mp, &["shown"]);
            if u.dead() {
                for b in [hp, mp] {
                    self.nodes[b]["shown"] = json!(false);
                }
            }
        }
        let peons: Vec<&&Placed> = mine.iter().filter(|u| map.text(Kind::Unit, &u.id, "type").split(',').any(|t| t.trim().eq_ignore_ascii_case("peon"))).collect();
        let idle = peons.iter().filter(|u| u.now.lit.as_deref().is_none_or(|l| l == "CmdStop")).count();
        if !peons.is_empty() {
            let peons = self.add(Some(ui), "CPeonBar", "", &[(BOTTOMLEFT, ui, BOTTOMLEFT, 0.00375, 0.17)], [BUTTON; 2], Value::Null);
            self.origin(peons, "PEON_BAR", 0);
            let icon = self.skin.named("IdlePeon");
            if idle > 0 {
                self.button(peons, "CCommandButton", &[(TOPLEFT, peons, TOPLEFT, 0.0, 0.0), (BOTTOMRIGHT, peons, BOTTOMRIGHT, 0.0, 0.0)], 0.0, Some(&icon), Some(idle as i64));
            }
        }
    }
}

impl Map {
    /// Has an ability what it needs?
    fn ability_allowed(&self, id: &str) -> bool {
        self.number(Kind::Ability, id, "checkdep") == 0.0 || self.wants(Kind::Ability, id, 0).is_empty()
    }
}

/// Where a card's button goes: the place wanted or the first free one
/// after it, else the first before it (Game.dll 1.26a, 0x6f36d3e0).
fn free_place(wanted: usize, free: impl Fn(usize) -> bool) -> Option<usize> {
    (wanted..12).chain((0..wanted).rev()).find(|i| free(*i))
}

/// A bonus as the game writes it, after the value.
fn plus(n: i64) -> String {
    match n {
        0 => String::new(),
        n if n > 0 => format!(" |CFF00FF00+{n}|R"),
        n => format!(" |CFFFF0000{n}|R"),
    }
}

/// The colour of mana's bars.
const MANA: [f32; 3] = [0.0, 0.0, 1.0];

/// The colour of as much life: green, yellow, red (1.26a's, measured).
fn health(part: f32) -> [f32; 3] {
    match part {
        p if p >= 0.6 => [2.0 * (1.0 - p), 1.0, 0.0],
        p if p >= 0.25 => [1.0, p / 0.6, 0.0],
        p => [1.0, 1.25 * p, 0.0],
    }
}

/// `hero`: `Hero`; nothing: `Unknown`.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or("Unknown".into(), |f| f.to_ascii_uppercase().to_string() + c.as_str())
}

#[cfg(test)]
#[path = "console.test.rs"]
mod tests;
