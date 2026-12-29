//! Projects. A folder with a `wc3.bni` file in it is a project, the way a
//! folder with `Cargo.toml` is a Rust package: every file in that folder
//! and below belongs to it and is read with its settings. The manifest is
//! an ordinary BNI file, parsed by `bni-rs`:
//!
//! ```ini
//! [project]
//! game=C:/Games/Warcraft III
//! game=../my-common-j
//!
//! [code]
//! sources=src,lib
//! exclude=**/old/**,test.j
//!
//! [map]
//! root=base.w3x
//! root=../shared/map
//! root=map
//!
//! [build]
//! name=debug
//!
//! [vjass]
//! enable=1
//!
//! [lint]
//! strict=error
//! infinite-loop=warning
//! unused-local=off
//! ```
//!
//! The format is documented in `docs/projects.md`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use bni_rs::ast::{Field, Item, Name};
use parser_rs::Level;

use crate::glob::{self, Glob};

/// The manifest's file name.
pub const MANIFEST: &str = "wc3.bni";

/// What one person has their own of the project's settings: a file beside
/// the manifest, kept out of the repository. One rule: a section it has
/// replaces the manifest's whole; nothing is merged key by key. Alone it
/// makes no project.
pub const LOCAL: &str = "wc3.local.bni";

/// What's made of the project's files and kept out of the repository
/// (a folder beside the manifest, in its `.gitignore`): what World Editor
/// makes on save that no root has (the minimap's picture and icons),
/// later converted icons and textures. A layer over the roots (a root's
/// copy of what can be made is never what's read); the build puts its
/// files in the map.
pub const GENERATED: &str = ".generated";

/// The project at `root`'s [`GENERATED`] folder, made if it isn't (and
/// put in the `.gitignore` beside the manifest, made if there's none).
pub fn generated_folder(root: &Path) -> std::io::Result<PathBuf> {
    let dir = root.join(GENERATED);
    if !dir.is_dir() {
        std::fs::create_dir_all(&dir)?;
    }
    let ignore = root.join(".gitignore");
    let text = std::fs::read_to_string(&ignore).unwrap_or_default();
    let listed = text.lines().any(|l| matches!(l.trim().trim_start_matches('/').trim_end_matches('/'), GENERATED));
    if !listed {
        let mut t = text;
        if !t.is_empty() && !t.ends_with('\n') {
            t.push('\n');
        }
        t.push_str(GENERATED);
        t.push_str("/\n");
        std::fs::write(&ignore, t)?;
    }
    Ok(dir)
}

/// A project's settings, read from its manifest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    /// The folder that holds `wc3.bni`.
    pub root: PathBuf,
    /// The language sections (`[jass]`, `[vjass]`, `[zinc]`, `[cjass]`,
    /// `[lua]`, `[as]`): every file's settings before its header's
    /// (`parser_rs::settings`; see [`Project::file_settings`]).
    pub settings: parser_rs::settings::Settings,
    /// `[jass] file=` (with `strict=1`): the files of the one program the
    /// game runs, glued in this order, resolved against `root`.
    pub strict_files: Vec<PathBuf>,
    /// `[code] sources=`: the project's code, as masks resolved against
    /// `root`, in the order written. A plain path is a mask without
    /// wildcards. A file is code when a mask matches it or a folder (or
    /// map) it's in; see `glob`. The map's files are the project's by its
    /// `roots`, not by these.
    pub sources: Vec<Glob>,
    /// `[code] exclude=`: masks of what isn't code, even inside its
    /// sources. It doesn't touch the roots.
    pub exclude: Vec<Glob>,
    /// The roots as masks: everything in each is the project's.
    root_masks: Vec<Glob>,
    /// `[project] game=`: the game folders, resolved against `root` (an
    /// absolute path stays as written), in the order written. A file in a
    /// later folder overrides the same file in an earlier one; see `game`.
    pub game: Vec<PathBuf>,
    /// `[reforged] hd=1|0`: a Reforged game folder's HD files over its
    /// others (`crate::casc`); 0 by default.
    pub hd: bool,
    /// `[reforged] de=1|0`: 2.0's Definitive graphics (`_DE.w3mod`) in
    /// HD's place, drawn as HD.
    pub de: bool,
    /// `[reforged] locale=`: a Reforged game folder's locale (`ruRU`);
    /// the one installed by default.
    pub locale: Option<String>,
    /// `[map] root=`: the map's roots, resolved against `root` (an
    /// absolute path stays as written), in the order written. Each is a
    /// folder or a map whose top is the map's top (`war3map.w3i`,
    /// `Units\UnitFunc.txt`), each over the ones before, and all over the
    /// game's folders: see `game::Lookup`. A project is one map.
    /// Everything in a root is the project's, as code is.
    pub roots: Vec<PathBuf>,
    /// `[build]`: the build scenarios, in order (see `crate::build`).
    pub builds: Vec<Build>,
    /// `[lint] <rule>=off|info|warning|error`: rules switched or re-levelled
    /// from their defaults (`parser_rs::RULES`), by rule id.
    pub lint: HashMap<String, LintSetting>,
    /// `[lint] <group>=off|info|warning|error`: groups of rules
    /// (`parser_rs::GROUPS`), by group id. A rule set by name wins over
    /// its groups.
    pub lint_groups: HashMap<String, LintSetting>,
    /// `[fix] <fix>=1|0`: fixes turned off (`jass_rs::fix::FIXES`; all on
    /// by default), by name.
    pub fixes_off: std::collections::BTreeSet<String>,
    /// `[external] NAME="program","arg",...`: the tools JassHelper's
    /// `//! external NAME` runs on the map built, each its program and the
    /// arguments before the ones the build gives (a program with a `/` in
    /// it resolved against `root`; `"wine","tools/ObjectMerger.exe"` runs
    /// a Windows tool), in the order written.
    pub externals: Vec<(String, Vec<String>)>,
    /// `[test]`: the ways Test Map runs the game with the map
    /// (`crate::test_map`), in order.
    pub tests: Vec<Test>,
    /// The one of them in force: the default ([`Project::test_named`]),
    /// or the one Test Map was asked for.
    pub test: Test,
    /// `[icons]`: icons made from their sources (`crate::icons`).
    pub icons: Icons,
    /// `[as] natives=`: JASS files of the map (its lookup's names) whose
    /// natives and globals AngelScript's compiler sees in `Jass::`;
    /// `Scripts\common.j` and `Scripts\common.ai` when none.
    pub as_natives: Vec<String>,
}

impl Project {
    /// A game's files alone, in no project (a model opened from anywhere).
    pub fn of_game(game: Option<&Path>) -> Project {
        Project { game: game.map(Path::to_path_buf).into_iter().collect(), ..Default::default() }
    }

    /// `war3map.bni`'s text: what the map built by `build` must run with
    /// for every player alike, or they desync (its `vm`); none when it
    /// says nothing. Technical only: wc3-run's drawing is the player's
    /// (a map's say in it: natives, later), its features ours to test
    /// (`WC3RUN_FEATURES`). Read by wc3-run as the game reads its tables:
    /// plain `key=value` lines.
    pub fn run_file(&self, build: &Build) -> Option<String> {
        if build.vm.is_none() && build.press_key.is_none() {
            return None;
        }
        let mut text = String::from("// What wc3-run runs this map with (its build's, wc3.bni).\n");
        if let Some(vm) = build.vm {
            text += &format!("[jass]\nvm={}\n", u8::from(vm));
        }
        if let Some(press) = build.press_key {
            text += &format!("[loading]\npress_key={}\n", u8::from(press));
        }
        Some(text)
    }
}

/// `[icons]`: where the icons' sources are, and how they're made
/// (`crate::icons`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Icons {
    /// `source=`: the folder of the icons' sources (pictures, each with a
    /// `.bni` of the same name, and the project's sets, folders with a
    /// `set.bni`), resolved against the project's folder; `icons` when left
    /// out. Never built into the map.
    pub source: PathBuf,
    /// `set=`: the set an icon is made with when its own `.bni` doesn't
    /// say: a set's name; `classic` when left out.
    pub set: String,
    /// `quality=`: BLP's JPEG quality, 1 to 100; 90 when left out.
    pub quality: u8,
}

