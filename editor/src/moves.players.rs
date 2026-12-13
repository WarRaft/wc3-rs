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
/// Those that are 0 till they're set: the hero tokens, the bounty, the
/// allies' victory, the observer, the gold and the lumber gathered.
const ZERO: [i64; 6] = [3, 7, 8, 11, 15, 16];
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
            _ => set.or(ZERO.contains(&state).then_some(0)),
        }
    }

    /// The food a player's units make, and use (none's of one who isn't in
    /// the game).
    fn food(&self, map: &Map, player: i64) -> [i64; 2] {
        if !map.plays(player) {
            return [0; 2];
        }
        let mine = self.units.all.iter().filter(|u| u.owner == player && !u.gone && u.life > 0.0);
        mine.fold([0; 2], |[made, used], u| {
            let n = |name| map.number_asked(u, name).unwrap_or(0);
            [made + n("GetUnitFoodMade"), used + n("GetUnitFoodUsed")]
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
        if !matches!(name, "ConvertPlayerState" | "ConvertAllianceType" | "GetPlayerState" | "SetPlayerState" | "GetPlayerAlliance" | "SetPlayerAlliance" | "IsPlayerAlly" | "IsPlayerEnemy") {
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
            ("IsPlayerAlly" | "IsPlayerEnemy", [Some(Val::Player(a)), Some(Val::Player(b))]) => Some(Val::Bool(self.friends(*a, *b) == (name == "IsPlayerAlly"))),
            _ => None,
        })
    }

    /// Is `b` a friend to `a`: as the code set it, else as the map has it?
    pub(super) fn friends(&self, a: i64, b: i64) -> bool {
        self.players.allied.get(&(a, b, 0)).copied().unwrap_or_else(|| self.defs.map().is_some_and(|m| m.friends(a, b)))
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
