//! What each section and setting of a project's `wc3.bni` is, said once:
//! the hover over a key or a section in the manifest, and the extension's
//! Project Settings page (`wc3 settings`), which shows every setting with
//! its explanation and writes the manifest's text. The reader of these
//! settings is `crate::project::load`; what's here only explains them.

use serde_json::{Value, json};

/// What a setting's value is, for the settings page to edit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A folder, relative to the project or absolute.
    Folder,
    /// A folder or a map (`.w3x`, `.w3m`).
    FolderOrMap,
    /// A file, relative to the project or absolute.
    File,
    /// A mask of files (`src/**/*.j`), relative to the project.
    Mask,
    /// 1 or 0.
    Flag,
    /// A whole number.
    Number,
    /// One of `choices`.
    Choice,
    /// Any text.
    Text,
    /// Quoted words, comma-separated: a program and its arguments.
    Command,
    /// A slot of the game: `player<N>=user,human,...` (`crate::wgc`).
    Player,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Folder => "folder",
            Kind::FolderOrMap => "folderOrMap",
            Kind::File => "file",
            Kind::Mask => "mask",
            Kind::Flag => "flag",
            Kind::Number => "number",
            Kind::Choice => "choice",
            Kind::Text => "text",
            Kind::Command => "command",
            Kind::Player => "player",
        }
    }
}

/// A setting of a section.
pub struct Key {
    pub name: &'static str,
    pub kind: Kind,
    /// Written once per value (`game=` a line per folder).
    pub many: bool,
    /// A `Choice`'s values.
    pub choices: &'static [&'static str],
    /// What it is when left out.
    pub default: &'static str,
    /// What it does: Markdown, a sentence or a few.
    pub help: &'static str,
}

/// A section.
pub struct Section {
    pub name: &'static str,
    /// Written more than once (`[build]`: one per build).
    pub many: bool,
    pub title: &'static str,
    pub help: &'static str,
    pub keys: &'static [Key],
}

const fn key(name: &'static str, kind: Kind, default: &'static str, help: &'static str) -> Key {
    Key { name, kind, many: false, choices: &[], default, help }
}

const fn many(name: &'static str, kind: Kind, help: &'static str) -> Key {
    Key { name, kind, many: true, choices: &[], default: "", help }
}

