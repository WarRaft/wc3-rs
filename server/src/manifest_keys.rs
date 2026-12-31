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
    /// Two whole numbers, `800,600`.
    Pair,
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
            Kind::Pair => "pair",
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
        ],
    },
    Section {
        name: "reforged",
        many: false,
        title: "Reforged",
        help: "What a Reforged game folder gives: settings no other game has.",
        keys: &[
            key("hd", Kind::Flag, "0", "Its HD files over the others (models, textures)."),
            key("de", Kind::Flag, "0", "2.0's Definitive graphics in HD's place."),
            key("locale", Kind::Text, "the installed one", "Which locale's files (`ruRU`, `enUS` ...)."),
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
            many("sources", Kind::Mask, "A folder or a mask of the code (`src`, `src/**/*.j`), in any language: JASS, vJASS, Zinc, triggers are made into the map's script; AngelScript goes in as it is, from `war3map.as` right in the folder and what it includes. A line per mask."),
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
            choice("script", &["j", "lua", "as", "jvm"], "j", "What's in the map's root, war3map.<it>: the game's JASS (j), Lua, AngelScript (as: run by wc3-run, its own natives too, or by UjAPI with `[test] ujapi=1`), or wc3-run's VM's program alone (jvm: no war3map.j; runs on wc3-run only). Your own `war3map.as` (in the sources or a root) goes in with what it includes: `as` makes one script of it and what's made of the map's files, triggers and JASS (`gg_unit_` seen in it); `j` puts it beside war3map.j (both are run). Its config and main run after the made ones."),
            key("keep", Kind::Text, "", "Of what the build makes itself, the roots' own put in the map instead: `war3mapMap.blp` (a minimap drawn by hand), `war3map.mmp`, `war3map.shd` (its shadows); several with commas."),
            key("vm", Kind::Flag, "1", "How wc3-run runs the map's JASS: by its own VM (jass-vm; `war3map.j` compiled as it loads, or `script=jvm`'s program), or `0` by the game's. Built into the map's `war3map.bni`; the original game always runs its own."),
            key("press_key", Kind::Flag, "1", "After loading, the game waits for a key or a click (single player); `0`: wc3-run starts it at once. Built into the map's `war3map.bni`; the original game always waits."),
            key("uglify", Kind::Flag, "0", "The script's names made short."),
            key("inline", Kind::Flag, "0", "Calls of one-line functions inlined."),
            key("dead_code", Kind::Flag, "0", "What nothing reachable uses left out."),
            key("string_hash", Kind::Flag, "0", "`StringHash` of a literal worked out when building."),
            key("array_size", Kind::Number, "8192", "The elements of one of the game's arrays (its `JASS_MAX_ARRAY_SIZE`). `script=jvm`: any number, Reforged's 32768 too: every array has as many, and the constant is it. The game's JASS (more only in a modified game): an array bigger is split, and a struct without a size that has array members has as many instances as their elements fit in one."),
            key("compatible", Kind::Flag, "0", "The map runs in any 1.26a: the models and textures its `assets.bni` makes are put in it. `0`: wc3-run makes them as it opens the map."),
        ],
    },
    Section {
        name: "test",
        many: true,
        title: "Test Map",
        help: "How Test Map runs the game with the build: as World Editor's, the map copied into the game's `Maps\\Test` and the game started with it. Another [test] with a name is another way to run it: another build, window, game, players ...",
        keys: &[
            key("name", Kind::Text, "the default test", "The test's name, unique in the project. Left out: the default test (one at most), the one Test Map runs."),
            key("build", Kind::Text, "default", "Which build is tested: a [build]'s name, or `default`, the one with none."),
            key("game", Kind::Folder, "the last game folder with the game", "The game's folder the map is copied into and the game run in: Warcraft III 1.26a, or Reforged."),
            key("window", Kind::Flag, "1 (0 on Windows for Reforged and a version other than 1.26a)", "The game in a window, or `0`: on the whole screen. Alt+Enter changes it in the game (1.26a)."),
            key("window_size", Kind::Pair, "4:3, three quarters of the screen's height", "The window's width and height: `window_size=800,600`. In the system's points: on a screen of scale 2 (Retina) the game draws 1600 by 1200 pixels in it. With `window=0`: the window Alt+Enter goes to. Warcraft III 1.26a."),
            key("window_pos", Kind::Pair, "where the system puts it", "Where the window's top left corner is, from the main screen's: `window_pos=10,20`; less than 0 on a screen to the left or above. Not on Linux's Wayland, where the system alone places windows. Warcraft III 1.26a."),
            key("ujapi", Kind::Flag, "0", "The game with UjAPI (its author's own DLL, an experiment): its natives work, the game's own JASS VM runs the script. Warcraft III 1.26a."),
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

const fn enable(default: &'static str, help: &'static str) -> Key {
    key("enable", Kind::Flag, default, help)
}

/// The language sections (each also set by a file's header, `// @jass.strict=1`:
/// `parser_rs::settings`), for the hover and [`full`] (the settings page
/// has them not).
pub const LANGUAGES: &[Section] = &[
    Section {
        name: "jass",
        many: false,
        title: "JASS",
        help: "JASS: the game's, and jass-vm (ours: the game's and what no program of the game's means otherwise).",
        keys: &[
            enable("1", "JASS read: `.j` files (and the game's `.ai`, `.pld`)."),
            key("strict", Kind::Flag, "0", "Strict JASS: exactly the game's, for a program put together by a builder of one's own (`file=`); off, jass-vm."),
            many("file", Kind::File, "With `strict=1`, one per line: the files of the one program the game runs, glued in this order."),
            key("string_limit", Kind::Number, "1023", "`long-string`: a string literal's most bytes (0: no limit)."),
            key("concat_limit", Kind::Number, "4092", "`long-string`: a concatenation's most bytes (0: no limit)."),
        ],
    },
    Section { name: "vjass", many: false, title: "vJASS", help: "vJASS (JassHelper's), the standard: `library`, `struct` ... in `.j` files.", keys: &[enable("1", "vJASS read in `.j` files; off, `library` and `scope` are names.")] },
    Section { name: "zinc", many: false, title: "Zinc", help: "Zinc (JassHelper's): `.zn` files and `//! zinc` blocks.", keys: &[enable("1", "Zinc read.")] },
    Section {
        name: "cjass",
        many: false,
        title: "cJass",
        help: "cJass's features, over JASS, vJASS and Zinc alike, each on or off by name.",
        keys: &[
            enable("0", "cJass's features on (each one also by its name)."),
            key("declarations", Kind::Flag, "enable's value", "Several variables in one declaration (`integer i = 7, j, k`)."),
            key("increment", Kind::Flag, "enable's value", "`++` and `--`."),
            key("assignment", Kind::Flag, "enable's value", "`*=` and `/=`."),
            key("blocks", Kind::Flag, "enable's value", "`{ }` blocks (`loop { }`, `if (c) { }`)."),
            key("whilenot", Kind::Flag, "enable's value", "`whilenot` and `do { } whilenot`."),
            key("functions", Kind::Flag, "enable's value", "`type name(args) { }` functions."),
            key("line_end", Kind::Flag, "enable's value", "`;` between statements and `\\` joining lines."),
            key("macros", Kind::Flag, "enable's value", "`define`, `setdef`, `undef`."),
            key("predefined", Kind::Flag, "enable's value", "The predefined macros (`DATE`, `COUNTER` ...)."),
            key("include", Kind::Flag, "enable's value", "`include \"file\"` and `#guard`."),
            key("conditional", Kind::Flag, "enable's value", "`#if`, `#elseif`, `#else`, `#endif`."),
            key("error", Kind::Flag, "enable's value", "`#error \"message\"`."),
            key("enum", Kind::Flag, "enable's value", "`enum`."),
            key("stdlib", Kind::Flag, "enable's value", "cJass's library (`cj_types`, `cj_print` ...)."),
        ],
    },
    Section { name: "lua", many: false, title: "Lua", help: "Lua: `.lua` files.", keys: &[enable("1", "Lua read.")] },
    Section {
        name: "as",
        many: false,
        title: "AngelScript",
        help: "AngelScript: `.as` files; the map's script (`war3map.as`) checked by AngelScript's own compiler (as-cpp), JASS's natives in `namespace Jass`; run by wc3-run, or by UjAPI (`[test] ujapi=1`).",
        keys: &[
            enable("1", "AngelScript read."),
            many("natives", Kind::Text, "JASS files whose natives and globals are AngelScript's `Jass::` (UjAPI's way), as the map's files (its roots, then the game): left out: `Scripts\\common.j` and `Scripts\\common.ai`, and wc3-run's own natives when it runs the script (no UjAPI); UjAPI's natives too: `natives=AS\\Native\\common.j`, `natives=AS\\Native\\UjAPI.j`."),
        ],
    },
];

/// `[fix]`'s hover: its keys are the fixes' names (`jass_rs::fix::FIXES`).
const FIX_HELP: &str = "**[fix]** — Fixes\n\nWhat the editor's Fix button rewrites, each fix by its name: `empty-else=0` turns one off; all are on. Fix rewrites only what has one meaning, proved by reading the code again; a map's `war3map.j` alone and as strict JASS.";

/// The section `name`'s, and its key `key`'s.
pub fn find(section: &str, key: &str) -> Option<(&'static Section, &'static Key)> {
    let s = SECTIONS.iter().chain(LANGUAGES).find(|s| s.name == section)?;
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
        if name == "fix" {
            return Some(FIX_HELP.to_string());
        }
        let s = SECTIONS.iter().chain(LANGUAGES).find(|s| s.name == name)?;
        return Some(format!("**[{}]** — {}\n\n{}", s.name, s.title, s.help));
    }
    let eq = here.find('=')?;
    if col < indent || col > eq {
        return None;
    }
    let key = here[..eq].trim();
    // The section it's in: the nearest above.
    let section = lines[..line as usize].iter().rev().find_map(|l| l.trim_start().strip_prefix('[').and_then(|r| r.split(']').next()).map(str::trim))?;
    if section == "fix" {
        let f = jass_rs::fix::kind(key)?;
        let only = if f.strict { "" } else { " Not in strict JASS (a map's war3map.j)." };
        return Some(format!("**{key}** ([fix])\n\nFix: {}.{only} 1 or 0; left out: 1.", f.does));
    }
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

/// The manifest `text` with every setting in it ([`Full`]): each
/// section's keys in their order, those `text` sets as it writes them,
/// the rest at their defaults (one that isn't a value, or a key written
/// once per value, a commented-out line); `[lint]` every rule; what
/// `text` has that isn't known kept as written. Which lines are defaults
/// is said beside the text, not in it (a BNI line has no comment after
/// its value): the extension's inlay hints. Read only (its "All
/// Settings"): `text` is where settings are set.
pub fn full(text: &str) -> Full {
    let doc = bni_rs::parse_text(text);
    let lines: Vec<&str> = text.lines().collect();
    // Each section written, its keys and their lines as written.
    let written: Vec<(String, Vec<(String, String)>)> = doc
        .sections
        .iter()
        .map(|s| {
            let items = s.items.iter().filter_map(|i| Some((i.key.as_ref()?.text.trim().to_string(), lines.get(i.line.checked_sub(1)?)?.trim().to_string()))).collect();
            (s.name.text.trim().to_string(), items)
        })
        .collect();
    let value_of = |section: &str, key: &str| -> Option<String> {
        written.iter().filter(|(n, _)| n == section).flat_map(|(_, i)| i).rfind(|(k, _)| k == key).and_then(|(_, l)| l.split_once('=')).map(|(_, v)| v.split("//").next().unwrap_or("").trim().trim_matches('"').to_string())
    };
    let roots = value_of("map", "root").is_some();
    let cjass = value_of("cjass", "enable").unwrap_or_else(|| "0".into());
    let (before, after) = SECTIONS.split_at(SECTIONS.iter().position(|s| s.name == "code").map_or(0, |i| i + 1));
    let mut out = Full { text: "// wc3.bni with every setting: as wc3.bni (or wc3.local.bni) sets it, else its default.\n// Read only: settings are set there; this follows them.\n".into(), hints: Vec::new() };
    let default_of = |s: &Section, k: &Key, items: &[(String, String)]| -> Option<String> {
        Some(match (s.name, k.name) {
            ("build", "out") => {
                let name = items.iter().rfind(|(k, _)| k == "name").and_then(|(_, l)| l.split_once('=')).map(|(_, v)| v.trim().trim_matches('"').to_string()).filter(|n| !n.is_empty());
                let script = items.iter().rfind(|(k, _)| k == "script").and_then(|(_, l)| l.split_once('=')).map(|(_, v)| v.trim().to_string()).unwrap_or_else(|| "j".into());
                if roots {
                    format!("build/{}.w3x", name.as_deref().unwrap_or("map"))
                } else {
                    format!("build/war3map.{script}")
                }
            }
            ("test", "window") => (if cfg!(windows) { "0" } else { "1" }).into(),
            ("cjass", _) if k.default == "enable's value" => cjass.clone(),
            _ if k.default.is_empty() || k.default.contains(' ') => return None,
            _ => k.default.to_string(),
        })
    };
    let section = |out: &mut Full, s: &Section, items: &[(String, String)]| {
        out.line(&format!("\n[{}]", s.name), None);
        for k in s.keys {
            let set: Vec<&String> = items.iter().filter(|(n, _)| n == k.name || k.kind == Kind::Player && n.strip_prefix(k.name).is_some_and(|d| d.parse::<u32>().is_ok())).map(|(_, l)| l).collect();
            if !set.is_empty() {
                set.iter().for_each(|l| out.line(l, None));
            } else if k.many {
                out.line(&format!("// {}{}=", k.name, if k.kind == Kind::Player { "1" } else { "" }), Some("none".into()));
            } else if let Some(v) = default_of(s, k, items) {
                out.line(&format!("{}={v}", k.name), Some("default".into()));
            } else if k.default.is_empty() {
                out.line(&format!("// {}=", k.name), Some("default: none".into()));
            } else {
                out.line(&format!("// {}=", k.name), Some(format!("default: {}", k.default)));
            }
        }
        // What it has that isn't known: as written.
        for (n, l) in items {
            if find(s.name, n).is_none() {
                out.line(l, None);
            }
        }
    };
    let blocks = |name: &str| -> Vec<&Vec<(String, String)>> { written.iter().filter(|(n, _)| n == name).map(|(_, i)| i).collect() };
    let mut known: Vec<&str> = vec!["lint", "fix", "external"];
    for s in before.iter().chain(LANGUAGES) {
        known.push(s.name);
        section(&mut out, s, &blocks(s.name).into_iter().flatten().cloned().collect::<Vec<_>>());
    }
    // [lint]: what it sets, then every rule at its default.
    out.line("\n[lint]", None);
    let lint: Vec<(String, String)> = blocks("lint").into_iter().flatten().cloned().collect();
    lint.iter().for_each(|(_, l)| out.line(l, None));
    for r in parser_rs::diagnostic::RULES.iter().filter(|r| !lint.iter().any(|(n, _)| n == r.id)) {
        if r.enabled {
            out.line(&format!("// {}=", r.id), Some("default: on, at its own level".into()));
        } else {
            out.line(&format!("{}=off", r.id), Some("default".into()));
        }
    }
    // [fix]: what it sets, then every fix, on.
    out.line("\n[fix]", None);
    let fix: Vec<(String, String)> = blocks("fix").into_iter().flatten().cloned().collect();
    fix.iter().for_each(|(_, l)| out.line(l, None));
    for f in jass_rs::fix::FIXES.iter().filter(|f| !fix.iter().any(|(n, _)| n == f.name)) {
        out.line(&format!("{}=1", f.name), Some("default".into()));
    }
    out.line("\n[external]", None);
    let external: Vec<(String, String)> = blocks("external").into_iter().flatten().cloned().collect();
    if external.is_empty() {
        out.line("// NAME=\"program\",\"argument\"", Some("none".into()));
    }
    external.iter().for_each(|(_, l)| out.line(l, None));
    for s in after {
        known.push(s.name);
        let bs = blocks(s.name);
        if s.many && !bs.is_empty() {
            bs.iter().for_each(|b| section(&mut out, s, b));
        } else {
            section(&mut out, s, &bs.into_iter().flatten().cloned().collect::<Vec<_>>());
        }
    }
    // Sections not known: as written.
    for (n, items) in written.iter().filter(|(n, _)| !known.contains(&n.as_str())) {
        out.line(&format!("\n[{n}]"), None);
        items.iter().for_each(|(_, l)| out.line(l, None));
    }
    out
}

/// [`full`]'s: the text, and the hints of its lines (0-based) that
/// aren't `text`'s own: `default`, `default: <what it is>`, `none`.
#[derive(Debug, Default)]
pub struct Full {
    pub text: String,
    pub hints: Vec<(usize, String)>,
}

impl Full {
    /// As JSON: `{text, hints: [{line, label}]}`.
    pub fn json(&self) -> Value {
        json!({ "text": self.text, "hints": self.hints.iter().map(|(l, h)| json!({ "line": l, "label": h })).collect::<Vec<_>>() })
    }

    /// A line (a leading `\n` an empty one before it), and its hint.
    fn line(&mut self, line: &str, hint: Option<String>) {
        self.text.push_str(line);
        self.text.push('\n');
        if let Some(h) = hint {
            self.hints.push((self.text.lines().count() - 1, h));
        }
    }
}

#[cfg(test)]
#[path = "manifest_keys.test.rs"]
mod tests;
