//! The game's files, from the folders a project's `game=` lines name
//! (`Project::game`). A game file is named the way the game names it,
//! `Scripts\common.j`; `/` works too, and case doesn't matter.
//!
//! Each folder is searched the way Warcraft III searches its own: the
//! archives in the order the game opens them, each over the ones before,
//! then the folder itself over all of them:
//!
//! 1. `War3.mpq`
//! 2. `War3x.mpq`
//! 3. `War3xLocal.mpq`
//! 4. the map's tileset's archive: `C.mpq` (its letter's) of the highest
//!    archive above that has one, opened where it lies (Game.dll opens
//!    `%c.mpq` at priority 6, War3.mpq at 2, War3x.mpq at 3, War3Patch.mpq
//!    at 8): the tileset's water, cliffs, splats
//! 5. `War3Patch.mpq`
//! 6. `UjAPI.mpq` (UjAPI's folder, `UjAPIFiles`, as one of `game=`)
//! 7. the folder (`<folder>/Scripts/common.j`)
//!
//! A Reforged install (a CASC storage: `.build.info`, `Data`) is a game
//! folder too: its storage one layer, its mods inside it as the game
//! reads them (HD and the locale over the game's files: `crate::casc`).
//!
//! A later `game=` folder sits over an earlier one, archives and files
//! alike, so a folder with only `Scripts/common.j` in it replaces just
//! that file of the game below it. Archives a folder doesn't have are
//! skipped; names match whatever their case on disk (`war3.mpq`).
//!
//! Over all of them go the map's roots (`[map] root=`, [`Lookup`]): each
//! a folder or a map, each over the ones before, the way the game loads a
//! map's files over its own. Every file the server looks up for a project
//! (`UI\WorldEditStrings.txt`, `TerrainArt\Weather.slk`, the metadata
//! tables) goes through the same layers, and the last one that has it
//! wins: any of them can replace (shadow) any file below it.
//!
//! A few BNI files are read **with patches** ([`Game::read_patched`]):
//! `UI\TriggerData.patch.txt` beside `UI\TriggerData.txt` in any layer
//! changes it by meaning (replaces its keys, adds keys and sections:
//! `bni_rs::patch`) instead of replacing it whole. Which files: the ones
//! whose reader asks for it (the editor's data and strings,
//! `names::PATCHED`); everything else (tables, binaries, scripts) is read
//! as it is.

use std::path::{Path, PathBuf};


/// The game's scripts the project's files build on: their declarations
/// (natives, `Blizzard.j`'s functions and globals, `common.ai`'s AI API)
/// are visible to the project's files, each to the scripts the game runs
/// it with (see [`Script::sees`]).
pub const SCRIPTS: [&str; 3] = ["Scripts\\common.j", "Scripts\\Blizzard.j", "Scripts\\common.ai"];

/// Which of the game's scripts a file is, or which ones a file is run
/// with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    /// `common.j`: the natives, under every script.
    Common,
    /// `Blizzard.j`: map scripts run with it (and `common.j`).
    Blizzard,
    /// `common.ai`: AI scripts (`.ai`) run with it (and `common.j`), not
    /// with `Blizzard.j`.
    Ai,
}

impl Script {
    /// The game script `path` is, by its file name.
    pub fn of(path: &Path) -> Option<Script> {
        // By the path's end first (no copy): most files aren't one.
        let bytes = path.as_os_str().as_encoded_bytes();
        let ends = |name: &str| bytes.len() >= name.len() && bytes[bytes.len() - name.len()..].eq_ignore_ascii_case(name.as_bytes());
        let script = if ends("common.j") {
            Script::Common
        } else if ends("blizzard.j") {
            Script::Blizzard
        } else if ends("common.ai") {
            Script::Ai
        } else {
            return None;
        };
        // The whole name, not an end of it (`mycommon.j`).
        let name = path.file_name()?.to_str()?;
        let whole = match script {
            Script::Common => "common.j",
            Script::Blizzard => "blizzard.j",
            Script::Ai => "common.ai",
        };
        name.eq_ignore_ascii_case(whole).then_some(script)
    }

    /// The scripts a project file is run with: an AI script (`.ai`) with
    /// `common.ai`, anything else with `Blizzard.j`.
    pub fn for_file(path: &Path) -> Script {
        let ai = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ai"));
        if ai { Script::Ai } else { Script::Blizzard }
    }

