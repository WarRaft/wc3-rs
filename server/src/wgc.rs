//! A game's configuration (`.wgc`): what World Editor's AI testing gives
//! the game instead of a map (`War3.exe -loadfile game.wgc`): the map, its
//! players (users, computers with their AI and difficulty, observers),
//! teams, races, colors, handicaps, the fog, victory and defeat, and the
//! game's speed (above 100%: 400% is 4). Read by the game since the first
//! Frozen Throne beta (1.26a checked: a melee map with two computers and an
//! observer). The format: ChiefOfGxBxL's WC3MapSpecification
//! (`GameConfiguration/1.md`), XGM's "wgc file format".
//!
//! Little-endian 32-bit integers, strings ending with a 0 (no Unicode
//! before Reforged: ASCII):
//!
//! ```text
//! int     version (1)
//! int     flags: 0x1 the fog off, 0x2 victory and defeat off
//! int     speed: 0 paused, 1 100%, 4 400%
//! string  the map, as the game's folder has it (Reforged: _retail_'s)
//! int     players, then each:
//!   int     slot (from 0; empty slots not written)
//!   int     team (from 0; observers 0)
//!   int     race: 0x01 human, 0x02 orc, 0x04 night elf, 0x08 undead, 0x20 random
//!   int     color (from 0, red)
//!   int     handicap (50 to 100)
//!   int     flags: 0x1 a user (else a computer), 0x2 an observer,
//!           0x4 its own AI script, 0x8 the script's path absolute
//!   int     difficulty: 0 easy, 1 normal, 2 hard (a user, an observer: 1,
//!           else the map doesn't load)
//!   string  the AI script (empty: the race's own)
//! ```

/// Who plays a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controller {
    User,
    Computer,
    Observer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Race {
    Human = 0x01,
    Orc = 0x02,
    NightElf = 0x04,
    Undead = 0x08,
    Random = 0x20,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Easy = 0,
    Normal = 1,
    Hard = 2,
}

/// A slot of the game.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// From 0 (the game's Player 1).
    pub slot: u32,
    pub controller: Controller,
    pub race: Race,
    pub team: u32,
    pub color: u32,
    pub handicap: u32,
    pub difficulty: Difficulty,
    /// A computer's own AI script ("" the race's): relative to the game's
    /// folder, or absolute.
    pub script: String,
}

impl Player {
    /// A slot as the lobby has it by default: its own team and color (an
    /// observer's 0), the handicap 100%, a computer normal.
    pub fn new(slot: u32, controller: Controller, race: Race) -> Player {
        let own = if controller == Controller::Observer { 0 } else { slot };
        Player { slot, controller, race, team: own, color: own, handicap: 100, difficulty: Difficulty::Normal, script: String::new() }
    }
}

/// A `.wgc`.
#[derive(Debug, Clone, PartialEq)]
pub struct GameConfig {
    pub fog: bool,
    pub victory: bool,
    /// 1: 100%.
    pub speed: u32,
    /// As the game's folder has it: `Maps\Test\WorldEditTestMap.w3x`.
    pub map: String,
    pub players: Vec<Player>,
}

impl GameConfig {
    pub fn write(&self) -> Vec<u8> {
        let mut b = Vec::new();
        let int = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
        let string = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(s.as_bytes());
            b.push(0);
        };
        int(&mut b, 1);
        int(&mut b, u32::from(!self.fog) | u32::from(!self.victory) << 1);
        int(&mut b, self.speed);
        string(&mut b, &self.map);
        int(&mut b, self.players.len() as u32);
        for p in &self.players {
            let observer = p.controller == Controller::Observer;
            int(&mut b, p.slot);
            int(&mut b, if observer { 0 } else { p.team });
            int(&mut b, p.race as u32);
            int(&mut b, if observer { 0 } else { p.color });
            int(&mut b, p.handicap);
            let script = !p.script.is_empty() && p.controller == Controller::Computer;
            let absolute = script && (p.script.starts_with(['/', '\\']) || p.script.get(1..2) == Some(":"));
            int(&mut b, match p.controller {
                Controller::User => 0x1,
                Controller::Observer => 0x3,
                Controller::Computer => 0,
            } | u32::from(script) << 2 | u32::from(absolute) << 3);
            int(&mut b, if p.controller == Controller::Computer { p.difficulty as u32 } else { 1 });
            string(&mut b, if script { &p.script } else { "" });
        }
        b
    }

    pub fn read(b: &[u8]) -> Result<GameConfig, String> {
        let int_at = |at: &mut usize| -> Result<u32, String> {
            let v = b.get(*at..*at + 4).ok_or_else(|| format!("ends at {at}, an integer expected"))?;
            *at += 4;
            Ok(u32::from_le_bytes(v.try_into().unwrap()))
        };
        let string = |at: &mut usize| -> Result<String, String> {
            let end = b.get(*at..).and_then(|r| r.iter().position(|&c| c == 0)).ok_or_else(|| format!("a string at {at} doesn't end"))?;
            let s = String::from_utf8_lossy(&b[*at..*at + end]).into_owned();
            *at += end + 1;
            Ok(s)
        };
        let mut at = 0;
        let version = int_at(&mut at)?;
        if version != 1 {
            return Err(format!("version {version}: 1 known"));
        }
        let flags = int_at(&mut at)?;
        let speed = int_at(&mut at)?;
        let map = string(&mut at)?;
        let n = int_at(&mut at)?;
        let mut players = Vec::new();
        for _ in 0..n {
            let slot = int_at(&mut at)?;
            let team = int_at(&mut at)?;
            let race = match int_at(&mut at)? {
                0x01 => Race::Human,
                0x02 => Race::Orc,
                0x04 => Race::NightElf,
                0x08 => Race::Undead,
                _ => Race::Random,
            };
            let color = int_at(&mut at)?;
            let handicap = int_at(&mut at)?;
            let f = int_at(&mut at)?;
            let difficulty = match int_at(&mut at)? {
                0 => Difficulty::Easy,
                2 => Difficulty::Hard,
                _ => Difficulty::Normal,
            };
            let script = string(&mut at)?;
            let controller = if f & 2 != 0 {
                Controller::Observer
            } else if f & 1 != 0 {
                Controller::User
            } else {
                Controller::Computer
            };
            players.push(Player { slot, controller, race, team, color, handicap, difficulty, script });
        }
        Ok(GameConfig { fog: flags & 1 == 0, victory: flags & 2 == 0, speed, map, players })
    }
}

