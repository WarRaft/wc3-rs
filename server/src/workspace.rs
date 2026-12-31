//! The project model, in memory. Every file of every known project is
//! here, open in the editor or not: its text (the editor's while it's
//! open, the disk's otherwise), its language and its project. Whenever a
//! file changes, it's re-analyzed and the editor gets a report, so the
//! problems of the whole project are known without opening anything.
//!
//! - **Which projects.** Every `wc3.bni` under the workspace folders, and
//!   the project of any file opened from elsewhere.
//! - **Which files.** A project's `sources` and its map's folder roots:
//!   files with a known extension (`Language::from_path`),
//!   outside hidden folders, whose nearest `wc3.bni` is this project's
//!   (a nested project owns its own files). Plus the manifest itself,
//!   and the scripts inside every map (`.w3x`, `.w3m`) found the same
//!   way, each at a path inside the map's (see `map`).
//! - **Game files.** The game's scripts (`game::SCRIPTS`: `common.j`,
//!   `Blizzard.j`, `common.ai`) and its frame definitions (the `.fdf`
//!   files `UI\FrameDef\FrameDef.toc` lists and those include, seen by
//!   every file: `game::scripts`) from each project's `game=` folders, at the path they're
//!   found at: on disk, or inside an archive
//!   (`War3Patch.mpq/Scripts/Blizzard.j`). Their declarations are visible
//!   to the project's files the game runs with them: `Blizzard.j` to map
//!   scripts, `common.ai` to AI scripts (`.ai`), `common.j` to both; they get no diagnostics (they're the game's,
//!   not the project's) and can't be renamed into. Projects with the same
//!   `game=` folders share them.
//! - **Visibility.** A file sees the files of its own project and that
//!   project's game files (see [`Workspace::scope`]), so two projects with
//!   different game folders don't see each other's `common.j`. An AI
//!   script (`.ai`) runs on its own: it sees no other project file, and
//!   none sees it. A map's own `Scripts\Blizzard.j` (often an optimized
//!   copy) replaces the game's for that map's files, gets no diagnostics,
//!   and no other file sees it.
//! - **Identity.** A file is identified by its path on disk, the form the
//!   editor uses for files too; a document with no file (untitled) by the
//!   editor's URI.
//!
//! Text from disk is read as UTF-8, with invalid bytes replaced: old maps
//! often store scripts in a legacy code page.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parser_rs::Occurrence;

use crate::analysis;
use crate::facts::words;
use crate::document::{Document, Language};
use crate::map;
use crate::names::Names;
use crate::project::{self, Project, Projects};
use crate::protocol::ServerMsg;
use w3abdhqtu_rs::Kind;
use crate::objects::Meta as Metadata;

struct Entry {
    doc: Document,
    /// The editor owns the text; disk changes don't touch it.
    open: bool,
    /// From the last analysis; empty until the file is first analyzed.
    symbols: Vec<Occurrence>,
    /// Its blocks (`blocks::Blocks`), worked out with `symbols`.
    blocks: Arc<crate::blocks::Blocks>,
    /// How many of `symbols` are the file's own (its analysis'); the rest
    /// its strings that name a frame or a key (`link_strings`).
    own_symbols: usize,
    /// A file of code's string literals (`analysis::literals`).
    literals: Vec<parser_rs::Literal>,
    /// The root of the project it was last analyzed with.
    project: Option<PathBuf>,
    /// One of the game's scripts (see the module docs).
    game: bool,
    /// For the text form of object data, the game's metadata it was last
    /// checked with (empty outside a project with a game).
    objects: Option<Arc<Metadata>>,
    /// For the text form of regions, terrain or map info, the names its
    /// ids show as (`names`), from its project's layers.
    names: Option<Arc<Names>>,
    /// For the text form of terrain, what its file's points say (how many
    /// use each texture), read from the file as it is on disk.
    usage: Option<Arc<w3e_rs::text::Usage>>,
    /// A JASS file that parses: its program, to check its names (what its
    /// textmacros make, when it runs any: `expansion`).
    program: Option<Arc<jass_rs::Program>>,
    /// A vJASS file that runs textmacros: the text they make, and where
    /// each piece of it is said back in the file (`analysis::Expanded`).
    expansion: Option<Arc<analysis::Expanded>>,
    /// What a file of code declares for the rest of its project (while it
    /// doesn't parse, what it did when it last did, and the names new).
    declarations: Option<Arc<jass_rs::names::Declarations>>,
    /// What it declared when it last parsed.
    parsed: Option<Arc<jass_rs::names::Declarations>>,
    /// What it gives the checks of the whole project, once asked
    /// (`Workspace::facts`).
    facts: std::sync::OnceLock<crate::facts::Facts>,
    /// Its calls of functions that only pass their parameters on, by what
    /// functions those were (`jass_rs::fix::wrappers_key`).
    wrapper_calls: std::sync::Mutex<Option<(u64, Arc<Vec<(parser_rs::Span, String)>>)>>,
    /// Its own diagnostics (parse errors, lint), from its last analysis.
    own: Vec<analysis::Diagnostic>,
    /// The problems its textmacros' bodies alone cause, said at the macros
    /// (`analysis::MacroFound`): of its analysis, of its names' check.
    macro_own: Vec<analysis::MacroFound>,
    macro_named: Vec<analysis::MacroFound>,
    /// Its names checked against its project ([`Workspace::check_names`]).
    named: Vec<analysis::Diagnostic>,
    /// Its functions and globals nothing uses ([`Workspace::check_unused`]):
    /// checked again whenever any code is analyzed (a use elsewhere).
    unused: Vec<analysis::Diagnostic>,
    /// Its highlighting, from its last analysis, sent again with a new
    /// check of its names.
    tokens: Vec<u32>,
    /// The settings it was last analyzed with (its `[lint]` for its names).
    settings: Option<Arc<Project>>,
    /// JASS read strict, from its last analysis (`analysis::jass_dialect`):
    /// compiled code, a whole program with nothing to import. It sees only
    /// the game's files, and no other file sees it.
    strict: bool,
    /// A script a build made (`Project::is_generated`), from its last
    /// analysis: the next build makes it anew.
    generated: bool,
    /// One of a root of the project that a build makes anew
    /// (`build::makes_script`): read by no build, nobody's to mend, its
    /// problems not said.
    remade: bool,
    /// What AngelScript's compiler said in it, at its last build of the
    /// file's map (`as_worker`).
    compiler: Vec<analysis::Diagnostic>,
    /// An AngelScript file's types (`as_rs::declared_types`), when it was
    /// last read: its map's other files read again when they change.
    declared_types: Vec<String>,
    /// What it includes and the namespaces it shows (`as_rs::includes`,
    /// `usings`), read with them.
    includes: Vec<String>,
    usings: Vec<as_rs::Using>,
    /// The map (an archive) it's inside.
    map: Option<PathBuf>,
}

impl Entry {
    fn new(doc: Document, open: bool) -> Entry {
        Entry {
            map: doc.path.as_deref().and_then(map::split).map(|(m, _)| m.to_path_buf()),
            doc,
            open,
            symbols: Vec::new(),
            blocks: Arc::default(),
            own_symbols: 0,
            literals: Vec::new(),
            project: None,
            game: false,
            objects: None,
            names: None,
            usage: None,
            program: None,
            expansion: None,
            compiler: Vec::new(),
            declared_types: Vec::new(),
            includes: Vec::new(),
            usings: Vec::new(),
            declarations: None,
            parsed: None,
            facts: Default::default(),
            wrapper_calls: Default::default(),
            own: Vec::new(),
            macro_own: Vec::new(),
            macro_named: Vec::new(),
            named: Vec::new(),
            unused: Vec::new(),
            tokens: Vec::new(),
            settings: None,
            strict: false,
            generated: false,
            remade: false,
        }
    }

    fn game(doc: Document, open: bool) -> Entry {
        Entry { game: true, ..Entry::new(doc, open) }
    }
}

/// What a file is read with: its project's settings, and the game's
/// metadata when it's the text form of object data.
type Settings = (Option<Arc<Project>>, Option<Arc<Metadata>>);
/// A file to analyze, by id, with its [`Settings`].
type Job<'a> = (&'a String, &'a Entry, Option<Arc<Project>>, Option<Arc<Metadata>>);

/// A map's files as last read: when they last changed, its objects.
type MapState = (Option<std::time::SystemTime>, Option<wc3_build::objects::Objects>);

/// The section of what a build makes beside the author's AngelScript.
const MADE_BESIDE: &str = "war3map.made.as";

/// `common.ai`'s natives, and as declarations.
/// A project's own `Terrain.slk`: the root it's in, its path, what its
/// tiles forbid.
#[derive(Debug)]
struct OwnTable {
    root: PathBuf,
    path: PathBuf,
    tiles: crate::tile_pathing::Rules,
}

impl OwnTable {
    /// The top root's that has one.
    fn of(project: &Project) -> Option<OwnTable> {
        let (bytes, source) = crate::game::Lookup { roots: project.roots.clone(), ..Default::default() }.map().read(crate::tile_pathing::TABLE)?;
        let (root, path) = match source {
            crate::game::Source::File(f) => (project.roots.iter().rev().find(|r| f.starts_with(r))?.clone(), f),
            crate::game::Source::Archive(map) => (map.clone(), crate::map::inner_path(&map, crate::tile_pathing::TABLE)),
            _ => return None,
        };
        Some(OwnTable { root, path, tiles: crate::tile_pathing::of_table(&crate::document::decode(bytes)) })
    }
}

type AiNatives = (Vec<jass_rs::ai::Native>, jass_rs::names::Declarations);

#[derive(Default)]
pub struct Workspace {
    roots: Vec<PathBuf>,
    files: HashMap<String, Entry>,
    projects: Projects,
    /// Manifests of the projects loaded so far.
    manifests: HashSet<PathBuf>,
    /// Files a project's JASS imports (`//! import`), wherever they are:
    /// the project's files too, by its manifest.
    imported: HashMap<PathBuf, PathBuf>,
    /// Files cJass's `include` or vJASS's `//! import` puts into others:
    /// parts of the units that include them, not read on their own (their
    /// problems come through the units, said in them; what they declare
    /// is the units').
    included: HashSet<String>,
    /// What the project's structs give its modules (`jass_rs::Around`), as
    /// the files were last read with: when it changes, the files declaring
    /// modules are read again.
    around: Arc<jass_rs::Around>,
    /// The maps in the model, and the ids of all their source files,
    /// those the project excludes too: a manifest change re-checks them
    /// without reading the map again.
    maps: HashMap<PathBuf, Vec<String>>,
    /// The maps among `maps` that are a `[map] root=` of their project:
    /// their files go through the project's whole lookup. Any other map
    /// stands alone over the game (see `lookup`).
    root_maps: HashSet<PathBuf>,
    /// The game files of each set of `game=` folders, in their order.
    games: HashMap<crate::game::Lookup, Vec<String>>,
    /// The game files each project (by root) sees.
    project_games: HashMap<PathBuf, Vec<String>>,
    /// The game files of the project the last name query came from: a
    /// game file shared by projects with different `game=` folders (the
    /// game's `Blizzard.j` under a custom `common.j` and under the stock
    /// one) is read with these when they include it, so it sees one file
    /// per game path, the one that project sees.
    context: std::sync::Mutex<Option<Vec<String>>>,
    /// `common.ai`'s natives, by its id (and its text's length): what a
    /// map's code uses as the game's (`jass_rs::ai`).
    ai: std::sync::Mutex<HashMap<String, (usize, Arc<AiNatives>)>>,
    /// The game's metadata for the text forms of object data.
    objects: crate::objects::Cache,
    /// Each project's `assets.bni` as last seen: an asset changed in it,
    /// the map's data moved to its new reference (`assets::moved`).
    assets_seen: HashMap<PathBuf, String>,
    /// Each project's own `Terrain.slk` that counts, by the project's
    /// folder (`crate::tile_pathing`).
    tables: HashMap<PathBuf, OwnTable>,
    /// What those gone took with them: by the project's folder, with where
    /// the table was; and which of them the editor hasn't been asked about.
    tiles_lost: HashMap<PathBuf, (PathBuf, crate::tile_pathing::Rules)>,
    tiles_to_ask: Vec<PathBuf>,
    /// The names ids show as, for the text forms of regions, terrain and
    /// map info.
    names: crate::names::Cache,
    /// The layers opened, by lookup, for what files a call names
    /// (`check_arguments`); dropped when the disk changes.
    layers: HashMap<crate::game::Lookup, Arc<crate::game::Game>>,
    /// What terrain files' points say, by path (`terrain_usage`).
    usage: HashMap<PathBuf, Option<Arc<w3e_rs::text::Usage>>>,
    /// What the trigger files a file sees declare, by which files and
    /// texts they are (`project_triggers`): the last few.
    project_triggers: std::sync::Mutex<Vec<(u64, Arc<crate::triggers::ProjectTriggers>)>>,
    /// Files of the model that a text open in the editor stands for, by
    /// that text's id: a custom script (`war3map.wct`) opened as text
    /// under its own id, whose disk version leaves the model while it's
    /// open, so its code is there once.
    shadowed: HashMap<String, String>,
    /// Files to analyze and report.
    dirty: HashSet<String>,
    /// Files opened with the text they were last analyzed with: nothing of
    /// them or of what depends on them changed, only their highlighting is
    /// wanted (`take_reports`).
    opened: HashSet<String>,
    /// The game's declarations changed: every file's names are checked
    /// again (what a function of another file does by them).
    redeclared: bool,
    /// Files the editor should forget: they left the model.
    cleared: Vec<String>,
    /// The natives every file of code was last highlighted with
    /// (`natives_seen`): when they change (the game's scripts read), the
    /// open files are highlighted again.
    natives: Arc<HashSet<String>>,
    /// The names each map's files declare (`map_names`), by the map's
    /// folder (or archive) and when its files last changed.
    placed: std::sync::Mutex<HashMap<PathBuf, (MapState, Placed)>>,
    /// Those of each project's roots as declarations (`placed_declarations`),
    /// by the project's root and the names they're of.
    placed_declared: std::sync::Mutex<HashMap<PathBuf, (Vec<Placed>, Arc<jass_rs::names::Declarations>)>>,
    /// The names of the functions a build makes of each project's map
    /// (`build::map_part`), by the project's folder and when what makes
    /// them last changed ([`Workspace::made_names`]).
    /// Each project's (by its root), with its roots.
    made: std::sync::Mutex<HashMap<PathBuf, MadeOf>>,
    /// The triggers (`war3map.wtg`) beside each custom script whose
    /// triggers aren't in the model (not open in the editor), read from
    /// the disk or the map, by the map's folder (or archive): when the
    /// file last changed, and the triggers with the names they were read
    /// with (`refresh_triggers_beside`).
    beside: HashMap<PathBuf, (Option<std::time::SystemTime>, Option<Beside>)>,
    /// The types of the natives last read for AngelScript, by their texts'
    /// hash (`as_types`).
    as_host_types: Option<(u64, Arc<Vec<String>>)>,
    /// The AngelScript files' modules (`link_angelscript`).
    as_modules: Modules,
    /// AngelScript's compiler, a worker per map (`as_worker`).
    as_workers: crate::as_worker::Workers,
    /// Files whose compiler's problems changed since they were reported.
    republish: HashSet<String>,
}

/// AngelScript's modules: a script and all its `#include`s reach, each a
/// section of one program, seeing every other wherever it's included. A
/// file no script includes is a script of its own.
#[derive(Default)]
struct Modules {
    /// Of what they were made: each file, its settings, what it includes.
    made_of: u64,
    /// Each file's modules, by number, in order.
    of: HashMap<String, Vec<usize>>,
}

impl Modules {
    /// Are the two files in one module? (A file not read yet: with any.)
    fn together(&self, a: &str, b: &str) -> bool {
        match (self.of.get(a), self.of.get(b)) {
            (Some(x), Some(y)) => a == b || x.iter().any(|m| y.contains(m)),
            _ => true,
        }
    }
}

/// A map's triggers read from its `war3map.wtg`, and the names (the
/// trigger editor's data) they were read with.
type Beside = (Arc<wtg_rs::Triggers>, Arc<Names>);