    /// Does code run with `self` see the game script `other`? `common.j`
    /// is under everything; `Blizzard.j` and `common.ai` don't see each
    /// other. As a viewer, `Common` (`common.j` itself) sees all three.
    pub fn sees(self, other: Script) -> bool {
        self == Script::Common || other == Script::Common || self == other
    }
}

/// The game's files the project model holds ([`Workspace`]'s game files):
/// its scripts ([`SCRIPTS`]) and its frame definitions ([`FRAME_FILES`]),
/// looked up through `lookup` like any other file (the game folders, then
/// the map's roots; the last that has one wins), each at the path it's
/// found at: on disk, or inside an archive
/// (`War3Patch.mpq/Scripts/Blizzard.j`, see `map`). Text is read as
/// UTF-8, invalid bytes replaced.
///
/// The game loads `common.j` and `Blizzard.j` under every map script,
/// `common.j` and `common.ai` under every AI script. Nothing about them
/// needs a lookup of its own: a map script that wants a `common.ai`
/// function declares it as a `native` in its own code, and a root that
/// replaces one of them replaces it as it would any file. What such a
/// replacement breaks is for the build to find.
///
/// [`Workspace`]: crate::workspace::Workspace
pub fn scripts(lookup: &Lookup) -> Vec<(PathBuf, crate::document::Document)> {
    use crate::document::{Document, Language};
    let (game, errors) = lookup.open();
    for e in errors {
        eprintln!("wc3-server: {e}");
    }
    let read = |name: &str, language: Language| {
        let (bytes, source) = game.read(name)?;
        let path = match source {
            Source::Archive(archive) => crate::map::inner_path(&archive, &game.name_of(name)),
            Source::File(path) => path,
            Source::Storage(folder, inner) => folder.join(inner),
        };
        let text = crate::document::decode(bytes);
        Some((path.clone(), Document::new(language, 0, text, Some(path))))
    };
    let mut out: Vec<(PathBuf, Document)> = SCRIPTS.iter().filter_map(|name| read(name, Language::Jass)).collect();
    // jvm's declarations, beside common.j (those it hasn't).
    if let Some(root) = &lookup.jvm {
        let common = out.iter().find(|(p, _)| Script::of(p) == Some(Script::Common)).map(|(_, d)| d.text.as_str());
        let text = crate::jvm::script(common);
        if let Some(path) = crate::jvm::write(root, &text) {
            out.push((path.clone(), Document::new(Language::Jass, 0, text, Some(path))));
        }
    }
    // The list itself too (a `.toc`), the files it names after it.
    let all = game.names();
    out.extend(frame_names(
        |name| {
            let language = if name.eq_ignore_ascii_case(FRAME_FILES) { Language::Toc } else { Language::Fdf };
            read(name, language).map(|(p, d)| (d.text.clone(), (p, d)))
        },
        &all,
    ));
    out
}

/// The list of the game's frame definitions: each line a file.
pub const FRAME_FILES: &str = "UI\\FrameDef\\FrameDef.toc";

/// The game's frame definitions, as the game loads them: the list
/// [`FRAME_FILES`] itself first, the files it lists, and every `.fdf` path their strings name
/// (`IncludeFile "UI\\FrameDef\\UI\\EscMenuTemplates.fdf"`), once each, in
/// the order they're found; then the other `.fdf` files under
/// `UI\FrameDef\` of `all` (every file the game's layers have): a map's
/// own frame file may include one the list doesn't (Reforged's
/// `InfoPanelTemplates.fdf`). `read` gives a file's text and what's kept
/// of it.
pub fn frame_names<T>(read: impl Fn(&str) -> Option<(String, T)>, all: &[String]) -> Vec<T> {
    let Some((toc, list)) = read(FRAME_FILES) else { return Vec::new() };
    let mut queue: std::collections::VecDeque<String> = fdf_rs::toc::parse(&toc).files.into_iter().map(|f| f.text).collect();
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![list];
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name.to_ascii_lowercase().replace('/', "\\")) {
            continue;
        }
        let Some((text, kept)) = read(&name) else { continue };
        let doc = fdf_rs::parse(&text);
        queue.extend(fdf_rs::paths(&doc).into_iter().map(|p| p.text).filter(|p| p.to_ascii_lowercase().ends_with(".fdf")));
        out.push(kept);
    }
    for name in all.iter().filter(|n| {
        let l = n.to_ascii_lowercase().replace('/', "\\");
        l.starts_with("ui\\framedef\\") && l.ends_with(".fdf") && !seen.contains(&l)
    }) {
        if let Some((_, kept)) = read(name) {
            out.push(kept);
        }
    }
    out
}