const fn choice(name: &'static str, choices: &'static [&'static str], default: &'static str, help: &'static str) -> Key {
    Key { name, kind: Kind::Choice, many: false, choices, default, help }
}

/// The sections, in the order a manifest usually has them.
pub const SECTIONS: &[Section] = &[
    Section {
        name: "project",
        many: false,
        title: "Game",
        help: "The game the project is for. Its files are under the map's: the map can replace any of them.",
        keys: &[
            many(
                "game",
                Kind::Folder,
                "A game folder: Warcraft III 1.26, a Reforged install, UjAPI's ... A line per folder; a file in a later folder replaces the same file in an earlier one. Test Map runs the last one that has the game.",
            ),
            key("hd", Kind::Flag, "0", "Reforged: its HD files over the others (models, textures)."),
            key("de", Kind::Flag, "0", "Reforged 2.0: the Definitive graphics in HD's place."),
            key("locale", Kind::Text, "the installed one", "Reforged: which locale's files (`ruRU`, `enUS` ...)."),
            key(
                "jassdoc",
                Kind::Folder,
                "",
                "A copy of jassdoc (`common.j`, `Blizzard.j`, `common.ai` with doc comments): the game's natives and functions described by them in hovers and completion.",
            ),
        ],
    },
    Section {
        name: "map",
        many: false,
        title: "Map",
        help: "The map: its roots, the first lowest. A project is one map.",
        keys: &[many(
            "root",
            Kind::FolderOrMap,
            "A folder of the map's files (best: in version control) or a map. A file in a later root replaces the same file in an earlier one, and all are over the game's.",
        )],
    },
    Section {
        name: "code",
        many: false,
        title: "Code",
        help: "The project's code: JASS, vJASS, Zinc, cJass, Lua, AngelScript.",
        keys: &[
            many("sources", Kind::Mask, "A folder or a mask of the code (`src`, `src/**/*.j`). A line per mask."),
            many("exclude", Kind::Mask, "What isn't code, even inside the sources (`src/old/**`)."),
        ],
    },
    Section {
        name: "build",
        many: true,
        title: "Build",
        help: "A build: the map made of the roots and the code (WC3: Build Map). Another [build] with a name is another build: debug, release ...",
        keys: &[
            key("name", Kind::Text, "the default build", "The build's name, unique in the project. Left out: the default build (one at most)."),
            key("out", Kind::File, "build/<name>.w3x", "Where the map is written."),
            choice("script", &["jass", "lua", "as"], "jass", "The language of the map's script: JASS, Lua, or AngelScript (UjAPI)."),
            key("uglify", Kind::Flag, "0", "The script's names made short."),
            key("inline", Kind::Flag, "0", "Calls of one-line functions inlined."),
            key("dead_code", Kind::Flag, "0", "What nothing reachable uses left out."),
            key("string_hash", Kind::Flag, "0", "`StringHash` of a literal worked out when building."),
        ],
    },
    Section {
        name: "test",
        many: false,
        title: "Test Map",
        help: "How Test Map runs the game with the build: as World Editor's, the map copied into the game's `Maps\\Test` and the game started with it.",
        keys: &[
            key("build", Kind::Text, "the default build", "Which build is tested."),
            key("game", Kind::Folder, "the last game folder with the game", "The game's folder the map is copied into and the game run in: Warcraft III 1.26a (wc3-run runs it on macOS), or Reforged."),
            key("window", Kind::Flag, "1 on macOS and Linux, 0 on Windows", "The game in a window (`-window`), else the whole screen."),
            key(
                "command",
                Kind::Command,
                "",
                "What runs the game instead, its words quoted and comma-separated: `\"program\",\"{exe}\",\"-loadfile\",\"{map}\"`. `{game}` is the game's folder, `{exe}` its War3.exe, `{map}` the map as the game's folder has it.",
            ),
            key("map", Kind::Text, "", "A map of the game's folder run instead of the build, nothing built (`Maps\\Melee\\(2)HillsOfGlory.w3m`): the melee maps with computers."),
            Key {
                name: "player",
                kind: Kind::Player,
                many: true,
                choices: &[],
                default: "",
                help: "The game's slots, no lobby: `player1=user,human`, `player2=computer,orc,hard`. Who (user, computer, observer), the race (human, orc, nightelf, undead, random), a computer's difficulty (easy, normal, hard), and `team:N`, `color:N`, `handicap:N`, `script:\"AI\\my.ai\"`.",
            },
            key("speed", Kind::Number, "1", "The game's speed: 1 is 100%, 4 is 400% (with players)."),
            key("fog", Kind::Flag, "1", "The fog of war (with players)."),
            key("victory", Kind::Flag, "1", "Victory and defeat (with players)."),
        ],
    },
    Section {
        name: "features",
        many: false,
        title: "Features (wc3-run)",
        help: "What the map asks of wc3-run beyond the original game, built into it as `war3map.bni`. Every player of a game reads the same map, so has the same features; a map asking none plays as the original's.",
        keys: &[
            key("wc3run", Kind::Flag, "0", "The native `WC3RunVersion takes nothing returns integer`: the map can tell it runs in wc3-run (its version; 0 elsewhere)."),
            key("replacements", Kind::Flag, "0", "Every proven replacement of the game's functions on: the original's behaviour, faster."),
            key("jass", Kind::Flag, "0", "The map's script run by wc3-run's JASS VM, not the game's: the same results, faster. A script it can't compile (vJASS left in, a memory hack) still runs on the game's."),
        ],
    },
    Section {
        name: "publish",
        many: false,
        title: "Publish (WarRaft)",
        help: "Publishing the map to warraft.org (the command \"Publish to WarRaft\"): written by the command, read the next time.",
        keys: &[
            key("version", Kind::Text, "", "The version published last, semantic (semver.org: 1.2.0, 1.3.0-beta.1): the next must be higher."),
            key("post", Kind::Text, "", "The map's post on warraft.org (its id): each new version is a post answering it."),
        ],
    },
    Section {
        name: "graphics",
        many: false,
        title: "Graphics (wc3-run)",
        help: "How wc3-run draws the map, as its maker allows: built into the map as `war3map.bni`, which wc3-run reads when the game opens the map (the game itself doesn't). Left out: wc3-run's own.",
        keys: &[
            key("shadows", Kind::Flag, "1", "The sun's shadows of wc3-run: buildings, trees, units and hills casting them. 0 for a map whose light isn't a sun's (a dungeon lit by torches)."),
            key("shadow_strength", Kind::Number, "0.5", "How much of the sun a shadow takes, 0.2 to 0.8: lighter, the shadows hardly show; darker, they hide what's in them."),
            key("reflections", Kind::Flag, "1", "wc3-run's reflections on the water: what stands at its edge (trees, ships, the shore) mirrored in it, trembling with ripples; the game's water itself as it is. Seen whole from a low camera (cinematics); from the game's, only what's tall and near the edge. 0 for a map whose water mirrors nothing (lava, slime)."),
            key("ssao", Kind::Flag, "1", "wc3-run's ambient occlusion: the light from the sky taken from where things close a place in (the corners between rocks, the ground under trees, around units' feet); the sun's light as it is. 0 for the game's flat sky light."),
            key("contact_shadows", Kind::Flag, "1", "wc3-run's contact shadows, with its shadows: where a short way towards the sun is closed (a unit's feet, the grass, the stones' bases), what the shadow map is too coarse for. 0 for none."),
            key("contact_shadow_length", Kind::Number, "32", "How far towards the sun the contact shadows look, 8 to 64 world units: shorter, only what touches the ground; longer, more of what's near shades."),
        ],
    },
    Section {
        name: "icons",
        many: false,
        title: "Icons",
        help: "Icons made from pictures (the image viewer's As Icon): BTN, DISBTN ... made when the map names them.",
        keys: &[
            key("source", Kind::Folder, "icons", "The folder of the icons' pictures, never built into the map."),
            key("set", Kind::Text, "classic", "The frame set an icon is made with when its own .bni doesn't say."),
            key("quality", Kind::Number, "90", "BLP's JPEG quality, 1 to 100."),
        ],
    },
];

/// The section `name`'s, and its key `key`'s.
pub fn find(section: &str, key: &str) -> Option<(&'static Section, &'static Key)> {
    let s = SECTIONS.iter().find(|s| s.name == section)?;
    let k = s.keys.iter().find(|k| k.name == key || k.kind == Kind::Player && key.strip_prefix(k.name).is_some_and(|n| n.parse::<u32>().is_ok()))?;
    Some((s, k))
}

/// Everything, for the settings page.
pub fn json() -> Value {
    Value::Array(
        SECTIONS
            .iter()
            .map(|s| {
                json!({
                    "name": s.name, "many": s.many, "title": s.title, "help": s.help,
                    "keys": s.keys.iter().map(|k| json!({
                        "name": k.name, "kind": k.kind.name(), "many": k.many, "choices": k.choices, "default": k.default, "help": k.help,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// The hover in a manifest's text at 0-based `line`, `character`: a
/// section's name (`[test]`) or a setting's key (`window=`).
pub fn hover(text: &str, line: u32, character: u32) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let here = *lines.get(line as usize)?;
    let col = here.char_indices().nth(character as usize).map_or(here.len(), |(i, _)| i);
    let trimmed = here.trim_start();
    let indent = here.len() - trimmed.len();
    if trimmed.starts_with("//") {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let name = rest.split(']').next()?.trim();
        let s = SECTIONS.iter().find(|s| s.name == name)?;
        return Some(format!("**[{}]** — {}\n\n{}", s.name, s.title, s.help));
    }
    let eq = here.find('=')?;
    if col < indent || col > eq {
        return None;
    }
    let key = here[..eq].trim();
    // The section it's in: the nearest above.
    let section = lines[..line as usize].iter().rev().find_map(|l| l.trim_start().strip_prefix('[').and_then(|r| r.split(']').next()).map(str::trim))?;
    let (_, k) = find(section, key)?;
    let mut out = format!("**{key}** ([{section}])\n\n{}", k.help);
    if !k.choices.is_empty() {
        out.push_str(&format!("\n\nOne of: {}.", k.choices.join(", ")));
    }
    if !k.default.is_empty() {
        out.push_str(&format!("\n\nLeft out: {}.", k.default));
    }
    Some(out)
}

#[cfg(test)]
#[path = "manifest_keys.test.rs"]
mod tests;