impl Icons {
    /// The defaults for a project in `root`.
    pub fn new(root: &Path) -> Icons {
        Icons { source: root.join("icons"), set: "classic".into(), quality: 90 }
    }
}

impl Default for Icons {
    fn default() -> Icons {
        Icons::new(Path::new(""))
    }
}

/// A `[test]`: one way Test Map runs the game. Any number of them, each its
/// own section; one without a name is the default (one at most).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Test {
    /// `name=`: unique in the project; empty for the default.
    pub name: String,
    /// `build=`: the build tested; the default when left out or `default`.
    pub build: Option<String>,
    /// `game=`: the game's folder the map is copied into and the game run
    /// in (a wrapper's: Porting Kit's `drive_c`), resolved against the
    /// root; the last of `[project] game=` that has the game when left out.
    pub game: Option<PathBuf>,
    /// `window=1|0`: the game in a window (`-window`, Reforged's
    /// `-windowmode windowed`); left out, a window for 1.26a (wc3-run) and on
    /// macOS and Linux, the whole screen for the others on Windows.
    pub window: Option<bool>,
    /// `window_size=W,H`: the window's size, in points (wc3-run's); left
    /// out, 4:3, three quarters of the screen's height.
    pub window_size: Option<(u32, u32)>,
    /// `window_pos=X,Y`: where the window's top left corner is, in points
    /// from the main screen's (wc3-run's); left out, where the system
    /// puts it.
    pub window_pos: Option<(i32, i32)>,
    /// `ujapi=1|0`: the game with UjAPI (wc3-run's `-mod`; 0 when left out).
    pub ujapi: bool,
    /// `command="program","arg",...`: what runs the game, its `{game}`
    /// (the game's folder), `{exe}` (its `War3.exe`) and `{map}` (the map
    /// as the game's folder has it: `Maps\Test\WorldEditTestMap.w3x`)
    /// filled in; empty: Windows' `{exe} -loadfile {map}`.
    pub command: Vec<String>,
    /// `map=`: a map as the game's folder has it (`Maps\Melee\(2)
    /// HillsOfGlory.w3m`) run instead of the build (nothing built).
    pub map: Option<String>,
    /// `player<N>=` (N from 1): the game's slots, a game configuration
    /// (`.wgc`, `crate::wgc`) run instead of the map: users, computers
    /// (their AI, difficulty), observers, teams, races. Ordered by slot.
    pub players: Vec<crate::wgc::Player>,
    /// `speed=N`: the game's speed (1 100%, 4 400%; a `.wgc`).
    pub speed: Option<u32>,
    /// `fog=1|0`: the fog of war (0: off; a `.wgc`).
    pub fog: Option<bool>,
    /// `victory=1|0`: victory and defeat (0: off; a `.wgc`).
    pub victory: Option<bool>,
}

impl Test {
    /// Whether Test Map runs a game configuration (`.wgc`): any of
    /// `player<N>`, `speed`, `fog`, `victory` given.
    pub fn configured(&self) -> bool {
        !self.players.is_empty() || self.speed.is_some() || self.fog.is_some() || self.victory.is_some()
    }
}

/// What the build, or the test, with no `name=` is called where one is named
/// (`[test] build=default`).
pub const DEFAULT: &str = "default";

/// A `[build]`: a scenario of building the project's map. Any number of
/// them, each its own section; one without a name is the default (one at
/// most), what a build asked for by no name builds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Build {
    /// `name=`: unique in the project; empty for the default build.
    pub name: String,
    /// `out=`: where the map is written, resolved against the project's
    /// root; `build/<name>.w3x` when left out.
    pub out: Option<PathBuf>,
    /// `uglify=1`: the script's names made short.
    pub uglify: bool,
    /// `inline=1`: one-line functions' calls inlined (`wc3_build::inline`).
    pub inline: bool,
    /// `dead_code=1`: what nothing reachable uses left out
    /// (`wc3_build::dead_code`).
    pub dead_code: bool,
    /// `string_hash=1`: `StringHash` of a literal worked out
    /// (`wc3_build::string_hash`).
    pub string_hash: bool,
    /// `array_size=`: the elements of one of the game's arrays, its
    /// `JASS_MAX_ARRAY_SIZE` (some modified games have more); left out,
    /// the game's 8192 (`wc3_build::jass::Options::array_size`).
    pub array_size: Option<i64>,
    /// `compatible=1`: the map runs in any 1.26a: what its `assets.bni`
    /// makes is in it, not made by wc3-run (`build.rs` `assets`).
    pub compatible: bool,
    /// `keep=war3mapMap.blp,war3map.mmp,war3map.shd`: of what the build makes itself
    /// (`build::GENERATED_NAMES`), the roots' own put in the map instead.
    pub keep: Vec<String>,
    /// `script=j|lua|as|jvm`: what's in the map's root, `war3map.<it>`:
    /// the game's JASS, Lua, UjAPI's AngelScript, or wc3-run's VM's
    /// program alone (no `war3map.j`: wc3-run gives the game the
    /// program's declarations in its place).
    pub script: wc3_build::jass::Script,
    /// `vm=1|0`: how wc3-run runs the map's JASS: its own VM (jass-vm:
    /// `war3map.j` compiled as it loads it, or `script=jvm`'s program),
    /// or `0` the game's; left out, its own. Written into the map's
    /// `war3map.bni` as it's set; it doesn't change what's built.
    pub vm: Option<bool>,
    /// `press_key=`: `0`, wc3-run starts the game as soon as it's loaded
    /// (the game's single-player loading screen waits for a key or a
    /// click, `LOADING_PRESS_A_KEY`); left out or `1`, it waits. Written
    /// into the map's `war3map.bni` (`[loading] press_key=0`); the
    /// original game always waits.
    pub press_key: Option<bool>,
}

impl Build {
    /// Where the map is written: `build/<name>.w3x`; for a project of
    /// code alone (no `[map] root`), its script, `build/war3map.<ext>`.
    pub fn out(&self, project: &Project) -> PathBuf {
        if let Some(out) = &self.out {
            return out.clone();
        }
        if project.roots.is_empty() {
            return project.root.join("build").join(format!("war3map.{}", self.script.extension()));
        }
        let name = if self.name.is_empty() { "map" } else { self.name.as_str() };
        project.root.join("build").join(format!("{name}.w3x"))
    }

    /// What this build is called to people: its name, or "the default build".
    pub fn title(&self) -> String {
        if self.name.is_empty() { "the default build".into() } else { format!("build '{}'", self.name) }
    }
}

impl Project {
    /// Is the map UjAPI's too: played with it (`[test] ujapi=1`), or one of
    /// the game's folders is UjAPI's?
    pub fn has_ujapi(&self) -> bool {
        self.tests.iter().any(|t| t.ujapi) || self.game.iter().any(|g| g.join(crate::game::UJAPI).is_file())
    }