/// Does a change to `path` change what the game folder `folder` gives:
/// is it one of its archives ([`ARCHIVES`], directly in it), one of the
/// game's scripts ([`SCRIPTS`]) in it or a frame file (`UI\\FrameDef\\`'s
/// `.fdf` and `.toc`), in any case?
pub fn affects(folder: &Path, path: &Path) -> bool {
    let lower = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    let (folder, path) = (lower(folder), lower(path));
    let Some(rel) = path.strip_prefix(&folder).and_then(|r| r.strip_prefix('/')) else {
        return false;
    };
    ARCHIVES.iter().any(|a| rel == a.to_lowercase())
        || SCRIPTS.iter().any(|s| rel == s.replace('\\', "/").to_lowercase())
        || (rel.starts_with("ui/framedef/") && (rel.ends_with(".fdf") || rel.ends_with(".toc")))
}

/// Is `path` named like one of the game's archives?
pub fn is_archive_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| ARCHIVES.iter().any(|a| n.eq_ignore_ascii_case(a)))
}

/// Where a project looks its files up: its game folders, then its map's
/// roots, lowest first (see the module docs).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Lookup {
    pub game: Vec<PathBuf>,
    pub roots: Vec<PathBuf>,
    /// A Reforged game folder's HD files over its others (`[project]
    /// hd=1`), and its locale (`locale=`; `None`: the one installed):
    /// see `crate::casc`.
    pub hd: bool,
    /// 2.0's Definitive graphics over the rest (`de=1`, HD as well).
    pub de: bool,
    pub locale: Option<String>,
    /// The project's folder and its `[icons]`: the icons its sources make
    /// (`crate::icons::Store`), over the game's files and under the roots.
    pub icons: Option<(PathBuf, crate::project::Icons)>,
    /// jvm's declarations among the game's scripts (`crate::jvm`): the
    /// folder of a project that builds for it, where they're written.
    pub jvm: Option<PathBuf>,
    /// The project's `.generated` folder (`project::GENERATED`): over
    /// the roots (what can be made is read from it alone).
    pub generated: Option<PathBuf>,
    /// The project's AngelScript in `[code] sources=`, over the roots.
    pub angelscript: crate::angelscript::Sources,
}

impl Lookup {
    /// A project's: its `game=` folders and its `[map] root=`s.
    pub fn of(project: &crate::project::Project) -> Lookup {
        Lookup {
            game: project.game.clone(),
            roots: project.roots.clone(),
            hd: project.hd,
            de: project.de,
            locale: project.locale.clone(),
            icons: Some((project.root.clone(), project.icons.clone())),
            jvm: crate::jvm::wanted(project).then(|| project.root.clone()),
            generated: Some(project.root.join(crate::project::GENERATED)),
            angelscript: crate::angelscript::Sources::of(project),
        }
    }