/// A slot as `[test] player<N>=` has it (`N` from 1, as the game names
/// them): its fields comma-separated, any order: who (`user`, `computer`,
/// `observer`), the race (`human`, `orc`, `nightelf`, `undead`, `random`),
/// the difficulty (`easy`, `normal`, `hard`), `team:N`, `color:N` (from
/// 1, as the slot), `handicap:N` (50 to 100), `script:"AI\my.ai"`. Who
/// and the race needed.
pub fn parse_player(number: u32, fields: &[&str]) -> Result<Player, String> {
    if number == 0 || number > 24 {
        return Err(format!("player{number}: players are 1 to 24"));
    }
    let slot = number - 1;
    let (mut controller, mut race) = (None, None);
    let mut p = Player::new(slot, Controller::User, Race::Random);
    let (mut team, mut color) = (None, None);
    for f in fields {
        let f = f.trim();
        let (k, v) = match f.split_once(':') {
            Some((k, v)) => (k.trim(), Some(v.trim().trim_matches('"'))),
            None => (f, None),
        };
        let num = |what: &str, lo: u32, hi: u32| -> Result<u32, String> {
            v.and_then(|v| v.parse::<u32>().ok()).filter(|n| (lo..=hi).contains(n)).ok_or_else(|| format!("'{what}' is a number from {lo} to {hi}: {what}:{lo}"))
        };
        match (k.to_ascii_lowercase().as_str(), v) {
            ("user", None) => controller = Some(Controller::User),
            ("computer", None) => controller = Some(Controller::Computer),
            ("observer", None) => controller = Some(Controller::Observer),
            ("human", None) => race = Some(Race::Human),
            ("orc", None) => race = Some(Race::Orc),
            ("nightelf", None) => race = Some(Race::NightElf),
            ("undead", None) => race = Some(Race::Undead),
            ("random", None) => race = Some(Race::Random),
            ("easy", None) => p.difficulty = Difficulty::Easy,
            ("normal", None) => p.difficulty = Difficulty::Normal,
            ("hard", None) => p.difficulty = Difficulty::Hard,
            ("team", _) => team = Some(num("team", 1, 24)? - 1),
            ("color", _) => color = Some(num("color", 1, 24)? - 1),
            ("handicap", _) => p.handicap = num("handicap", 50, 100)?,
            ("script", Some(s)) if !s.is_empty() => p.script = s.to_string(),
            _ => return Err(format!("'{f}': expected user, computer, observer; human, orc, nightelf, undead, random; easy, normal, hard; team:N, color:N, handicap:N, script:\"AI\\my.ai\"")),
        }
    }
    p.controller = controller.ok_or("who plays it: user, computer or observer")?;
    let own = Player::new(slot, p.controller, Race::Random);
    p.team = team.unwrap_or(own.team);
    p.color = color.unwrap_or(own.color);
    p.race = match (race, p.controller) {
        (Some(r), _) => r,
        (None, Controller::Observer) => Race::Human,
        (None, _) => return Err("its race: human, orc, nightelf, undead or random".into()),
    };
    if !p.script.is_empty() && p.controller != Controller::Computer {
        return Err("'script' is a computer's".into());
    }
    Ok(p)
}

#[cfg(test)]
#[path = "wgc.test.rs"]
mod tests;
