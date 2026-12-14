//! The players' gold, lumber and food, and who's a friend of whom, for the
//! Console view: as the code sets them. As 1.26a has it (wc3-run's
//! `tests/maps/code-resources`): gold and lumber are from 0 to 1000000;
//! what's told of a state (`TriggerRegisterPlayerStateEvent`) is told
//! where it's set, if it's another and the limit holds; food made and used
//! is the units', and goes on from what it's set to as they come and go.

use super::told::holds;
use super::*;
use crate::console::Map;

const GOLD: i64 = 1;
const LUMBER: i64 = 2;
const CAP: i64 = 4;
const USED: i64 = 5;
const CEILING: i64 = 6;
const BOUNTY: i64 = 7;
/// Those that are 0 till they're set: the hero tokens, the
/// allies' victory, the observer, the gold and the lumber gathered.
const ZERO: [i64; 5] = [3, 8, 11, 15, 16];
const MOST: i64 = 1_000_000;

/// What the resource bar says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Resources {
    pub gold: i64,
    pub lumber: i64,
    pub used: i64,
    pub made: i64,
}

#[derive(Debug, Default)]
pub(super) struct Players {
    /// The states set, by player and state; of food, what's added to the
    /// units'.
    states: HashMap<(i64, i64), i64>,
    /// `SetPlayerAlliance`'s, by who, to whom, in what.
    allied: HashMap<(i64, i64, i64), bool>,
    /// The upgrades' levels set, by player.
    pub(super) techs: HashMap<(i64, String), i32>,
}