    /// Where the files `path` (a file of `project`) is read with are
    /// looked up: the project's layers ([`of`](Self::of)), except for a
    /// file inside a map that isn't one of its roots (a map kept in the
    /// repository to take things from), read with that map alone over
    /// the game: the game folders, then the map.
    pub fn for_file(project: &crate::project::Project, path: &Path) -> Lookup {
        let path = crate::project::normalize(path);
        // By the path, so it holds for a map the project names nowhere.
        let map = path.ancestors().skip(1).find(|a| crate::map::is_map_name(a));
        match map.filter(|m| !project.roots.iter().any(|r| r == m)) {
            Some(map) => Lookup { game: project.game.clone(), roots: vec![map.to_path_buf()], hd: project.hd, de: project.de, locale: project.locale.clone(), icons: None, jvm: crate::jvm::wanted(project).then(|| project.root.clone()), generated: None, angelscript: Default::default() },
            None => Lookup::of(project),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.game.is_empty() && self.roots.is_empty()
    }

    /// Opens every layer. Never fails: a game archive or a root that can't
    /// be opened is left out and reported (`path: error`), and the rest
    /// still apply; a game folder or root that doesn't exist adds nothing.
    /// What the map says picks some of them ([`ByMap`]), as in a running
    /// game.
    pub fn open(&self) -> (Game, Vec<String>) {
        let map = self.map();
        let info = map.read("war3map.w3i").and_then(|(b, _)| w3i_rs::parse(&b).ok());
        let terrain = || map.read("war3map.w3e").filter(|(b, _)| b.get(..4) == Some(b"W3E!")).and_then(|(b, _)| b.get(8).copied());
        self.open_as(match &info {
            Some(i) => ByMap::of(i),
            None => ByMap { set: None, tileset: terrain().and_then(letter) },
        })
    }

    /// [`open`](Self::open) by `by`, whatever the map's `war3map.w3i` on
    /// disk says (one changed and not saved).
    pub fn open_as(&self, by: ByMap) -> (Game, Vec<String>) {
        let graphics = crate::casc::Graphics::of(self.hd, self.de);
        let (mut game, mut errors) = Game::open_with(&self.game, graphics, self.locale.as_deref(), by);
        // (`.generated` is the project's own, whatever the roots are.)
        game.project = self.generated.as_ref().and_then(|g| g.parent()).map(Path::to_path_buf);
        if let Some((root, icons)) = &self.icons {
            let catalog = crate::icons::Catalog::new(root, icons);
            if !catalog.is_empty() {
                game.layers.push_store(Box::new(crate::icons::Store(catalog)));
            }
        }
        if let Some(assets) = crate::assets::Store::of(&self.map(), &game) {
            game.layers.push_store(Box::new(assets));
        }
        for root in self.roots.iter().filter(|r| r.exists()) {
            if let Err(e) = game.layers.push(root) {
                errors.push(e);
            }
        }
        if self.angelscript != Default::default() {
            game.layers.push_store(Box::new(self.angelscript.clone()));
        }
        if let Some(g) = self.generated.as_ref().filter(|g| g.is_dir())
            && let Err(e) = game.layers.push(g)
        {
            errors.push(e);
        }
        (game, errors)
    }

    /// The path a map's data names the file `file` by, for a field that
    /// takes a `kind` (`None`: any): its place in the root it's in, when
    /// the game, asked for that path, takes this very file. Else why not,
    /// for the user: another kind of file, one in no root, or one that
    /// something else is taken instead of (a root over it has the path, or
    /// a `.dds` is there beside the `.blp`).
    pub fn path_of(&self, file: &Path, kind: Option<wc3_build::resource::Kind>) -> Result<String, String> {
        use wc3_build::resource::Kind;
        let file = crate::project::normalize(file);
        let shown = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let Some(kind) = kind {
            // (A sound's `.mp3` is read as written.)
            let music = kind == Kind::Sound && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
            if Kind::of(&shown) != Some(kind) && !music {
                let (what, more) = match kind {
                    Kind::Texture => ("a texture", ""),
                    Kind::Model => ("a model", ""),
                    Kind::Sound => ("a sound", ", .mp3"),
                };
                return Err(format!("{shown} isn't {what} ({}{more})", kind.extensions().join(", ")));
            }
        }
        // Its path in each root it's in (one may be in another), the topmost first.
        let names: Vec<String> = self
            .generated
            .iter()
            .chain(self.roots.iter().rev())
            .filter_map(|r| file.strip_prefix(crate::project::normalize(r)).ok())
            .map(|n| n.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("\\"))
            .filter(|n| !n.is_empty())
            .collect();
        if names.is_empty() {
            return Err(format!("{shown} is in none of the map's folders ([map] root= in wc3.bni): the map won't have it"));
        }
        let (game, _) = self.open();
        let mut other = None;
        for name in names {
            let found = match kind.or(Kind::of(&name)) {
                Some(k) => game.find_resource(&name, k).map(|(n, _, s)| (n, s)),
                None => game.find(&name).map(|s| (name.clone(), s)),
            };
            let Some((found, from)) = found else { continue };
            let at = match &from {
                Source::File(p) => p.clone(),
                Source::Archive(p) | Source::Storage(p, _) => found.split('\\').fold(p.clone(), |p, n| p.join(n)),
            };
            if at.to_string_lossy().to_lowercase() == file.to_string_lossy().to_lowercase() {
                return Ok(name);
            }
            other.get_or_insert((name, at));
        }
        Err(match other {
            Some((name, at)) => format!("the game takes another file by the path {name}: {}", at.display()),
            None => format!("{shown} can't be read as the map's file"),
        })
    }

    /// The roots' files alone.
    pub(crate) fn map(&self) -> Game {
        let mut roots = Game::default();
        for root in self.roots.iter().filter(|r| r.exists()) {
            let _ = roots.layers.push(root);
        }
        roots
    }

    /// Does a change to `path` change the game's scripts ([`scripts`]):
    /// an archive or a script of a game folder ([`affects`]), a root map
    /// itself, or a script in a root folder?
    pub fn scripts_affected_by(&self, path: &Path) -> bool {
        self.game.iter().any(|folder| affects(folder, path))
            || self.roots.iter().any(|root| path == root || affects(root, path))
    }

    /// Does a change to `path` change what these layers give of the files
    /// the caller reads: in a game folder, what `in_game` says (a change to
    /// one of its archives, or to one of those files in it); in a root,
    /// anything (the root map itself, or a file under a root folder); in
    /// the icons' folder, anything (what icons it makes).
    pub fn affected_by(&self, path: &Path, in_game: impl Fn(&Path, &Path) -> bool) -> bool {
        self.game.iter().any(|folder| in_game(folder, path)) || self.roots.iter().any(|root| path.starts_with(root)) || self.icons.as_ref().is_some_and(|(_, icons)| path.starts_with(&icons.source)) || self.generated.as_ref().is_some_and(|g| path.starts_with(g))
    }
}

/// The game's archives, in the order it opens them: each one over the
/// ones before; UjAPI's over them (its `common.j` with its natives).
pub const ARCHIVES: [&str; 5] = {
    let [a, b, c, d] = storm_rs::archive::WAR3_ARCHIVES;
    [a, b, c, d, UJAPI]
};
pub(crate) const UJAPI: &str = "UjAPI.mpq";

pub use storm_rs::archive::Source;

/// The game's files, layered: see the module docs. Built on
/// `storm_rs::archive::Layers`, with the game's archives in its order.
#[derive(Debug, Default)]
pub struct Game {
    layers: storm_rs::archive::Layers,
    /// With a Reforged folder's HD files.
    hd: bool,
    /// The tileset whose archive is among them.
    tileset: Option<char>,
    set: Option<DataSet>,
    /// What the text forms on disk were read with and into
    /// (`crate::text_form`), once each.
    forms: std::sync::Mutex<Forms>,
    /// The project's folder, whose `tiles.bni` says what its tiles forbid
    /// ([`tile_rules`](Self::tile_rules)).
    project: Option<PathBuf>,
}

/// What a text form is made of: its text, and the other file it's read
/// with (`crate::text_form::other`).
type FormKey = (Vec<u8>, Option<Vec<u8>>);

/// The metadata read, by kind; a text form as the game's file, by its
/// path and text.
#[derive(Default)]
struct Forms {
    meta: std::collections::HashMap<w3abdhqtu_rs::Kind, std::sync::Arc<w3abdhqtu_rs::Metadata>>,
    made: std::collections::HashMap<PathBuf, (FormKey, Result<Vec<u8>, String>)>,
}

impl std::fmt::Debug for Forms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Forms").finish_non_exhaustive()
    }
}