/// What a map's files name in World Editor's script: each name and its type.
type Placed = Arc<Vec<(String, &'static str)>>;

/// The map's files that name what World Editor's script declares.
const NAMING: [&str; 8] = ["war3map.w3r", "war3map.w3c", "war3map.w3s", "war3map.doo", "war3mapUnits.doo", "war3map.w3u", "war3map.w3t", "war3map.w3a"];

/// The id of a file on disk.
pub fn path_id(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Workspace {
    /// The workspace folders. Loads every project found in them.
    pub fn set_roots(&mut self, roots: Vec<PathBuf>) {
        self.roots = roots;
        self.sync_disk();
    }

    /// The editor opened a document. A file from a project not loaded yet
    /// loads that project too.
    pub fn open(&mut self, id: String, path: Option<PathBuf>, language: Language, version: i32, text: String) {
        let new_project = path
            .as_deref()
            .and_then(project::find_manifest)
            .is_some_and(|m| !self.manifests.contains(&m));
        // A custom script's text is JASS, or Lua in a Lua map.
        let language = match path.as_deref() {
            Some(p) if crate::customtext::is_custom_text_file(p) => crate::customtext::language(p),
            _ => language,
        };
        // The text stands for a file of the model with the same path (a
        // custom script opened as text, under the editor's own id): that
        // one leaves until the text is closed, and isn't loaded meanwhile
        // (a text open before its project is).
        if let Some(disk) = path.as_deref().map(path_id).filter(|d| *d != id)
            && self.files.get(&disk).is_none_or(|e| !e.open)
        {
            if self.files.contains_key(&disk) {
                self.remove(&disk);
            }
            self.shadowed.insert(id.clone(), disk);
        }
        // The text the model has: what it knows of the file stays.
        if let Some(entry) = self.files.get_mut(&id).filter(|e| e.doc.language == language && e.doc.text == text && e.doc.path == path) {
            entry.open = true;
            entry.doc.version = version;
            self.opened.insert(id);
            if new_project {
                self.sync_disk();
            }
            return;
        }
        let doc = Document::new(language, version, text, path);
        let entry = if self.is_game(&id) { Entry::game(doc, true) } else { Entry::new(doc, true) };
        self.files.insert(id.clone(), entry);
        self.dirty.insert(id);
        if new_project {
            self.sync_disk();
        }
    }

    pub fn edit(&mut self, id: &str, version: i32, changes: &[(crate::document::Range, String)]) {
        if let Some(entry) = self.files.get_mut(id).filter(|e| e.open) {
            for (range, text) in changes {
                entry.doc.apply(*range, text);
            }
            entry.doc.version = version;
            self.dirty.insert(id.to_string());
        }
        // A new `//! import`: what it leads to joins the model.
        if self.imports_unloaded(id) {
            self.sync_disk();
        }
    }

    /// Does file `id` import (`//! import`) a file the model hasn't?
    fn imports_unloaded(&self, id: &str) -> bool {
        let Some(e) = self.files.get(id).filter(|e| e.doc.language == Language::Jass && !e.game) else { return false };
        let Some(path) = e.doc.path.as_deref() else { return false };
        let root = e.project.as_deref();
        analysis::imports(&e.doc.text).iter().any(|(_, i)| analysis::import_target(path, i, root).is_some_and(|t| !self.files.contains_key(&path_id(&t))))
    }

    /// The editor switched the document's language; `None` means one the
    /// server doesn't analyze, which is the same as closing it.
    pub fn set_language(&mut self, id: &str, language: Option<Language>) {
        match language {
            Some(language) => {
                if let Some(entry) = self.files.get_mut(id) {
                    entry.doc.language = language;
                    self.dirty.insert(id.to_string());
                }
            }
            None => self.close(id),
        }
    }

    /// The editor closed a document. A project file goes back to its text
    /// on disk and stays in the model; anything else leaves it.
    pub fn close(&mut self, id: &str) {
        // A text that stood for a file of the model: the file comes back.
        if let Some(disk) = self.shadowed.remove(id) {
            self.remove(id);
            if self.member(Path::new(&disk)).is_some()
                && let Some(doc) = load(Path::new(&disk))
            {
                self.files.insert(disk.clone(), Entry::new(doc, false));
                self.dirty.insert(disk);
            }
            return;
        }
        let Some(entry) = self.files.get(id) else {
            return;
        };
        let path = entry.doc.path.clone();
        let game = self.is_game(id);
        // As it is on disk (not edited, or saved): what the model knows of
        // it stays.
        if let Some(path) = path.as_deref().filter(|p| game || self.member(p).is_some())
            && let Some(doc) = load(path)
            && self.same(id, &doc)
        {
            let entry = self.files.get_mut(id).expect("looked at");
            entry.open = false;
            entry.doc.version = doc.version;
            entry.tokens = Vec::new();
            self.opened.remove(id);
            self.republish.insert(id.to_string());
            return;
        }
        if game
            && let Some(doc) = path.as_deref().and_then(load)
        {
            self.files.insert(id.to_string(), Entry::game(doc, false));
            self.dirty.insert(id.to_string());
            return;
        }
        let member = path.filter(|p| self.member(p).is_some());
        match member.and_then(|p| load(&p)) {
            Some(doc) => {
                self.files.insert(id.to_string(), Entry::new(doc, false));
                self.dirty.insert(id.to_string());
            }
            None => self.remove(id),
        }
    }

    /// Is `doc` what the model has of file `id`, its text and language?
    fn same(&self, id: &str, doc: &Document) -> bool {
        self.files.get(id).is_some_and(|e| e.doc.language == doc.language && e.doc.text == doc.text)
    }

    /// Files changed on disk (created, modified or deleted). A manifest
    /// change reloads every project, since `sources` may have changed and
    /// settings apply to all files. A change to a game folder's archive or
    /// script (`game::affects`) reads its game files again. Open files keep
    /// the editor's text.

    /// The game's declarations `names` changed (`crate::declarations`:
    /// what they do, their descriptions): the files with any of them are
    /// read again. None: nothing is.
    pub fn declarations_changed(&mut self, names: &[String]) {
        if names.is_empty() {
            return;
        }
        let names: HashSet<&str> = names.iter().map(String::as_str).collect();
        let with: Vec<String> = self.files.iter().filter(|(_, e)| words(&e.doc.text).any(|w| names.contains(w))).map(|(id, _)| id.clone()).collect();
        self.redeclared |= !with.is_empty();
        self.dirty.extend(with);
    }

    pub fn disk_changed(&mut self, paths: &[PathBuf]) {
        self.assets_changed(paths);
        self.tables_changed(paths);
        // The game's metadata changed: check the object-data texts again.
        // A terrain file (or its map) changed: count its points again.
        let before = self.usage.len();
        self.usage.retain(|file, _| {
            let points = crate::text_form::points_of(&file.to_string_lossy()).map(PathBuf::from);
            !paths.iter().any(|p| file == p || file.starts_with(p) || points.as_ref() == Some(p))
        });
        if self.usage.len() != before {
            let texts = self.files.iter().filter(|(_, e)| e.usage.is_some());
            let ids: Vec<String> = texts.map(|(id, _)| id.clone()).collect();
            self.dirty.extend(ids);
        }
        // What a build makes of a map: made again when a file of its
        // project (but code: it's made without it) or of its roots changed.
        let code = |p: &PathBuf| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["j", "zn", "lua", "as"].contains(&e.to_ascii_lowercase().as_str()));
        if let Ok(mut made) = self.made.lock() {
            made.retain(|root, (roots, _)| !paths.iter().filter(|p| !code(p)).any(|p| p.starts_with(root) || roots.iter().any(|r| p.starts_with(r) || r.starts_with(p))));
        }
        // The layers a file or root of theirs changed in: opened again
        // when asked.
        self.layers.retain(|lookup, _| !paths.iter().any(|p| lookup.affected_by(p, |folder, path| path.starts_with(folder))));
        // The names changed: show the texts' hints again.
        if self.names.disk_changed(paths) {
            let texts = self.files.iter().filter(|(_, e)| e.names.is_some());
            let ids: Vec<String> = texts.map(|(id, _)| id.clone()).collect();
            self.dirty.extend(ids);
        }
        if self.objects.disk_changed(paths) {
            let texts = self.files.iter().filter(|(_, e)| {
                e.doc.language == Language::Bni
                    && e.doc.path.as_deref().is_some_and(|p| crate::text_form::kind_of(&p.to_string_lossy()).is_some())
            });
            let ids: Vec<String> = texts.map(|(id, _)| id.clone()).collect();
            self.dirty.extend(ids);
        }
        if paths.iter().any(|p| project::is_manifest(p)) {
            self.sync_disk();
            self.dirty.extend(self.files.keys().cloned());
            return;
        }
        // A folder a project names (`sources=`, `root=`) made or removed:
        // the project's files found again, its manifest checked again
        // ("source path 'src' does not exist" gone).
        if paths.iter().any(|p| self.names_folder(p)) {
            self.sync_disk();
            self.dirty.extend(self.files.keys().cloned());
            return;
        }

        // A game folder's archive or script changed: the game files of
        // every set of folders with it in are read again.
        let mut game_changed = false;
        for path in paths {
            let stale: Vec<crate::game::Lookup> =
                self.games.keys().filter(|lookup| lookup.scripts_affected_by(path)).cloned().collect();
            for stack in stale {
                self.games.remove(&stack);
                game_changed = true;
            }
        }
        if game_changed {
            self.sync_disk();
        }
        for path in paths {
            if self.is_game(&path_id(path)) || crate::game::is_archive_name(path) {
                continue;
            }
            if map::is_map_name(path) {
                self.reload_map(path);
                continue;
            }
            let id = path_id(path);
            if self.files.get(&id).is_some_and(|e| e.open) || self.is_shadowed(&id) {
                continue;
            }
            match self.member(path).and_then(|_| load(path)) {
                // (Written again as it was: nothing changed.)
                Some(doc) if self.same(&id, &doc) => {}
                Some(doc) => {
                    self.files.insert(id.clone(), Entry::new(doc, false));
                    self.dirty.insert(id);
                }
                None => {
                    if self.files.contains_key(&id) {
                        self.remove(&id);
                    }
                }
            }
        }
        // A file that now imports what the model hasn't: the model grows.
        if paths.iter().any(|p| self.imports_unloaded(&path_id(p))) {
            self.sync_disk();
        }
    }

    /// Every file's diagnostics said again by the next
    /// [`Self::take_reports`], changed or not (a model kept between
    /// questions asked for all of them: the MCP server's `code_check`).
    pub fn republish_all(&mut self) {
        self.republish.extend(self.files.keys().cloned());
    }

    /// Is the model empty of work?
    pub fn is_idle(&self) -> bool {
        self.dirty.is_empty() && self.opened.is_empty() && self.cleared.is_empty() && self.republish.is_empty()
    }

    /// AngelScript's compiler run as a process (`program as-worker`), not
    /// a thread: what the editor's server does.
    pub fn compiler_process(&mut self, program: PathBuf) {
        self.as_workers.set_spawn(crate::as_worker::Spawn::Process(program));
    }

    /// Called when a build of AngelScript's compiler is done (from its
    /// thread): the server's loop woken.
    pub fn on_background(&mut self, notify: Arc<dyn Fn() + Send + Sync>) {
        self.as_workers.set_notify(notify);
    }

    /// What AngelScript's compiler said since, put in its files (those
    /// whose problems changed reported again).
    pub fn poll_background(&mut self) {
        let done = self.as_workers.take();
        self.compiled(done);
    }

    /// [`take_reports`](Self::take_reports), then again once AngelScript's
    /// compiler is done: every file's report with what it says (the newest
    /// of each file). For one answer of everything (`wc3 mcp`, tests).
    pub fn take_reports_waiting(&mut self) -> Vec<ServerMsg> {
        let mut out = self.take_reports();
        let done = self.as_workers.wait();
        self.compiled(done);
        for msg in self.take_reports() {
            if let ServerMsg::File { id, .. } = &msg
                && let Some(at) = out.iter().position(|m| matches!(m, ServerMsg::File { id: i, .. } if i == id))
            {
                out[at] = msg;
            } else {
                out.push(msg);
            }
        }
        out
    }

    /// Builds done: each map's AngelScript files with what was said in them.
    fn compiled(&mut self, done: Vec<crate::as_worker::Done>) {
        for d in done {
            let mine: Vec<(String, PathBuf)> = self
                .files
                .iter()
                .filter(|(_, e)| !e.game && e.doc.language == Language::AngelScript)
                .filter_map(|(id, e)| Some((id.clone(), e.doc.path.clone()?)))
                .collect();
            for (id, path) in mine {
                if self.lookup(&path) != d.lookup {
                    continue;
                }
                let e = self.files.get_mut(&id).expect("listed");
                let said = crate::angelscript::diagnostics(&d.messages, &path.to_string_lossy(), &e.doc.text);
                if e.compiler != said {
                    e.compiler = said;
                    self.republish.insert(id);
                }
            }
        }
    }

    /// Analyzes every changed file, in parallel, keeps its symbols for the
    /// index, and returns the reports in a stable order: cleared files
    /// first (empty reports), then the rest by id. Files not open in the
    /// editor get diagnostics only: tokens are for highlighting what's on
    /// screen.
    pub fn take_reports(&mut self) -> Vec<ServerMsg> {
        let cleared = std::mem::take(&mut self.cleared);
        // A map's that is apart: nothing else saw it.
        let left = cleared.iter().any(|id| map::split(Path::new(id)).is_none_or(|(m, _)| self.maps.contains_key(m)));
        let mut out: Vec<ServerMsg> = cleared
            .into_iter()
            .map(|id| ServerMsg::File { id, version: 0, diagnostics: Vec::new(), tokens: Vec::new(), generated: false })
            .collect();

        let mut ids: Vec<String> = std::mem::take(&mut self.dirty).into_iter().collect();
        // Custom scripts whose triggers aren't open: those read again when
        // they changed, and the scripts with them.
        ids.extend(self.refresh_triggers_beside());
        // A map's triggers changed: its custom script is read again (the
        // code of a trigger turned off isn't code).
        let scripts: Vec<String> = ids.iter().filter_map(|id| self.custom_script_id_beside(id)).collect();
        ids.extend(scripts);
        // An AngelScript file whose types changed (a class added ...): its
        // map's other AngelScript files read again (as-rs asks the types).
        ids.extend(self.as_types_changed(&ids));
        // A file that declares textmacros changed: the files that run
        // textmacros are read again (what they make may have changed).
        if ids.iter().any(|id| self.files.get(id).is_some_and(|e| e.doc.text.contains("//! textmacro"))) {
            let users: Vec<String> = self.files.iter().filter(|(_, e)| !e.game && e.doc.text.contains("runtextmacro")).map(|(id, _)| id.clone()).collect();
            ids.extend(users);
        }
        // A file included or imported changed: the files it's put into
        // are read again (their text has it).
        let changed: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let units: Vec<String> = self
            .files
            .iter()
            .filter(|(_, e)| e.expansion.as_ref().is_some_and(|x| x.map.expansions.iter().any(|ex| (ex.name.starts_with("include ") || ex.name.starts_with("import ")) && changed.contains(ex.defined.file.as_str()))))
            .map(|(id, _)| id.clone())
            .collect();
        ids.extend(units);
        ids.sort();
        ids.dedup();
        // Opened as they were: read for their highlighting alone, what
        // else is known of them and of the others stays.
        let opened: HashSet<String> = std::mem::take(&mut self.opened).into_iter().filter(|id| ids.binary_search(id).is_err() && self.files.contains_key(id)).collect();
        ids.extend(opened.iter().cloned());
        let busy = crate::status::busy("Reading the projects' settings and the game's data");
        let settings: Vec<Settings> = ids
            .iter()
            .map(|id| {
                let Some(path) = self.files.get(id).and_then(|e| e.doc.path.clone()) else {
                    return (None, None);
                };
                let bni = self.files[id].doc.language == Language::Bni;
                let objects = bni.then(|| self.object_metadata(&path)).flatten();
                if bni && crate::hints::has_names(&path) {
                    let names = self.names(&path);
                    let usage = crate::terrain::is_terrain_file(&path).then(|| self.terrain_usage(&path)).flatten();
                    let entry = self.files.get_mut(id).expect("listed");
                    entry.names = Some(names);
                    entry.usage = usage;
                }
                (self.settings_for(&path), objects)
            })
            .collect();
        drop(busy);
        let as_types = self.as_types(&ids);
        let natives = Arc::clone(&self.natives);
        let mut jobs: Vec<Job> = Vec::new();
        for (id, (project, objects)) in ids.iter().zip(settings) {
            if let Some(entry) = self.files.get(id) {
                jobs.push((id, entry, project, objects));
            }
        }
        // A custom script, its code that isn't code left out (see `custom_script_read`).
        let _busy = crate::status::busy(match jobs.as_slice() {
            [(id, ..)] => format!("Analyzing {}", crate::status::name(Path::new(id.as_str()))),
            jobs => format!("Analyzing {} files", jobs.len()),
        });
        let read: HashMap<String, Document> = jobs.iter().filter_map(|(id, _, _, _)| Some(((*id).clone(), self.custom_script_read(id)?))).collect();
        // vJASS files that run textmacros: read through them, with the
        // textmacros of their project's files (the build's engine).
        let mut macro_files: HashMap<(Option<PathBuf>, Option<PathBuf>), Vec<(String, String)>> = HashMap::new();
        let mut expansions: HashMap<String, Arc<analysis::Expanded>> = HashMap::new();
        for (id, entry, project, _) in &jobs {
            let doc = read.get(*id).unwrap_or(&entry.doc);
            if entry.game || doc.language != Language::Jass || analysis::jass_dialect(doc, project.as_deref()) == jass_rs::Dialect::Strict {
                continue;
            }
            let cjass = Project::file_settings(project.as_deref(), &doc.text, doc.language).0.cjass_on();
            let vjass = analysis::jass_dialect(doc, project.as_deref()) == jass_rs::Dialect::VJass;
            let textmacros = doc.text.contains("runtextmacro") && vjass;
            // `//! import`: its file's text in place (JassHelper's).
            let imports = vjass && doc.text.contains("//! import") && !wc3_build::preprocess::imports(&doc.text, false).is_empty();
            if !cjass && !textmacros && !imports {
                continue;
            }
            let root = project.as_ref().map(|p| p.root.clone());
            let map = self.apart_of(entry).map(Path::to_path_buf);
            let files = macro_files.entry((root.clone(), map.clone())).or_insert_with(|| {
                self.files
                    .iter()
                    .filter(|(_, e)| self.apart_of(e) == map.as_deref())
                    .filter(|(_, e)| !e.game && e.doc.language == Language::Jass && e.doc.text.contains("//! textmacro"))
                    // Of the same project: the nearest manifest above it, or
                    // the project that imports it.
                    .filter(|(_, e)| {
                        let path = e.doc.path.as_deref();
                        let manifest = path.and_then(|p| self.imported.get(p).cloned()).or_else(|| path.and_then(project::find_manifest));
                        manifest.and_then(|m| m.parent().map(Path::to_path_buf)) == root
                    })
                    .map(|(fid, e)| (fid.clone(), e.doc.text.clone()))
                    .collect()
            });
            // An included or imported file open: its text as it's edited.
            let opened = |p: &Path| self.files.get(&path_id(p)).filter(|e| e.open).map(|e| e.doc.text.clone());
            if let Some(e) = analysis::read_through(doc, id, files, project.as_deref(), &opened) {
                expansions.insert((*id).clone(), Arc::new(e));
            }
        }
        let around = Arc::clone(&self.around);
        let results = parallel_map(&jobs, |(id, entry, project, objects)| {
            let _busy = crate::status::busy(id.as_str());
            let doc = read.get(*id).unwrap_or(&entry.doc);
            let a = analysis::analyze_with(doc, project.as_deref(), entry.open, objects.as_deref(), expansions.get(*id).map(|e| e.as_ref()), &around, analysis::Seen { as_types: as_types.get(*id).map(|t| t.as_ref()), natives: Some(natives.as_ref()), view: is_view(id) });
            let blocks = crate::blocks::Blocks::of(&doc.text, doc.language, analysis::jass_dialect(doc, project.as_deref()), doc.version, &a.symbols);
            ((*id).clone(), entry.doc.version, (a, blocks))
        });
        // A view of code (what a build makes, a file without it, what
        // textmacros make): highlighted, its problems the file's own.
        let quiet: HashSet<String> = ids.iter().filter(|id| self.is_map_script(id) || is_view(id)).cloned().collect();
        let built: HashSet<String> = ids.iter().filter(|id| self.files.get(*id).is_some_and(|e| is_built_script(&e.doc, self.map_of(id).is_some()))).cloned().collect();
        let mut roots: HashMap<String, Option<Arc<Project>>> = jobs.iter().map(|(id, _, p, _)| ((*id).clone(), p.clone())).collect();
        let mut objects: HashMap<String, Option<Arc<Metadata>>> =
            jobs.iter().map(|(id, _, _, o)| ((*id).clone(), o.clone())).collect();
        // What any file declares for the others changed (or files left):
        // every JASS file's names are checked again, else the analyzed ones'.
        let mut changed = left || std::mem::take(&mut self.redeclared);
        // The maps that are apart whose files were: their own files alone see it.
        let mut maps_changed: HashSet<PathBuf> = HashSet::new();
        // The names declared otherwise than before (functions, globals):
        // the files that name one are checked again, no other.
        let mut redeclared: HashSet<String> = HashSet::new();
        let mut analyzed = Vec::new();
        // The files whose macros' problems may have changed: said again.
        let mut macro_files: Vec<String> = Vec::new();
        for (id, _, (mut a, blocks)) in results {
            let apart = self.apart(&id).map(Path::to_path_buf);
            if let Some(entry) = self.files.get_mut(&id) {
                if opened.contains(&id) {
                    entry.tokens = a.tokens;
                    self.republish.insert(id);
                    continue;
                }
                entry.blocks = Arc::new(blocks);
                entry.own_symbols = a.symbols.len();
                entry.symbols = a.symbols;
                entry.literals = a.literals;
                entry.settings = roots.remove(&id).flatten();
                entry.project = entry.settings.as_ref().map(|p| p.root.clone());
                entry.objects = objects.remove(&id).flatten();
                entry.generated = !entry.game && entry.doc.path.as_deref().is_some_and(|p| Project::is_generated(entry.settings.as_deref(), p));
                entry.strict = !entry.game
                    && entry.doc.language == Language::Jass
                    && analysis::jass_dialect(&entry.doc, entry.settings.as_deref()) == jass_rs::Dialect::Strict;
                if entry.game || quiet.contains(&id) || self.included.contains(&id) {
                    a.diagnostics.clear();
                }
                // A map's own script (`war3map.j` inside a map): World
                // Editor's (or a build's) writing, not the user's to tidy:
                // its style isn't said (empty branches World Editor always
                // writes, locals it leaves unused); what's wrong still is.
                if built.contains(&id) {
                    a.diagnostics.retain(|d| !matches!(d.rule, parser_rs::rule::EMPTY_BRANCH | parser_rs::rule::UNUSED_LOCAL));
                }
                entry.facts = Default::default();
                entry.wrapper_calls = Default::default();
                // While it's being typed in it may not parse: what it
                // declared stays (else each such moment all that use it
                // would be checked, and say it's gone).
                let mut declares = a.declarations;
                if a.program.is_some() {
                    entry.parsed = declares.clone();
                } else if entry.doc.language == Language::Jass
                    && let (Some(was), Some(now)) = (&entry.parsed, &declares)
                {
                    let mut d = (**was).clone();
                    for n in now.others.iter().filter(|n| !was.functions.contains_key(*n) && !was.globals.contains_key(*n) && !was.types.contains_key(*n)) {
                        d.name(n.clone());
                    }
                    declares = Some(Arc::new(d));
                }
                let declares = if self.included.contains(&id) { None } else { declares };
                match (&entry.declarations, &declares) {
                    _ if apart.is_some() => maps_changed.extend(apart),
                    (Some(was), Some(now)) => match was.changed(now) {
                        Some(names) => redeclared.extend(names),
                        None => changed = true,
                    },
                    (was, now) => changed |= was.is_some() != now.is_some(),
                }
                entry.program = a.program;
                entry.expansion = expansions.remove(&id);
                entry.declarations = declares;
                entry.own = a.diagnostics;
                macro_files.extend(entry.macro_own.iter().chain(&a.macro_found).map(|m| m.file.clone()));
                entry.macro_own = a.macro_found;
                entry.tokens = a.tokens;
                analyzed.push(id);
            }
        }
        // The natives seen changed (the game's scripts, UjAPI's, read): the
        // open files of code highlighted again with them.
        let seen = self.natives_seen();
        if seen != *self.natives {
            self.natives = Arc::new(seen);
            let open: Vec<String> = self.files.iter().filter(|(_, e)| e.open && matches!(e.doc.language, Language::Jass | Language::Zinc | Language::Lua | Language::AngelScript)).map(|(id, _)| id.clone()).collect();
            self.dirty.extend(open);
        }
        // cJass's includes: the files put into others aren't read alone. A
        // file in an include cycle is a unit of its own (none of them is
        // put into a file outside it): each says the cycle.
        let edges: HashMap<String, HashSet<String>> = self
            .files
            .iter()
            .filter_map(|(id, e)| Some((id.clone(), e.expansion.as_ref()?)))
            .map(|(id, x)| (id, x.map.expansions.iter().filter(|e| e.name.starts_with("include ") || e.name.starts_with("import ")).map(|e| e.defined.file.clone()).collect()))
            .collect();
        let reaches = |from: &str, to: &str| {
            let mut seen: HashSet<&str> = HashSet::new();
            let mut stack = vec![from];
            while let Some(f) = stack.pop() {
                if f == to {
                    return true;
                }
                if seen.insert(f) {
                    stack.extend(edges.get(f).into_iter().flatten().map(String::as_str));
                }
            }
            false
        };
        let included: HashSet<String> = edges
            .iter()
            .flat_map(|(by, to)| to.iter().filter(move |f| *f != by).map(move |f| (by, f)))
            .filter(|(by, f)| !reaches(f, by))
            .map(|(_, f)| f.clone())
            .collect();
        for id in included.iter().filter(|id| !self.included.contains(*id)) {
            if let Some(e) = self.files.get_mut(id) {
                e.own.clear();
                e.named.clear();
                e.declarations = None;
                e.program = None;
                changed = true;
                analyzed.push(id.clone());
            }
        }
        for id in self.included.iter().filter(|id| !included.contains(*id)) {
            self.dirty.insert(id.clone());
        }
        self.included = included;
        // The modules' structs: changed (a struct of another file, what it
        // implements), the files declaring modules read again.
        let around = Arc::new(self.module_around());
        if *around != *self.around {
            self.around = around;
            let modules: Vec<String> = self.files.iter().filter(|(_, e)| e.declarations.as_ref().is_some_and(|d| !d.modules.is_empty())).map(|(id, _)| id.clone()).collect();
            self.dirty.extend(modules);
        }
        // A view's names aren't checked: its problems are its file's.
        let recheck: Vec<String> = if changed {
            self.files.iter().filter(|(id, e)| e.program.is_some() && !is_view(id)).map(|(id, _)| id.clone()).collect()
        } else {
            let same_map: Vec<&String> = if maps_changed.is_empty() { Vec::new() } else { self.files.iter().filter(|(_, e)| e.map.as_ref().is_some_and(|m| maps_changed.contains(m))).map(|(id, _)| id).collect() };
            let done: HashSet<&String> = analyzed.iter().chain(same_map).collect();
            let code: Vec<(&String, &Entry)> = self.files.iter().filter(|(id, e)| e.program.is_some() && !is_view(id) && (done.contains(id) || !redeclared.is_empty())).collect();
            // (What its textmacros and macros make names them too.)
            let names_one = |e: &Entry| words(&e.doc.text).chain(e.expansion.iter().flat_map(|x| words(&x.map.text))).any(|w| redeclared.contains(w));
            let named = parallel_map(&code, |(id, e)| done.contains(id) || names_one(e));
            code.into_iter().zip(named).filter(|(_, n)| *n).map(|((id, _), _)| id.clone()).collect()
        };
        drop(_busy);
        let _busy = crate::status::busy(format!("Checking names in {} files", recheck.len()));
        let mut named = self.check_names(&recheck);
        // Objects' ids, files and frames where a declaration says one
        // goes: are they there?
        // A function of the code that a build makes too (`made-by-build`).
        for (id, found) in self.check_made(&recheck) {
            match named.iter_mut().find(|n| n.0 == id) {
                Some(n) => n.1.extend(found),
                None => named.push((id, found, Vec::new())),
            }
        }
        for (id, found) in self.check_arguments(&recheck) {
            match named.iter_mut().find(|n| n.0 == id) {
                Some(n) => n.1.extend(found),
                None => named.push((id, found, Vec::new())),
            }
        }
        drop(_busy);
        // Code's strings that name a frame or a key: again for the code
        // analyzed, and for all of it when what's declared may have
        // changed (a frame file analyzed, or files left).
        let frames_changed = changed || analyzed.iter().any(|id| self.files.get(id).is_some_and(|e| e.doc.language == Language::Fdf));
        let relink: Vec<String> = self
            .files
            .iter()
            .filter(|(id, e)| !e.game && (!e.literals.is_empty() || e.symbols.len() > e.own_symbols) && (frames_changed || analyzed.contains(*id)))
            .map(|(id, _)| id.clone())
            .collect();
        let _busy = crate::status::busy(format!("Linking strings in {} files", relink.len()));
        self.link_strings(&relink);
        drop(_busy);
        // A frame file analyzed (what it declares may have changed), or
        // files left: every frame file's inherited frames are checked again.
        let frame_file = |e: &Entry| matches!(e.doc.language, Language::Fdf | Language::Toc);
        let frames: Vec<String> = if changed || analyzed.iter().any(|id| self.files.get(id).is_some_and(frame_file)) {
            self.files.iter().filter(|(_, e)| frame_file(e)).map(|(id, _)| id.clone()).collect()
        } else {
            Vec::new()
        };
        let _busy = crate::status::busy(format!("Checking frames in {} files", frames.len()));
        named.extend(self.check_frames(&frames).into_iter().map(|(id, d)| (id, d, Vec::new())));
        drop(_busy);
        // An AngelScript file analyzed: its map's script built again by
        // AngelScript's compiler, in its worker (what it says comes back
        // later: `poll_background`).
        self.check_angelscript(&analyzed);
        let analyzed: HashSet<String> = analyzed.into_iter().collect();
        let mut ids: Vec<String> = analyzed.iter().cloned().collect();
        for (id, diags, at_macros) in named {
            let entry = self.files.get_mut(&id).expect("checked");
            // Sent again only when they changed.
            if entry.named != diags && !analyzed.contains(&id) {
                ids.push(id.clone());
            }
            entry.named = diags;
            if entry.macro_named != at_macros {
                macro_files.extend(entry.macro_named.iter().chain(&at_macros).map(|m| m.file.clone()));
            }
            entry.macro_named = at_macros;
        }
        ids.extend(macro_files.into_iter().filter(|f| self.files.contains_key(f)));
        // Functions and globals nothing uses (`unused-function`,
        // `unused-global`): every file of code again when some code was
        // analyzed (a use in one is another's).
        if !analyzed.is_empty() {
            // Only maps that are apart analyzed: a use in them is theirs.
            let maps: Option<HashSet<&Path>> = analyzed.iter().map(|id| self.apart(id)).collect();
            let code: Vec<String> = self
                .files
                .iter()
                .filter(|(id, e)| e.program.is_some() && !is_view(id) && maps.as_ref().is_none_or(|m| e.map.as_deref().is_some_and(|x| m.contains(x))))
                .map(|(id, _)| id.clone())
                .collect();
            let _busy = crate::status::busy(format!("Finding what's unused in {} files", code.len()));
            for (id, found) in self.check_unused(&code) {
                let entry = self.files.get_mut(&id).expect("checked");
                if entry.unused != found {
                    entry.unused = found;
                    ids.push(id);
                }
            }
        }
        // The scripts roots have that a build makes anew: asked again when
        // what they'd be made of may have changed.
        let of_a_build = |e: &Entry| e.doc.path.as_deref().and_then(|p| p.extension()).is_some_and(|x| ["wtg", "wct", "trg", "bni"].iter().any(|k| x.eq_ignore_ascii_case(k)));
        if changed || analyzed.iter().any(|id| self.files.get(id).is_some_and(|e| e.generated || of_a_build(e))) {
            ids.extend(self.check_remade());
        }
        self.poll_background();
        ids.extend(std::mem::take(&mut self.republish).into_iter().filter(|f| self.files.contains_key(f)));
        ids.sort();
        ids.dedup();
        for id in ids {
            let e = &self.files[&id];
            // AngelScript's compiler's errors on a line where as-rs says
            // one: left out (the same problem said once, ours). One of the
            // compiler's alone is a case as-rs doesn't catch.
            let ours: HashSet<u32> = e.own.iter().filter(|d| d.level == parser_rs::Level::Error).map(|d| d.range.start.line).collect();
            if e.remade {
                out.push(ServerMsg::File { id: id.clone(), version: e.doc.version, diagnostics: Vec::new(), tokens: e.tokens.clone(), generated: e.generated });
                continue;
            }
            let mut diagnostics = e.own.clone();
            diagnostics.extend(e.named.iter().cloned());
            diagnostics.extend(e.unused.iter().cloned());
            diagnostics.extend(e.compiler.iter().filter(|d| d.level != parser_rs::Level::Error || !ours.contains(&d.range.start.line)).cloned());
            // The problems its textmacros' bodies cause where they're used.
            diagnostics.extend(self.macro_diagnostics(&id));
            // What its `@lint-ignore`s suppress, of both.
            let mut diagnostics = analysis::suppress(&e.doc, e.settings.as_deref(), diagnostics);
            diagnostics.sort_by_key(|d| (d.range.start.line, d.range.start.character));
            out.push(ServerMsg::File { id: id.clone(), version: e.doc.version, diagnostics, tokens: e.tokens.clone(), generated: e.generated });
        }
        out
    }

    /// The maps of the AngelScript files `ids` (each project's lookup)
    /// built by AngelScript's own compiler, each in its worker (its
    /// natives read again: a changed one registered again). A file's text
    /// is the editor's when it's in the model.
    fn check_angelscript(&mut self, ids: &[String]) {
        let mut lookups: Vec<(crate::game::Lookup, PathBuf)> = Vec::new();
        let is_as = |e: &Entry| !e.game && e.doc.language == Language::AngelScript;
        for id in ids {
            let Some(e) = self.files.get(id) else { continue };
            let Some(path) = e.doc.path.clone() else { continue };
            // An AngelScript file, or one of the natives' JASS files of
            // its project (`[as] natives=`, else the game's): its map's
            // script built again (a changed native registered again).
            let path = if is_as(e) {
                path
            } else {
                let names = self.settings_for(&path).map(|p| p.as_natives.clone()).filter(|n| !n.is_empty());
                let names: Vec<String> = names.unwrap_or_else(|| crate::angelscript::NATIVES.iter().map(|n| n.to_string()).collect());
                let at = path.to_string_lossy().replace('/', "\\").to_lowercase();
                if !names.iter().any(|n| at.ends_with(&format!("\\{}", n.to_lowercase()))) {
                    continue;
                }
                // The map's own AngelScript file stands for it.
                let lookup = self.lookup(&path);
                let scripts: Vec<PathBuf> = self.files.values().filter(|e| is_as(e)).filter_map(|e| e.doc.path.clone()).collect();
                let Some(script) = scripts.into_iter().find(|p| self.lookup(p) == lookup) else { continue };
                script
            };
            let lookup = self.lookup(&path);
            if lookup != crate::game::Lookup::default() && !lookups.iter().any(|(l, _)| *l == lookup) {
                lookups.push((lookup, path));
            }
        }
        for (lookup, first) in lookups {
            let read = self.as_reader(&lookup);
            let Some((script_name, script)) = crate::angelscript::SCRIPTS.iter().find_map(|n| read(n).map(|s| (n.to_string(), s))) else { continue };
            let natives = self.as_natives(&first, &read);
            // One script with what a build makes: its names known. (Its
            // section is no file's: what's said of it is no one's.)
            let (script, script_name) = match self.made_beside(&first, &lookup) {
                Some(made) => {
                    let name = script_name.replace('\\', "\\\\");
                    ((MADE_BESIDE.to_string(), format!("#include \"{name}\"\n{made}")), MADE_BESIDE.to_string())
                }
                None => (script, script_name),
            };
            self.as_workers.submit(&lookup, crate::as_worker::Job { natives, script, script_name, read: Box::new(read) });
        }
    }

    /// What a build of `script=as` makes that the AngelScript file `path`
    /// sees, as declarations (`angelscript::made_declared`): what the map
    /// places and names, the triggers' and the project's JASS, `Blizzard.j`.
    /// `None` where a build makes no one script of them.
    fn made_beside(&self, path: &Path, lookup: &crate::game::Lookup) -> Option<String> {
        let id = path_id(path);
        let settings = self.files.get(&id)?.settings.clone()?;
        if settings.roots.is_empty() || settings.build_named(None).is_none_or(|b| b.script != wc3_build::jass::Script::AngelScript) {
            return None;
        }
        let placed = self.placed_declarations(&settings);
        let (mut all, mut types, mut own) = (Vec::new(), HashSet::new(), HashSet::new());
        all.extend(placed.as_deref());
        for fid in self.games.get(lookup).into_iter().flatten() {
            let Some(d) = self.files.get(fid).and_then(|e| e.declarations.as_deref()) else { continue };
            match crate::game::Script::of(Path::new(fid)) {
                Some(crate::game::Script::Common) => types.extend(d.types.keys().cloned()),
                Some(crate::game::Script::Blizzard) => all.push(d),
                _ => {}
            }
        }
        for e in self.files.values().filter(|e| !e.game && !e.strict && e.project.as_ref() == Some(&settings.root)) {
            match e.doc.language {
                Language::AngelScript => own.extend(as_rs::symbols(&e.doc.text).into_iter().filter(|o| o.declaration && o.namespace.is_empty() && o.scope == parser_rs::Scope::Project).map(|o| o.name)),
                _ => all.extend(e.declarations.as_deref()),
            }
        }
        types.insert("handle".into());
        Some(crate::angelscript::made_declared(&all, &types, &own))
    }

    /// The map `lookup`'s files read for AngelScript (its roots, then the
    /// game): a file's section name (its path when it's on disk) and its
    /// text, the editor's when the file's an AngelScript file in the model.
    fn as_reader(&mut self, lookup: &crate::game::Lookup) -> impl Fn(&str) -> Option<(String, String)> + Send + use<> {
        let game = self.layers.entry(lookup.clone()).or_insert_with(|| Arc::new(lookup.open().0)).clone();
        let texts: HashMap<String, String> = self.files.iter().filter(|(_, e)| !e.game && e.doc.language == Language::AngelScript).map(|(id, e)| (id.clone(), e.doc.text.clone())).collect();
        move |name: &str| -> Option<(String, String)> {
            let (bytes, source) = game.read(name)?;
            match source {
                crate::game::Source::File(p) => {
                    let text = texts.get(&path_id(&p)).cloned();
                    Some((p.to_string_lossy().into_owned(), text.unwrap_or_else(|| crate::document::decode(bytes))))
                }
                _ => Some((name.to_string(), crate::document::decode(bytes))),
            }
        }
    }

    /// The natives' JASS files of the project of `path` (`[as] natives=`,
    /// else the game's), read by `read`: name, text.
    fn as_natives(&mut self, path: &Path, read: &dyn Fn(&str) -> Option<(String, String)>) -> Vec<(String, String)> {
        let names = self.settings_for(path).map(|p| p.as_natives.clone()).unwrap_or_default();
        let names: Vec<String> = if names.is_empty() { crate::angelscript::NATIVES.iter().map(|n| n.to_string()).collect() } else { names };
        let mut natives = names.iter().filter_map(|n| read(n)).collect();
        crate::jvm::beside(&mut natives, self.settings_for(path).as_deref());
        natives
    }

    /// Of the files `ids`, the AngelScript ones whose declared types
    /// changed since they were read (each kept in its entry): the other
    /// AngelScript files of their maps.
    fn as_types_changed(&mut self, ids: &[String]) -> Vec<String> {
        let mut maps = Vec::new();
        for id in ids {
            let Some(e) = self.files.get_mut(id).filter(|e| !e.game && e.doc.language == Language::AngelScript) else { continue };
            let declared = as_rs::declared_types(&e.doc.text);
            e.includes = as_rs::includes(&e.doc.text).into_iter().map(|(name, _)| name).collect();
            e.usings = as_rs::usings(&e.doc.text);
            if e.declared_types != declared {
                e.declared_types = declared;
                if let Some(p) = e.doc.path.clone() {
                    maps.push(p);
                }
            }
        }
        let moved = self.link_angelscript();
        let maps: Vec<crate::game::Lookup> = maps.iter().map(|p| self.lookup(p)).filter(|l| *l != crate::game::Lookup::default()).collect();
        if maps.is_empty() {
            return moved;
        }
        let others: Vec<(String, PathBuf)> = self.files.iter().filter(|(id, e)| !e.game && e.doc.language == Language::AngelScript && !ids.contains(id)).filter_map(|(id, e)| Some((id.clone(), e.doc.path.clone()?))).collect();
        others.into_iter().filter(|(id, p)| moved.contains(id) || maps.contains(&self.lookup(p))).map(|(id, _)| id).collect()
    }

    /// The AngelScript files put in their modules again ([`Modules`]) when
    /// what one includes, its settings or the files themselves changed: the
    /// files now in others than before.
    fn link_angelscript(&mut self) -> Vec<String> {
        let mut files: Vec<(String, PathBuf)> = self.files.iter().filter(|(_, e)| !e.game && e.doc.language == Language::AngelScript).filter_map(|(id, e)| Some((id.clone(), e.doc.path.clone()?))).collect();
        files.sort();
        let settings: Vec<Option<Arc<Project>>> = files.iter().map(|(_, p)| self.settings_for(p)).collect();
        let made_of = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for ((id, _), s) in files.iter().zip(&settings) {
                (id, &self.files[id].includes, s.as_ref().map(|s| Arc::as_ptr(s) as usize)).hash(&mut h);
            }
            h.finish()
        };
        if self.as_modules.made_of == made_of {
            return Vec::new();
        }
        let at: HashMap<String, usize> = files.iter().enumerate().map(|(i, (id, _))| (id.to_lowercase(), i)).collect();
        let includes: Vec<Vec<usize>> = files
            .iter()
            .zip(&settings)
            .map(|((id, _), s)| self.files[id].includes.iter().filter_map(|i| at.get(&self.as_included_by(id, i, s.as_deref())?.to_lowercase()).copied()).collect())
            .collect();
        let mut included = vec![false; files.len()];
        for (i, to) in includes.iter().enumerate() {
            to.iter().filter(|t| **t != i).for_each(|t| included[*t] = true);
        }
        // The scripts: what the game begins at, and what nothing includes;
        // then the first of each circle none of them reaches.
        let script = |i: usize| files[i].1.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.as"));
        let (first, rest): (Vec<usize>, Vec<usize>) = (0..files.len()).partition(|&i| script(i) || !included[i]);
        let mut of: Vec<Vec<usize>> = vec![Vec::new(); files.len()];
        for (n, &root) in first.iter().chain(&rest).enumerate() {
            if n >= first.len() && !of[root].is_empty() {
                continue;
            }
            let mut left = vec![root];
            while let Some(i) = left.pop() {
                if of[i].last() != Some(&n) {
                    of[i].push(n);
                    left.extend(&includes[i]);
                }
            }
        }
        let of: HashMap<String, Vec<usize>> = files.into_iter().map(|(id, _)| id).zip(of).collect();
        // Which files each sees: a number alone says nothing (they shift).
        let groups = |of: &HashMap<String, Vec<usize>>| {
            let mut by: HashMap<usize, Vec<String>> = HashMap::new();
            for (id, ms) in of {
                ms.iter().for_each(|m| by.entry(*m).or_default().push(id.clone()));
            }
            by.values_mut().for_each(|v| v.sort());
            by
        };
        let (was, now) = (groups(&self.as_modules.of), groups(&of));
        let seen = |of: &HashMap<String, Vec<usize>>, by: &HashMap<usize, Vec<String>>, id: &str| -> Vec<Vec<String>> {
            let mut v: Vec<Vec<String>> = of.get(id).into_iter().flatten().map(|m| by[m].clone()).collect();
            v.sort();
            v
        };
        let moved = of.keys().filter(|id| seen(&of, &now, id) != seen(&self.as_modules.of, &was, id)).cloned().collect();
        self.as_modules = Modules { made_of, of };
        moved
    }

    /// The namespaces `ns` shows to the AngelScript file `id` at `line`
    /// (`using namespace`): what its module's files say in `ns`, and its own
    /// function around the line.
    pub fn shown_namespaces<'a>(&'a self, id: &'a str) -> impl Fn(&str, usize) -> Vec<String> + 'a {
        let is_as = |e: &Entry| e.doc.language == Language::AngelScript;
        let all: Vec<(&str, &as_rs::Using)> = match self.files.get(id).filter(|e| is_as(e)) {
            None => Vec::new(),
            Some(_) => self.files.iter().filter(|(fid, e)| is_as(e) && !e.usings.is_empty() && self.as_modules.together(id, fid)).flat_map(|(fid, e)| e.usings.iter().map(|u| (fid.as_str(), u))).collect(),
        };
        move |ns, line| {
            all.iter()
                .filter(|(fid, u)| u.namespace == ns && u.within.is_none_or(|(a, b)| *fid == id && a <= line && line <= b))
                .map(|(_, u)| u.target.clone())
                .collect()
        }
    }

    /// The types AngelScript's parser knows in the AngelScript files of
    /// `ids`, by file (those of a map: its natives' types and its add-ons'
    /// (`as_cpp::wc3::types`, kept while the natives stay the same), the
    /// types its module's files declare): as-rs asks them where
    /// AngelScript's parser does.
    fn as_types(&mut self, ids: &[String]) -> HashMap<String, Arc<HashSet<String>>> {
        let mut out = HashMap::new();
        let mut by_map: HashMap<(crate::game::Lookup, Vec<usize>), Arc<HashSet<String>>> = HashMap::new();
        for id in ids {
            let Some(path) = self.files.get(id).filter(|e| !e.game && e.doc.language == Language::AngelScript).and_then(|e| e.doc.path.clone()) else { continue };
            let lookup = self.lookup(&path);
            if lookup == crate::game::Lookup::default() {
                continue;
            }
            let key = (lookup.clone(), self.as_modules.of.get(id).cloned().unwrap_or_default());
            if !by_map.contains_key(&key) {
                let read = self.as_reader(&lookup);
                let natives = self.as_natives(&path, &read);
                let hash = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    natives.hash(&mut h);
                    h.finish()
                };
                let host = match &self.as_host_types {
                    Some((k, t)) if *k == hash => t.clone(),
                    _ => {
                        let files: Vec<(&str, &str)> = natives.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
                        let t = Arc::new(as_cpp::wc3::types(&files));
                        self.as_host_types = Some((hash, t.clone()));
                        t
                    }
                };
                let mut types: HashSet<String> = host.iter().cloned().collect();
                types.extend(self.module_types(id));
                by_map.insert(key.clone(), Arc::new(types));
            }
            out.insert(id.clone(), by_map[&key].clone());
        }
        out
    }

    /// The types the files of `id`'s module declare.
    fn module_types(&self, id: &str) -> impl Iterator<Item = String> {
        self.files.iter().filter(|(fid, e)| !e.game && e.doc.language == Language::AngelScript && self.as_modules.together(id, fid)).flat_map(|(_, e)| e.declared_types.iter().cloned())
    }

    /// The AngelScript types `id` knows, without reading the game again: the
    /// host's last read (`as_types`') and its module's. For what reads one
    /// file now (its quick fixes).
    pub fn as_types_seen(&self, id: &str) -> HashSet<String> {
        let host = self.as_host_types.iter().flat_map(|(_, t)| t.iter().cloned());
        host.chain(self.module_types(id)).collect()
    }

    /// The problems the bodies of the textmacros file `id` declares cause
    /// where they're used (each file's `macro_own`, `macro_named`): each
    /// once, at the body, with every place it's used as related
    /// information.
    fn macro_diagnostics(&self, id: &str) -> Vec<analysis::Diagnostic> {
        let Some(me) = self.files.get(id) else { return Vec::new() };
        let lines = me.doc.lines();
        let mut out: Vec<analysis::Diagnostic> = Vec::new();
        let mut users: Vec<(&String, &Entry)> = self.files.iter().filter(|(_, e)| !e.macro_own.is_empty() || !e.macro_named.is_empty()).collect();
        users.sort_by_key(|(uid, _)| uid.as_str());
        for (uid, e) in users {
            let mut found = e.macro_own.iter().chain(&e.macro_named).filter(|m| m.file == id).peekable();
            if found.peek().is_none() {
                continue;
            }
            let user_lines = e.doc.lines();
            for m in found {
                let range = lines.range(&me.doc.text, m.line, m.col, m.end_col);
                let used = user_lines.range(&e.doc.text, m.used.line, m.used.col, m.used.col + m.macro_name.chars().count());
                let place = analysis::Related { id: uid.clone(), range: used, message: format!("{} used here", analysis::what(&m.macro_name)) };
                let message = format!("{} (in what {} makes)", m.message, analysis::what(&m.macro_name));
                match out.iter_mut().find(|d| d.range == range && d.message == message) {
                    Some(d) => {
                        if !d.related.contains(&place) {
                            d.related.push(place);
                        }
                    }
                    None => out.push(analysis::Diagnostic { range, level: m.level, message, rule: m.rule, fix: None, related: vec![place] }),
                }
            }
        }
        out
    }

    /// The names of the JASS files `ids` checked against what the files
    /// each one sees declare (its project's, the game's scripts it runs
    /// with: [`Workspace::scope`]), in parallel: `jass_rs::names`. Only
    /// where the game's `common.j` is seen (without it every native would
    /// be unknown); never in the game's scripts or a map's own script,
    /// whose problems aren't reported. Each id with its diagnostics.
    fn check_names(&self, ids: &[String]) -> Vec<(String, Vec<analysis::Diagnostic>, Vec<analysis::MacroFound>)> {
        let jobs: Vec<(&String, &Entry)> = ids.iter().filter_map(|id| self.files.get(id).map(|e| (id, e))).collect();
        // What each project's map places and names: the same for its files.
        let mut placed: HashMap<&Path, Option<Arc<jass_rs::names::Declarations>>> = HashMap::new();
        for (_, e) in jobs.iter().filter(|(_, e)| !e.game && !e.strict && e.program.is_some()) {
            if let Some(p) = e.settings.as_deref().filter(|p| !p.roots.is_empty()) {
                placed.entry(&p.root).or_insert_with(|| self.placed_declarations(p));
            }
        }
        parallel_map(&jobs, |(id, e)| {
            let _busy = crate::status::busy(id.as_str());
            let Some(program) = e.program.as_deref().filter(|_| !e.game && !self.is_map_script(id) && !self.included.contains(*id)) else {
                return ((*id).clone(), Vec::new(), Vec::new());
            };
            let mut env = Vec::new();
            let mut common = false;
            for (fid, _, _) in self.scope(id).filter(|(fid, _, _)| fid != id) {
                common |= self.files[fid].game && crate::game::Script::of(Path::new(fid)) == Some(crate::game::Script::Common);
                if let Some(d) = self.files[fid].declarations.as_deref() {
                    env.push(d);
                }
            }
            if !common {
                return ((*id).clone(), Vec::new(), Vec::new());
            }
            // A map's custom script: what World Editor's script declares
            // for it too.
            let map = self.map_declarations(id).map(Arc::new).or_else(|| placed.get(e.settings.as_deref().filter(|_| !e.game && !e.strict)?.root.as_path())?.clone());
            if let Some(d) = &map {
                env.push(d);
            }
            // common.ai's natives: a map's code's too (not an AI script's,
            // which sees all of common.ai).
            let ai = (crate::game::Script::for_file(Path::new(id.as_str())) != crate::game::Script::Ai).then(|| self.ai_natives(id)).flatten();
            if let Some(a) = &ai {
                env.push(&a.1);
            }
            let natives: &[jass_rs::ai::Native] = ai.as_ref().map_or(&[], |a| a.0.as_slice());
            let (named, at_macros) = analysis::names(&e.doc, e.settings.as_deref(), program, &env, e.expansion.as_deref(), natives);
            ((*id).clone(), named, at_macros)
        })
    }

    /// `common.ai`'s natives for `id`'s project (its game's `common.ai`).
    fn ai_natives(&self, id: &str) -> Option<Arc<AiNatives>> {
        let e = self.files.get(id)?;
        let set: Vec<&String> = match e.project.as_ref().and_then(|r| self.project_games.get(r)) {
            Some(ids) => ids.iter().collect(),
            None => self.game_set(None)?.iter().collect(),
        };
        let ai = set.into_iter().find(|g| crate::game::Script::of(Path::new(g.as_str())) == Some(crate::game::Script::Ai))?;
        let doc = &self.files.get(ai.as_str())?.doc;
        let mut cache = self.ai.lock().ok()?;
        if let Some((len, n)) = cache.get(ai.as_str())
            && *len == doc.text.len()
        {
            return Some(n.clone());
        }
        let natives = jass_rs::ai::natives(&doc.text);
        let d = jass_rs::ai::declarations(&natives);
        let n = Arc::new((natives, d));
        cache.insert(ai.clone(), (doc.text.len(), n.clone()));
        Some(n)
    }

    /// The functions of the JASS files `ids` (a project's code, not
    /// strict, of a project with a map) a build makes of the map's files
    /// too: an error each, at its name.
    fn check_made(&self, ids: &[String]) -> Vec<(String, Vec<analysis::Diagnostic>)> {
        let mut out = Vec::new();
        for id in ids {
            let Some(e) = self.files.get(id) else { continue };
            let text = &e.doc.text;
            let mut found = Vec::new();
            for (name, line) in self.made_here(id) {
                if name == "main" || name == "config" {
                    continue;
                }
                let Some(range) = name_range(text, line + 1, &name) else { continue };
                let message = format!("{name}: a build makes this function of the map's files, and this would be a second (the game refuses the script): take it out (the Merge button in the editor's title merges main and config with the build's)");
                found.push(analysis::Diagnostic { range, level: parser_rs::Level::Error, message, rule: parser_rs::rule::MADE_BY_BUILD, fix: None, related: Vec::new() });
            }
            for (name, line) in self.made_globals_here(id) {
                let Some(range) = text.lines().nth(line.saturating_sub(1)).and_then(|at| name_in_line(at, line, &name)) else { continue };
                let message = format!("{name}: a build makes this global of the map's files (a region, unit, camera, sound ... placed in the World Editor), and this would be a second (the build fails): take it out, the build's is there to use");
                found.push(analysis::Diagnostic { range, level: parser_rs::Level::Error, message, rule: parser_rs::rule::MADE_BY_BUILD, fix: None, related: Vec::new() });
            }
            out.push((id.clone(), found));
        }
        out
    }

    /// The functions and globals the JASS files `ids` (a project's code,
    /// not strict) declare that nothing uses: no reference in any file of
    /// code they see, no word of what a build makes of the map's files
    /// (World Editor's triggers call and set them), no `ExecuteFunc` whose
    /// name is told as the map is built (`jass_rs::execute`). By name alone: a name used anywhere is
    /// used. `main`, `config` and what a build makes (`made-by-build`'s)
    /// aren't said. A warning each, at its name.
    fn check_unused(&self, ids: &[String]) -> Vec<(String, Vec<analysis::Diagnostic>)> {
        use parser_rs::{Scope, SymbolKind};
        let asked: Vec<(&String, &Entry)> = ids
            .iter()
            .filter_map(|id| Some((id, self.files.get(id)?)))
            .filter(|(id, e)| !(e.game || e.strict || e.settings.is_none() || e.doc.language != Language::Jass || self.is_map_script(id) || self.included.contains(*id) || is_view(id)))
            .collect();
        // What the files seen use, per set of them (one project's files
        // see the same): each file's facts found once, in parallel.
        let scopes = parallel_map(&asked, |(id, _)| {
            let mut seen: Vec<&str> = self.scope(id).map(|(fid, _, _)| fid).collect();
            seen.sort_unstable();
            seen
        });
        let all: Vec<&str> = scopes.iter().flatten().copied().collect::<HashSet<_>>().into_iter().collect();
        let all: Vec<&str> = all.into_iter().filter(|f| self.files.get(*f).is_some_and(|e| e.facts.get().is_none())).collect();
        parallel_map(&all, |f| self.facts(f).is_some());
        let mut sets: HashMap<&[&str], Used> = HashMap::new();
        for ((id, e), seen) in asked.iter().zip(&scopes) {
            sets.entry(seen.as_slice()).or_insert_with(|| self.used(id, e, seen));
        }
        let jobs: Vec<(&String, &Entry, &Used)> = asked.iter().zip(&scopes).map(|((id, e), seen)| (*id, *e, &sets[seen.as_slice()])).collect();
        parallel_map(&jobs, |(id, e, used)| {
            let facts = self.facts(id).expect("asked");
            let mut found = Vec::new();
            let declared = e
                .symbols
                .iter()
                .take(e.own_symbols)
                .filter(|o| o.declaration && o.scope == Scope::Project && matches!(o.kind, SymbolKind::Function | SymbolKind::Global | SymbolKind::Constant))
                .filter(|o| o.name != "main" && o.name != "config");
            let mut any = false;
            for o in declared {
                any = true;
                let global = o.kind != SymbolKind::Function;
                if used.uses(o.symbol_name()) || used.uses(&o.name) || used.made.names.contains(&o.name) || (global && used.says(&o.name)) {
                    continue;
                }
                // A function of parameters is surely unused (`ExecuteFunc`
                // calls none such); one of none may be called by an
                // `ExecuteFunc` of a name told only as the game runs.
                let (rule, what) = match o.kind {
                    SymbolKind::Function if facts.with_params.contains(&o.line) => (parser_rs::rule::UNUSED_FUNCTION, "function"),
                    SymbolKind::Function => (parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING, "function"),
                    _ => (parser_rs::rule::UNUSED_GLOBAL, "global"),
                };
                found.push(parser_rs::Diagnostic::warning(rule, format!("{what} '{}' is never used", o.symbol_name()), o.line).at(parser_rs::Span::new(o.line, o.col, o.line, o.end_col)));
            }
            // A library's or a scope's private ones: used in this file
            // alone (JassHelper renames them), each named once in it, so
            // Fix removes the one meant; one a string says (`SCOPE_PRIVATE
            // + "F"`) kept.
            let own = &e.symbols[..e.own_symbols];
            let private = |o: &&parser_rs::Occurrence| {
                o.declaration && matches!(o.scope, Scope::Local(_)) && matches!(o.kind, SymbolKind::Function | SymbolKind::Global | SymbolKind::Constant)
            };
            for o in own.iter().filter(private) {
                any = true;
                let declared_once = own.iter().filter(|x| x.declaration && x.name == o.name).count() == 1;
                let referenced = own.iter().any(|x| !x.declaration && x.name == o.name && x.scope == o.scope);
                if !declared_once || referenced || facts.words.contains(&o.name) || used.uses(&o.name) {
                    continue;
                }
                let (rule, what) = match o.kind {
                    SymbolKind::Function if facts.with_params.contains(&o.line) => (parser_rs::rule::UNUSED_FUNCTION, "function"),
                    SymbolKind::Function => (parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING, "function"),
                    _ => (parser_rs::rule::UNUSED_GLOBAL, "global"),
                };
                found.push(parser_rs::Diagnostic::warning(rule, format!("{what} '{}' is never used", o.name), o.line).at(parser_rs::Span::new(o.line, o.col, o.line, o.end_col)));
            }
            if !any && !e.doc.text.contains("ExecuteFunc") {
                return ((*id).clone(), Vec::new());
            }
            // A function of no parameters doing one thing, called once, in
            // this file, by name alone (not in a string, nor by what a
            // build makes): its call can be what it does.
            for (name, line) in &facts.inline {
                // Its one reference a call (`function F` given as code is one too).
                if used.refs.get(name.as_str()).is_some_and(|(n, _)| *n == 1) && facts.refs.contains_key(name) && !used.says(name) && !may_be(&used.computed, name) {
                    found.push(parser_rs::Diagnostic::warning(parser_rs::rule::INLINE_FUNCTION, format!("function '{name}' does one thing and is called once: its call can be what it does"), *line));
                }
            }
            // `ExecuteFunc` of a global: what the project gives it, or
            // `dynamic-execute-func` when that's told only as the game runs.
            for c in &facts.executes {
                let Some(g) = c.global.as_deref() else { continue };
                match used.assigned.get(g) {
                    Some(Some(values)) => {
                        if used.functions.contains("ExecuteFunc") {
                            // `""` (and `null`) calls nothing, on purpose.
                            for name in values.iter().filter(|n| !n.is_empty() && !used.functions.contains(**n)) {
                                found.push(parser_rs::Diagnostic::warning(parser_rs::rule::UNKNOWN_NAME, format!("ExecuteFunc({g}): '{g}' is set to \"{name}\", and no function '{name}' is declared: it calls nothing"), c.line).at(c.arg));
                            }
                        }
                    }
                    other => {
                        let (what, name) = g.strip_prefix('.').map_or(("global", g), |f| ("field", f));
                        let why = if other.is_some() { "is set to what's told only as the game runs" } else { "is set nowhere the project's code is" };
                        found.push(parser_rs::Diagnostic::error(parser_rs::rule::DYNAMIC_EXECUTE_FUNC, format!("ExecuteFunc of the {what} '{name}', which {why}: which function it calls can't be known (one set only to literals, or constants of them, can)"), c.line).at(c.arg));
                    }
                }
            }
            // `ExecuteFunc` of a name told as the map is built that no
            // function has: it calls nothing (where the game's scripts are
            // seen: their functions are names too).
            if used.functions.contains("ExecuteFunc") {
                for c in &facts.executes {
                    for name in c.name.iter().chain(&c.either).filter(|n| !used.functions.contains(n.as_str())) {
                        found.push(parser_rs::Diagnostic::warning(parser_rs::rule::UNKNOWN_NAME, format!("ExecuteFunc(\"{name}\"): no function '{name}' is declared: it calls nothing"), c.line).at(c.literal.unwrap_or(c.arg)));
                    }
                }
            }
            // The project's (`duplicate-function`, `shared-function`, `wrapper-call`).
            if e.program.is_some() {
                let root = crate::fix::shared_root(id);
                for (name, span) in &facts.top {
                    if let Some(kept) = used.same.get(name) {
                        found.push(parser_rs::Diagnostic::warning(parser_rs::rule::DUPLICATE_FUNCTION, format!("function '{name}' is the same as '{kept}': its uses can be that one's"), span.start_line).at(*span));
                    }
                    if let Some(root) = &root {
                        let others = used.refs.get(name.as_str()).map_or(0, |(_, fs)| fs.iter().filter(|f| **f != id.as_str() && !crate::fix::is_map_of(f, root)).count());
                        if others > 0 && name != "main" && name != "config" {
                            found.push(parser_rs::Diagnostic::warning(parser_rs::rule::SHARED_FUNCTION, format!("function '{name}' of this trigger is used by {others} other {}: its place is functions/{name}.j", if others == 1 { "file" } else { "files" }), span.start_line).at(*span));
                        }
                    }
                }
                let calls = {
                    let mut kept = e.wrapper_calls.lock().unwrap_or_else(|e| e.into_inner());
                    match &*kept {
                        Some((key, calls)) if *key == used.wrappers_key => calls.clone(),
                        _ => {
                            let dialect = analysis::jass_dialect(&e.doc, e.settings.as_deref());
                            let calls = Arc::new(jass_rs::fix::wrapper_calls(&e.doc.text, dialect, &used.wrappers));
                            *kept = Some((used.wrappers_key, calls.clone()));
                            calls
                        }
                    }
                };
                for (span, name) in calls.iter() {
                    found.push(parser_rs::Diagnostic::warning(parser_rs::rule::WRAPPER_CALL, format!("'{name}' only passes its parameters on: what it passes on can be written here"), span.start_line).at(*span));
                }
            }
            ((*id).clone(), analysis::project_lint(&e.doc, e.settings.as_deref(), found))
        })
    }

    /// What the files `seen` (those `id` sees) use, for [`Self::check_unused`].
    fn used<'a>(&'a self, id: &str, e: &Entry, seen: &[&'a str]) -> Used<'a> {
        let mut u = Used { made: e.settings.as_deref().filter(|p| !p.roots.is_empty()).map(|p| self.made(p)).unwrap_or_default(), ..Default::default() };
        for fid in seen.iter().copied() {
            let Some(f) = self.facts(fid) else { continue };
            for (name, n) in &f.refs {
                let r = u.refs.entry(name).or_default();
                r.0 += n;
                r.1.push(fid);
            }
            u.names.extend(f.names.iter().map(String::as_str));
            // What `ExecuteFunc` calls, told as the map is built ("A" + "B" too).
            u.names.extend(f.executes.iter().flat_map(|c| c.name.iter().chain(&c.either)).map(String::as_str));
            for (g, v) in &f.assigned {
                let e = u.assigned.entry(g.as_str()).or_insert_with(|| Some(Vec::new()));
                match (e.as_mut(), v) {
                    (Some(list), Some(v)) => list.push(v.as_str()),
                    (_, None) => *e = None,
                    _ => {}
                }
            }
            u.functions.extend(f.functions.iter().map(String::as_str));
            u.words.extend(f.words.iter().map(String::as_str));
            u.wrappers.extend(f.wrappers.iter().cloned());
        }
        // An `ExecuteFunc` of a global calls what the project gives it.
        let held: Vec<&str> = seen
            .iter()
            .filter_map(|fid| self.facts(fid))
            .flat_map(|f| f.executes.iter().filter_map(|c| c.global.as_deref()))
            .filter_map(|g| u.assigned.get(g).cloned().flatten())
            .flatten()
            .collect();
        u.names.extend(held);
        u.computed = self.computed_calls(seen);
        u.wrappers_key = jass_rs::fix::wrappers_key(&u.wrappers);
        let own: Vec<String> = seen.iter().filter(|fid| self.files[**fid].doc.language == Language::Jass && !self.is_game(fid) && !self.is_strict(fid)).map(|fid| fid.to_string()).collect();
        debug_assert!(seen.contains(&id));
        u.same = crate::fix::duplicates(self, &own).0;
        u
    }

    /// The `ExecuteFunc` calls of the files `seen` (the game's aside)
    /// whose function is told only as the game runs: what each name surely
    /// begins and ends with ([`may_be`]).
    pub fn computed_calls<'a>(&'a self, seen: &[&str]) -> Vec<(&'a str, &'a str)> {
        let facts: Vec<&crate::facts::Facts> = seen.iter().filter(|f| !self.is_game(f)).filter_map(|f| self.facts(f)).collect();
        let mut out: Vec<(&str, &str)> = Vec::new();
        for c in facts.iter().flat_map(|f| &f.executes).filter(|c| c.name.is_none() && c.either.is_empty()) {
            if let Some(g) = &c.global {
                let mut values = facts.iter().flat_map(|f| &f.assigned).filter(|(n, _)| n == g).peekable();
                if values.peek().is_some() && values.all(|(_, v)| v.is_some()) {
                    continue;
                }
            }
            let ends = (c.ends.0.as_str(), c.ends.1.as_str());
            if !out.contains(&ends) {
                out.push(ends);
            }
        }
        out
    }

    /// What file `id` gives the checks of the whole project, found once.
    pub fn facts(&self, id: &str) -> Option<&crate::facts::Facts> {
        let e = self.files.get(id)?;
        Some(e.facts.get_or_init(|| crate::facts::Facts::of(&e.doc, e.settings.as_deref(), &e.symbols, &e.literals, e.program.as_deref())))
    }

    /// File `id`'s program, when it parses.
    pub fn program(&self, id: &str) -> Option<Arc<jass_rs::Program>> {
        self.files.get(id)?.program.clone()
    }

    /// The words of what a build makes of the map of file `id`'s project
    /// (World Editor's triggers' calls and names).
    pub fn made_words(&self, id: &str) -> HashSet<String> {
        let Some(p) = self.files.get(id).and_then(|e| e.settings.as_deref()).filter(|p| !p.roots.is_empty()) else { return HashSet::new() };
        self.made(p).words.clone()
    }

    /// The globals and functions of file `id` found unused, and those to
    /// inline (its `unused-global`, `unused-function`, `inline-function`
    /// warnings as the editor shows them: on, not suppressed), for Fix.
    pub fn unused_names(&self, id: &str) -> (HashSet<String>, HashSet<String>, HashSet<String>) {
        let (mut globals, mut functions, mut inline) = (HashSet::new(), HashSet::new(), HashSet::new());
        let Some(e) = self.files.get(id) else { return (globals, functions, inline) };
        for d in analysis::suppress(&e.doc, e.settings.as_deref(), e.unused.clone()) {
            // "global 'X' is never used"
            let Some(name) = d.message.split('\'').nth(1) else { continue };
            if d.rule == parser_rs::rule::UNUSED_GLOBAL {
                globals.insert(name.to_string());
            } else if d.rule == parser_rs::rule::UNUSED_FUNCTION || d.rule == parser_rs::rule::UNUSED_FUNCTION_TAKES_NOTHING {
                functions.insert(name.to_string());
            } else if d.rule == parser_rs::rule::INLINE_FUNCTION {
                inline.insert(name.to_string());
            }
        }
        (globals, functions, inline)
    }

    /// What a build of `project`'s map makes of its files (its code not
    /// read): made once, again when a file of its project or roots but
    /// code changes on disk ([`Workspace::disk_changed`]).
    fn made(&self, project: &Project) -> Arc<Made> {
        if let Some((_, made)) = self.made.lock().ok().and_then(|c| c.get(&project.root).cloned()) {
            return made;
        }
        let lookup = crate::game::Lookup::of(project);
        let (game, names) = (self.layers.get(&lookup), self.names.peek(&lookup));
        let opened = game.zip(names.as_ref()).map(|(g, n)| (&**g, &**n));
        let made = Arc::new(match crate::build::map_part(project, false, opened) {
            Ok(Some(m)) => Made::of(&m),
            _ => Made::default(),
        });
        if let Ok(mut c) = self.made.lock() {
            c.insert(project.root.clone(), (project.roots.clone(), made.clone()));
        }
        made
    }

    /// What a build makes of the map's files with the project's code read
    /// too: a placed thing the code names (`gg_unit_h006_0035`) made into
    /// its variable as the build does, not `set u = CreateUnit(...)`
    /// (Edemium's merge: every such unit and destructable kept as not
    /// the build's). Made each time it's asked (the merge); without it
    /// (the code doesn't read), [`Self::made`].
    fn made_with_code(&self, project: &Project) -> Arc<Made> {
        let lookup = crate::game::Lookup::of(project);
        let (game, names) = (self.layers.get(&lookup), self.names.peek(&lookup));
        let opened = game.zip(names.as_ref()).map(|(g, n)| (&**g, &**n));
        match crate::build::map_part(project, true, opened) {
            Ok(Some(m)) => Arc::new(Made::of(&m)),
            _ => self.made(project),
        }
    }

    /// Every native the files read declare (the game's `common.j`,
    /// `common.ai`, UjAPI's, a project's own): highlighted as the game's
    /// library wherever they're named.
    fn natives_seen(&self) -> HashSet<String> {
        self.files
            .values()
            .filter_map(|e| e.declarations.as_deref())
            .flat_map(|d| d.functions.iter().filter(|(_, s)| s.native).map(|(n, _)| n.clone()))
            .collect()
    }

    /// The functions of a file of code (name, 0-based line) whose names a
    /// build of its project's map makes too, `main` and `config` (whose
    /// parts merge with the build's) among them.
    pub fn made_here(&self, id: &str) -> Vec<(String, usize)> {
        let Some(e) = self.files.get(id) else { return Vec::new() };
        let Some(program) = e.program.as_deref() else { return Vec::new() };
        if e.game || e.strict || e.doc.language != Language::Jass || self.is_map_script(id) || self.apart(id).is_some() {
            return Vec::new();
        }
        let Some(project) = e.settings.as_deref().filter(|p| !p.roots.is_empty()) else { return Vec::new() };
        let made = self.made(project);
        top_functions(program).into_iter().filter(|(n, _)| made.names.contains(n)).map(|(n, l)| (n, l.saturating_sub(1))).collect()
    }

    /// The globals of file `id` (at its top or in a library, not private)
    /// a build makes of the map's files too (`gg_rct_*` ...): name, line
    /// (from 1). As [`Self::made_here`], which files.
    fn made_globals_here(&self, id: &str) -> Vec<(String, usize)> {
        let Some(e) = self.files.get(id) else { return Vec::new() };
        let Some(program) = e.program.as_deref() else { return Vec::new() };
        if e.game || e.strict || e.doc.language != Language::Jass || self.is_map_script(id) || self.apart(id).is_some() {
            return Vec::new();
        }
        let Some(project) = e.settings.as_deref().filter(|p| !p.roots.is_empty()) else { return Vec::new() };
        let made = self.made(project);
        if made.globals.is_empty() {
            return Vec::new();
        }
        fn walk(items: &[jass_rs::ast::TopLevel], made: &HashSet<String>, out: &mut Vec<(String, usize)>) {
            use jass_rs::ast::{Access, TopLevel};
            let one = |g: &jass_rs::ast::GlobalDecl, out: &mut Vec<(String, usize)>| {
                if g.modifiers.access != Access::Private && made.contains(&g.name) {
                    out.push((g.name.clone(), g.line));
                }
            };
            for item in items {
                match item {
                    TopLevel::Globals(gs) => gs.iter().for_each(|g| one(g, out)),
                    TopLevel::Global(g) => one(g, out),
                    TopLevel::Library(l) => walk(&l.items, made, out),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&program.items, &made.globals, &mut out);
        out
    }

    /// The project's `wc3.bni` when the file `id` is a map root's own
    /// script (its `war3map.j`): the merge is offered to move it into the
    /// project's code first (the extension's Merge does, asked).
    pub fn map_script_manifest(&self, id: &str) -> Option<PathBuf> {
        let e = self.files.get(id)?;
        let project = e.settings.as_deref()?;
        // As the merge's error says (strict: a folder root's), the map's
        // script by its name: not a strict file of `[jass] file=`.
        let named = e.doc.path.as_deref().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("war3map.j"));
        ((e.strict && named) || self.is_map_script(id)).then(|| project.root.join(crate::project::MANIFEST))
    }

    /// The two texts of the merge of the file of code `id`'s `main` and
    /// `config` with the build's ([`crate::merge::views`]).
    pub fn merge_views(&self, id: &str) -> Result<(String, String), String> {
        let e = self.files.get(id).ok_or("the file isn't open")?;
        let project = e.settings.as_deref().filter(|p| !p.roots.is_empty()).ok_or("the file's project has no map")?;
        let made = self.made_with_code(project);
        if made.text.is_empty() {
            // The map's own script (a root's war3map.j): a build keeps it
            // as it is; merged only once it's the project's code.
            if e.strict || self.is_map_script(id) {
                return Err("this is the map's own script (war3map.j in a map root): a build keeps it as it is and makes nothing to merge with. Move it into the project's code (e.g. src/war3map.j, with sources=src under [code] in wc3.bni); the build then makes main and config of the map's files, and Merge takes out what it makes again".into());
            }
            return Err("a build of this project makes nothing of the map's files".into());
        }
        crate::merge::views(&e.doc.text, &made.text, &made.names)
    }

    /// The file of code `id` with the merge's left text put back
    /// ([`crate::merge::apply`]).
    pub fn merge_apply(&self, id: &str, left: &str) -> Result<String, String> {
        let e = self.files.get(id).ok_or("the file isn't open")?;
        let project = e.settings.as_deref().filter(|p| !p.roots.is_empty()).ok_or("the file's project has no map")?;
        crate::merge::apply(&e.doc.text, left, &self.made(project).names)
    }

    /// Soft links: each string literal of the code files `ids` whose text
    /// is a name a frame file declares (a frame, a key: `Scope::Data`)
    /// becomes a reference to it, whatever it's passed to
    /// (`BlzCreateFrame("EscMenuButtonTemplate", ...)`, `"ACCEPT"`), in
    /// every language. The names are looked up in a set built once per
    /// project (what its files see), so each string costs O(1). What a
    /// literal means by where it's passed (a function's declaration
    /// saying so) is for later.
    /// What the JASS files `ids` pass where a declaration's doc comment
    /// says what goes: a rawcode no object of those kinds has, the game's
    /// or the map's (`unknown-object`; the project's objects' names, read
    /// only for a file that has such a rawcode); a file's path neither the
    /// project nor its layers have (`missing-file`; a resource looked up
    /// as the game does, `resource::find`); a frame's name nothing
    /// declares, where the game's frame files are seen (`unknown-name`).
    fn check_arguments(&mut self, ids: &[String]) -> Vec<(String, Vec<analysis::Diagnostic>)> {
        let mut out = Vec::new();
        for id in ids {
            let args = crate::index::rawcode_arguments(self, id);
            let strings = crate::index::string_arguments(self, id);
            if args.is_empty() && strings.is_empty() {
                continue;
            }
            let Some(path) = self.files.get(id).and_then(|e| e.doc.path.clone()) else { continue };
            let mut found: Vec<parser_rs::Diagnostic> = Vec::new();
            if strings.iter().any(|s| s.meaning == jass_rs::doc::Meaning::File) {
                let lookup = self.lookup(&path);
                let game = self.layers.entry(lookup.clone()).or_insert_with(|| Arc::new(lookup.open().0)).clone();
                for s in strings.iter().filter(|s| s.meaning == jass_rs::doc::Meaning::File && !s.text.trim().is_empty()) {
                    let there = self.file_at(id, &s.text).is_some()
                        || match wc3_build::resource::Kind::of(&s.text) {
                            Some(kind) => game.find_resource(&s.text, kind).is_some(),
                            // Another extension, or none: as written, else as any kind of resource.
                            None => {
                                game.find(&s.text).is_some()
                                    || [wc3_build::resource::Kind::Texture, wc3_build::resource::Kind::Model, wc3_build::resource::Kind::Sound].into_iter().any(|k| game.find_resource(&s.text, k).is_some())
                            }
                        };
                    if !there {
                        let message = format!("'{}' is neither the project's nor the game's (`{}` of `{}`: a file's path)", s.text, s.param, s.function);
                        found.push(parser_rs::Diagnostic::warning(parser_rs::rule::MISSING_FILE, message, s.span.start_line).at(s.span));
                    }
                }
            }
            if strings.iter().any(|s| s.meaning == jass_rs::doc::Meaning::Frame) {
                let mut seen_game = false;
                let mut declared: HashSet<String> = HashSet::new();
                for (fid, doc, symbols) in self.scope(id) {
                    seen_game |= doc.language == Language::Fdf && self.files[fid].game;
                    declared.extend(symbols.iter().filter(|o| o.declaration && o.scope == parser_rs::Scope::Data).map(|o| o.name.clone()));
                }
                for s in strings.iter().filter(|s| seen_game && s.meaning == jass_rs::doc::Meaning::Frame && !declared.contains(&s.text)) {
                    let message = format!("frame '{}' is declared nowhere: the project's or the game's frame files (`{}` of `{}`)", s.text, s.param, s.function);
                    found.push(parser_rs::Diagnostic::warning(parser_rs::rule::UNKNOWN_NAME, message, s.span.start_line).at(s.span));
                }
            }
            let names = if args.is_empty() { None } else { Some(self.names(&path)) };
            found.extend(args
                .iter()
                .filter(|(_, _, a)| names.as_ref().is_some_and(|n| crate::index::object_of(a, n) == Some(None)))
                .map(|(line, col, a)| {
                    let message = format!("'{}' is no {} of the game's or the map's (`{}` of `{}`)", a.code, crate::index::kinds_words(a), a.param, a.function);
                    let span = parser_rs::Span { start_line: *line, start_col: *col, end_line: *line, end_col: col + 6 };
                    parser_rs::Diagnostic::warning(parser_rs::rule::UNKNOWN_OBJECT, message, *line).at(span)
                }));
            let e = &self.files[id];
            out.push((id.clone(), analysis::lint_found(&e.doc, e.settings.as_deref(), found)));
        }
        out
    }

    fn link_strings(&mut self, ids: &[String]) {
        let mut names: HashMap<Option<PathBuf>, HashSet<String>> = HashMap::new();
        let mut links: Vec<(String, Vec<Occurrence>)> = Vec::new();
        for id in ids {
            let Some(e) = self.files.get(id) else { continue };
            let set = names.entry(e.project.clone()).or_insert_with(|| {
                self.scope(id)
                    .flat_map(|(_, _, symbols)| symbols)
                    .filter(|o| o.declaration && o.scope == parser_rs::Scope::Data)
                    .map(|o| o.name.clone())
                    .collect()
            });
            let found = e
                .literals
                .iter()
                .filter(|l| set.contains(&l.text))
                .map(|l| Occurrence {
                    name: l.text.clone(),
                    line: l.span.start_line,
                    col: l.span.start_col,
                    end_col: l.span.end_col,
                    kind: parser_rs::SymbolKind::Frame,
                    declaration: false,
                    scope: parser_rs::Scope::Data,
                    namespace: String::new(),
                    qualifier: None,
                    public: None,
                })
                .collect();
            links.push((id.clone(), found));
        }
        for (id, found) in links {
            let entry = self.files.get_mut(&id).expect("listed");
            if entry.symbols[entry.own_symbols..] == found[..] {
                continue;
            }
            entry.symbols.truncate(entry.own_symbols);
            entry.symbols.extend(found);
            entry.facts = Default::default();
        }
    }

    /// The file a path names as the game looks it up (from the map's or
    /// the game's top: `UI\\FrameDef\\UI\\EscMenuTemplates.fdf`,
    /// `war3mapImported\\Menu.toc`): of the files `id` sees, one whose path
    /// ends with it (any case, either separator), the project's over the
    /// game's.
    pub fn file_at(&self, id: &str, path: &str) -> Option<&str> {
        // (A storage's file is `<folder>/War3.w3mod:UI\\...`: its `:` a separator too.)
        let norm = |p: &str| p.replace(['\\', ':'], "/").to_lowercase();
        let tail = format!("/{}", norm(path).trim_start_matches('/'));
        self.scope(id).map(|(fid, _, _)| fid).filter(|fid| norm(fid).ends_with(&tail)).min_by_key(|fid| self.is_game(fid))
    }

    /// The file an `#include` of the AngelScript file `id` means: beside
    /// it, else from the map's root (`angelscript::include_places`), in its
    /// map or folder, the project's sources or another of its roots. Its id.
    pub fn as_included(&self, id: &str, include: &str) -> Option<String> {
        self.as_included_by(id, include, self.files.get(id)?.settings.as_deref())
    }

    /// The same with its project's settings given (before it's analyzed).
    fn as_included_by(&self, id: &str, include: &str, project: Option<&Project>) -> Option<String> {
        let entry = self.files.get(id)?;
        let path = entry.doc.path.as_deref()?;
        let there = |p: &Path| self.files.contains_key(&path_id(p)) || p.is_file() || crate::map::bytes(p).is_some();
        let include = crate::angelscript::include_name(include).replace('\\', "/");
        // The map a file is inside of, then the project's roots.
        let map = path.ancestors().skip(1).find(|a| a.is_file());
        // (A map no project takes in: its own files alone.)
        let sources = project.filter(|p| map.is_none_or(|m| p.roots.iter().any(|r| r == m))).map(crate::angelscript::Sources::of).unwrap_or_default();
        // One of the sources sees them first, as they lie over the roots.
        if let Some(p) = sources.name_of(path).and_then(|name| crate::angelscript::include_places(&include, &name).iter().find_map(|at| sources.path(at))) {
            return Some(path_id(&p));
        }
        let beside = crate::project::normalize(&path.parent()?.join(include.trim_start_matches('/')));
        if there(&beside) {
            return Some(path_id(&beside));
        }
        let mut roots: Vec<&Path> = project.into_iter().flat_map(|p| p.roots.iter().rev().map(|r| r.as_path())).collect();
        let name = match map.or_else(|| roots.iter().copied().find(|r| path.starts_with(r))) {
            Some(within) => path.strip_prefix(within).ok()?.to_string_lossy().replace('/', "\\"),
            None => sources.name_of(path)?,
        };
        if let Some(m) = map {
            roots.insert(0, m);
        }
        let places = crate::angelscript::include_places(&include, &name);
        if let Some(p) = places.iter().find_map(|at| sources.path(at)) {
            return Some(path_id(&p));
        }
        places.iter().flat_map(|at| roots.iter().map(move |r| r.join(at.replace('\\', "/")))).find(|p| there(p)).map(|p| path_id(&p))
    }

    /// The frame files `ids` (FDF) and their lists (`.toc`), checked
    /// against what the files each one sees (its project's and the
    /// game's): each frame an FDF block inherits (`INHERITS "Template"`)
    /// that none declares (`unknown-name`); each file a list names, or an
    /// FDF string names as a `.fdf` (`IncludeFile`), that none is
    /// (`missing-file`). Only where the game's frame files are seen
    /// (without them every template and file of the game would be
    /// unknown); never in the game's own.
    fn check_frames(&self, ids: &[String]) -> Vec<(String, Vec<analysis::Diagnostic>)> {
        let jobs: Vec<(&String, &Entry)> = ids.iter().filter_map(|id| self.files.get(id).map(|e| (id, e))).filter(|(_, e)| !e.game).collect();
        parallel_map(&jobs, |(id, e)| {
            let mut declared: HashSet<&str> = HashSet::new();
            let mut game = false;
            for (fid, doc, symbols) in self.scope(id) {
                game |= doc.language == Language::Fdf && self.files[fid].game;
                declared.extend(symbols.iter().filter(|o| o.declaration && o.scope == parser_rs::Scope::Data).map(|o| o.name.as_str()));
            }
            if !game {
                return ((*id).clone(), Vec::new());
            }
            let missing = |n: &fdf_rs::Named| {
                let message = format!("'{}' is neither the project's nor the game's", n.text);
                parser_rs::Diagnostic::warning(parser_rs::rule::MISSING_FILE, message, n.span.start_line).at(n.span)
            };
            let found: Vec<parser_rs::Diagnostic> = if e.doc.language == Language::Toc {
                fdf_rs::toc::parse(&e.doc.text).files.iter().filter(|f| self.file_at(id, &f.text).is_none()).map(missing).collect()
            } else {
                let parsed = fdf_rs::parse(&e.doc.text);
                let unknown = fdf_rs::required(&parsed).into_iter().filter(|n| !declared.contains(n.text.as_str())).map(|n| {
                    let message = format!("frame '{}' is declared nowhere: in the file, the project or the game's frame files", n.text);
                    parser_rs::Diagnostic::error(parser_rs::rule::UNKNOWN_NAME, message, n.span.start_line).at(n.span)
                });
                let files = fdf_rs::paths(&parsed)
                    .into_iter()
                    .filter(|p| p.text.to_ascii_lowercase().ends_with(".fdf") && self.file_at(id, &p.text).is_none())
                    .map(|p| missing(&p));
                unknown.chain(files).collect()
            };
            ((*id).clone(), analysis::lint_found(&e.doc, e.settings.as_deref(), found))
        })
    }

    /// The map's triggers beside the custom script `id`
    /// (`war3map.wct`), and the names they're read with: the model's
    /// `war3map.wtg` (the editor's text, when it's open), else the file
    /// read from the disk or the map ([`Workspace::refresh_triggers_beside`]).
    fn triggers_beside(&self, id: &str) -> Option<(Arc<wtg_rs::Triggers>, Option<Arc<Names>>)> {
        let path = self.files.get(id)?.doc.path.as_deref().filter(|p| crate::customtext::is_custom_text_file(p))?;
        let dir = path.parent()?;
        let wtg = self.files.values().find(|e| e.doc.path.as_deref().is_some_and(|p| p.parent() == Some(dir) && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.wtg"))));
        match wtg {
            Some(e) => Some((Arc::new(wtg_rs::text::from_text(&e.doc.text, None).file?), e.names.clone())),
            None => self.beside.get(dir)?.1.as_ref().map(|(t, n)| (t.clone(), Some(n.clone()))),
        }
    }

    /// Reads again the triggers (`war3map.wtg`) beside each custom script
    /// whose triggers aren't in the model, when the file (or its map)
    /// changed, with the trigger editor's data of the script's project;
    /// the scripts whose triggers were read again.
    fn refresh_triggers_beside(&mut self) -> Vec<String> {
        let scripts: Vec<(String, PathBuf)> = self
            .files
            .iter()
            .filter_map(|(id, e)| Some((id.clone(), e.doc.path.clone().filter(|p| crate::customtext::is_custom_text_file(p))?)))
            .collect();
        let mut changed = Vec::new();
        for (id, path) in scripts {
            let Some(dir) = path.parent().map(Path::to_path_buf) else { continue };
            let wtg = dir.join("war3map.wtg");
            let in_model = self.files.values().any(|e| e.doc.path.as_deref().is_some_and(|p| p.parent() == Some(dir.as_path()) && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.wtg"))));
            if in_model {
                continue;
            }
            let stamp = match crate::map::split(&wtg) {
                Some((map, _)) => std::fs::metadata(map),
                None => std::fs::metadata(&wtg),
            }
            .and_then(|m| m.modified())
            .ok();
            if self.beside.get(&dir).is_some_and(|(s, _)| *s == stamp) {
                continue;
            }
            let _busy = crate::status::busy(format!("Reading the triggers of {}", wtg.display()));
            let bytes = if wtg.is_file() { std::fs::read(&wtg).ok() } else { crate::map::bytes(&wtg) };
            let names = {
                let _busy = crate::status::busy("Reading World Editor's names (TriggerData)");
                self.names(&path)
            };
            let triggers = bytes.and_then(|b| {
                if names.triggers.is_empty() {
                    return None;
                }
                let file = wtg_rs::parse_any(&b, &names.triggers).ok()?;
                let text = wtg_rs::text::to_text_any(&file).ok()?;
                wtg_rs::text::from_text(&text, None).file
            });
            self.beside.insert(dir, (stamp, triggers.map(|t| (Arc::new(t), names))));
            changed.push(id);
        }
        changed
    }

    /// What World Editor's script of a map declares for its custom script
    /// `id` (`war3map.wct`): of the map's triggers beside it
    /// (`war3map.wtg`, in the model), each trigger's `gg_trg_` and the
    /// triggers' variables (`udg_`); of its other files, what they place
    /// and name ([`Workspace::map_names`]). `None` for any other file, or
    /// without the triggers.
    fn map_declarations(&self, id: &str) -> Option<jass_rs::names::Declarations> {
        let path = self.files.get(id)?.doc.path.as_deref()?;
        let dir = path.parent()?;
        let (file, names) = self.triggers_beside(id)?;
        let ui = names.as_ref().map(|n| n.trigger_ui.clone()).unwrap_or_default();
        let mut text = String::from("globals\n");
        for t in file.triggers.iter().filter(|t| t.is_comment == 0) {
            text += &format!("trigger gg_trg_{} = null\n", wtg_rs::jass::ident(&t.name));
        }
        for v in &file.variables {
            let m = wtg_rs::jass::map_variable(&wtg_rs::text::Declared { variable: v.clone(), scope: wtg_rs::text::Scope::Global }, &ui);
            text += &format!("{} {}{}\n", m.ty, if m.array.is_some() { "array " } else { "" }, m.name);
        }
        let types = names.as_ref().and_then(|n| n.types.as_ref());
        for (name, ty) in self.map_names(dir, types).iter() {
            text += &format!("{ty} {name}\n");
        }
        text += "endglobals\n";
        Some(jass_rs::names::Declarations::of(&jass_rs::parse(&text).ok()?))
    }

    /// What a build declares for a project's code (not strict) of the
    /// things its map's roots place and name (`gg_unit_h000_0004`,
    /// `gg_rct_`, `gg_dest_`, `gg_cam_`, sounds: [`Workspace::map_names`]),
    /// every root's (a later root's file replaces an earlier one's: the
    /// names of each root that has it, the build's being the last's).
    /// `None` without roots.
    /// The same for every file of the project: kept while the names are
    /// the same.
    fn placed_declarations(&self, project: &Project) -> Option<Arc<jass_rs::names::Declarations>> {
        let names = self.names.peek(&crate::game::Lookup::of(project));
        let types = names.as_ref().and_then(|n| n.types.as_ref());
        let named: Vec<Placed> = project.roots.iter().rev().map(|root| self.map_names(root, types)).collect();
        if let Some((of, d)) = self.placed_declared.lock().ok().and_then(|c| c.get(&project.root).cloned())
            && of.len() == named.len()
            && of.iter().zip(&named).all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return Some(d);
        }
        let mut seen = HashSet::new();
        let mut text = String::from("globals\n");
        for names in &named {
            for (name, ty) in names.iter() {
                if seen.insert(name.clone()) {
                    text += &format!("{ty} {name}\n");
                }
            }
        }
        if seen.is_empty() {
            return None;
        }
        text += "endglobals\n";
        let d = Arc::new(jass_rs::names::Declarations::of(&jass_rs::parse(&text).ok()?));
        if let Ok(mut c) = self.placed_declared.lock() {
            c.insert(project.root.clone(), (named, d.clone()));
        }
        Some(d)
    }

    /// What the files of the map `dir` (a folder, or a map's archive) name
    /// in World Editor's script ([`wc3_build::map::declared_names`]): read
    /// again only when they've changed.
    fn map_names(&self, dir: &Path, types: Option<&wc3_build::objects::Objects>) -> Placed {
        let folder = dir.is_dir();
        let stamp = if folder {
            NAMING.iter().flat_map(|n| [n.to_string(), crate::text_form::text_of(n)]).filter_map(|n| std::fs::metadata(dir.join(n)).and_then(|m| m.modified()).ok()).max()
        } else {
            crate::map::split(&dir.join("x")).and_then(|(map, _)| std::fs::metadata(map).and_then(|m| m.modified()).ok())
        };
        // Read again when the files change, or what the types are.
        if let Some(names) = self.placed.lock().ok().and_then(|c| c.get(dir).filter(|((s, t), _)| *s == stamp && t.as_ref() == types).map(|(_, n)| n.clone())) {
            return names;
        }
        let stamp = (stamp, types.cloned());
        // (These need nothing of the game's to read a text form.)
        let read = |n: &str| if folder { crate::text_form::read(&dir.join(n), &Default::default())?.ok() } else { crate::map::bytes(&dir.join(n)) };
        let info = read("war3map.w3i").and_then(|b| w3i_rs::parse(&b).ok());
        let regions = read("war3map.w3r").and_then(|b| w3r_rs::parse(&b).ok());
        let layout = w3c_rs::Layout::from_w3i_version(info.as_ref().map_or(25, |i| i.version));
        let cameras = read("war3map.w3c").and_then(|b| w3c_rs::parse(&b, layout).ok());
        let sounds = read("war3map.w3s").and_then(|b| w3s_rs::parse(&b).ok());
        let doodads = read("war3map.doo").and_then(|b| doo_rs::parse_doodads_any(&b).ok());
        let units = read("war3mapUnits.doo").and_then(|b| doo_rs::parse_units_any(&b).ok());
        let names = Arc::new(wc3_build::map::declared_names(regions.as_ref(), cameras.as_ref(), sounds.as_ref(), doodads.as_ref(), units.as_ref(), stamp.1.as_ref()));
        if let Ok(mut c) = self.placed.lock() {
            c.insert(dir.to_path_buf(), (stamp, names.clone()));
        }
        names
    }

    /// The set of game files read together with the game file `id` (or,
    /// for `None`, with a file outside every project): the last name
    /// query's project's, if it has `id`; else the first set (by `game=`
    /// folders and map roots) that has it. Each game path appears once in a set, so a
    /// name never resolves to two of the game's files.
    fn game_set(&self, id: Option<&str>) -> Option<&Vec<String>> {
        let has = |ids: &Vec<String>| id.is_none_or(|id| ids.iter().any(|g| g == id));
        let context = self.context.lock().ok().and_then(|c| c.clone());
        if let Some(ctx) = context.filter(|c| has(c)) {
            return self.games.values().find(|ids| **ids == ctx);
        }
        let mut sets: Vec<(&crate::game::Lookup, &Vec<String>)> =
            self.games.iter().filter(|(_, ids)| has(ids)).collect();
        sets.sort_by(|a, b| (&a.0.game, &a.0.roots, a.1).cmp(&(&b.0.game, &b.0.roots, b.1)));
        sets.first().map(|(_, ids)| *ids)
    }

    /// A name query comes from `id`: if it's a project's file, its
    /// project's game files become the ones a shared game file is read
    /// with (see `context`).
    pub fn note_context(&self, id: &str) {
        let Some(entry) = self.files.get(id).filter(|e| !e.game) else {
            return;
        };
        let Some(ids) = entry.project.as_ref().and_then(|r| self.project_games.get(r)) else {
            return;
        };
        if let Ok(mut c) = self.context.lock() {
            *c = Some(ids.clone());
        }
    }

    /// Is `id` a script a build made (`Project::is_generated`), as its
    /// last analysis found?
    pub fn is_generated(&self, id: &str) -> bool {
        self.files.get(id).is_some_and(|e| e.generated)
    }

    /// Is `id` strict JASS (compiled code: a map's `war3map.j`)?
    pub fn is_strict(&self, id: &str) -> bool {
        self.files.get(id).is_some_and(|e| e.strict)
    }

    /// Is `id` one of the game's scripts?
    pub fn is_game(&self, id: &str) -> bool {
        self.games.values().any(|ids| ids.iter().any(|g| g == id))
    }

    /// The files `id` sees (see the module docs): its project's files and
    /// the game files it's run with (`game::Script::sees`: an AI script
    /// gets `common.ai`, any other `Blizzard.j`, both `common.j`); for a
    /// game file, the game files it comes with; for a file with no
    /// project, every file; a file of a map no project takes in
    /// ([`Workspace::apart`]), that map's alone, and no other file sees it.
    /// An AI script runs on its own, so among the
    /// project's files it sees only itself, and the other files don't see
    /// it. Of the AngelScript files, an AngelScript file sees its module's
    /// ([`Modules`]).
    pub fn scope<'a>(&'a self, id: &str) -> impl Iterator<Item = (&'a str, &'a Document, &'a [Occurrence])> + 'a {
        self.scope_of(id, |_, _| true)
    }

    /// [`Workspace::scope`]'s files that `keep` keeps (by id and
    /// document), asked first: what it drops isn't looked at further.
    fn scope_of<'a>(&'a self, id: &str, keep: impl Fn(&str, &Document) -> bool + 'a) -> impl Iterator<Item = (&'a str, &'a Document, &'a [Occurrence])> + 'a {
        use crate::game::Script;
        let me = self.files.get(id);
        let viewer = if me.is_some_and(|e| e.game) {
            Script::of(Path::new(id)).unwrap_or(Script::Common)
        } else {
            Script::for_file(Path::new(id))
        };
        let sees = move |fid: &str| Script::of(Path::new(fid)).is_none_or(|s| viewer.sees(s));
        // Among non-game files: an AI script only itself, anything else
        // anything but AI scripts. Strict JASS (compiled code) only
        // itself, and no other file it; but the files of a project's
        // strict program (`[jass] file=`) are one file glued in their
        // order: each sees itself and those before it.
        let me_id = id.to_string();
        let me_strict = me.is_some_and(|e| e.strict);
        let me_rank = self.strict_rank(id);
        let my_map = me.and_then(|e| self.apart_of(e));
        let is_as = |e: &Entry| e.doc.language == Language::AngelScript;
        let me_as = me.is_some_and(is_as);
        let shares = move |fid: &str| {
            if me_as && self.files.get(fid).is_some_and(is_as) && !self.as_modules.together(&me_id, fid) {
                return false;
            }
            // A map apart: its files, itself alone.
            if self.files.get(fid).and_then(|e| self.apart_of(e)) != my_map {
                return false;
            }
            let strict = self.files.get(fid).is_some_and(|e| e.strict);
            if me_strict || strict {
                return fid == me_id
                    || matches!((&me_rank, self.strict_rank(fid)), (Some((p, mine)), Some((q, theirs))) if *p == q && theirs <= *mine);
            }
            match viewer {
                Script::Ai => fid == me_id,
                _ => Script::for_file(Path::new(fid)) != Script::Ai,
            }
        };
        // A game file sees the one set of game files it's read with.
        let game: Option<HashSet<&str>> = if me.is_some_and(|e| e.game) {
            Some(self.game_set(Some(id)).into_iter().flatten().map(String::as_str).collect())
        } else {
            None
        };
        // A file outside every project: one set of game files too.
        let loose_games: HashSet<&str> = if me.is_some_and(|e| !e.game && e.project.is_none()) {
            self.game_set(None).into_iter().flatten().map(String::as_str).collect()
        } else {
            HashSet::new()
        };
        // A map that isn't a root: its own copies of the game's scripts
        // replace the game's for its files, and no other file sees them.
        let mine: Vec<&str> = self.map_of(id).map(|m| self.map_scripts(m)).unwrap_or_default();
        let mine_kinds: Vec<Script> = mine.iter().filter_map(|f| Script::of(Path::new(f))).collect();
        let project = me.and_then(|e| e.project.clone()).filter(|_| game.is_none());
        let project_games: HashSet<&str> = project
            .as_ref()
            .and_then(|r| self.project_games.get(r))
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        self.files.iter().filter_map(move |(fid, e)| {
            if !keep(fid, &e.doc) {
                return None;
            }
            let visible = match (&game, &project) {
                (Some(stack), _) => stack.contains(fid.as_str()) && sees(fid),
                (None, Some(root)) => {
                    let replaced = Script::of(Path::new(fid)).is_some_and(|s| mine_kinds.contains(&s));
                    (project_games.contains(fid.as_str()) && sees(fid) && !replaced)
                        || (mine.contains(&fid.as_str()) && sees(fid))
                        || (!e.game && e.project.as_ref() == Some(root) && shares(fid) && !self.is_map_script(fid))
                }
                (None, None) => {
                    if e.game {
                        loose_games.contains(fid.as_str()) && sees(fid)
                    } else {
                        shares(fid)
                    }
                }
            };
            visible.then_some((fid.as_str(), &e.doc, e.symbols.as_slice()))
        })
    }

    /// Where `id` is in its project's strict program (`[jass] strict=1`,
    /// `file=` lines): the project's root and its place, `None` for a file
    /// that isn't one of them.
    fn strict_rank(&self, id: &str) -> Option<(PathBuf, usize)> {
        let e = self.files.get(id)?;
        let project = e.settings.as_deref().filter(|p| p.settings.strict)?;
        let path = e.doc.path.as_deref()?;
        let at = project.strict_files.iter().position(|f| f == path)?;
        Some((project.root.clone(), at))
    }

    /// The map `id` is inside, if any.
    fn map_of(&self, id: &str) -> Option<&Path> {
        self.maps.keys().find(|m| Path::new(id).starts_with(m)).map(PathBuf::as_path)
    }

    /// The map `id` is inside, when no project takes it in (a copy in
    /// `.backup`, another map just looked at): its files and the rest see
    /// nothing of each other.
    fn apart(&self, id: &str) -> Option<&Path> {
        self.files.get(id).and_then(|e| self.apart_of(e))
    }

    fn apart_of<'a>(&self, e: &'a Entry) -> Option<&'a Path> {
        e.map.as_deref().filter(|m| !e.game && !self.maps.contains_key(*m))
    }

    /// The own copies of the game's scripts (`Scripts\common.j`,
    /// `Scripts\Blizzard.j`, `Scripts\common.ai`) of a map that isn't a
    /// root, in the model. A root map's are found by the project's lookup
    /// like any of its files.
    fn map_scripts(&self, map: &Path) -> Vec<&str> {
        if self.root_maps.contains(map) {
            return Vec::new();
        }
        self.maps.get(map).into_iter().flatten()
            .filter(|id| is_script_in(map, id) && self.files.contains_key(*id))
            .map(String::as_str)
            .collect()
    }

    /// Which of the roots' scripts (`war3map.j` ...) a build makes anew,
    /// asked again; the ids of those it's otherwise for than before.
    fn check_remade(&mut self) -> Vec<String> {
        let scripts: Vec<(String, bool)> = {
            let mut makes: HashMap<PathBuf, bool> = HashMap::new();
            self.files
                .iter()
                .filter(|(_, e)| e.generated && !e.game)
                .filter_map(|(id, e)| {
                    let (p, path) = (e.settings.as_deref()?, e.doc.path.as_deref()?);
                    let remade = crate::build::is_root_script(p, path) && *makes.entry(p.root.clone()).or_insert_with(|| crate::build::makes_script(p));
                    (remade != e.remade).then(|| (id.clone(), remade))
                })
                .collect()
        };
        for (id, remade) in &scripts {
            self.files.get_mut(id).expect("listed").remade = *remade;
        }
        scripts.into_iter().map(|(id, _)| id).collect()
    }

    /// Is `id` a script of a root that a build makes anew (its problems
    /// aren't said)?
    pub fn is_remade(&self, id: &str) -> bool {
        self.files.get(id).is_some_and(|e| e.remade)
    }

    /// Is `id` the own copy of one of the game's scripts of a map that
    /// isn't a root? Maps often carry an optimized `Blizzard.j`, which the
    /// game loads instead of its own.
    pub fn is_map_script(&self, id: &str) -> bool {
        self.map_of(id).is_some_and(|m| !self.root_maps.contains(m) && is_script_in(m, id))
    }

    /// The text form of the custom script (`war3map.wct`) beside the
    /// file `id` (a map's `war3map.wtg`): its id and text, the model's (the
    /// editor's, when it's open), else read from the disk or the map.
    /// `None` when there's none.
    pub fn custom_script_beside(&self, id: &str) -> Option<(String, String)> {
        let dir = self.files.get(id)?.doc.path.as_ref()?.parent()?.to_path_buf();
        let found = self.files.iter().find(|(_, e)| {
            e.doc.path.as_deref().is_some_and(|p| p.parent() == Some(dir.as_path()) && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.wct")))
        });
        if let Some((fid, e)) = found {
            return Some((fid.clone(), e.doc.text.clone()));
        }
        let path = dir.join("war3map.wct");
        let bytes = if path.is_file() { std::fs::read(&path).ok()? } else { crate::map::bytes(&path)? };
        let doc = crate::customtext::document(&path, &bytes)?;
        Some((path_id(&path), doc.text))
    }

    /// The id of the custom script (`war3map.wct`) in the model beside
    /// the map's triggers `id` (a `war3map.wtg`).
    fn custom_script_id_beside(&self, id: &str) -> Option<String> {
        let path = self.files.get(id)?.doc.path.clone()?;
        if !path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.wtg")) {
            return None;
        }
        let dir = path.parent()?;
        self.files
            .iter()
            .find(|(_, e)| e.doc.path.as_deref().is_some_and(|p| p.parent() == Some(dir) && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("war3map.wct"))))
            .map(|(fid, _)| fid.clone())
    }

    /// The custom script `id` (`war3map.wct`) as it's read as code: the
    /// code of a trigger that's off or a comment, by the map's triggers
    /// beside it (`war3map.wtg`, in the model), left out (its lines kept,
    /// empty), as World Editor leaves it out of the map's script; a
    /// trigger's text of custom text there is often no code at all.
    /// `None` for any other file, or without the triggers.
    fn custom_script_read(&self, id: &str) -> Option<Document> {
        let doc = &self.files.get(id)?.doc;
        let beside = self.triggers_beside(id)?;
        let triggers = &beside.0.triggers;
        // Each trigger's piece (in 1.31's layout a comment has none).
        let comments: Vec<bool> = triggers.iter().map(|t| t.is_comment != 0).collect();
        let each = crate::customtext::pieces(&doc.text).of_triggers(&comments).ok()?;
        let mut lines: Vec<String> = parser_rs::lines::split_inclusive(&doc.text).map(String::from).collect();
        for ((marker, end, _), t) in each.iter().zip(triggers).filter_map(|(p, t)| Some(((*p)?, t))) {
            if t.enabled == 0 || t.is_comment != 0 {
                for line in &mut lines[marker + 1..end] {
                    *line = if line.ends_with(parser_rs::lines::is_break) { "\n".into() } else { String::new() };
                }
            }
        }
        Some(Document::new(doc.language, doc.version, lines.concat(), doc.path.clone()))
    }

    /// One file's text and symbols.
    pub fn file(&self, id: &str) -> Option<(&Document, &[Occurrence])> {
        self.files.get(id).map(|e| (&e.doc, e.symbols.as_slice()))
    }

    /// The file's blocks as of its last analysis (`blocks::Blocks`):
    /// what its symbols' blocks are, what folds.
    pub fn blocks(&self, id: &str) -> Option<&crate::blocks::Blocks> {
        self.files.get(id).map(|e| e.blocks.as_ref())
    }

    /// For each module, the members of the structs implementing it (and of
    /// the structs they extend), by what every file declares.
    fn module_around(&self) -> jass_rs::Around {
        let mut all = jass_rs::names::Declarations::default();
        for e in self.files.values().filter(|e| self.apart_of(e).is_none()) {
            if let Some(d) = e.declarations.as_deref() {
                all.extend(d);
            }
        }
        let mut out = jass_rs::Around::new();
        for (name, s) in &all.structs {
            if s.implements.is_empty() {
                continue;
            }
            let mut members = std::collections::HashSet::new();
            let mut at = Some(name.clone());
            for _ in 0..64 {
                let Some(t) = at else { break };
                let Some(m) = all.structs.get(&t) else { break };
                members.extend(m.methods.iter().cloned());
                members.extend(m.fields.iter().map(|(f, _, _)| f.clone()));
                members.extend(m.statics.iter().cloned());
                at = m.parent.clone();
            }
            for module in &s.implements {
                out.entry(module.clone()).or_default().extend(members.iter().cloned());
            }
        }
        out
    }

    /// Every struct, interface and module the files `id` sees declare
    /// (their members, what they extend), its own too.
    pub fn types_seen(&self, id: &str) -> jass_rs::names::Declarations {
        let mut all = jass_rs::names::Declarations::default();
        for (f, _, _) in self.scope(id) {
            if let Some(d) = self.files[f].declarations.as_deref() {
                all.extend(d);
            }
        }
        all
    }

    /// File `id`'s program as a build reads it: through its preprocessors
    /// when it has any (cJass's, textmacros: its expansion), with where its
    /// pieces are written; else its text.
    fn read_program(&self, id: &str) -> Option<(jass_rs::ast::Program, Option<&analysis::Expanded>)> {
        let e = self.files.get(id).filter(|e| e.doc.language == Language::Jass)?;
        let dialect = analysis::jass_dialect(&e.doc, e.settings.as_deref());
        let expansion = e.expansion.as_deref();
        let text = expansion.map_or(e.doc.text.as_str(), |x| x.map.text.as_str());
        Some((jass_rs::parse_with(text, dialect).ok()?, expansion))
    }

    /// Where `name` at `line` (1-based) of the text read (its column found
    /// by the name when `col` is 0) is written in file `id`: its line and
    /// column there; `None` when it's written elsewhere (another file, a
    /// macro's body).
    fn written_at(text: &str, expansion: Option<&analysis::Expanded>, name: &str, line: usize, col: usize) -> Option<(usize, usize)> {
        let col = if col > 0 {
            col
        } else {
            let l = parser_rs::lines::line(text, line)?;
            let b = l.match_indices(name).map(|(b, _)| b).find(|b| !l[b + name.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))?;
            l[..b].chars().count() + 1
        };
        match expansion {
            None => Some((line, col)),
            Some(x) => {
                let (spelled, _) = x.map.origin(line, col)?;
                (spelled.file == x.me).then_some((spelled.line, spelled.col))
            }
        }
    }

    /// The calls in file `id` of functions neither it nor the files it
    /// sees declare, with their arguments' types and what's wanted of them
    /// (`code_natives`). A file read through cJass or textmacros: as they
    /// make it (its lines too).
    /// `None` when it sees no game's `common.j` (names aren't checked then).
    /// What the names' check sees, as it does: the map's script's
    /// declarations, common.ai's natives (a map's code's too).
    pub fn unknown_calls(&self, id: &str) -> Option<Vec<jass_rs::names::UnknownCall>> {
        let (program, _) = self.read_program(id)?;
        let mut common = false;
        let mut env: Vec<&jass_rs::names::Declarations> = Vec::new();
        for (fid, _, _) in self.scope(id).filter(|(f, _, _)| *f != id) {
            common |= self.files[fid].game && crate::game::Script::of(Path::new(fid)) == Some(crate::game::Script::Common);
            env.extend(self.files[fid].declarations.as_deref());
        }
        if !common {
            return None;
        }
        let map = self.map_declarations(id);
        env.extend(map.as_ref());
        let ai = (crate::game::Script::for_file(Path::new(id)) != crate::game::Script::Ai).then(|| self.ai_natives(id)).flatten();
        if let Some(a) = &ai {
            env.push(&a.1);
        }
        Some(jass_rs::names::unknown_calls(&program, &env))
    }

    /// The parameters of the overload the call of `name` at `line`, `col`
    /// (1-based, codepoints) of file `id` calls (jass-vm's: the one
    /// its arguments fit, as a build chooses it), with what the files it
    /// sees declare; `None` when it calls no overload there. A file read
    /// through cJass or textmacros: as they make it.
    pub fn called_overload(&self, id: &str, name: &str, line: usize, col: usize) -> Option<Vec<String>> {
        let (program, expansion) = self.read_program(id)?;
        let text = expansion.map_or(self.files[id].doc.text.as_str(), |x| x.map.text.as_str());
        let env: Vec<&jass_rs::names::Declarations> = self.scope(id).filter(|(f, _, _)| *f != id).filter_map(|(f, _, _)| self.files[f].declarations.as_deref()).collect();
        jass_rs::names::resolve_calls(&program, &env)
            .into_iter()
            .filter(|(_, n, _)| n == name)
            .find(|(s, _, _)| {
                Workspace::written_at(text, expansion, name, s.start_line, s.start_col)
                    .is_some_and(|(l, c)| l == line && (c..=c + name.chars().count()).contains(&col))
            })
            .map(|(_, _, p)| p)
    }

    /// The parameters' types of the function `name` declared at `line` of
    /// file `id` (its line as written: one cJass or a textmacro makes,
    /// where its name is written).
    pub fn declared_params(&self, id: &str, name: &str, line: usize) -> Option<Vec<String>> {
        let (program, expansion) = self.read_program(id)?;
        let text = expansion.map_or(self.files[id].doc.text.as_str(), |x| x.map.text.as_str());
        fn all<'p>(items: &'p [jass_rs::ast::TopLevel], out: &mut Vec<&'p jass_rs::ast::FunctionSig>) {
            for i in items {
                match i {
                    jass_rs::ast::TopLevel::Function(f) => out.push(&f.sig),
                    jass_rs::ast::TopLevel::Library(l) => all(&l.items, out),
                    _ => {}
                }
            }
        }
        let mut sigs = Vec::new();
        all(&program.items, &mut sigs);
        sigs.into_iter()
            .filter(|s| s.name == name)
            .find(|s| Workspace::written_at(text, expansion, name, s.line, 0).is_some_and(|(l, _)| l == line))
            .map(|s| s.params.iter().map(|p| p.type_name.clone()).collect())
    }

    /// A vJASS file read through its textmacros: the text they make and
    /// where each piece of it is written (`analysis::Expanded`).
    pub fn expansion(&self, id: &str) -> Option<&analysis::Expanded> {
        self.files.get(id).and_then(|e| e.expansion.as_deref())
    }

    /// The settings `id` was last analyzed with: its project's.
    pub fn settings(&self, id: &str) -> Option<&Project> {
        self.files.get(id)?.settings.as_deref()
    }

    /// The text form of object data `id` and the game's metadata it was
    /// last checked with; `None` for any other file.
    pub fn object_text(&self, id: &str) -> Option<(&Document, &Metadata)> {
        let entry = self.files.get(id)?;
        Some((&entry.doc, entry.objects.as_deref()?))
    }

    /// Every file's id, text and symbols, in no particular order.
    /// A file of code's string literals (empty for any other).
    pub fn literals(&self, id: &str) -> &[parser_rs::Literal] {
        self.files.get(id).map_or(&[], |e| e.literals.as_slice())
    }

    pub fn all_files(&self) -> impl Iterator<Item = (&str, &Document, &[Occurrence])> {
        self.files.iter().map(|(id, e)| (id.as_str(), &e.doc, e.symbols.as_slice()))
    }

    /// A map changed on disk (or appeared, or went away): its files are
    /// read again. Open ones keep the editor's text.
    fn reload_map(&mut self, path: &Path) {
        let old = self.maps.remove(path).unwrap_or_default();
        let mut all = Vec::new();
        let mut kept = Vec::new();
        let _busy = crate::status::busy(format!("Reading map {}", path.display()));
        if map::is_map(path)
            && let Some(project) = self.member(path)
        {
            for (inner, doc) in map::files(path) {
                let id = path_id(&inner);
                all.push(id.clone());
                if !project.contains(&inner) {
                    continue;
                }
                kept.push(id.clone());
                if self.files.get(&id).is_some_and(|e| e.open) || self.is_shadowed(&id) {
                    continue;
                }
                self.files.insert(id.clone(), Entry::new(doc, false));
                self.dirty.insert(id);
            }
        }
        for id in old {
            if !kept.contains(&id) && self.files.get(&id).is_some_and(|e| !e.open) {
                self.remove(&id);
            }
        }
        if !all.is_empty() {
            self.maps.insert(path.to_path_buf(), all);
        }
    }

    /// Has the model `path` as read from disk, or a file in it?
    pub fn holds(&self, path: &Path) -> bool {
        self.files.iter().any(|(id, e)| !e.open && Path::new(id).starts_with(path))
    }

    /// Does a text open in the editor stand for the file `id`?
    fn is_shadowed(&self, id: &str) -> bool {
        self.shadowed.values().any(|d| d == id)
    }

    fn remove(&mut self, id: &str) {
        self.files.remove(id);
        self.dirty.remove(id);
        self.cleared.push(id.to_string());
    }

    /// The project `path` is a file of, if any (see the module docs):
    /// its nearest project, or a loaded project that lists it in
    /// `sources` from outside its own root. A map counts as a file too.
    fn member(&mut self, path: &Path) -> Option<Arc<Project>> {
        if Language::from_path(path).is_none() && !map::is_map_name(path) {
            return None;
        }
        self.owner(path)
    }

    /// The project whose `sources` take in `path`, whatever kind of file
    /// it is: its nearest project, or a loaded project that lists it from
    /// outside its own root. A file in a map belongs where the map does.
    fn owner(&mut self, path: &Path) -> Option<Arc<Project>> {
        if let Some(manifest) = self.imported.get(path).cloned()
            && let Some(project) = self.projects.for_file(&manifest)
        {
            return Some(project);
        }
        if let Some(project) = self.projects.for_file(path)
            && project.contains(path)
        {
            return Some(project);
        }
        let manifests: Vec<PathBuf> = self.manifests.iter().cloned().collect();
        manifests.iter().find_map(|m| {
            let project = self.projects.for_file(m)?;
            (!path.starts_with(&project.root) && project.contains(path)).then_some(project)
        })
    }

    /// The settings `path` is read with: its project's, or, for a file
    /// that isn't one of a project's files (outside `sources`, say), those
    /// of the nearest `wc3.bni` above it.
    fn settings_for(&mut self, path: &Path) -> Option<Arc<Project>> {
        self.member(path).or_else(|| self.projects.for_file(path))
    }

    /// The `game=` folders of the project `path` belongs to, in their
    /// order: the one whose `sources` take it in, else the nearest
    /// `wc3.bni` above it (a map next to its manifest belongs to that
    /// project, `sources` or not; see `settings_for`). None for a file
    /// with no `wc3.bni` above it.
    pub fn game_folders(&mut self, path: &Path) -> Vec<PathBuf> {
        self.settings_for(path).map(|p| p.game.clone()).unwrap_or_default()
    }

    /// The game's metadata for the object-data file `path` (`.w3a` ...),
    /// from its project's game folders (`game_folders`): empty outside a
    /// project. `None` when `path` isn't object data.
    pub fn object_metadata(&mut self, path: &Path) -> Option<Arc<Metadata>> {
        let kinds: Vec<Kind> = if crate::objects::is_collection_file(path) {
            w3o_rs::KINDS.to_vec()
        } else {
            vec![crate::text_form::kind_of(&path.to_string_lossy())?]
        };
        let lookup = self.lookup(path);
        Some(Arc::new(Metadata(kinds.into_iter().map(|k| (k, self.objects.get(&lookup, k))).collect())))
    }

    /// A binary file as text, or its text as the file's bytes
    /// (`objects::TO_TEXT`, `TO_BYTES`; `SETTLE`), whatever its kind: by its name,
    /// with its project's game. The error is a message to show.
    pub fn convert(&mut self, op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        let path = Path::new(name);
        if crate::models::is_model_file(path) {
            crate::models::convert(op, name, data)
        } else if crate::cameras::is_camera_file(path) {
            crate::cameras::convert(op, name, data)
        } else if op == crate::objects::SETTLE {
            crate::text_form::settle(path).map(|_| Vec::new())
        } else if crate::terrain::is_terrain_file(path) {
            crate::terrain::convert(op, name, data)
        } else if crate::mapinfo::is_info_file(path) {
            crate::mapinfo::convert(op, name, data)
        } else if crate::regions::is_region_file(path) {
            crate::regions::convert(op, name, data)
        } else if crate::sounds::is_sound_file(path) {
            crate::sounds::convert(op, name, data)
        } else if crate::ai::is_ai_file(path) {
            let names = self.names(path);
            crate::ai::convert(op, name, data, &names.ai_functions)
        } else if crate::imports::is_import_file(path) {
            crate::imports::convert(op, name, data)
        } else if crate::minimap::is_minimap_file(path) {
            crate::minimap::convert(op, name, data)
        } else if crate::replays::is_replay_file(path) {
            crate::replays::convert(op, name, data)
        } else if crate::placement::is_placement_file(path) {
            crate::placement::convert(op, name, data)
        } else if crate::triggers::is_trigger_file(path) {
            let names = self.names(path);
            crate::triggers::convert(op, name, data, &names.triggers)
        } else if crate::customtext::is_custom_text_file(path) {
            crate::customtext::convert(op, name, data)
        } else {
            let meta = self.object_metadata(path).unwrap_or_default();
            if crate::objects::is_collection_file(path) {
                crate::objects::convert_collection(op, name, data, &meta)
            } else {
                crate::objects::convert(op, name, data, meta.single())
            }
        }
    }

    /// The names (`names::Names`) the ids in the text form at `path` show
    /// as, from its project's layers.
    pub fn names(&mut self, path: &Path) -> Arc<Names> {
        let lookup = self.lookup(path);
        self.names.get(&lookup)
    }

    /// What the trigger files (`.trg`) file `id` sees declare, but
    /// itself: worked out once for the files and texts they are (by their
    /// ids and [`Document::revision`]s), not again each query, nor when
    /// `id` alone changes.
    pub fn project_triggers(&self, id: &str) -> Arc<crate::triggers::ProjectTriggers> {
        use std::hash::{Hash, Hasher};
        let me = id.to_string();
        let files: Vec<(&str, &Document)> = self
            .scope_of(id, move |fid, d| fid != me && d.path.as_deref().is_some_and(crate::triggers::is_trg_file))
            .map(|(fid, d, _)| (fid, d))
            .collect();
        // Which files, in any order (each one's hash, summed), seen by whom.
        let mut seen_by = std::hash::DefaultHasher::new();
        (id, files.len()).hash(&mut seen_by);
        let key = files.iter().fold(seen_by.finish(), |sum, (fid, d)| {
            let mut h = std::hash::DefaultHasher::new();
            fid.hash(&mut h);
            d.revision().hash(&mut h);
            sum.wrapping_add(h.finish())
        });
        if let Ok(kept) = self.project_triggers.lock()
            && let Some((_, p)) = kept.iter().find(|(k, _)| *k == key)
        {
            return p.clone();
        }
        let mut files = files;
        files.sort_by(|a, b| a.0.cmp(b.0));
        let made = Arc::new(crate::triggers::ProjectTriggers::of(&files));
        if let Ok(mut kept) = self.project_triggers.lock() {
            if kept.len() >= 8 {
                kept.remove(0);
            }
            kept.push((key, made.clone()));
        }
        made
    }

    /// The text of file `id`, the names its ids show as, and for terrain
    /// what its points say, when it's the text form of regions, sounds,
    /// terrain or map info.
    pub fn names_text(&self, id: &str) -> Option<(&Document, &Names, Option<&w3e_rs::text::Usage>)> {
        let entry = self.files.get(id)?;
        Some((&entry.doc, entry.names.as_deref()?, entry.usage.as_deref()))
    }

    /// What the points of the terrain file at `path` say, read once from
    /// the file (on disk or in its map) until it changes on disk.
    fn terrain_usage(&mut self, path: &Path) -> Option<Arc<w3e_rs::text::Usage>> {
        self.usage
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let bytes = crate::text_form::read(path, &Default::default()).and_then(Result::ok).or_else(|| map::bytes(path))?;
                let terrain = w3e_rs::parse(&bytes).ok()?;
                Some(Arc::new(w3e_rs::text::Usage::of(&terrain)))
            })
            .clone()
    }

    /// Where the files `path` is read with are looked up: its project's
    /// game folders and map roots (`game::Lookup`); nothing outside a
    /// project.
    ///
    /// A file inside a map that isn't one of the project's roots (a map
    /// kept in the repository to take things from) is read with that map
    /// alone over the game: the game folders, then the map.
    pub fn lookup(&mut self, path: &Path) -> crate::game::Lookup {
        match self.settings_for(path) {
            Some(project) => crate::game::Lookup::for_file(&project, path),
            None => crate::game::Lookup::default(),
        }
    }

    /// Every folder whose changes matter: the workspace folders, and the
    /// roots, sources and game folders of every loaded project (which may
    /// lie outside them). Folders inside another listed one are left out.
    /// Is `path` a folder (or one gone: no extension, not there) that a
    /// project's `sources=` or `root=` names, or one above such?
    fn names_folder(&mut self, path: &Path) -> bool {
        if !(path.is_dir() || (!path.exists() && path.extension().is_none())) {
            return false;
        }
        let manifests: Vec<PathBuf> = self.manifests.iter().cloned().collect();
        manifests.iter().any(|m| {
            self.projects.for_file(m).is_some_and(|project| {
                project.sources.iter().map(|g| &g.base).chain(&project.roots).any(|named| named.starts_with(path))
            })
        })
    }

    pub fn watch_paths(&mut self) -> Vec<PathBuf> {
        let mut paths = self.roots.clone();
        let manifests: Vec<PathBuf> = self.manifests.iter().cloned().collect();
        for m in manifests {
            if let Some(project) = self.projects.for_file(&m) {
                paths.push(project.root.clone());
                paths.extend(project.scopes().into_iter().filter(|s| s.is_dir()));
                paths.extend(project.game.iter().filter(|g| g.is_dir()).cloned());
            }
        }
        // Imported files outside the projects' folders: their folders.
        paths.extend(self.imported.keys().filter_map(|f| f.parent().map(Path::to_path_buf)));
        paths.sort();
        paths.dedup();
        let mut out: Vec<PathBuf> = Vec::new();
        for p in paths {
            if !out.iter().any(|kept| p.starts_with(kept)) {
                out.push(p);
            }
        }
        out
    }

    /// Brings the disk side of the model up to date: finds the projects,
    /// loads their files that aren't loaded yet, and drops files that are
    /// no longer part of any project (unless they're open).
    /// An `assets.bni` of a project changed: the references of the assets
    /// changed in it moved in the project's files (`assets::moved`); the
    /// files changed come back to `disk_changed` as any.
    fn assets_changed(&mut self, paths: &[PathBuf]) {
        for path in paths.iter().filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(wc3_build::assets::FILE))) {
            let Some(project) = self.projects.for_file(path) else { continue };
            if crate::assets::file(&project).ok().as_deref() != Some(path.as_path()) {
                continue;
            }
            let new = std::fs::read(path).map(crate::document::decode).unwrap_or_default();
            let Some(old) = self.assets_seen.insert(path.clone(), new.clone()) else { continue };
            let (_, moves) = crate::assets::moved(&old, &new);
            match crate::assets::move_references(&project, &moves) {
                Ok(files) if !files.is_empty() => eprintln!("{}: {} assets changed, their references moved in {} files", path.display(), moves.len(), files.len()),
                Ok(_) => {}
                Err(e) => eprintln!("{}: {e}", path.display()),
            }
            if let Ok(text) = std::fs::read(path) {
                self.assets_seen.insert(path.clone(), crate::document::decode(text));
            }
        }
    }

    /// A project's own `Terrain.slk` changed, or went: what its tiles
    /// forbade otherwise than the table that counts now is kept to ask
    /// about ([`Self::take_tiles_lost`]).
    fn tables_changed(&mut self, paths: &[PathBuf]) {
        let named = |p: &Path| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("Terrain.slk"));
        for manifest in self.manifests.clone() {
            let Some(project) = self.projects.for_file(&manifest) else { continue };
            let seen = self.tables.get(&project.root);
            if !paths.iter().any(|p| project.roots.iter().any(|r| p == r || named(p) && p.starts_with(r)) || seen.is_some_and(|t| t.path.starts_with(p))) {
                continue;
            }
            let now = OwnTable::of(&project);
            let gone = seen.filter(|t| project.roots.contains(&t.root) && now.as_ref().is_none_or(|n| n.root != t.root));
            // (A root gone whole isn't a table taken out of it. One lower
            // than the table there now wasn't what counted.)
            let place = |root: &Path| project.roots.iter().position(|r| r == root);
            if let Some(gone) = gone.filter(|t| t.root.exists() && now.as_ref().is_none_or(|n| place(&n.root) < place(&t.root)))
                && let Some((table, _)) = crate::game::Lookup::of(&project).open().0.read(crate::tile_pathing::TABLE)
            {
                let counts = crate::tile_pathing::of_table(&crate::document::decode(table));
                let lost = crate::tile_pathing::lost(&gone.tiles, &counts, &crate::tile_pathing::of(&project.root));
                if !lost.is_empty() {
                    self.tiles_lost.insert(project.root.clone(), (gone.path.clone(), lost));
                    self.tiles_to_ask.push(project.root.clone());
                }
            } else {
                self.tiles_lost.remove(&project.root);
            }
            match now {
                Some(t) => self.tables.insert(project.root.clone(), t),
                None => self.tables.remove(&project.root),
            };
        }
    }

    /// What the tables gone since the last call took with them, to ask
    /// about: the project's folder, the table's path, its tiles.
    pub fn take_tiles_lost(&mut self) -> Vec<(PathBuf, PathBuf, crate::tile_pathing::Rules)> {
        let mut ask = std::mem::take(&mut self.tiles_to_ask);
        ask.sort();
        ask.dedup();
        ask.into_iter().filter_map(|root| self.tiles_lost.get(&root).map(|(path, lost)| (root.clone(), path.clone(), lost.clone()))).collect()
    }

    /// What the table gone from the project in `root` took with it, into
    /// its `tiles.bni`; a tile that's there stays as it is.
    pub fn keep_tiles(&mut self, root: &Path) -> Result<(), String> {
        let (_, mut rules) = self.tiles_lost.get(root).cloned().ok_or("Terrain.slk is there again: nothing to keep.")?;
        rules.extend(crate::tile_pathing::of(root));
        let file = root.join(crate::tile_pathing::FILE);
        std::fs::write(&file, crate::tile_pathing::write(&rules)).map_err(|e| format!("{}: {e}", file.display()))?;
        self.tiles_lost.remove(root);
        Ok(())
    }

    fn sync_disk(&mut self) {
        let mut manifests: HashSet<PathBuf> =
            self.manifests.iter().filter(|m| m.is_file()).cloned().collect();
        for root in &self.roots {
            let _busy = crate::status::busy(format!("Looking for projects in {}", root.display()));
            walk(root, &mut |p| {
                if project::is_manifest(p) && !project::is_local(p) {
                    manifests.insert(p.to_path_buf());
                }
            });
        }
        for entry in self.files.values().filter(|e| e.open) {
            if let Some(m) = entry.doc.path.as_deref().and_then(project::find_manifest) {
                manifests.insert(m);
            }
        }

        let mut wanted: HashMap<String, PathBuf> = HashMap::new();
        let mut maps: Vec<(PathBuf, Arc<Project>)> = Vec::new();
        let mut imported: HashMap<PathBuf, PathBuf> = HashMap::new();
        for manifest in &manifests {
            let Some(project) = self.projects.for_file(manifest) else {
                continue;
            };
            if let Ok(f) = crate::assets::file(&project)
                && let Ok(text) = std::fs::read(&f)
            {
                self.assets_seen.entry(f).or_insert_with(|| crate::document::decode(text));
            }
            if self.tables.get(&project.root).is_none_or(|t| !project.roots.contains(&t.root)) {
                match OwnTable::of(&project) {
                    Some(t) => self.tables.insert(project.root.clone(), t),
                    None => self.tables.remove(&project.root),
                };
            }
            let before: HashSet<String> = wanted.keys().cloned().collect();
            wanted.insert(path_id(manifest), manifest.clone());
            let local = manifest.with_file_name(project::LOCAL);
            if local.is_file() {
                wanted.insert(path_id(&local), local);
            }
            for scope in project.scopes() {
                let _busy = crate::status::busy(format!("Listing {}", scope.display()));
                walk(&scope, &mut |p| {
                    let owned = !p.starts_with(&project.root)
                        || project::find_manifest(p).as_deref() == Some(manifest.as_path());
                    if !owned || !project.contains(p) {
                        return;
                    }
                    if Language::from_path(p).is_some() {
                        wanted.entry(path_id(p)).or_insert_with(|| p.to_path_buf());
                    } else if map::is_map_name(p) && !maps.iter().any(|(m, _)| m == p) {
                        maps.push((p.to_path_buf(), project.clone()));
                    }
                });
            }
            // What its JASS imports (`//! import`), wherever it is: the
            // project's too, and what that imports.
            let mut queue: Vec<PathBuf> = wanted.iter().filter(|(id, _)| !before.contains(*id)).map(|(_, p)| p.clone()).filter(|p| Language::from_path(p) == Some(Language::Jass)).collect();
            while let Some(file) = queue.pop() {
                let text = match self.files.get(&path_id(&file)) {
                    Some(e) => e.doc.text.clone(),
                    None => match std::fs::read(&file) {
                        Ok(b) => crate::document::decode(b),
                        Err(_) => continue,
                    },
                };
                for (_, import) in analysis::imports(&text) {
                    let Some(target) = analysis::import_target(&file, &import, Some(&project.root)) else { continue };
                    if Language::from_path(&target).is_none() || wanted.contains_key(&path_id(&target)) {
                        continue;
                    }
                    wanted.insert(path_id(&target), target.clone());
                    imported.insert(target.clone(), manifest.clone());
                    queue.push(target);
                }
            }
        }
        self.manifests = manifests;
        self.imported = imported;

        // A map already in the model isn't read again: its files are known,
        // and the ones the project (still) wants are loaded below if they
        // aren't yet. A new map is read once.
        let mut found_maps = HashMap::new();
        self.root_maps = maps.iter().filter(|(m, p)| p.roots.contains(m)).map(|(m, _)| m.clone()).collect();
        for (path, project) in maps {
            let ids = match self.maps.remove(&path) {
                Some(ids) => ids,
                None => {
                    let _busy = crate::status::busy(format!("Reading map {}", path.display()));
                    let mut ids = Vec::new();
                    for (inner, doc) in map::files(&path) {
                        let id = path_id(&inner);
                        if project.contains(&inner) && !self.files.contains_key(&id) && !self.is_shadowed(&id) {
                            self.files.insert(id.clone(), Entry::new(doc, false));
                            self.dirty.insert(id.clone());
                        }
                        ids.push(id);
                    }
                    ids
                }
            };
            for id in ids.iter().filter(|id| project.contains(Path::new(id))) {
                wanted.insert(id.clone(), PathBuf::from(id));
            }
            if !ids.is_empty() {
                found_maps.insert(path, ids);
            }
        }
        self.maps = found_maps;

        // The game files of every project, shared by projects with the same
        // `game=` folders; each set is read once.
        let mut games = HashMap::new();
        let mut project_games = HashMap::new();
        for manifest in &self.manifests.clone() {
            let Some(project) = self.projects.for_file(manifest) else {
                continue;
            };
            let lookup = crate::game::Lookup::of(&project);
            if lookup.is_empty() {
                continue;
            }
            let ids: Vec<String> = match games.get(&lookup).or_else(|| self.games.get(&lookup)) {
                Some(ids) => ids.clone(),
                None => {
                    let _busy = crate::status::busy(format!("Reading the game's scripts for {}", crate::status::name(&project.root)));
                    crate::game::scripts(&lookup)
                }
                    .into_iter()
                    .map(|(path, doc)| {
                        let id = path_id(&path);
                        if !self.files.get(&id).is_some_and(|e| e.open) {
                            self.files.insert(id.clone(), Entry::game(doc, false));
                            self.dirty.insert(id.clone());
                        }
                        id
                    })
                    .collect(),
            };
            for id in &ids {
                wanted.insert(id.clone(), PathBuf::from(id));
            }
            games.insert(lookup, ids.clone());
            project_games.insert(project.root.clone(), ids);
        }
        self.games = games;
        self.project_games = project_games;
        // A file may have become a game file, or stopped being one.
        let game_ids: HashSet<String> = self.games.values().flatten().cloned().collect();
        for (id, entry) in self.files.iter_mut() {
            let game = game_ids.contains(id);
            if entry.game != game {
                entry.game = game;
                self.dirty.insert(id.clone());
            }
        }

        let _busy = crate::status::busy(format!("Loading the projects' files ({})", wanted.len()));
        for (id, path) in &wanted {
            if self.files.contains_key(id) || self.is_shadowed(id) {
                continue;
            }
            if let Some(doc) = load(path) {
                let entry = if self.is_game(id) { Entry::game(doc, false) } else { Entry::new(doc, false) };
                self.files.insert(id.clone(), entry);
                self.dirty.insert(id.clone());
            }
        }
        let gone: Vec<String> = self
            .files
            .iter()
            .filter(|(id, e)| !e.open && !wanted.contains_key(*id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.remove(&id);
        }
    }
}