    /// The lint's options for JASS `source` of `project` (or none): its
    /// string limits, vanilla's without them.
    pub fn jass_lint_options<'a>(settings: &parser_rs::settings::Settings, source: Option<&'a str>) -> jass_rs::lint::Options<'a> {
        let vanilla = jass_rs::lint::Options::default();
        jass_rs::lint::Options {
            source,
            string_limit: settings.string_limit.unwrap_or(vanilla.string_limit),
            concat_limit: settings.concat_limit.unwrap_or(vanilla.concat_limit),
            strict: false,
        }
    }

    /// A file's settings: `project`'s language sections (the defaults
    /// without one), `text`'s header over them, read in the comment of its
    /// `language` (`//`, Lua's `--`); with what's wrong in the header.
    /// Read before the file is parsed; the server, the build and MCP all
    /// ask this, so none reads a file otherwise.
    pub fn file_settings(project: Option<&Project>, text: &str, language: crate::document::Language) -> (parser_rs::settings::Settings, Vec<parser_rs::ParseError>) {
        let mut settings = project.map(|p| p.settings.clone()).unwrap_or_default();
        let comment = if language == crate::document::Language::Lua { "--" } else { "//" };
        let header = parser_rs::settings::header(text, comment);
        let mut errors = settings.apply(&header);
        // What the header makes contradictory: said at its first setting.
        if let Some(first) = header.settings.first() {
            let had = project.map(|p| p.settings.conflicts()).unwrap_or_default();
            for message in settings.conflicts().into_iter().filter(|m| !had.contains(m)) {
                errors.push(parser_rs::ParseError { message, line: first.line, col: first.start, end_col: first.end });
            }
        }
        (settings, errors)
    }

    /// The build asked for by `name`: that one; without a name, the
    /// default (the `[build]` without one), else the first; without any
    /// `[build]`, a default one. `default` is the default too, unless a
    /// build has that name.
    pub fn build_named(&self, name: Option<&str>) -> Option<Build> {
        match name.filter(|n| !n.is_empty()) {
            Some(n) if n != DEFAULT || self.builds.iter().any(|b| b.name == n) => self.builds.iter().find(|b| b.name == n).cloned(),
            _ => Some(self.builds.iter().find(|b| b.name.is_empty()).or(self.builds.first()).cloned().unwrap_or_default()),
        }
    }

    /// The test asked for by `name`, as [`Project::build_named`]: that
    /// one; without a name, the default, else the first, else one of
    /// nothing but defaults.
    pub fn test_named(&self, name: Option<&str>) -> Option<Test> {
        match name.filter(|n| !n.is_empty()) {
            Some(n) if n != DEFAULT || self.tests.iter().any(|t| t.name == n) => self.tests.iter().find(|t| t.name == n).cloned(),
            _ => Some(self.tests.iter().find(|t| t.name.is_empty()).or(self.tests.first()).cloned().unwrap_or_default()),
        }
    }

    /// The project with the test `name` in force ([`Project::test_named`]).
    pub fn with_test(mut self, name: Option<&str>) -> Result<Project, String> {
        self.test = self.test_named(name).ok_or_else(|| {
            let names: Vec<&str> = self.tests.iter().map(|t| if t.name.is_empty() { DEFAULT } else { t.name.as_str() }).collect();
            format!("there's no [test] with name={}; it has {}", name.unwrap_or_default(), if names.is_empty() { "none".into() } else { names.join(", ") })
        })?;
        Ok(self)
    }

    /// Is `path` what a build of the project makes: its map (`build/map.w3x`,
    /// a file inside it) or, for code alone, its script
    /// (`build/war3map.j`)? Compiled code, read as strict JASS.
    pub fn is_built(&self, path: &Path) -> bool {
        let path = normalize(path);
        let default = self.build_named(None);
        self.builds.iter().chain(default.as_ref()).any(|b| path.starts_with(normalize(&b.out(self))))
    }

    /// Why the map of `b` can't be written where it goes: inside a root
    /// of the map, or among the project's code, it would be read as the
    /// map's (or the code's) by the next build. `None` when it can.
    pub fn out_problem(&self, b: &Build) -> Option<String> {
        let out = normalize(&b.out(self));
        if let Some(r) = self.roots.iter().find(|r| out == normalize(r) || (r.is_dir() && out.starts_with(normalize(r)))) {
            return Some(format!("{} writes {} inside the map's root {}: the next build would take it as one of the map's files; give it an 'out' elsewhere", b.title(), out.display(), r.display()));
        }
        let code = self.sources.iter().any(|m| m.matches(&out)) && !self.exclude.iter().any(|m| m.matches(&out));
        code.then(|| format!("{} writes {} among the project's code ([code] sources): give it an 'out' elsewhere, or exclude it", b.title(), out.display()))
    }
}

/// What a project does with a lint rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LintSetting {
    Off,
    /// On, at this level, whatever level the rule reports at by default.
    On(Level),
}

impl LintSetting {
    fn from_name(name: &str) -> Option<LintSetting> {
        match name.to_ascii_lowercase().as_str() {
            "off" => Some(LintSetting::Off),
            "warning" => Some(LintSetting::On(Level::Warning)),
            "error" => Some(LintSetting::On(Level::Error)),
            "info" => Some(LintSetting::On(Level::Info)),
            _ => None,
        }
    }
}

/// Applies the project's lint settings (or none) to `diags`: drops the
/// rules that are off, by the project's choice or by default, and sets the
/// level of those it re-levels. A file's own settings (`file`, its
/// header's `@lint.rule=...`, the last of a rule's) come first: a rule's,
/// then a group's; then the project's: a rule's, then a group's; then its
/// default.
pub fn apply_lint(diags: Vec<parser_rs::Diagnostic>, project: Option<&Project>, file: &[(String, String)]) -> Vec<parser_rs::Diagnostic> {
    diags
        .into_iter()
        .filter_map(|mut d| {
            let rule = parser_rs::find_rule(d.rule);
            let in_file = |name: &str| file.iter().rev().find(|(r, _)| r == name).and_then(|(_, v)| LintSetting::from_name(v));
            let setting = in_file(d.rule)
                .or_else(|| rule.and_then(|r| r.groups.iter().find_map(|g| in_file(g))))
                .or_else(|| {
                    project
                        .and_then(|p| p.lint.get(d.rule).or_else(|| rule.and_then(|r| r.groups.iter().find_map(|g| p.lint_groups.get(*g)))))
                        .copied()
                });
            let enabled = rule.is_none_or(|r| r.enabled);
            match setting {
                Some(LintSetting::Off) => None,
                Some(LintSetting::On(level)) => {
                    d.level = level;
                    Some(d)
                }
                None => enabled.then_some(d),
            }
        })
        .collect()
}

/// A problem in the manifest's settings, with the exact columns of the
/// offending name or value (1-based, codepoint-counted, end-exclusive).
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub level: Level,
    pub message: String,
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    /// In [`LOCAL`], not in the manifest.
    pub local: bool,
}

impl std::fmt::Display for Issue {
    /// Its file, its line, what's wrong.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", if self.local { LOCAL } else { MANIFEST }, self.line, self.message)
    }
}

impl Project {
    /// The manifest's path.
    pub fn manifest(&self) -> PathBuf {
        self.root.join(MANIFEST)
    }

    /// Where the project's files are: the folders its `sources` look in,
    /// and its roots.
    pub fn scopes(&self) -> Vec<PathBuf> {
        let mut scopes: Vec<PathBuf> = Vec::new();
        for mask in self.sources.iter().chain(&self.root_masks) {
            if !scopes.contains(&mask.base) {
                scopes.push(mask.base.clone());
            }
        }
        // The strict program's files: the project's code wherever they are.
        for file in &self.strict_files {
            if !scopes.iter().any(|s| file.starts_with(s)) {
                scopes.push(file.clone());
            }
        }
        scopes
    }

    /// Is `path` one of the project's files: the manifest itself, or a
    /// file one of its `sources` masks matches (itself or a folder or
    /// map it's in), not
    /// inside a hidden (`.name`) folder below it, and not excluded.
    /// Doesn't check which project is nearest; see [`find_manifest`].
    pub fn contains(&self, path: &Path) -> bool {
        if path == self.manifest() || path == self.root.join(LOCAL) || self.strict_files.iter().any(|f| f == path) {
            return true;
        }
        // No hidden folder below the mask's base; `matches` has checked
        // the base itself, in any case.
        let visible = |base: &Path| {
            let parts: Vec<_> = path.components().skip(base.components().count()).collect();
            !parts.split_last().is_some_and(|(_, dirs)| dirs.iter().any(|c| is_hidden(c.as_os_str())))
        };
        let code = self.sources.iter().any(|m| m.matches(path) && visible(&m.base))
            && !self.exclude.iter().any(|m| m.matches(path));
        code || self.root_masks.iter().any(|m| m.matches(path) && visible(&m.base))
    }
}

/// Hidden folders (`.git`, `.idea`, `.vscode`, ...) are never part of a
/// project.
pub fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|n| n.starts_with('.') && n != "." && n != "..")
}