/// The folder of a map's game data set, and where it goes among the
/// game's layers: over its folder's archives, under that folder's loose
/// files and everything above (Game.dll gives the set 9 to 12, the
/// archives 0 to 8, the map 16; Storm looks on disk first).
#[derive(Debug, Clone)]
struct DataSet {
    folder: &'static str,
    /// Past each game folder's archives, then past the game's layers.
    tops: Vec<usize>,
}

/// The folder the game looks a map's tables up in first, by its
/// `war3map.w3i`: a custom map's are `Custom_V1` (The Frozen Throne),
/// `Custom_V0`; a melee one's the game's latest (none), `Melee_V0`. As
/// Game.dll 1.26a picks it (`0x6f01f510`): the set the map names (1
/// custom, 2 melee; any other as 0), else by its being a melee map. Seen
/// in the game: a custom map's tavern has `Custom_V1`'s five heroes, not
/// `Units\\`' eight.
pub fn data_set(info: &w3i_rs::Info) -> Option<&'static str> {
    let melee = match info.game_data_set {
        1 => false,
        2 => true,
        _ => info.flags & 4 != 0,
    };
    match (melee, info.version >= 25) {
        (false, true) => Some("Custom_V1"),
        (false, false) => Some("Custom_V0"),
        (true, true) => None,
        (true, false) => Some("Melee_V0"),
    }
}

/// What of a map picks the game's files it's read with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ByMap {
    /// The tables' data set ([`data_set`]).
    pub set: Option<&'static str>,
    /// The tileset whose archive (`C.mpq`; a Reforged install's mod) is
    /// over the game's: `war3map.w3i`'s, as Game.dll opens it (0x6f01ddd0,
    /// before it reads the terrain); `war3map.w3e`'s of a map without one.
    pub tileset: Option<char>,
}