/// Is `id` the file `Scripts\Blizzard.j` (any case) inside `map`?
/// Is `id` one of the game's scripts (`game::SCRIPTS`) at its place in
/// `map`, in any case?
fn is_script_in(map: &Path, id: &str) -> bool {
    Path::new(id).strip_prefix(map).is_ok_and(|rel| {
        let rel: Vec<String> = rel.iter().map(|p| p.to_string_lossy().to_lowercase()).collect();
        crate::game::SCRIPTS
            .iter()
            .any(|s| s.to_lowercase().split('\\').map(String::from).collect::<Vec<_>>() == rel)
    })
}

/// A file's disk version (from inside its map for a file in a map), or
/// `None` if it can't be read or has no known language.
fn load(path: &Path) -> Option<Document> {
    if !path.exists() {
        return map::load(path);
    }
    let language = Language::from_path(path)?;
    let bytes = std::fs::read(path).ok()?;
    if crate::customtext::is_custom_text_file(path) {
        return crate::customtext::document(path, &bytes);
    }
    let text = crate::document::decode(bytes);
    Some(Document::new(language, 0, text, Some(path.to_path_buf())))
}

/// Calls `f` for `path` if it's a file, or for every file below it if it's
/// a folder, skipping hidden folders and not following symlinked ones.
fn walk(path: &Path, f: &mut impl FnMut(&Path)) {
    if path.is_file() {
        f(path);
        return;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let child = entry.path();
        if kind.is_dir() {
            if !project::is_hidden(&entry.file_name()) {
                walk(&child, f);
            }
        } else if kind.is_file() || (kind.is_symlink() && child.is_file()) {
            f(&child);
        }
    }
}