/// Resolves `.` and `..` lexically, so `root/./src` and `root/a/../src`
/// are the same path as `root/src`, the form the editor and a directory
/// walk produce.
pub fn normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The path a setting's value `text` names: against `root`, an absolute
/// path as written. `\` separates parts like `/` (Warcraft III paths are
/// often written the Windows way), and `.` / `..` resolve.
pub fn resolve(root: &Path, text: &str) -> PathBuf {
    let text = if cfg!(windows) { text.to_string() } else { text.replace('\\', "/") };
    normalize(&root.join(text))
}

/// Is `path` a project's settings: its manifest, or [`LOCAL`] beside it?
pub fn is_manifest(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == MANIFEST || n == LOCAL)
}

/// Is `path` a [`LOCAL`]?
pub fn is_local(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == LOCAL)
}

/// The text of the [`LOCAL`] of the project rooted at `root` as saved, empty
/// when there's none.
pub fn local_text(root: &Path) -> String {
    std::fs::read(root.join(LOCAL)).map(crate::document::decode).unwrap_or_default()
}

/// The file a setting of `section` is written in: [`LOCAL`] when it has the
/// section, else the manifest.
fn file_of(root: &Path, section: &str) -> PathBuf {
    let local = bni_rs::parse_text(&local_text(root));
    root.join(if local.section(section).is_some() { LOCAL } else { MANIFEST })
}

/// The settings in force as one text: `main` (the manifest's) with the
/// sections `local` ([`LOCAL`]'s) has taken out and `local` put after it.
/// `manifest-edit.js`'s `inForce` is the extension's.
pub fn in_force(main: &str, local: &str) -> String {
    let replaced = bni_rs::parse_text(local);
    let mut out = String::new();
    let mut skip = false;
    for line in main.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix('[') {
            skip = rest.split_once(']').is_some_and(|(name, _)| replaced.section(name).is_some());
        }
        if !skip || t.is_empty() || t.starts_with("//") {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(local);
    out
}

/// Reads the project rooted at `root`: its manifest's text `src`, and
/// [`LOCAL`] beside it as saved ([`load_with`]).
pub fn load(root: &Path, src: &str) -> (Project, Vec<Issue>) {
    load_with(root, src, &local_text(root))
}

/// Reads the manifest text `src` of the project rooted at `root`, and the
/// text `local` of its [`LOCAL`]: a section `local` has is the project's,
/// whole; the manifest's of that name (every `[build]`) aren't read. Never
/// fails: settings that can't be used are skipped and reported as issues,
/// and the rest still apply. BNI syntax errors and BNI lint aren't
/// repeated here; those come from `bni-rs` itself.
pub fn load_with(root: &Path, src: &str, local: &str) -> (Project, Vec<Issue>) {
    let (doc, local) = (bni_rs::parse_text(src), bni_rs::parse_text(local));
    let sections: Vec<(bool, &bni_rs::ast::Section)> = doc
        .sections
        .iter()
        .filter(|s| local.section(&s.name.text).is_none())
        .map(|s| (false, s))
        .chain(local.sections.iter().map(|s| (true, s)))
        .collect();
    let mut build_places: Vec<(usize, usize, usize)> = Vec::new();
    // The builds the tests name, where they do.
    let mut test_builds: Vec<(String, Name, bool)> = Vec::new();
    let mut project = Project {
        root: root.to_path_buf(),
        icons: Icons::new(root),
        ..Project::default()
    };
    let mut issues = Vec::new();
    // Where each language's `enable` was written, for a contradiction.
    let mut enables: Vec<(&str, Name, bool)> = Vec::new();
    let mut map_line: Option<usize> = None;

    for &(in_local, section) in &sections {
        let before = issues.len();
        let items = &section.items;
        match section.name.text.as_str() {
            "project" => {
                for item in items {
                    match key_of(item, &mut issues) {
                        Some("game") => read_game(root, item, &mut project, &mut issues),
                        Some(key @ ("sources" | "exclude")) => issues.push(at_name(
                            item.key.as_ref().expect("key_of returned a key"),
                            Level::Error,
                            format!("'{key}' is code's: it goes in [code] (the map's files are its [map] root= lines)"),
                        )),
                        Some(_) => unknown_key(item, "project", &mut issues),
                        None => {}
                    }
                }
            }
            "reforged" => {
                for item in items {
                    match key_of(item, &mut issues) {
                        Some(name @ ("hd" | "de")) => {
                            let key = item.key.as_ref().expect("key_of returned a key");
                            let value = match item.fields.as_slice() {
                                [field] if field.text().trim() == "1" => Some(true),
                                [field] if field.text().trim() == "0" => Some(false),
                                _ => None,
                            };
                            match (value, name) {
                                (Some(v), "hd") => project.hd = v,
                                (Some(v), _) => project.de = v,
                                (None, _) => issues.push(at_name(key, Level::Error, format!("'{name}' is 1 or 0"))),
                            }
                        }
                        Some("locale") => {
                            let key = item.key.as_ref().expect("key_of returned a key");
                            match item.fields.as_slice() {
                                [field] if field.text().trim().len() == 4 => project.locale = Some(field.text().trim().to_string()),
                                _ => issues.push(at_name(key, Level::Error, "'locale' is a locale's four letters: ruRU, enUS ...".into())),
                            }
                        }
                        Some(_) => unknown_key(item, "reforged", &mut issues),
                        None => {}
                    }
                }
            }
            "code" => {
                for item in items {
                    match key_of(item, &mut issues) {
                        Some("sources") => read_sources(root, item, &mut project, &mut issues),
                        Some("exclude") => read_exclude(root, item, &mut project, &mut issues),
                        Some(_) => unknown_key(item, "code", &mut issues),
                        None => {}
                    }
                }
            }
            "map" => {
                if let Some(first) = map_line {
                    issues.push(at_name(
                        &section.name,
                        Level::Warning,
                        format!("[map] is already at line {first}: a project is one map, so these roots are added to it"),
                    ));
                }
                map_line.get_or_insert(section.line);
                for item in items {
                    match key_of(item, &mut issues) {
                        Some("root") => read_root(root, item, &mut project, &mut issues),
                        Some(_) => unknown_key(item, "map", &mut issues),
                        None => {}
                    }
                }
            }
            "build" => read_build(section, &mut project, &mut issues, &mut build_places),
            language @ ("jass" | "vjass" | "zinc" | "cjass" | "lua" | "as") => {
                for item in items {
                    let Some(key) = key_of(item, &mut issues) else { continue };
                    let name = item.key.as_ref().expect("key_of returned a key");
                    if (language, key) == ("jass", "file") {
                        read_strict_file(root, item, &mut project, &mut issues);
                        continue;
                    }
                    if (language, key) == ("as", "natives") {
                        match item.fields.as_slice() {
                            [f] if !f.text().trim().is_empty() => project.as_natives.push(f.text().trim().trim_matches('"').to_string()),
                            _ => issues.push(at_name(name, Level::Error, "'natives' is a JASS file of the map (AS\\Native\\common.j)".into())),
                        }
                        continue;
                    }
                    let value = match item.fields.as_slice() {
                        [field] => field.text().trim().to_string(),
                        [] => {
                            issues.push(at_name(name, Level::Error, format!("'{key}' needs a value")));
                            continue;
                        }
                        _ => {
                            issues.push(at_name(name, Level::Error, format!("'{key}' takes a single value")));
                            continue;
                        }
                    };
                    if let Err(message) = project.settings.set(language, key, &value, parser_rs::settings::Scope::Project) {
                        let level = if parser_rs::settings::Settings::scope(language, key).is_none() { Level::Warning } else { Level::Error };
                        issues.push(at_name(name, level, message));
                    } else if key == "enable" {
                        enables.push((language, section.name.clone(), in_local));
                    }
                }
            }
            "lint" => {
                for item in items {
                    if let Some(rule) = key_of(item, &mut issues) {
                        read_lint(item, rule, &mut project, &mut issues);
                    }
                }
            }
            "fix" => {
                for item in items {
                    if let Some(name) = key_of(item, &mut issues) {
                        read_fix(item, name, &mut project, &mut issues);
                    }
                }
            }
            "external" => {
                for item in items {
                    let Some(tool) = key_of(item, &mut issues) else { continue };
                    let mut argv: Vec<String> = item.fields.iter().map(|f| f.text().trim().to_string()).collect();
                    if argv.first().is_none_or(|p| p.is_empty()) {
                        issues.push(at_name(item.key.as_ref().expect("a key"), Level::Error, format!("'{tool}' needs its program: {tool}=\"path/to/tool\" (and arguments, comma-separated)")));
                        continue;
                    }
                    if argv[0].contains(['/', '\\']) && Path::new(&argv[0]).is_relative() {
                        argv[0] = root.join(&argv[0]).to_string_lossy().into_owned();
                    }
                    if project.externals.iter().any(|(t, _)| t == tool) {
                        issues.push(at_name(item.key.as_ref().expect("a key"), Level::Warning, format!("'{tool}' is named already: the first is run")));
                        continue;
                    }
                    project.externals.push((tool.to_string(), argv));
                }
            }
            "test" => test_builds.extend(read_test(section, &mut project, &mut issues).map(|(b, key)| (b, key, in_local))),
            "icons" => {
                for item in items {
                    let Some(name) = key_of(item, &mut issues) else { continue };
                    let key = item.key.as_ref().expect("a key");
                    let one = match item.fields.as_slice() {
                        [f] => Some(f.text().trim().to_string()),
                        _ => None,
                    };
                    match (name, one) {
                        ("source", Some(v)) if !v.is_empty() => project.icons.source = resolve(root, &v),
                        ("set", Some(v)) if !v.is_empty() => project.icons.set = v,
                        ("quality", Some(v)) => match v.parse::<u8>() {
                            Ok(q @ 1..=100) => project.icons.quality = q,
                            _ => issues.push(at_name(key, Level::Error, "'quality' is a number from 1 to 100".into())),
                        },
                        ("source" | "set", _) => issues.push(at_name(key, Level::Error, format!("'{name}' takes one value"))),
                        _ => unknown_key(item, "icons", &mut issues),
                    }
                }
            }
            // Publishing to WarRaft (the extension's): the version
            // published last, the map's post on warraft.org.
            "publish" => {
                for item in items {
                    let Some(name) = key_of(item, &mut issues) else { continue };
                    let key = item.key.as_ref().expect("a key");
                    let value = match item.fields.as_slice() {
                        [f] => f.text().trim().trim_matches('"').to_string(),
                        _ => String::new(),
                    };
                    match name {
                        "version" => match semver::Version::parse(&value) {
                            Ok(_) if value.chars().count() <= 32 => {}
                            _ => issues.push(at_name(key, Level::Error, "'version' is a semantic version, up to 32 characters (1.2.0, 1.3.0-beta.1)".into())),
                        },
                        "post" => {
                            if !(value.len() == 24 && value.bytes().all(|b| b.is_ascii_hexdigit())) {
                                issues.push(at_name(key, Level::Error, "'post' is a post's id on warraft.org (24 hex digits)".into()));
                            }
                        }
                        _ => unknown_key(item, "publish", &mut issues),
                    }
                }
            }
            // An empty name is already a bni-rs lint warning.
            "" => {}
            other => issues.push(at_name(
                &section.name,
                Level::Warning,
                format!("unknown section [{other}] (expected [project], [reforged], [code], [map], [build], [jass], [vjass], [zinc], [cjass], [lua], [as], [lint], [fix], [external], [test], [icons] or [publish])"),
            )),
        }
        issues[before..].iter_mut().for_each(|i| i.local = in_local);
    }
    // The language sections together: what none says alone.
    for message in project.settings.conflicts() {
        let language = message.trim_start_matches('\'').split('.').next().unwrap_or("");
        if let Some((_, name, local)) = enables.iter().rev().find(|(l, ..)| *l == language) {
            issues.push(Issue { local: *local, ..at_name(name, Level::Error, message) });
        }
    }
    if project.settings.strict && project.strict_files.is_empty()
        && let Some((local, section)) = sections.iter().find(|(_, s)| s.name.text == "jass") {
            issues.push(Issue { local: *local, ..at_name(&section.name, Level::Error, "'strict=1' needs the program's files: 'file=' lines, in the order the game reads them".into()) });
        }
    // Where each build writes its map, once the roots and the code are known.
    let local_builds = local.section("build").is_some();
    for (b, (line, col, end_col)) in project.builds.iter().zip(&build_places) {
        if let Some(message) = project.out_problem(b) {
            issues.push(Issue { level: Level::Error, message, line: *line, col: *col, end_col: *end_col, local: local_builds });
        }
    }
    for (build, key, in_local) in &test_builds {
        if project.build_named(Some(build)).is_none() {
            issues.push(Issue { local: *in_local, ..at_name(key, Level::Error, format!("there's no [build] with name={build}")) });
        }
    }
    project.test = project.test_named(None).unwrap_or_default();
    // With UjAPI: its natives' common.j over the game's, unless the project
    // has an UjAPI of its own.
    if project.tests.iter().any(|t| t.ujapi)
        && !project.game.iter().any(|g| g.join(crate::game::UJAPI).is_file())
    {
        if let Some(own) = crate::test_map::ujapi_folder() {
            project.game.push(own);
        } else if crate::test_map::is_program()
            && let Some((local, item)) = sections.iter().rev().filter(|(_, s)| s.name.text == "test").find_map(|(l, s)| s.items.iter().find(|i| i.key.as_ref().is_some_and(|k| k.text == "ujapi") && i.fields.first().is_some_and(|f| f.text().trim() == "1")).map(|i| (*l, i)))
            && let Some(key) = &item.key
        {
            issues.push(Issue { local, ..at_name(key, Level::Warning, "'ujapi=1', and this program has no UjAPI with it: its natives aren't known (each an unknown name) and Test Map can't run. `wc3 install` of the extension's binary puts UjAPI beside it; WC3_UJAPI names a folder with it; or its folder as another [project] game=".into()) });
        }
    }
    (project, issues)
}

/// The item's key, or `None` (with an issue) for a keyless `=value` line.
fn key_of<'a>(item: &'a Item, issues: &mut Vec<Issue>) -> Option<&'a str> {
    match &item.key {
        Some(key) => Some(key.text.as_str()),
        None => {
            issues.push(Issue {
                level: Level::Warning,
                message: "setting without a name".into(),
                line: item.line,
                col: item.eq.start_col,
                end_col: item.eq.end_col,
                local: false,
            });
            None
        }
    }
}