impl ByMap {
    pub fn of(info: &w3i_rs::Info) -> ByMap {
        ByMap { set: data_set(info), tileset: letter(info.tileset) }
    }
}

/// A tileset's letter, when `b` is one.
pub fn letter(b: u8) -> Option<char> {
    b.is_ascii_alphabetic().then_some(b as char)
}

impl Game {
    /// Opens the game folders, lowest first. Never fails: an archive that
    /// can't be opened is left out and reported (`path: error`), and the
    /// rest still apply. A folder that doesn't exist adds nothing.
    pub fn open(folders: &[PathBuf]) -> (Game, Vec<String>) {
        Game::open_with(folders, crate::casc::Graphics::Sd, None, ByMap::default())
    }

    /// [`open`](Self::open), a Reforged folder (`crate::casc`) its
    /// storage's mods for `graphics` and `locale`, the tileset's archive
    /// and the data set's tables the map picks (`by`) over the game's.
    pub fn open_with(folders: &[PathBuf], graphics: crate::casc::Graphics, locale: Option<&str>, by: ByMap) -> (Game, Vec<String>) {
        let ByMap { set, tileset } = by;
        let mut layers = storm_rs::archive::Layers::default();
        let mut errors = Vec::new();
        let mut tops = Vec::new();
        for folder in folders {
            if crate::casc::is_storage(folder) {
                // (The set one of its mods: no layer of its own.)
                match crate::casc::Mods::open(folder, graphics, tileset, locale, set) {
                    Ok(mods) => layers.push_store(Box::new(mods)),
                    Err(e) => errors.push(e),
                }
                continue;
            }
            // The tileset's archive (`C.mpq` in War3x.mpq: its water,
            // cliffs, splats) under War3Patch.mpq, as the game opens it.
            let inner = tileset.map(|t| format!("{}.mpq", t.to_ascii_uppercase()));
            let (l, e) = storm_rs::archive::Layers::open_with_inner(std::slice::from_ref(folder), &storm_rs::archive::WAR3_ARCHIVES, inner.as_deref());
            layers.extend(l);
            errors.extend(e);
            // UjAPI's over them, under the folder (its layer again, on top).
            let ujapi = folder.join(UJAPI);
            if ujapi.is_file() {
                errors.extend([&ujapi, folder].into_iter().filter_map(|p| layers.push(p).err()));
            }
            // (The folder itself its last layer.)
            tops.push(layers.len() - folder.is_dir() as usize);
        }
        tops.push(layers.len());
        (Game { layers, hd: graphics != crate::casc::Graphics::Sd, set: set.map(|folder| DataSet { folder, tops }), tileset, forms: Default::default(), project: None }, errors)
    }

    /// The map or archive at `path` written over: read as it is now.
    pub fn reopen(&mut self, path: &Path) -> Result<(), String> {
        self.layers.reopen(path)
    }

    /// Opened with a Reforged folder's HD files over the rest
    /// (`[reforged] hd=1`, or `de=1`): what a type's `file:hd` is read for.
    pub fn hd(&self) -> bool {
        self.hd
    }

    /// What it was opened by.
    pub fn by_map(&self) -> ByMap {
        ByMap { set: self.set(), tileset: self.tileset }
    }