/// `items.iter().map(f)`, spread over the CPU cores when there's more
/// than one item.
fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let chunk = items.len().div_ceil(threads);
    let f = &f;
    std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| s.spawn(move || part.iter().map(f).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("analysis panicked")).collect()
    })
}

/// Is `doc` a map's own script, `war3map.j` inside a map (`in_map`)?
fn is_built_script(doc: &Document, in_map: bool) -> bool {
    in_map && doc.path.as_deref().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("war3map.j"))
}

#[cfg(test)]
#[path = "workspace.test.rs"]
mod tests;

/// A project's roots and what a build makes of them.
type MadeOf = (Vec<PathBuf>, Arc<Made>);

/// What a build of a project's map makes of its files ([`Workspace::made`]).
#[derive(Default)]
pub struct Made {
    /// The names of its functions.
    names: HashSet<String>,
    /// The names of its globals (`gg_rct_*`, `gg_unit_*` ...).
    globals: HashSet<String>,
    /// Its functions in the game's JASS (`main` twice: its parts before
    /// and after the code's).
    text: String,
    /// The words of `text`.
    words: HashSet<String>,
}

/// What the files one of a project's sees use ([`Workspace::used`]), of
/// their [`Facts`](crate::facts::Facts).
#[derive(Default)]
struct Used<'a> {
    /// Each name's references: how many, the files they're in.
    refs: HashMap<&'a str, (usize, Vec<&'a str>)>,
    /// The names as they're written, and what `ExecuteFunc` calls.
    names: HashSet<&'a str>,
    /// The functions declared.
    functions: HashSet<&'a str>,
    /// The words of strings (a global's name in
    /// `TriggerRegisterVariableEvent`).
    words: HashSet<&'a str>,
    /// What a build makes of the map's files.
    made: Arc<Made>,
    /// The project's functions the same as another's (`duplicate-function`).
    same: HashMap<String, String>,
    /// The functions that only pass their parameters on (`wrapper-call`).
    wrappers: Vec<jass_rs::fix::Wrapper>,
    wrappers_key: u64,
    /// Each global's values (`None`: one told only as the game runs).
    assigned: HashMap<&'a str, Option<Vec<&'a str>>>,
    /// The names `ExecuteFunc` makes as the game runs ([`Workspace::computed_calls`]).
    computed: Vec<(&'a str, &'a str)>,
}