fn unknown_key(item: &Item, section: &str, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    let expected = match section {
        "project" => "game",
        "reforged" => "hd', 'de' or 'locale",
        "code" => "sources' or 'exclude",
        "map" => "root",
        "build" => "name', 'out', 'script', 'vm', 'uglify', 'inline', 'dead_code', 'string_hash', 'array_size', 'press_key', 'keep' or 'compatible",
        "test" => "name', 'build', 'game', 'window', 'window_size', 'window_pos', 'ujapi', 'command', 'map', 'speed', 'fog', 'victory' or 'player1' to 'player24",
        "icons" => "source', 'set' or 'quality",
        "publish" => "version' or 'post",
        _ => "?",
    };
    issues.push(at_name(
        key,
        Level::Warning,
        format!("unknown setting '{}' in [{section}] (expected '{expected}')", key.text),
    ));
}

/// `<rule>=off|info|warning|error`, or `<group>=...` for every rule of a
/// group. Set twice: the last one wins, as lint settings are often
/// appended to override earlier ones.
fn read_lint(item: &Item, rule: &str, project: &mut Project, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    let is_group = parser_rs::find_group(rule).is_some();
    if !is_group && parser_rs::find_rule(rule).is_none() {
        issues.push(at_name(
            key,
            Level::Warning,
            format!("unknown lint rule or group '{rule}' (they are listed in wc3-rs's docs/lint.md)"),
        ));
        return;
    }
    let [field] = item.fields.as_slice() else {
        issues.push(at_name(key, Level::Error, format!("'{rule}' needs one value: off, info, warning or error")));
        return;
    };
    let value = field.text();
    match LintSetting::from_name(value.trim()) {
        Some(setting) => {
            let map = if is_group { &mut project.lint_groups } else { &mut project.lint };
            map.insert(rule.to_string(), setting);
        }
        None => issues.push(at_field(
            field,
            Level::Error,
            format!("unknown lint setting '{value}' (expected off, info, warning or error)"),
        )),
    }
}