impl Run<'_> {
    /// A player's state; None: not known without the game.
    fn state(&self, map: &Map, player: i64, state: i64) -> Option<i64> {
        let set = self.players.states.get(&(player, state)).copied();
        match state {
            CAP | USED => {
                let [made, used] = self.food(map, player);
                Some(match (state, set) {
                    (USED, _) => used + set.unwrap_or(0),
                    (_, Some(more)) => made + more,
                    _ => made.min(self.state(map, player, CEILING)?),
                })
            }
            CEILING => Some(set.unwrap_or_else(|| map.food_ceiling())),
            GOLD | LUMBER => Some(set.unwrap_or(0)),
            BOUNTY => Some(set.unwrap_or(i64::from(player == 12))),
            _ => set.or(ZERO.contains(&state).then_some(0)),
        }
    }

    /// The food a player's units make, and use (none's of one who isn't in
    /// the game).
    /// The most food it may have, what it uses.
    pub(super) fn food_of(&self, player: i64) -> [i64; 2] {
        self.defs.map().map_or([0; 2], |m| [CAP, USED].map(|s| self.state(m, player, s).unwrap_or(0)))
    }

    fn food(&self, map: &Map, player: i64) -> [i64; 2] {
        // (Of one who isn't in the game only those the code made.)
        let plays = map.plays(player);
        let mine = self.units.all.iter().enumerate().filter(|(i, u)| (plays || self.units.codes(*i)) && u.owner == player && !u.gone && u.life > 0.0);
        mine.fold([0; 2], |[made, used], (i, u)| {
            let n = |name| map.number_asked(u, name).unwrap_or(0);
            // (A building being built gives none yet, a wisp that's one now
            // eats none; what's trained does.)
            let gives = if self.works.site(i) { 0 } else { n("GetUnitFoodMade") };
            let eats = if self.works.eaten(i) { 0 } else { n("GetUnitFoodUsed") };
            [made + gives, used + eats + self.works.trained(i).map_or(0, |id| map.food_of(id))]
        })
    }

    /// The viewer's, for the bar.
    pub(super) fn resources(&self) -> Option<Resources> {
        let (map, me) = (self.defs.map()?, self.defs.viewer()?);
        let of = |s| self.state(map, me, s);
        Some(Resources { gold: of(GOLD)?, lumber: of(LUMBER)?, used: of(USED)?, made: of(CAP)? })
    }

    /// A native of these; None: it's none.
    pub(super) fn player(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        if !matches!(name, "ConvertPlayerState" | "ConvertAllianceType" | "GetPlayerState" | "SetPlayerState" | "GetPlayerAlliance" | "SetPlayerAlliance" | "IsPlayerAlly" | "IsPlayerEnemy" | "SetPlayerTechResearched" | "AddPlayerTechResearched" | "GetPlayerTechCount" | "GetPlayerTechResearched") {
            return None;
        }
        let map = self.defs.map()?;
        Some(match (name, v) {
            ("ConvertPlayerState" | "ConvertAllianceType", [Some(Val::Int(i))]) => Some(Val::Const(*i)),
            ("GetPlayerState", [Some(Val::Player(p)), Some(Val::Const(s))]) => self.state(map, *p, *s).map(Val::Int),
            ("SetPlayerState", [Some(Val::Player(p)), Some(Val::Const(s)), to]) => {
                let Some(Val::Int(to)) = to else {
                    self.note(line, "what it's set to isn't known without the game: it stays as it was");
                    return Some(None);
                };
                let was = self.state(map, *p, *s);
                let food = self.food(map, *p);
                let to = match *s {
                    GOLD | LUMBER => (*to).clamp(0, MOST),
                    CAP => to - food[0],
                    USED => to - food[1],
                    _ => *to,
                };
                // (The cap there is stays, over a ceiling set under it.)
                if *s == CEILING
                    && let Some(cap) = self.state(map, *p, CAP)
                {
                    self.players.states.insert((*p, CAP), cap - food[0]);
                }
                self.players.states.insert((*p, *s), to);
                self.tell_state(*p, *s, was, line);
                None
            }
            ("SetPlayerAlliance", [Some(Val::Player(a)), Some(Val::Player(b)), Some(Val::Const(what)), Some(Val::Bool(on))]) => {
                self.players.allied.insert((*a, *b, *what), *on);
                None
            }
            ("GetPlayerAlliance", [Some(Val::Player(a)), Some(Val::Player(b)), Some(Val::Const(0))]) => Some(Val::Bool(self.friends(*a, *b))),
            ("GetPlayerAlliance", [Some(Val::Player(a)), Some(Val::Player(b)), Some(Val::Const(what))]) => self.players.allied.get(&(*a, *b, *what)).map(|on| Val::Bool(*on)),
            (_, [Some(Val::Player(p)), Some(Val::Int(id)), more]) if name.contains("Tech") => {
                let (id, has) = map.tech(*p, *id, &self.players.techs);
                match (name, more) {
                    ("GetPlayerTechCount", _) => Some(Val::Int(has)),
                    ("GetPlayerTechResearched", _) => Some(Val::Bool(has > 0)),
                    (_, Some(Val::Int(n))) => {
                        // (Set only up.)
                        let to = if name.starts_with("Add") { has + n } else { has.max(*n) };
                        self.players.techs.insert((*p, id.clone()), map.tech_most(&id, to));
                        self.risen(map, *p);
                        None
                    }
                    _ => None,
                }
            }
            ("IsPlayerAlly" | "IsPlayerEnemy", [Some(Val::Player(a)), Some(Val::Player(b))]) => Some(Val::Bool(self.friends(*a, *b) == (name == "IsPlayerAlly"))),
            _ => None,
        })
    }

    /// An upgrade of a player's is another: its units' life, mana.
    pub(super) fn risen(&mut self, map: &Map, player: i64) {
        for u in self.units.all.iter_mut().filter(|u| u.owner == player && !u.gone) {
            map.rises_by(u, &self.players.techs);
        }
    }

    /// One made for a player, with its upgrades.
    pub(super) fn made_for(&self, map: &Map, owner: i64, id: i64, at: [f64; 2], facing: f64) -> Option<crate::console::Stands> {
        let mut new = map.made(owner, id, at, facing)?;
        map.rises_by(&mut new, &self.players.techs);
        Some(new)
    }

    /// A player's gold and lumber.
    pub(super) fn resources_of(&self, player: i64) -> [i64; 2] {
        self.defs.map().map_or([0; 2], |m| [GOLD, LUMBER].map(|s| self.state(m, player, s).unwrap_or(0)))
    }

    /// Gold and lumber paid, told of as they're less.
    pub(super) fn pay(&mut self, player: i64, price: [i64; 2], line: usize) {
        let had = self.resources_of(player);
        for (i, state) in [GOLD, LUMBER].into_iter().enumerate().filter(|(i, _)| price[*i] != 0) {
            self.players.states.insert((player, state), (had[i] - price[i]).clamp(0, MOST));
            self.tell_state(player, state, Some(had[i]), line);
        }
    }

    /// Is `b` a friend to `a`: as the code set it, else as the map has it?
    pub(super) fn friends(&self, a: i64, b: i64) -> bool {
        self.players.allied.get(&(a, b, 0)).copied().unwrap_or_else(|| self.defs.map().is_some_and(|m| m.friends(a, b)))
    }

    /// What else a player lets another (`ALLIANCE_...`).
    pub(super) fn allied(&self, a: i64, b: i64, what: i64) -> bool {
        self.players.allied.get(&(a, b, what)).copied().unwrap_or(false)
    }

    /// Is there a bounty for its units: the creeps' by default?
    pub(super) fn gives_bounty(&self, player: i64) -> bool {
        self.players.states.get(&(player, BOUNTY)).map_or(player == 12, |v| *v != 0)
    }

    /// The food there is, for what changes the units: each player's whose
    /// units there are.
    pub(super) fn eaten(&self) -> Vec<(i64, i64, Option<i64>)> {
        let Some(map) = self.defs.map().filter(|_| self.told.hears_states()) else { return Vec::new() };
        (0..16).flat_map(|p| [(p, USED), (p, CAP)]).map(|(p, s)| (p, s, self.state(map, p, s))).collect()
    }

    /// It's another now: told.
    pub(super) fn eaten_since(&mut self, was: Vec<(i64, i64, Option<i64>)>, line: usize) {
        for (p, s, v) in was {
            self.tell_state(p, s, v, line);
        }
    }

    /// A state's triggers run here, if it's another than it was.
    fn tell_state(&mut self, player: i64, state: i64, was: Option<i64>, line: usize) {
        let Some(now) = self.defs.map().and_then(|m| self.state(m, player, state)).filter(|n| Some(*n) != was) else { return };
        self.state_is(player, state, &|op, limit| holds(op, now as f64, limit), line);
    }
}