/// May one of the names `computed` ([`Workspace::computed_calls`]) come to
/// `name`, a function's of no parameters?
pub fn may_be(computed: &[(&str, &str)], name: &str) -> bool {
    computed.iter().any(|(head, tail)| name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail))
}

impl Used<'_> {
    /// Is `name` used by code, the build's too?
    fn uses(&self, name: &str) -> bool {
        self.refs.contains_key(name) || self.names.contains(name) || self.made.words.contains(name)
    }

    /// Is `name` in a string, or in what a build makes?
    fn says(&self, name: &str) -> bool {
        self.words.contains(name) || self.made.words.contains(name)
    }
}

impl Made {
    fn of(m: &wc3_build::ir::Module) -> Made {
        let text = wc3_build::jass::print_code(m);
        Made { names: m.functions.iter().map(|f| f.sig.name.clone()).collect(), globals: m.globals.iter().map(|g| g.name.clone()).collect(), words: words(&text).map(String::from).collect(), text }
    }
}

/// A view of code the editor shows (what a build makes, a file without
/// it, what its textmacros make): highlighted, its problems its file's.
fn is_view(id: &str) -> bool {
    id.starts_with("wc3made:") || id.starts_with("wc3merge:") || id.starts_with("wc3expanded:")
}

/// The functions `program` declares by their own names (at its top, in a
/// library or scope but not private or public, which a build renames):
/// each with its line (1-based).
fn top_functions(program: &jass_rs::Program) -> Vec<(String, usize)> {
    fn walk(items: &[jass_rs::ast::TopLevel], out: &mut Vec<(String, usize)>) {
        use jass_rs::ast::{Access, TopLevel};
        for item in items {
            match item {
                TopLevel::Function(f) if f.sig.modifiers.access == Access::Default => out.push((f.sig.name.clone(), f.sig.line)),
                TopLevel::Library(l) => walk(&l.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&program.items, &mut out);
    out
}

/// Where `name` is on line `line` (1-based) of `text`, after `function`.
fn name_range(text: &str, line: usize, name: &str) -> Option<crate::document::Range> {
    name_in_line(text.lines().nth(line.checked_sub(1)?)?, line, name)
}

/// [`name_range`] in the text's line `line` (1-based), `at`.
pub(crate) fn name_in_line(at: &str, line: usize, name: &str) -> Option<crate::document::Range> {
    let from = at.find("function").map_or(0, |k| k + "function".len());
    let start = from + at[from..].find(name)?;
    let col = at[..start].encode_utf16().count() as u32;
    let line = (line - 1) as u32;
    Some(crate::document::Range { start: crate::document::Position { line, character: col }, end: crate::document::Position { line, character: col + name.encode_utf16().count() as u32 } })
}