/// `[fix] <fix>=1|0`: a fix on or off.
fn read_fix(item: &Item, name: &str, project: &mut Project, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    if jass_rs::fix::kind(name).is_none() {
        issues.push(at_name(key, Level::Warning, format!("unknown fix '{name}' (they are listed in wc3-rs's docs/lint.md)")));
        return;
    }
    match item.fields.as_slice() {
        [field] if field.text().trim() == "1" => {
            project.fixes_off.remove(name);
        }
        [field] if field.text().trim() == "0" => {
            project.fixes_off.insert(name.to_string());
        }
        _ => issues.push(at_name(key, Level::Error, format!("'{name}' is 1 or 0"))),
    }
}

/// `[jass] file=<path>`: one file of the strict program, absolute or
/// relative to the project root, in the order written. One that doesn't
/// exist is a warning: the setting is kept.
fn read_strict_file(root: &Path, item: &Item, project: &mut Project, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    let [field] = item.fields.as_slice() else {
        issues.push(at_name(key, Level::Error, "'file' takes one path (another 'file=' line for another file)".into()));
        return;
    };
    let text = field.text();
    let text = text.trim();
    if text.is_empty() {
        issues.push(at_field(field, Level::Error, "'file' needs a path".into()));
        return;
    }
    let path = resolve(root, text);
    if !path.is_file() {
        issues.push(at_field(field, Level::Warning, format!("file '{text}' does not exist")));
    }
    project.strict_files.push(path);
}

/// `game=<folder>`: one path, absolute or relative to the project root;
/// each `game=` line adds a folder on top of the earlier ones. A folder
/// that doesn't exist is only a warning: the setting is kept, so a
/// manifest shared between machines still loads.
fn read_game(root: &Path, item: &Item, project: &mut Project, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    let [field] = item.fields.as_slice() else {
        let message = if item.fields.is_empty() {
            "'game' needs a value: the Warcraft III folder"
        } else {
            "'game' takes a single path (quote a path that contains a comma; add another 'game=' line for another folder)"
        };
        issues.push(at_name(key, Level::Error, message.into()));
        return;
    };
    let text = field.text();
    let text = text.trim();
    if text.is_empty() {
        issues.push(at_field(field, Level::Error, "'game' needs a value: the Warcraft III folder".into()));
        return;
    }
    let path = resolve(root, text);
    if !path.exists() {
        issues.push(at_field(field, Level::Warning, format!("game folder '{text}' does not exist")));
    } else if !path.is_dir() {
        issues.push(at_field(field, Level::Warning, format!("game path '{text}' is not a folder")));
    }
    project.game.push(path);
}

/// `new` written as a root right under the root `after` (its `root=`
/// line in `[map]`), as `wc3.bni` writes a path: relative to the project,
/// quoted as a JASS string when it needs it. An error when `after` isn't
/// one of its roots.
pub fn add_root_after(project: &Project, after: &Path, new: &Path) -> Result<(), String> {
    let after = normalize(after);
    let manifest = file_of(&project.root, "map");
    let text = std::fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut section = String::new();
    let at = lines.iter().position(|l| {
        let t = l.trim();
        if t.starts_with('[') {
            section = t.trim_matches(|c| c == '[' || c == ']').trim().to_string();
        }
        section == "map" && t.strip_prefix("root").map(str::trim_start).and_then(|r| r.strip_prefix('=')).is_some_and(|v| normalize(&resolve(&project.root, &unquote(v.trim()))) == after)
    });
    let Some(at) = at else { return Err(format!("{} isn't one of the project's roots ([map] root= in {})", after.display(), manifest.display())) };
    let rel = new.strip_prefix(&project.root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| new.to_string_lossy().into_owned());
    let value = if rel.chars().all(|c| c.is_alphanumeric() || "_./:-".contains(c)) { rel } else { format!("\"{}\"", rel.replace('\\', "\\\\").replace('"', "\\\"")) };
    lines.insert(at + 1, format!("root={value}"));
    std::fs::write(&manifest, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", manifest.display()))
}

/// A value as written, its JASS string's quotes and escapes undone.
fn unquote(v: &str) -> String {
    match v.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        Some(inner) => {
            let mut out = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                out.push(if c == '\\' { chars.next().unwrap_or('\\') } else { c });
            }
            out
        }
        None => v.to_string(),
    }
}