    /// The data set its tables are of ([`data_set`]).
    pub fn set(&self) -> Option<&'static str> {
        self.set.as_ref().map(|s| s.folder)
    }

    /// What the project says its ground tiles forbid (`tiles.bni`), over
    /// the tables.
    pub fn tile_rules(&self) -> crate::tile_pathing::Rules {
        self.project.as_deref().map(crate::tile_pathing::of).unwrap_or_default()
    }

    /// The text form of `name` (`war3map.w3u.bni`) and its path, when
    /// that's what the layers have of it: in the topmost that has either
    /// (both in one is an error the build says; the text is read). On
    /// disk alone: an archive holds the game's files.
    pub fn form(&self, name: &str) -> Option<(Vec<u8>, PathBuf)> {
        if !crate::text_form::has_form(name) {
            return None;
        }
        let text = crate::text_form::text_of(name);
        let (at, found) = self.layers.holders(&text).into_iter().rev().find_map(|l| match self.layers.read_in(l, &text)? {
            (bytes, Source::File(path)) => Some((l, (bytes, path))),
            _ => None,
        })?;
        self.layers.holders(name).last().is_none_or(|l| *l <= at).then_some(found)
    }

    /// The metadata of `kind` by these layers, read once.
    pub fn object_metadata(&self, kind: w3abdhqtu_rs::Kind) -> std::sync::Arc<w3abdhqtu_rs::Metadata> {
        if let Some(m) = self.forms.lock().ok().and_then(|f| f.meta.get(&kind).cloned()) {
            return m;
        }
        let m = std::sync::Arc::new(crate::objects::metadata_in(self, kind));
        if let Ok(mut f) = self.forms.lock() {
            f.meta.insert(kind, m.clone());
        }
        m
    }

    /// `name` read of its text form, when that's what there is of it.
    fn read_form(&self, name: &str) -> Option<Result<(Vec<u8>, Source), String>> {
        let (text, path) = self.form(name)?;
        let source = Source::File(path.clone());
        // (Kept: a big one takes its time. By the other file it's read
        // with too.)
        let key = (text, crate::text_form::other(&path.to_string_lossy(), self));
        if let Some(made) = self.forms.lock().ok().and_then(|f| f.made.get(&path).filter(|(k, _)| *k == key).map(|(_, m)| m.clone())) {
            return Some(made.map(|b| (b, source)));
        }
        let made = crate::text_form::to_bytes(&path.to_string_lossy(), &key.0, self);
        if let Ok(mut f) = self.forms.lock() {
            f.made.insert(path, (key, made.clone()));
        }
        Some(made.map(|b| (b, source)))
    }

    /// With `meta` as the metadata of `kind`.
    #[cfg(test)]
    pub(crate) fn with_metadata(self, kind: w3abdhqtu_rs::Kind, meta: w3abdhqtu_rs::Metadata) -> Game {
        self.forms.lock().unwrap().meta.insert(kind, std::sync::Arc::new(meta));
        self
    }

    /// Why `name` can't be read though it's there: its text form's error.
    pub fn form_error(&self, name: &str) -> Option<String> {
        self.read_form(name)?.err()
    }

    /// Where `name` comes from: the topmost layer that has it (without
    /// reading it); its text form's place when that's what there is.
    pub fn find(&self, name: &str) -> Option<Source> {
        if let Some((_, path)) = self.form(name) {
            return Some(Source::File(path));
        }
        match self.in_set(name) {
            Some((_, n)) => self.layers.find(&n),
            None => self.layers.find(name),
        }
    }

    /// `name` in the map's data set and the layer that has it, when
    /// that's the one the game reads.
    fn in_set(&self, name: &str) -> Option<(usize, String)> {
        let set = self.set.as_ref()?;
        let inner = format!("{}\\{name}", set.folder);
        let game = *set.tops.last()?;
        let at = self.layers.holders(&inner).into_iter().rev().find(|l| *l < game)?;
        let top = set.tops.iter().copied().find(|t| *t > at)?;
        self.layers.holders(name).last().is_none_or(|l| *l < top).then_some((at, inner))
    }

    /// The name `name` is under where it comes from: its data set's
    /// (`Custom_V1\Units\UnitData.slk`), or its own.
    pub fn name_of(&self, name: &str) -> String {
        self.in_set(name).map_or_else(|| name.to_string(), |(_, n)| n)
    }

    /// Every file's name its layers know (`storm_rs::archive::Layers::
    /// names`): sorted, each once.
    /// A text form's is its binary's.
    pub fn names(&self) -> Vec<String> {
        let mut names = self.layers.names();
        names.retain(|n| !crate::text_form::is_points(n));
        let mut forms = false;
        for n in &mut names {
            if let Some(b) = crate::text_form::binary_of(n) {
                *n = b.to_string();
                forms = true;
            }
        }
        if forms {
            names.sort_by_key(|n| n.to_ascii_lowercase());
            names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        }
        names
    }

    /// The contents of `name` from the topmost layer that has it, and
    /// where it came from. One kept as its text (`war3map.w3u.bni`) as
    /// the game's file; none when the text doesn't read ([`form_error`](Self::form_error)).
    pub fn read(&self, name: &str) -> Option<(Vec<u8>, Source)> {
        if let Some(made) = self.read_form(name) {
            return made.ok();
        }
        self.in_set(name).and_then(|(l, n)| self.layers.read_in(l, &n)).or_else(|| self.layers.read(name))
    }

    /// The resource `path` (a texture, a model, a sound) as the game finds
    /// it ([`wc3_build::resource`]): its extension dropped, its kind's
    /// tried in order, the first the layers have; the name found, its
    /// contents, where from.
    pub fn find_resource(&self, path: &str, kind: wc3_build::resource::Kind) -> Option<(String, Vec<u8>, Source)> {
        wc3_build::resource::find(path, kind, |n| self.read(n)).map(|(n, (b, s))| (n, b, s))
    }

    /// A file by the name a map's data gives it: that name, else, for a
    /// model, a texture or a sound, the one the game finds by it (its
    /// extension dropped, its kind's tried: `war3mapImported\X.mdl` read
    /// as the map's `X.MDX`). Its name as found, its bytes, its source.
    pub fn read_resource(&self, path: &str) -> Option<(String, Vec<u8>, Source)> {
        if let Some((bytes, source)) = self.read(path) {
            return Some((path.to_string(), bytes, source));
        }
        self.find_resource(path, wc3_build::resource::Kind::of(path)?)
    }

    /// What a model in the folder `dir` names as `path`: the game's way
    /// ([`find_resource`](Self::find_resource)), else in `dir` itself, at
    /// that path or by its name alone, with the same extensions. The
    /// second is only for a model kept with its files (a download, one
    /// not in the map yet): the game never looks beside a model. One of
    /// the game's own it's kept with another of, at its very path
    /// (`ReplaceableTextures\\AshenvaleTree\\AshenTree.blp` in `dir`), is
    /// that other: imported, it replaces the game's.
    pub fn find_beside(&self, path: &str, kind: wc3_build::resource::Kind, dir: Option<&Path>) -> Option<(String, Vec<u8>, Source)> {
        let near = || {
            let mut near = Game::default();
            near.layers.push(dir.filter(|d| d.is_dir())?).ok()?;
            Some(near)
        };
        let found = self.find_resource(path, kind);
        // (A file on disk is the project's own: as the map has it.)
        if found.as_ref().is_some_and(|f| !matches!(f.2, Source::File(_)))
            && let Some((folder, _)) = path.split_once(['\\', '/'])
            && dir.is_some_and(|d| has_folder(d, folder))
            && let Some(own) = near().and_then(|n| n.find_resource(path, kind))
        {
            return Some(own);
        }
        found.or_else(|| {
            let near = near()?;
            let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
            near.find_resource(path, kind).or_else(|| near.find_resource(name, kind))
        })
    }

    /// The text of BNI file `name` (`UI\TriggerData.txt`) changed by its
    /// patches ([`patch_name`]: `UI\TriggerData.patch.txt`), each by
    /// meaning (`bni_rs::patch`), lowest first: those in the layer `name`
    /// comes from and in the layers over it. A patch below that layer
    /// changed a file that layer replaces, so it's shadowed with that
    /// file. Without `name` anywhere, every patch goes on an empty file.
    /// `None` when there is neither. Only for the files a caller chooses
    /// to read so (see the module docs).
    pub fn read_patched(&self, name: &str) -> Option<String> {
        let base = self.layers.holders(name).last().copied();
        let mut text = match base {
            Some(layer) => crate::document::decode(self.layers.read_in(layer, name)?.0),
            None => String::new(),
        };
        let patch = patch_name(name);
        let patches: Vec<usize> = self.layers.holders(&patch).into_iter().filter(|&l| base.is_none_or(|b| l >= b)).collect();
        if base.is_none() && patches.is_empty() {
            return None;
        }
        for layer in patches {
            if let Some((bytes, _)) = self.layers.read_in(layer, &patch) {
                text = bni_rs::patch(&text, &crate::document::decode(bytes));
            }
        }
        Some(text)
    }
}

/// Whether the folder `dir` has a folder `name`, its letters' case aside.
fn has_folder(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).is_ok_and(|all| all.flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name) && e.path().is_dir()))
}

/// The name of the patch to `name`: `.patch` before its extension
/// (`UI\TriggerData.txt`: `UI\TriggerData.patch.txt`), or after a name
/// without one.
pub fn patch_name(name: &str) -> String {
    let file = name.rfind(['\\', '/']).map_or(0, |i| i + 1);
    match name[file..].rfind('.').filter(|&i| i > 0) {
        Some(dot) => format!("{}.patch{}", &name[..file + dot], &name[file + dot..]),
        None => format!("{name}.patch"),
    }
}

#[cfg(test)]
#[path = "game.test.rs"]
mod tests;