/// The project's listfile for its map `map`: its root `(listfile)` (a file
/// root of that name: the layers merge what every `(listfile)` names),
/// else `(listfile)` beside `wc3.bni`, made, its root written right under
/// the map's.
pub fn listfile_root(project: &Project, map: &Path) -> Result<PathBuf, String> {
    if let Some(r) = project.roots.iter().find(|r| r.is_file() && r.file_name().is_some_and(|n| n.eq_ignore_ascii_case("(listfile)"))) {
        return Ok(r.clone());
    }
    let file = project.root.join("(listfile)");
    add_root_after(project, map, &file)?;
    if !file.exists() {
        std::fs::write(&file, "").map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(file)
}

/// `root=<folder, map or file>`: one path, absolute or relative to the project
/// root; each `root=` line goes on top of the earlier ones. Everything
/// in it is the project's. One that doesn't exist is only a warning, like
/// a game folder.
fn read_root(root: &Path, item: &Item, project: &mut Project, issues: &mut Vec<Issue>) {
    let key = item.key.as_ref().expect("key_of returned a key");
    let [field] = item.fields.as_slice() else {
        let message = if item.fields.is_empty() {
            "'root' needs a value: a folder or a map (.w3x, .w3m)"
        } else {
            "'root' takes a single path (quote a path that contains a comma; add another 'root=' line for another root)"
        };
        issues.push(at_name(key, Level::Error, message.into()));
        return;
    };
    let text = field.text();
    let text = text.trim();
    if text.is_empty() {
        issues.push(at_field(field, Level::Error, "'root' needs a value: a folder or a map (.w3x, .w3m)".into()));
        return;
    }
    let path = resolve(root, text);
    // Roots go from the top down, and none may hold another: a file would
    // be in two maps' layers at once, a `war3map.j` both a map's script
    // and a file of the map above. One that meets a root above is left out.
    if let Some(above) = project.roots.iter().find(|r| overlap(r, &path)) {
        let message = if normalize(above) == normalize(&path) {
            format!("root '{text}' is already a root above; it's left out")
        } else if inside(&path, above) {
            format!("root '{text}' is inside the root {} above: roots can't hold one another; it's left out", above.display())
        } else {
            format!("root '{text}' holds the root {} above: roots can't hold one another; it's left out", above.display())
        };
        issues.push(at_field(field, Level::Error, message));
        return;
    }
    if !path.exists() {
        issues.push(at_field(field, Level::Warning, format!("root '{text}' does not exist")));
    }
    // A file that isn't a map is a layer of itself, under its name (a
    // `(listfile)`: the maps' files it names, merged with theirs).
    project.root_masks.push(Glob::new(root, text));
    project.roots.push(path);
}

/// Is `path` `dir` or inside it (compared as the file system on Windows
/// and macOS does: case aside)?
fn inside(path: &Path, dir: &Path) -> bool {
    let low = |p: &Path| normalize(p).to_string_lossy().to_lowercase().replace('\\', "/");
    let (p, d) = (low(path), low(dir));
    p == d || p.strip_prefix(&d).is_some_and(|rest| rest.starts_with('/') || d.ends_with('/'))
}

/// Do two roots meet: one of them inside the other, or both the same?
fn overlap(a: &Path, b: &Path) -> bool {
    inside(a, b) || inside(b, a)
}

/// The scripts a build makes, by their names in a map: what a map's own
/// one there is, an earlier build's.
pub const MAP_SCRIPTS: [&str; 2] = ["war3map.j", "scripts\\war3map.j"];

impl Project {
    /// The name `path` has in a map, lowercase, `\`-separated: inside a
    /// map archive (any: a root of the project's or not), else inside one
    /// of the project's folder roots.
    pub fn map_name(project: Option<&Project>, path: &Path) -> Option<String> {
        if let Some((_, name)) = crate::map::split(path) {
            return Some(name.to_ascii_lowercase());
        }
        let project = project?;
        project.roots.iter().filter(|r| r.is_dir()).find_map(|r| {
            let rest = path.strip_prefix(r).ok()?;
            let parts: Vec<String> = rest.iter().filter_map(|p| p.to_str()).map(str::to_ascii_lowercase).collect();
            (!parts.is_empty()).then(|| parts.join("\\"))
        })
    }

    /// Is `path` a script a build made, which the next build makes anew:
    /// a map's `war3map.j` or `Scripts\war3map.j` (World Editor's,
    /// JassHelper's, a build's of ours: the triggers and the custom script
    /// are in it already), or what a build of the project wrote
    /// ([`Project::is_built`]).
    pub fn is_generated(project: Option<&Project>, path: &Path) -> bool {
        Project::map_name(project, path).is_some_and(|n| MAP_SCRIPTS.contains(&n.as_str()))
            || project.is_some_and(|p| p.is_built(path))
    }

    /// Is `path` code the game runs as it is, read as strict JASS whatever
    /// its settings say (the game knows no header, a comment to it):
    /// a generated script ([`Project::is_generated`]), or a map's AI script
    /// (`.ai`) or preload file (`.pld`).
    pub fn is_compiled(project: Option<&Project>, path: &Path) -> bool {
        Project::is_generated(project, path)
            || Project::map_name(project, path).is_some_and(|n| n.ends_with(".ai") || n.ends_with(".pld"))
    }
}

/// `[build]`: one build scenario, named by `name=`, unique.
fn read_build(section: &bni_rs::ast::Section, project: &mut Project, issues: &mut Vec<Issue>, places: &mut Vec<(usize, usize, usize)>) {
    let mut name: Option<String> = None;
    let mut build = Build::default();
    // Where a problem of the build is shown: its `out=`, else its header.
    let mut place = (section.name.span.start_line, section.name.span.start_col, section.name.span.end_col);
    for item in &section.items {
        match key_of(item, issues) {
            Some("out") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] if !field.text().trim().is_empty() => {
                        if build.out.is_some() {
                            issues.push(at_name(key, Level::Warning, "'out' set twice; the last one is used".into()));
                        }
                        build.out = Some(resolve(&project.root, field.text().trim()));
                        let at = at_field(field, Level::Error, String::new());
                        place = (at.line, at.col, at.end_col);
                    }
                    _ => issues.push(at_name(key, Level::Error, "'out' needs a single path".into())),
                }
            }
            Some("script") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] => match wc3_build::jass::Script::from_name(field.text().trim()) {
                        Some(s) => build.script = s,
                        None => issues.push(at_field(field, Level::Error, "'script' is j, lua, as or jvm".into())),
                    },
                    _ => issues.push(at_name(key, Level::Error, "'script' is j, lua, as or jvm".into())),
                }
            }
            Some("keep") => {
                for field in &item.fields {
                    let name = field.text().trim().to_string();
                    if crate::build::is_generated_name(&name) {
                        build.keep.push(name);
                    } else {
                        issues.push(at_field(field, Level::Error, format!("'keep' is of what a build makes itself: {}; every other file of the roots is kept as it is", crate::build::GENERATED_NAMES.join(", "))));
                    }
                }
            }
            Some("vm") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] if field.text().trim() == "1" => build.vm = Some(true),
                    [field] if field.text().trim() == "0" => build.vm = Some(false),
                    _ => issues.push(at_name(key, Level::Error, "'vm' is 1 or 0".into())),
                }
            }
            Some("array_size") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] => match field.text().trim().parse::<i64>() {
                        Ok(n) if n >= 2 => build.array_size = Some(n),
                        _ => issues.push(at_field(field, Level::Error, "'array_size' is a whole number, from 2 (the game's: 8192)".into())),
                    },
                    _ => issues.push(at_name(key, Level::Error, "'array_size' is a whole number, from 2 (the game's: 8192)".into())),
                }
            }
            Some("press_key") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] if field.text().trim() == "1" => build.press_key = Some(true),
                    [field] if field.text().trim() == "0" => build.press_key = Some(false),
                    _ => issues.push(at_name(key, Level::Error, "'press_key' is 1 or 0".into())),
                }
            }
            Some("uglify") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                match item.fields.as_slice() {
                    [field] if field.text().trim() == "1" => build.uglify = true,
                    [field] if field.text().trim() == "0" => build.uglify = false,
                    _ => issues.push(at_name(key, Level::Error, "'uglify' is 1 or 0".into())),
                }
            }
            Some(flag @ ("inline" | "dead_code" | "string_hash" | "compatible")) => {
                let key = item.key.as_ref().expect("key_of returned a key");
                let on = match item.fields.as_slice() {
                    [field] if field.text().trim() == "1" => true,
                    [field] if field.text().trim() == "0" => false,
                    _ => {
                        issues.push(at_name(key, Level::Error, format!("'{flag}' is 1 or 0")));
                        continue;
                    }
                };
                match flag {
                    "inline" => build.inline = on,
                    "dead_code" => build.dead_code = on,
                    "compatible" => build.compatible = on,
                    _ => build.string_hash = on,
                }
            }
            Some("optimize") => issues.push(at_name(
                item.key.as_ref().expect("key_of returned a key"),
                Level::Warning,
                "'optimize' is each by its name now: inline=1, dead_code=1 (and string_hash=1)".into(),
            )),
            Some("name") => {
                let key = item.key.as_ref().expect("key_of returned a key");
                if name.is_some() {
                    issues.push(at_name(key, Level::Error, "a build has one 'name'".into()));
                    continue;
                }
                let [field] = item.fields.as_slice() else {
                    issues.push(at_name(key, Level::Error, "'name' needs a single value".into()));
                    continue;
                };
                let text = field.text().trim().to_string();
                if text.is_empty() {
                    issues.push(at_field(field, Level::Error, "'name' needs a value".into()));
                } else if project.builds.iter().any(|b| b.name == text) {
                    issues.push(at_field(field, Level::Error, format!("there's already a build named '{text}'")));
                    name = Some(text);
                } else {
                    name = Some(text);
                }
            }
            Some(_) => unknown_key(item, "build", issues),
            None => {}
        }
    }
    match name {
        Some(n) if !project.builds.iter().any(|b| b.name == n) => {
            project.builds.push(Build { name: n, ..build });
            places.push(place);
        }
        Some(_) => {}
        // No name: the default build, one at most.
        None if project.builds.iter().any(|b| b.name.is_empty()) => {
            issues.push(at_name(&section.name, Level::Error, "there's a default build already (a [build] without a 'name'): name this one".into()))
        }
        None => {
            project.builds.push(build);
            places.push(place);
        }
    }
}

/// `[test]`: one way Test Map runs the game, named by `name=`, unique. The
/// build it names, with the setting that does.
fn read_test(section: &bni_rs::ast::Section, project: &mut Project, issues: &mut Vec<Issue>) -> Option<(String, Name)> {
    let mut test = Test::default();
    let mut name: Option<String> = None;
    let mut build_key: Option<&Name> = None;
    let two = |item: &Item| match item.fields.as_slice() {
        [a, b] => a.text().trim().parse::<i32>().ok().zip(b.text().trim().parse::<i32>().ok()),
        _ => None,
    };
    for item in &section.items {
        let Some(setting) = key_of(item, issues) else { continue };
        let key = item.key.as_ref().expect("a key");
        let one = || match item.fields.as_slice() {
            [f] => Some(f.text().trim().to_string()),
            _ => None,
        };
        match setting {
            "name" => match one().map(|n| n.trim_matches('"').to_string()).filter(|n| !n.is_empty()) {
                Some(_) if name.is_some() => issues.push(at_name(key, Level::Error, "a test has one 'name'".into())),
                Some(n) => {
                    if project.tests.iter().any(|t| t.name == n) {
                        issues.push(at_name(key, Level::Error, format!("there's already a test named '{n}'")));
                    }
                    name = Some(n);
                }
                None => issues.push(at_name(key, Level::Error, "'name' needs a single value".into())),
            },
            "build" => {
                test.build = one().map(|b| b.trim_matches('"').to_string());
                build_key = Some(key);
            }
            "window_size" => match two(item).filter(|s| (320..=16384).contains(&s.0) && (240..=16384).contains(&s.1)) {
                Some((w, h)) => test.window_size = Some((w as u32, h as u32)),
                None => issues.push(at_name(key, Level::Error, "'window_size' is the width and the height, from 320,240: window_size=800,600".into())),
            },
            "window_pos" => match two(item) {
                Some(at) => test.window_pos = Some(at),
                None => issues.push(at_name(key, Level::Error, "'window_pos' is the place of the window's top left corner: window_pos=10,20".into())),
            },
            "game" => test.game = one().map(|g| project.root.join(g.trim_matches('"'))),
            "window" => match one().as_deref() {
                Some("1") => test.window = Some(true),
                Some("0") => test.window = Some(false),
                _ => issues.push(at_name(key, Level::Error, "'window' is 1 or 0".into())),
            },
            "ujapi" => match one().as_deref() {
                Some(v @ ("1" | "0")) => test.ujapi = v == "1",
                _ => issues.push(at_name(key, Level::Error, "'ujapi' is 1 or 0".into())),
            },
            "command" => {
                let argv: Vec<String> = item.fields.iter().map(|f| f.text().trim().trim_matches('"').to_string()).collect();
                if argv.first().is_none_or(|p| p.is_empty()) {
                    issues.push(at_name(key, Level::Error, "'command' needs its program: command=\"program\",\"{exe}\",\"-loadfile\",\"{map}\"".into()));
                } else {
                    test.command = argv;
                }
            }
            "map" => test.map = one().map(|m| m.trim_matches('"').to_string()).filter(|m| !m.is_empty()),
            "speed" => match one().and_then(|v| v.parse::<u32>().ok()) {
                Some(n) if n <= 64 => test.speed = Some(n),
                _ => issues.push(at_name(key, Level::Error, "'speed' is a number: 1 100%, 4 400% (0 paused)".into())),
            },
            flag @ ("fog" | "victory") => match one().as_deref() {
                Some(v @ ("1" | "0")) => {
                    let on = Some(v == "1");
                    if flag == "fog" { test.fog = on } else { test.victory = on }
                }
                _ => issues.push(at_name(key, Level::Error, format!("'{flag}' is 1 or 0"))),
            },
            other if other.starts_with("player") && other[6..].parse::<u32>().is_ok() => {
                let number: u32 = other[6..].parse().unwrap();
                let fields: Vec<String> = item.fields.iter().map(|f| f.text().trim().to_string()).collect();
                let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
                match crate::wgc::parse_player(number, &fields) {
                    Ok(p) if test.players.iter().any(|q| q.slot == p.slot) => issues.push(at_name(key, Level::Warning, format!("'{other}' is given already: the first is used"))),
                    Ok(p) => {
                        test.players.push(p);
                        test.players.sort_by_key(|p| p.slot);
                    }
                    Err(e) => issues.push(at_name(key, Level::Error, format!("'{other}': {e}"))),
                }
            }
            _ => unknown_key(item, "test", issues),
        }
    }
    test.name = name.unwrap_or_default();
    // (A name taken is said at its key.)
    if project.tests.iter().any(|t| t.name == test.name) {
        if test.name.is_empty() {
            issues.push(at_name(&section.name, Level::Error, "there's a default test already (a [test] without a 'name'): name this one".into()));
        }
        return None;
    }
    let build = test.build.clone().zip(build_key.cloned());
    project.tests.push(test);
    build
}

fn read_sources(root: &Path, item: &Item, project: &mut Project, issues: &mut Vec<Issue>) {
    for field in &item.fields {
        let text = field.text();
        let text = text.trim();
        if text.is_empty() {
            issues.push(at_field(field, Level::Warning, "empty source path".into()));
            continue;
        }
        if glob::is_mask(text) {
            let mask = Glob::new(root, text);
            if !matches_anything(&mask) {
                issues.push(at_field(field, Level::Warning, format!("source mask '{text}' matches nothing")));
            }
            project.sources.push(mask);
            continue;
        }
        let mask = Glob::new(root, text);
        if !mask.base.exists() {
            issues.push(at_field(
                field,
                Level::Warning,
                format!("source path '{text}' does not exist"),
            ));
        }
        project.sources.push(mask);
    }
}

/// Does anything under the mask's base folder match it?
fn matches_anything(mask: &Glob) -> bool {
    fn walk(dir: &Path, mask: &Glob) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        entries.flatten().any(|e| {
            let path = e.path();
            mask.matches(&path)
                || (e.file_type().is_ok_and(|t| t.is_dir()) && !is_hidden(&e.file_name()) && walk(&path, mask))
        })
    }
    walk(&mask.base, mask)
}

/// `exclude=<mask>,...`: what isn't part of the project. A mask that
/// matches nothing isn't reported: there may be nothing to exclude yet.
fn read_exclude(root: &Path, item: &Item, project: &mut Project, issues: &mut Vec<Issue>) {
    if item.fields.is_empty() {
        let key = item.key.as_ref().expect("key_of returned a key");
        issues.push(at_name(key, Level::Warning, "empty exclude mask".into()));
    }
    for field in &item.fields {
        let text = field.text();
        let text = text.trim();
        if text.is_empty() {
            issues.push(at_field(field, Level::Warning, "empty exclude mask".into()));
            continue;
        }
        project.exclude.push(Glob::new(root, text));
    }
}

fn at_name(name: &Name, level: Level, message: String) -> Issue {
    Issue {
        level,
        message,
        line: name.span.start_line,
        col: name.span.start_col,
        end_col: name.span.end_col,
        local: false,
    }
}

fn at_field(field: &Field, level: Level, message: String) -> Issue {
    // An empty field is zero-width; widen it so the editor shows it.
    let end_col = field.span.end_col.max(field.span.start_col + 1);
    Issue {
        level,
        message,
        line: field.span.start_line,
        col: field.span.start_col,
        end_col,
        local: false,
    }
}

/// The manifest of the project `file` belongs to: the nearest `wc3.bni`
/// in the file's folder or any folder above it.
pub fn find_manifest(file: &Path) -> Option<PathBuf> {
    file.parent()?
        .ancestors()
        .map(|dir| dir.join(MANIFEST))
        .find(|manifest| manifest.is_file())
}

/// What identifies one saved version of a manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

/// Loaded projects, keyed by manifest path. A manifest is read again
/// (and the [`LOCAL`] beside it) only when its modification time or size changes, so a lookup per
/// request costs a few `stat` calls. Settings come from the manifest as
/// saved on disk, not from unsaved edits in the editor.
#[derive(Default)]
pub struct Projects {
    cache: HashMap<PathBuf, ([Option<Stamp>; 2], Arc<Project>)>,
}

impl Projects {
    /// The project `file` belongs to, or `None` when there's no
    /// `wc3.bni` above it (or it can't be read).
    pub fn for_file(&mut self, file: &Path) -> Option<Arc<Project>> {
        let manifest = find_manifest(file)?;
        let stamp = [manifest.clone(), manifest.with_file_name(LOCAL)]
            .map(|p| std::fs::metadata(p).ok().map(|meta| Stamp { modified: meta.modified().ok(), len: meta.len() }));
        if let Some((cached, project)) = self.cache.get(&manifest)
            && *cached == stamp
        {
            return Some(project.clone());
        }
        let src = std::fs::read_to_string(&manifest).ok()?;
        let root = manifest.parent()?.to_path_buf();
        let project = Arc::new(load(&root, &src).0);
        self.cache.insert(manifest, (stamp, project.clone()));
        Some(project)
    }
}

#[cfg(test)]
#[path = "project.test.rs"]
pub(crate) mod tests;
