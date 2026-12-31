//! Building a project's map: a `[build]` of its `wc3.bni` (see
//! docs/build.md).
//!
//! - **The map's files** are its roots', each over the ones before (the
//!   last that has a file wins, as the lookup finds it), but for what's
//!   the project's and not the game's: the patches of the editor's files
//!   (`X.patch.txt`), `.trg` files, the project's code, `wc3.bni`, the
//!   map's script (made anew) and the archive's own files.
//! - **The script** (`war3map.j`) is `wc3_build::whole`'s: the map's part
//!   made of its files (through the project's lookup), the triggers, the
//!   map's custom script (the roots' `war3map.wct`, when they have one,
//!   whatever the triggers are: a trigger file's code of custom text
//!   beside it, `X.j`, over its piece there), the project's code,
//!   JassHelper's preprocessor
//!   run over all of it (`//! import "path"` found beside the importing
//!   file, else in the project's folder, else in its layers). The triggers are the
//!   project's `.trg` files when it has any (in the order of their paths),
//!   else the `war3map.wtg` of the roots; the code of a trigger of custom
//!   text is in the roots' `war3map.wct`, found by the trigger's name; a
//!   trigger file's `.j` beside it (the project's code) stands for its
//!   piece there.
//! - **The archive**: always a new one (the base's tables, sizes and
//!   protection aren't the build's), with the header of a map (`HM3W`: its
//!   name, flags and players from `war3map.w3i`). When the first root is a
//!   map, its files nobody knows the names of (a protected map's) are
//!   carried as they're stored (`storm_rs::archive::carry`).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use jass_rs::Dialect;
use storm_rs::archive::{MpqArchiveBuilder, carry, create::MpqCreateOptions, folder_files};
use storm_rs::MpqArchive;
use wc3_build::whole::{Code, Input};
use wtg_rs::text::{Declared, Scope};

use crate::game::{Game, Lookup};
use crate::project::Project;

/// What a build made.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    /// The build's name.
    pub name: String,
    /// Where the map was written.
    pub out: PathBuf,
    /// The map whose files without names the archive carries, if any (the first root, when a map).
    pub base: Option<PathBuf>,
    /// The map's files (the script among them).
    pub files: usize,
    /// The script's name (`war3map.j`, `war3map.lua`) and lines.
    pub script: String,
    pub script_lines: usize,
    /// Where the triggers came from: `.trg` files, `war3map.wtg`, none.
    pub triggers: String,
    /// What it says about the build: layers that couldn't be read, names
    /// left long.
    pub notes: Vec<String>,
    /// What's wrong with the script, which is written all the same
    /// (AngelScript's `ExecuteFunc` of a name that can't be told).
    pub errors: Vec<String>,
    /// The natives its `war3map.j` declares that the project's game hasn't
    /// ([`foreign_natives`]): a game without them doesn't load the map.
    pub foreign: Vec<String>,
}

/// The natives the script `script` declares that neither `common.j` nor
/// `common.ai` (`read` from the project's layers) does. The game compiles
/// no script with one its engine hasn't: the map isn't loaded, and it
/// stays in its menu, saying nothing (1.26a, seen). None without a
/// `common.j`.
pub fn foreign_natives(script: &str, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Vec<String> {
    let of = |n: &str| read(n).map(|b| wc3_build::from_jass::native_signatures(&crate::document::decode(b)));
    let Some(mut has) = of("Scripts\\common.j") else { return Vec::new() };
    has.extend(of("Scripts\\common.ai").into_iter().flatten());
    let has: std::collections::HashSet<String> = has.into_iter().map(|s| s.name).collect();
    wc3_build::from_jass::native_signatures(script).into_iter().map(|s| s.name).filter(|n| !has.contains(n)).collect()
}

/// `foreign`, said: how many, the first of them.
pub fn foreign_said(foreign: &[String]) -> String {
    let more = foreign.len().saturating_sub(5);
    format!("war3map.j declares {} native{} the project's game hasn't ({}{})", foreign.len(), if foreign.len() == 1 { "" } else { "s" }, foreign[..foreign.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
}

/// The map's files, by their names in lowercase: the name to write,
/// where it comes from.
type Files = BTreeMap<String, (String, From)>;

/// Where a file of the map comes from.
#[derive(Debug, Clone, PartialEq)]
enum From {
    /// A file on disk, in a root folder.
    Disk(PathBuf),
    /// A file on disk kept as its text form (`crate::text_form`).
    Text(PathBuf),
    /// A root map (by its root's number), the file's name in it.
    Archive(usize, String),
}

/// The game's declarations a map's script runs over: `Scripts\\common.j`
/// and `Scripts\\Blizzard.j` (`common.ai` for an AI script, `ai`), `read`
/// from a project's layers. Empty without a `common.j`: names aren't
/// checked then (every native would be unknown).
pub fn game_declarations(read: &dyn Fn(&str) -> Option<Vec<u8>>, ai: bool) -> Vec<jass_rs::names::Declarations> {
    let game = |n: &str| read(n).map(crate::document::decode).and_then(|t| jass_rs::parse(&t).ok()).map(|p| jass_rs::names::Declarations::of(&p));
    let Some(common) = game("Scripts\\common.j") else { return Vec::new() };
    let second = if ai { "Scripts\\common.ai" } else { "Scripts\\Blizzard.j" };
    std::iter::once(common).chain(game(second)).collect()
}

/// The build's own errors in the `war3map.j` it made: the script read as
/// strict JASS, the game's (`jass_rs::strict::check`: a parse error, a
/// rule of the group `strict` such as a call above its function, a
/// declaration twice, a name or type over the game's `common.j` and
/// `Blizzard.j`, `read` from the project's layers; not
/// `dynamic-execute-func`: the code's, not the build's). The sources are
/// jass-vm; what the game runs is strict, and anything here is the
/// build's mistake, not the code's.
pub fn strict_check(script: &str, read: &dyn Fn(&str) -> Option<Vec<u8>>, options: &jass_rs::lint::Options) -> Vec<String> {
    let mut env = game_declarations(read, false);
    // common.ai's natives: declared before the first function, or an error.
    let ai = read("Scripts\\common.ai").map(|b| jass_rs::ai::natives(&crate::document::decode(b))).unwrap_or_default();
    env.push(jass_rs::ai::declarations(&ai));
    let env: Vec<&jass_rs::names::Declarations> = env.iter().collect();
    let undeclared = jass_rs::parse_with(script, jass_rs::Dialect::Strict).map(|p| jass_rs::ai::undeclared(script, &p, &ai)).unwrap_or_default();
    jass_rs::strict::check_with(&[("war3map.j", script)], &env, options)
        .into_iter()
        .map(|f| f.diagnostic)
        .chain(undeclared)
        // An `ExecuteFunc` of a name told as the game runs is the code's
        // (its error said in the sources), and the game runs it.
        .filter(|d| d.level == parser_rs::Level::Error && d.rule != parser_rs::rule::DYNAMIC_EXECUTE_FUNC)
        .map(|d| format!("war3map.j:{}: the build made what the game doesn't read (strict JASS): {}", d.line, d.message))
        .collect()
}

/// The build `name` of `project` (its first without a name; a build of
/// its own without a `[build]`), made.
pub fn build(project: &Project, name: Option<&str>) -> Result<Built, Vec<String>> {
    let b = project.build_named(name).ok_or_else(|| vec![format!("the project has no build named '{}' ({})", name.unwrap_or(""), names(project))])?;
    if let Some(problem) = project.out_problem(&b) {
        return Err(vec![problem]);
    }
    let out = b.out(project);
    let lookup = Lookup::of(project);
    let (game, mut notes) = lookup.open();
    let names = crate::names::names(&lookup);
    let alone = project.roots.is_empty();
    let (mut code, variables, initialization, triggers) = code(project, &game, &names, alone, true)?;
    // No triggers (a protected map's `war3map.wtg` taken out): its
    // `war3map.wct` can't be told whose, and is what's left of them, the
    // map's code being its `war3map.j`: not built.
    if triggers == "none" && code.iter().any(|c| c.name == "war3map.wct") {
        code.retain(|c| c.name != "war3map.wct");
        notes.push("the map has no triggers: its war3map.wct (what's left of them) isn't built".to_string());
    }
    // For jvm: its declarations first (the code declares none of them);
    // a map's own script kept as it is (no code) declares its own.
    if b.script == wc3_build::jass::Script::Jvm && !code.is_empty() {
        let common_j = game.read("Scripts\\common.j").map(|(b, _)| crate::document::decode(b));
        let text = crate::jvm::script(common_j.as_deref());
        if !text.is_empty() {
            code.insert(0, Code { name: crate::jvm::FILE.into(), text, dialect: Dialect::JassVm });
        }
    }
    let read = |n: &str| game.read(n).map(|(b, _)| b);
    let read_patched = |n: &str| game.read_patched(n);
    // JassHelper's `//! import "path"`: beside the file importing it, else
    // in the project's folder, else in the project's layers (the map's
    // roots, the game) as a file of the map.
    let import = |from: &str, path: &str| -> Option<(String, String)> {
        let rel = path.replace('\\', "/");
        let candidates = [Path::new(from).parent().map(|d| d.join(&rel)), Some(project.root.join(&rel))];
        if let Some(p) = candidates.into_iter().flatten().find(|p| p.is_file()) {
            return std::fs::read(&p).ok().map(|b| (p.to_string_lossy().into_owned(), crate::document::decode(b)));
        }
        game.read(&path.replace('/', "\\")).map(|(b, _)| (path.to_string(), crate::document::decode(b)))
    };
    let said = |e: Vec<wc3_build::ir::Error>| e.into_iter().map(|e| if e.origin.line > 0 { format!("{}:{}: {}", e.origin.file, e.origin.line, e.message) } else { format!("{}: {}", e.origin.file, e.message) }).collect::<Vec<_>>();
    // The game's natives and functions: what a hook of one takes, what
    // Lua's of them give back.
    let game_sigs = || -> Vec<wc3_build::ir::Signature> {
        ["Scripts\\common.j", "Scripts\\Blizzard.j"].iter().filter_map(|n| read(n)).flat_map(|b| wc3_build::from_jass::signatures(&crate::document::decode(b))).collect()
    };

    // Code alone: its script, nothing of a map's.
    if alone {
        let sources: Vec<(wc3_build::from_jass::Source, Dialect)> = code.iter().map(|c| (wc3_build::from_jass::Source { name: &c.name, text: &c.text }, c.dialect)).collect();
        let text = |n: &str| read(n).map(crate::document::decode).unwrap_or_default();
        // AngelScript's: common.j's names in Jass::, what's used of Blizzard.j.
        let (common_j, blizzard_j) = if b.script == wc3_build::jass::Script::AngelScript { (text("Scripts\\common.j"), text("Scripts\\Blizzard.j")) } else { Default::default() };
        let options = wc3_build::jass::Options { uglify: b.uglify, inline: b.inline, dead_code: b.dead_code, string_hash: b.string_hash, game: game_sigs(), script: b.script, common_j, blizzard_j, game_types: read("Scripts\\common.j").map(|b| wc3_build::from_jass::types(&crate::document::decode(b))).unwrap_or_default(), ai_natives: read("Scripts\\common.ai").map(|b| wc3_build::from_jass::native_signatures(&crate::document::decode(b))).unwrap_or_default(), array_size: b.array_size.unwrap_or(wc3_build::jass::ARRAY_SIZE), beside: Default::default() };
        // The game's declarations: an overload's arguments' types by them.
        let game_declared = game_declarations(&read, false);
        let env: Vec<&jass_rs::names::Declarations> = game_declared.iter().collect();
        let module = wc3_build::from_jass::module_with_env(&sources, &import, &env).map_err(said)?;
        if let Some(e) = module.externals.first() {
            return Err(vec![format!("{}:{}: `//! external {}` runs a tool on the map, and code alone makes no map: give the project a [map] root=", e.origin.file, e.origin.line, e.tool)]);
        }
        if b.script == wc3_build::jass::Script::Jvm {
            return Err(vec![format!("{}: script=jvm makes a map's program, and code alone makes no map: give the project a [map] root=", b.title())]);
        }
        let built = wc3_build::jass::build_with(&module, &options).map_err(said)?;
        notes.extend(built.notes);
        let mut errors = said(built.problems);
        if b.script == wc3_build::jass::Script::Jass {
            errors.extend(strict_check(&built.script, &read, &Project::jass_lint_options(&project.settings, None)));
        }
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
        }
        std::fs::write(&out, &built.script).map_err(|e| vec![format!("{}: {e}", out.display())])?;
        return Ok(Built { name: b.name, out, base: None, files: 1, script: format!("war3map.{}", b.script.extension()), script_lines: parser_rs::lines::lines(&built.script).count(), triggers, notes, errors, foreign: Vec::new() });
    }

    // A program alone runs on wc3-run's VM only.
    if b.script == wc3_build::jass::Script::Jvm && b.vm == Some(false) {
        return Err(vec![format!("{}: script=jvm puts only war3map.jvm in the map, which runs on wc3-run's VM, and vm=0 asks for the game's", b.title())]);
    }
    let (files, base) = map_files(project, &b, &game, &out)?;
    // Its author's AngelScript (World Editor makes none), with what it
    // includes. `script=as`: one script with what's made (`joined`), so
    // each sees the other's names; `j`: put in beside war3map.j, and the
    // game (ours, UjAPI's) runs both. The made `config` and `main` first, then
    // the author's.
    let mut own_as: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some((name, bytes)) = own_angelscript(&read) {
        use wc3_build::jass::Script;
        if matches!(b.script, Script::Jvm | Script::Lua) {
            return Err(vec![format!("{}: script={}, and the project has code in AngelScript ({name}): script=as makes one script of all of it, script=j a war3map.j beside it", b.title(), b.script.extension())]);
        }
        let (kept, wrong) = angelscript_files(&name, &bytes, &read);
        if !wrong.is_empty() {
            return Err(wrong);
        }
        // What the game reads nothing of.
        let has = |n: &str| kept.iter().any(|(k, _)| k.eq_ignore_ascii_case(n));
        let left: Vec<String> = angelscript_names(project).into_iter().filter(|n| !has(n)).collect();
        if !left.is_empty() {
            notes.push(format!("not in the map, as {name} doesn't include them: {}", left.join(", ")));
        }
        own_as = kept;
        // A map's own script in a root and nothing to make it with: kept as
        // it is, as a map's own war3map.j is.
        let nothing = (triggers == "none" || (triggers == "war3map.wtg" && trigger_count(&game, &names) == 0)) && code.iter().all(|c| c.name.starts_with("war3map.wtg: "));
        if b.script == Script::AngelScript && nothing && crate::angelscript::Sources::of(project).path(&name).is_none() {
            notes.push(format!("the map's own script ({name}) is kept as it is, with the {} files it includes: a root has it, and the project no triggers nor code ([code] sources= makes it the project's, one with what a build makes)", own_as.len() - 1));
            // (UjAPI's to run: checked by its natives as it's edited.)
            let wrong = if project.has_ujapi() { Vec::new() } else { compile_angelscript(project, &own_as, &read) };
            if let Some(text) = project.run_file(&b) {
                own_as.push(("war3map.bni".into(), text.into_bytes()));
            }
            let mut errors = wrong;
            errors.extend(derived(project, &b, &files, &mut own_as, &mut notes));
            errors.extend(assets(&b, &files, &mut own_as, &game, &mut notes)?);
            let written = write(project, &files, base.as_deref(), &own_as, &game, &out, &mut notes).map_err(|e| vec![e])?;
            let lines = parser_rs::lines::lines(&String::from_utf8_lossy(&bytes)).count();
            return Ok(Built { name: b.name, out, base, files: written, script: name, script_lines: lines, triggers, notes, errors, foreign: Vec::new() });
        }
        notes.push(match b.script {
            Script::Jass => format!("{name} is put in with the {} files it includes, beside war3map.j: the game runs both", own_as.len() - 1),
            _ => format!("one script made of {name}, the {} files it includes and what the build makes: its config and main run after the made ones", own_as.len() - 1),
        });
    }
    let own_joined = b.script == wc3_build::jass::Script::AngelScript && !own_as.is_empty();
    let beside = if own_joined { crate::angelscript::beside(&own_as) } else { Default::default() };
    // AngelScript with no script of the map to include it is in no build.
    if own_as.is_empty() {
        let strays: Vec<String> = angelscript_names(project).into_iter().filter(|n| !crate::angelscript::SCRIPTS.iter().any(|s| s.eq_ignore_ascii_case(n))).collect();
        if let Some(first) = strays.first() {
            return Err(vec![format!("{} AngelScript files ({first} ...) and no war3map.as to include them: the map's AngelScript starts at a war3map.as right in a folder of [code] sources= (sources=src: src/war3map.as) or in a root, and what it includes goes in with it", strays.len())]);
        }
    }
    // The map's own script (a protected map's is often only
    // `Scripts\war3map.j`): what the game runs.
    // A Lua map's (1.31 and later): `war3map.lua`.
    let own_script = ["war3map.j", "Scripts\\war3map.j", "war3map.lua"]
        .iter()
        .find_map(|n| read(n).filter(|b| !String::from_utf8_lossy(b).trim().is_empty()).map(|b| (n.to_string(), b)));
    // Nothing to make it of but where things are (no triggers, no code):
    // it's kept as it is. Made of the map's files alone, it would have none
    // of its code, and the game would run that instead. An empty
    // `war3map.wtg` (World Editor writes one always) is no triggers when
    // the script has functions World Editor makes none of.
    let empty = triggers == "none" || (triggers == "war3map.wtg" && trigger_count(&game, &names) == 0 && own_script.as_ref().is_some_and(|(n, b)| authored(n, b)));
    if empty
        && code.is_empty()
        && !own_joined
        && let Some((name, bytes)) = &own_script
    {
        notes.push(format!("the map has no triggers and the project no code: its own script ({name}) is kept as it is"));
        // Written as it is, under its name (a build's own made else); its
        // program for wc3-run's VM of it as the game reads it, and what the
        // map asks of wc3-run.
        let mut kept = Vec::new();
        let mut errors = Vec::new();
        if b.script == wc3_build::jass::Script::Jvm {
            // Its program alone, the game given its declarations.
            if name.ends_with(".lua") {
                return Err(vec![format!("{}: script=jvm makes a program of JASS, and the map's own script is Lua ({name})", b.title())]);
            }
            let texts: Vec<(&str, Vec<u8>)> = [("common.j", "Scripts\\common.j"), ("Blizzard.j", "Scripts\\Blizzard.j")].iter().filter_map(|(n, path)| read(path).map(|b| (*n, b))).chain([("war3map.j", bytes.clone())]).collect();
            let texts: Vec<(&str, &[u8])> = texts.iter().map(|(n, b)| (*n, b.as_slice())).collect();
            let program = wc3_build::bytecode::strict_sized(&texts, b.array_size.unwrap_or(wc3_build::jass::ARRAY_SIZE)).and_then(|p| wc3_build::bytecode::with_script(&p.write(), bytes)).map_err(|e| vec![format!("war3map.jvm: {e}")])?;
            kept.push((wc3_build::bytecode::FILE.into(), program));
        } else {
            kept.push((name.clone(), bytes.clone()));
        }
        kept.extend(own_as);
        if let Some(text) = project.run_file(&b) {
            kept.push(("war3map.bni".into(), text.into_bytes()));
        }
        errors.extend(derived(project, &b, &files, &mut kept, &mut notes));
        errors.extend(assets(&b, &files, &mut kept, &game, &mut notes)?);
        let written = write(project, &files, base.as_deref(), &kept, &game, &out, &mut notes).map_err(|e| vec![e])?;
        let lines = parser_rs::lines::lines(&String::from_utf8_lossy(bytes)).count();
        let foreign = match b.script {
            wc3_build::jass::Script::Jvm => Vec::new(),
            _ if name.ends_with(".j") => foreign_natives(&crate::document::decode(bytes.clone()), &read),
            _ => Vec::new(),
        };
        if !foreign.is_empty() {
            notes.push(format!("{}: a game without them doesn't load the map", foreign_said(&foreign)));
        }
        return Ok(Built { name: b.name, out, base, files: written, script: name.clone(), script_lines: lines, triggers, notes, errors, foreign });
    }
    if triggers == "none"
        && let Some((name, _)) = &own_script
    {
        notes.push(format!("the map has no triggers: its own script ({name}) is replaced by one made of its files and the project's code, which has none of the map's own code"));
    }
    let input = Input { read: &read, read_patched: &read_patched, variables, initialization, code, uglify: b.uglify, inline: b.inline, dead_code: b.dead_code, string_hash: b.string_hash, script: b.script, import: &import, program: false, array_size: b.array_size.unwrap_or(wc3_build::jass::ARRAY_SIZE), beside };
    let script = wc3_build::whole::script(&input).map_err(said)?;
    notes.extend(script.notes);
    let mut errors = said(script.problems.clone());
    errors.extend(said(script.program_problems.clone()).into_iter().map(|w| format!("war3map.jvm: {w}")));
    if b.script == wc3_build::jass::Script::Jass {
        errors.extend(strict_check(&script.text, &read, &Project::jass_lint_options(&project.settings, None)));
    }
    // What's in the map's root: the script, or the program alone.
    let mut made = match (&script.program, b.script) {
        (Some(p), wc3_build::jass::Script::Jvm) => {
            let p = wc3_build::bytecode::files_from(p, &project.root.to_string_lossy()).map_err(|e| vec![format!("war3map.jvm: {e}")])?;
            vec![(wc3_build::bytecode::FILE.into(), p)]
        }
        (None, wc3_build::jass::Script::Jvm) => return Err(if errors.is_empty() { vec!["war3map.jvm isn't made".into()] } else { errors }),
        _ if own_joined => {
            let files = join_angelscript(&script.text, own_as);
            errors.extend(compile_angelscript(project, &files, &read));
            files
        }
        _ => {
            if !own_as.is_empty() {
                errors.extend(compile_angelscript(project, &own_as, &read));
            }
            vec![(format!("war3map.{}", b.script.extension()), script.text.clone().into_bytes())].into_iter().chain(own_as).collect()
        }
    };
    // Triggers of `.trg` files: World Editor's files of them too, so the
    // map opens with the triggers it runs.
    made.extend(triggers_back(project, &game, &names, &mut notes));
    // A map of Lua says so in its war3map.w3i (from 1.31's layout).
    if b.script == wc3_build::jass::Script::Lua
        && let Some(mut info) = read("war3map.w3i").and_then(|b| w3i_rs::parse(&b).ok())
    {
        if info.version >= 28 {
            info.script = 1;
            made.push(("war3map.w3i".into(), info.to_bytes().map_err(|e| vec![format!("war3map.w3i: {e}")])?));
        } else {
            notes.push(format!("war3map.w3i is of the layout before 1.31 (version {}), which has no script's language: the map says JASS, its script is war3map.lua", info.version));
        }
    }

    // What every player runs the map with alike (its build's vm): war3map.bni.
    if let Some(text) = project.run_file(&b) {
        made.push(("war3map.bni".into(), text.into_bytes()));
    }
    made.extend(icons(project, &files, &made, &game, &mut notes)?);
    errors.extend(derived(project, &b, &files, &mut made, &mut notes));
    errors.extend(assets(&b, &files, &mut made, &game, &mut notes)?);
    let written = write(project, &files, base.as_deref(), &made, &game, &out, &mut notes).map_err(|e| vec![e])?;
    // JassHelper's `//! external`s: the tools on the map written.
    run_externals(project, &script.externals, &out, &mut notes)?;
    let foreign = if b.script == wc3_build::jass::Script::Jass { foreign_natives(&script.text, &read) } else { Vec::new() };
    if !foreign.is_empty() {
        notes.push(format!("{}: a game without them doesn't load the map", foreign_said(&foreign)));
    }
    Ok(Built { name: b.name, out, base, files: written, script: format!("war3map.{}", b.script.extension()), script_lines: parser_rs::lines::lines(&script.text).count(), triggers, notes, errors, foreign })
}

/// The map's own AngelScript, the one the game runs (`angelscript::SCRIPTS`):
/// its name and bytes; not one a build of ours made of JASS (it's made
/// again).
pub fn own_angelscript(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<(String, Vec<u8>)> {
    crate::angelscript::SCRIPTS
        .iter()
        .find_map(|n| read(n).filter(|b| !b.trim_ascii().is_empty()).map(|b| (n.to_string(), b)))
        .filter(|(_, b)| !b.starts_with(wc3_build::angelscript::MADE.as_bytes()))
}

/// The script `name` and every file it includes, each once, by their
/// names in the map; and what it includes that isn't there.
fn angelscript_files(name: &str, bytes: &[u8], read: &dyn Fn(&str) -> Option<Vec<u8>>) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let mut files = vec![(name.to_string(), bytes.to_vec())];
    let mut wrong = Vec::new();
    let mut k = 0;
    while k < files.len() {
        let (from, text) = (files[k].0.clone(), crate::document::decode(files[k].1.clone()));
        k += 1;
        for (include, at) in as_rs::includes(&text) {
            let places = crate::angelscript::include_places(&include, &from);
            if places.iter().any(|p| files.iter().any(|(n, _)| n.eq_ignore_ascii_case(p))) {
                continue;
            }
            match places.iter().find_map(|p| read(p).map(|b| (p.clone(), b))) {
                Some(found) => files.push(found),
                None => wrong.push(format!("{from}:{}: #include \"{include}\": no such file in the project's sources or the map's roots", at.start_line)),
            }
        }
    }
    (files, wrong)
}

/// The map's `war3map.as` made of `text` (what the build made) and the
/// author's `own` (its script first, then what that includes).
fn join_angelscript(text: &str, own: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let mut has = Vec::new();
    let mut files = Vec::new();
    for (k, (name, bytes)) in own.into_iter().enumerate() {
        let (renamed, found) = crate::angelscript::own_entries(&String::from_utf8_lossy(&bytes));
        // (Its bytes as they are when there's nothing to rename.)
        let bytes = if found.is_empty() { bytes } else { renamed.into_bytes() };
        has.extend(found);
        files.push((if k == 0 { crate::angelscript::own_name(&name) } else { name }, bytes));
    }
    let made = crate::angelscript::joined(text, &files[0].0, &has);
    files.insert(0, (crate::angelscript::SCRIPTS[0].to_string(), made.into_bytes()));
    files
}

/// What AngelScript's compiler finds wrong with the script `files` (the
/// first run, the rest what's included): the game would run none of it
/// (a name both the author's code and what's made declare). Nothing
/// without the natives' files.
fn compile_angelscript(project: &Project, files: &[(String, Vec<u8>)], read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Vec<String> {
    let names: Vec<String> = if project.as_natives.is_empty() { crate::angelscript::NATIVES.iter().map(|n| n.to_string()).collect() } else { project.as_natives.clone() };
    let mut natives: Vec<(String, String)> = names.iter().filter_map(|n| Some((n.clone(), crate::document::decode(read(n)?)))).collect();
    if natives.is_empty() {
        return Vec::new();
    }
    crate::jvm::beside(&mut natives, Some(project));
    let texts: HashMap<String, (String, String)> = files.iter().map(|(n, b)| (n.to_ascii_lowercase(), (n.clone(), crate::document::decode(b.clone())))).collect();
    let Some(script) = texts.get(&files[0].0.to_ascii_lowercase()).cloned() else { return Vec::new() };
    let script_name = script.0.clone();
    let job = crate::as_worker::Job { natives, script, script_name, read: Box::new(move |n: &str| texts.get(&n.to_ascii_lowercase()).cloned()) };
    let mut errors: Vec<String> = crate::as_worker::build_now(job).into_iter().filter(|m| m.kind == as_cpp::Kind::Error).map(|m| format!("{}:{}:{}: {}", m.section, m.row, m.col, m.text)).collect();
    if errors.len() > 20 {
        let more = errors.len() - 20;
        errors.truncate(20);
        errors.push(format!("... and {more} errors more of AngelScript's compiler"));
    }
    errors
}

/// The project's AngelScript files (its sources', its roots'), by their
/// names in the map.
fn angelscript_names(project: &Project) -> Vec<String> {
    let is = |n: &str| n.to_ascii_lowercase().ends_with(".as");
    let mut out = crate::angelscript::Sources::of(project).all();
    for root in &project.roots {
        let names: Vec<String> = if root.is_dir() {
            let hidden = |p: &Path| p.strip_prefix(root).is_ok_and(|r| r.components().any(|c| crate::project::is_hidden(c.as_os_str())));
            folder_files(root).into_iter().flatten().filter(|(p, _)| !hidden(p)).map(|(_, n)| n).collect()
        } else {
            MpqArchive::open(root).map(|a| a.list_files()).unwrap_or_default()
        };
        for n in names.into_iter().filter(|n| is(n)) {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&n)) {
                out.push(n);
            }
        }
    }
    out
}

/// How many triggers the map's `war3map.wtg` has (one that doesn't read: some).
fn trigger_count(game: &Game, names: &crate::names::Names) -> usize {
    match game.read("war3map.wtg").map(|(b, _)| wtg_rs::parse_any(&b, &names.triggers)) {
        Some(Ok(wtg_rs::File::Classic(f))) => f.triggers.len() + f.variables.len(),
        Some(Ok(wtg_rs::File::Tree(t))) => wtg_rs::tree::split(&t).map_or(1, |(f, _)| f.triggers.len() + f.variables.len()),
        Some(Err(_)) => 1,
        None => 0,
    }
}

/// Does a build make the map's script anew (of the project's code, the
/// map's triggers), the script a root has read by nothing then? Else that
/// one is the map's code, kept as it is.
pub fn makes_script(project: &Project) -> bool {
    if !code_files(project, &["j", "zn", "lua", "as"]).is_empty() {
        return true;
    }
    let lookup = Lookup::of(project);
    let game = lookup.open().0;
    let names = crate::names::names(&lookup);
    let Ok((code, _, _, triggers)) = code(project, &game, &names, false, false) else { return false };
    match triggers.as_str() {
        "none" => false,
        "war3map.wtg" if trigger_count(&game, &names) == 0 && code.iter().all(|c| c.name.starts_with("war3map.wtg: ")) => {
            !["war3map.j", "Scripts\\war3map.j", "war3map.lua"].iter().find_map(|n| game.read(n).map(|(b, _)| (n, b))).is_some_and(|(n, b)| authored(n, &b))
        }
        _ => true,
    }
}

/// Is `path` the map's script (`war3map.j`, `Scripts\war3map.j`,
/// `war3map.lua`) in a root of `project`, a folder's or a map's?
pub fn is_root_script(project: &Project, path: &Path) -> bool {
    project.roots.iter().any(|r| {
        path.strip_prefix(r).is_ok_and(|rel| {
            let rel = rel.to_string_lossy().replace('\\', "/");
            ["war3map.j", "Scripts/war3map.j", "war3map.lua"].iter().any(|n| rel.eq_ignore_ascii_case(n))
        })
    })
}

/// Has the map's script `name` code of its author's: a function World
/// Editor makes none of (a build of the map's files wouldn't have it)?
fn authored(name: &str, bytes: &[u8]) -> bool {
    let text = crate::document::decode(bytes.to_vec());
    // World Editor's: its map part, and a placed thing's drops.
    let made = |f: &str| {
        let numbered = |start: &str| f.strip_prefix(start).is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_digit));
        matches!(f, "main" | "config") || crate::merge::world_editor(f) || ["Unit", "Item", "Doodad", "ItemTable"].iter().any(|p| numbered(p)) && f.ends_with("_DropItems")
    };
    if name.ends_with(".lua") {
        return parser_rs::lines::lines(&text).filter_map(|l| l.trim_start().strip_prefix("function ")).any(|l| !made(l.split(['(', ' ']).next().unwrap_or("")));
    }
    jass_rs::names::Declarations::of(&match jass_rs::parse(&text) {
        Ok(p) => p,
        Err(_) => return true,
    })
    .functions
    .keys()
    .any(|f| !made(f))
}

/// What a build of the project's map makes of its files alone, around
/// its code ([`wc3_build::whole::map_part`]: `config`, `main`'s parts,
/// `InitCustomTeams` ...); `None` when a build makes none (code alone, or
/// a map whose own script is kept). `with_code`: the code read too, as a
/// build reads it (what it names gives placed things their `gg_` names);
/// without it the same functions, sooner.
/// `opened`: its layers and names as the editor has them read already.
pub fn map_part(project: &Project, with_code: bool, opened: Option<(&Game, &crate::names::Names)>) -> Result<Option<wc3_build::ir::Module>, Vec<String>> {
    if project.roots.is_empty() {
        return Ok(None);
    }
    let lookup = Lookup::of(project);
    let read_now;
    let (game, names) = match opened {
        Some(o) => o,
        None => {
            read_now = (lookup.open().0, crate::names::names(&lookup));
            (&read_now.0, &read_now.1)
        }
    };
    let (mut code, variables, initialization, triggers) = code(project, game, names, false, with_code)?;
    if triggers == "none" {
        code.retain(|c| c.name != "war3map.wct");
    }
    let read = |n: &str| game.read(n).map(|(b, _)| b);
    let read_patched = |n: &str| game.read_patched(n);
    let own = ["war3map.j", "Scripts\\war3map.j", "war3map.lua"].iter().any(|n| read(n).is_some_and(|b| !String::from_utf8_lossy(&b).trim().is_empty()));
    // Without its code read: whether it has any.
    let own_as = own_angelscript(&read);
    let own = own || own_as.is_some();
    let has_code = !code.is_empty() || own_as.is_some_and(|(n, _)| crate::angelscript::Sources::of(project).path(&n).is_some()) || (!with_code && !code_files(project, &["j", "zn"]).is_empty());
    if triggers == "none" && !has_code && own {
        return Ok(None);
    }
    if !with_code {
        code.clear();
    }
    let import = |from: &str, path: &str| -> Option<(String, String)> {
        let rel = path.replace('\\', "/");
        let candidates = [Path::new(from).parent().map(|d| d.join(&rel)), Some(project.root.join(&rel))];
        if let Some(p) = candidates.into_iter().flatten().find(|p| p.is_file()) {
            return std::fs::read(&p).ok().map(|b| (p.to_string_lossy().into_owned(), crate::document::decode(b)));
        }
        game.read(&path.replace('/', "\\")).map(|(b, _)| (path.to_string(), crate::document::decode(b)))
    };
    let input = Input { read: &read, read_patched: &read_patched, variables, initialization, code, uglify: false, inline: false, dead_code: false, string_hash: false, script: wc3_build::jass::Script::Jass, import: &import, program: false, array_size: wc3_build::jass::ARRAY_SIZE, beside: Default::default() };
    wc3_build::whole::map_part(&input)
        .map(Some)
        .map_err(|e| e.into_iter().map(|e| if e.origin.line > 0 { format!("{}:{}: {}", e.origin.file, e.origin.line, e.message) } else { format!("{}: {}", e.origin.file, e.message) }).collect())
}

/// The functions [`map_part`] makes of the name `name` (`main`'s two
/// parts), in the game's JASS, as a build puts them in.
pub fn made_function(module: &wc3_build::ir::Module, name: &str) -> Option<String> {
    let found: Vec<&wc3_build::ir::Function> = module.functions.iter().filter(|f| f.sig.name == name).collect();
    let n = found.len();
    let mut out = String::new();
    for (k, f) in found.into_iter().enumerate() {
        let one = wc3_build::ir::Module { functions: vec![f.clone()], ..Default::default() };
        if n > 1 {
            out += if k == 0 { "// Before every other part of it (the code's, the triggers').\n" } else { "\n// After every other part of it.\n" };
        }
        out += &wc3_build::jass::print_code(&one);
    }
    (n > 0).then_some(out)
}

/// The icons the map names (`crate::icons`): made of their sources, each
/// one a path in the map's files or what the build made (its script)
/// names, and the disabled button of each, which the game asks for by
/// itself; not one a root has (its own file wins).
fn icons(project: &Project, files: &Files, made: &[(String, Vec<u8>)], game: &Game, notes: &mut Vec<String>) -> Result<Vec<(String, Vec<u8>)>, Vec<String>> {
    let catalog = crate::icons::Catalog::new(&project.root, &project.icons);
    if catalog.is_empty() {
        return Ok(Vec::new());
    }
    // Their pictures and sounds name nothing.
    let skip = |n: &str| {
        let n = n.to_ascii_lowercase();
        [".blp", ".dds", ".tga", ".png", ".jpg", ".mp3", ".wav", ".ogg", ".flac"].iter().any(|e| n.ends_with(e))
    };
    let made_names: std::collections::HashSet<String> = made.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
    let texts: Vec<Vec<u8>> = files
        .iter()
        .filter(|(k, _)| !skip(k) && !made_names.contains(*k))
        .filter_map(|(_, (name, _))| game.read(name).map(|(b, _)| b))
        .chain(made.iter().map(|(_, b)| b.clone()))
        .collect();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for path in catalog.named(texts.iter().map(Vec::as_slice)) {
        if files.contains_key(&path.to_ascii_lowercase()) {
            continue;
        }
        match catalog.make(&path) {
            Ok((_, bytes)) => out.push((path, bytes)),
            Err(e) => errors.push(format!("{path}: {e}")),
        }
    }
    if !out.is_empty() {
        notes.push(format!("{} icons made of their sources", out.len()));
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

/// What can be made of the map's files: World Editor makes it on save,
/// the build makes it anew each time. Its one place is the project's
/// `.generated` (`project::GENERATED`): a root's copy (a map saved by
/// World Editor has one) is read only when the build keeps it (`[build]
/// keep=`: a picture the author drew), as it may show what's no more.
///
/// The shadows (`war3map.shd`) aren't in every build's map:
/// [`has_shadows`].
pub const GENERATED_NAMES: [&str; 3] = ["war3mapMap.blp", "war3map.mmp", SHADOWS];
/// The shadows World Editor bakes: the original game's.
pub const SHADOWS: &str = "war3map.shd";

/// Has the map of `b` the baked shadows? The original game draws them;
/// a map it can't run (`script=jvm`, AngelScript without UjAPI) is
/// wc3-run's alone, which draws its own by the sun.
pub fn has_shadows(project: &Project, b: &crate::project::Build) -> bool {
    match b.script {
        wc3_build::jass::Script::Jvm => false,
        wc3_build::jass::Script::AngelScript => project.has_ujapi(),
        _ => true,
    }
}

/// Is `name` (a map's path) one of [`GENERATED_NAMES`]?
pub fn is_generated_name(name: &str) -> bool {
    GENERATED_NAMES.iter().any(|g| g.eq_ignore_ascii_case(name))
}

/// What makes [`GENERATED_NAMES`]: the minimap's picture
/// (`war3mapMap.blp`) and icons (`war3map.mmp`) and the shadows
/// (`war3map.shd`) of the map of the project at a folder, World Editor's
/// code (`wc3_editor::derived`), which the one binary puts here. A program
/// without it (a library user) takes what `.generated` has.
pub type Derive = fn(&Path, &[&str]) -> Vec<(String, Result<Vec<u8>, String>)>;
pub static DERIVED: std::sync::OnceLock<Derive> = std::sync::OnceLock::new();

/// [`GENERATED_NAMES`] made anew into `.generated` and put in `made`
/// (`files` has them from `.generated` alone, [`map_files`]); why one
/// couldn't be (a warning: the map is built with `.generated`'s, or
/// without it, a black minimap).
fn derived(project: &Project, b: &crate::project::Build, files: &Files, made: &mut Vec<(String, Vec<u8>)>, notes: &mut Vec<String>) -> Vec<String> {
    let Some(derive) = DERIVED.get() else { return Vec::new() };
    if !has_shadows(project, b) && !is_kept(files, project, SHADOWS) && project.roots.iter().any(|r| in_root(r, SHADOWS)) {
        notes.push(format!("the roots' own {SHADOWS} not in the map: the original game can't run it, and wc3-run draws its own shadows ([build] keep={SHADOWS} keeps it)"));
    }
    let names: Vec<&str> = GENERATED_NAMES.into_iter().filter(|n| *n != SHADOWS || has_shadows(project, b)).filter(|n| !made.iter().any(|(m, _)| m.eq_ignore_ascii_case(n)) && !is_kept(files, project, n)).collect();
    if names.is_empty() {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let mut done = Vec::new();
    let dir = crate::project::generated_folder(&project.root);
    for (name, bytes) in derive(&project.root, &names) {
        match bytes {
            Ok(b) => {
                if let Ok(dir) = &dir
                    && let Err(e) = std::fs::write(dir.join(&name), &b)
                {
                    errors.push(format!("{}: {e}", dir.join(&name).display()));
                }
                done.push(name.clone());
                made.push((name, b));
            }
            Err(e) => errors.push(format!("{name}: not made{}: {e}", if files.contains_key(&name.to_ascii_lowercase()) { " (.generated's put in)" } else { "" })),
        }
    }
    if let Err(e) = dir {
        errors.push(format!("{}: {e}", project.root.join(crate::project::GENERATED).display()));
    }
    if !done.is_empty() {
        notes.push(format!("made anew into {}: {}", crate::project::GENERATED, done.join(", ")));
        // The roots' own, which a reader may think are in the map.
        let over: Vec<&str> = done.iter().map(String::as_str).filter(|n| project.roots.iter().any(|r| in_root(r, n))).collect();
        if !over.is_empty() {
            notes.push(format!("the roots' own {} not in the map, the one made in its place ([build] keep={} keeps the roots')", over.join(", "), over.join(",")));
        }
    }
    errors
}

/// Is the [`GENERATED_NAMES`] file `name` of `files` a root's, kept
/// (`[build] keep=`), not `.generated`'s?
fn is_kept(files: &Files, project: &Project, name: &str) -> bool {
    match files.get(&name.to_ascii_lowercase()) {
        Some((_, From::Disk(p))) => !p.starts_with(project.root.join(crate::project::GENERATED)),
        Some((_, From::Archive(..) | From::Text(_))) => true,
        None => false,
    }
}

/// Has the root `root` (a folder or a map) the file `name`?
fn in_root(root: &Path, name: &str) -> bool {
    if root.is_dir() {
        return std::fs::read_dir(root).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name)));
    }
    crate::map::is_map_name(root) && MpqArchive::open(root).is_ok_and(|a| a.has_file(name))
}

/// What the map's `assets.bni` makes (`crate::assets`) is made by wc3-run
/// as it opens the map; a `compatible=1` build has it in the map, for any
/// 1.26a: put in `made` (what a root has at a path is the root's). Given:
/// the assets the map's files name that it hasn't.
fn assets(b: &crate::project::Build, files: &Files, made: &mut Vec<(String, Vec<u8>)>, game: &Game, notes: &mut Vec<String>) -> Result<Vec<String>, Vec<String>> {
    use wc3_build::assets::{FILE, parse, references};
    let (list, issues) = match files.get(FILE).and_then(|(name, _)| game.read(name)) {
        Some((text, _)) => parse(&crate::document::decode(text)),
        None => Default::default(),
    };
    if !issues.is_empty() {
        return Err(issues.into_iter().map(|(line, why)| format!("{FILE}:{line}: {why}")).collect());
    }
    let mut unknown = Vec::new();
    let has: std::collections::BTreeSet<String> = list.iter().map(|a| a.reference()).collect();
    let names = |n: &str| [".w3a", ".w3b", ".w3d", ".w3h", ".w3q", ".w3t", ".w3u", ".w3s", ".w3i", ".j", ".lua", ".as", ".jvm", ".txt", ".slk", ".fdf", ".mdx", ".mdl"].iter().any(|e| n.to_ascii_lowercase().ends_with(e));
    let texts = files.iter().filter(|(k, _)| names(k) && !made.iter().any(|(n, _)| n.eq_ignore_ascii_case(k))).filter_map(|(_, (n, _))| Some((n.clone(), game.read(n)?.0)));
    for (name, bytes) in texts.chain(made.iter().filter(|(n, _)| names(n)).cloned()) {
        unknown.extend(references(&bytes).into_iter().filter(|r| !has.contains(r)).map(|r| format!("{name}: {r} isn't in {FILE}")));
    }
    if !b.compatible || list.is_empty() {
        return Ok(unknown);
    }
    let catalog = crate::assets::catalog(&list);
    let lacks = catalog.lacks();
    if !lacks.is_empty() {
        return Err(lacks.into_iter().map(|n| format!("{FILE}: {n} isn't downloaded (WC3: Download Assets, or `wc3 assets`)")).collect());
    }
    let (mut n, mut errors) = (0, Vec::new());
    for name in catalog.names() {
        if files.contains_key(&name.to_ascii_lowercase()) {
            notes.push(format!("{name}: the root's file, not the one of {FILE}"));
            continue;
        }
        match catalog.make(&name, |p| game.read_resource(p).map(|(_, b, _)| b)) {
            Some(Ok(bytes)) => {
                made.push((name, bytes));
                n += 1;
            }
            Some(Err(e)) => errors.push(format!("{FILE}: {name}: {e}")),
            None => {}
        }
    }
    notes.push(format!("{n} files of the store's assets in the map (compatible=1)"));
    if errors.is_empty() { Ok(unknown) } else { Err(errors) }
}

/// `args` split as a command line: by spaces, a `"..."` one argument
/// (its quotes off).
fn split_args(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in args.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out
}

/// Runs JassHelper's `//! external`s on the map built at `map`, in order,
/// as JassHelper does: the tool the project's `[external]` names, given
/// the map's path, the lookup paths (`;` between, `/` for `\`: the
/// project's folder, its roots and game folders) and the directive's own
/// arguments; an `externalblock`'s lines its input, or the file
/// `$FILENAME$` names (with its `extension=`). One that fails (not 0) is
/// the build's error, with what it said; what one says otherwise, a note.
fn run_externals(project: &Project, externals: &[wc3_build::ir::External], map: &Path, notes: &mut Vec<String>) -> Result<(), Vec<String>> {
    use std::io::Write as _;
    let lookups: Vec<String> = std::iter::once(&project.root).chain(&project.roots).chain(&project.game).map(|p| p.to_string_lossy().replace('\\', "/")).collect();
    for (k, e) in externals.iter().enumerate() {
        let at = format!("{}:{}: `//! external {}`", e.origin.file, e.origin.line, e.tool);
        let Some((_, argv)) = project.externals.iter().find(|(t, _)| *t == e.tool) else {
            return Err(vec![format!("{at}: wc3.bni has no [external] {}= (the tool's program)", e.tool)]);
        };
        let mut args = split_args(&e.args);
        let mut file = None;
        if let Some(input) = &e.input
            && args.iter().any(|a| a.contains("$FILENAME$"))
        {
            let ext = e.extension.as_deref().unwrap_or("txt");
            let path = std::env::temp_dir().join(format!("wc3-external-{}-{k}.{ext}", std::process::id()));
            std::fs::write(&path, input).map_err(|err| vec![format!("{at}: {}: {err}", path.display())])?;
            for a in &mut args {
                *a = a.replace("$FILENAME$", &path.to_string_lossy());
            }
            file = Some(path);
        }
        let stdin = e.input.as_ref().filter(|_| file.is_none());
        let mut command = std::process::Command::new(&argv[0]);
        command.args(&argv[1..]).arg(map).arg(lookups.join(";")).args(&args).current_dir(&project.root);
        command.stdin(if stdin.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() });
        command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        let ran = command.spawn().and_then(|mut child| {
            if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
                pipe.write_all(text.as_bytes())?;
            }
            child.wait_with_output()
        });
        if let Some(path) = file {
            let _ = std::fs::remove_file(path);
        }
        let output = ran.map_err(|err| vec![format!("{at}: {} can't be run: {err}", argv[0])])?;
        let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
        let (out, err) = (said(&output.stdout), said(&output.stderr));
        if !output.status.success() {
            let what = [err, out].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
            let code = output.status.code().map_or("a signal".to_string(), |c| c.to_string());
            return Err(vec![format!("{at} failed ({code}){}", if what.is_empty() { String::new() } else { format!(": {what}") })]);
        }
        notes.push(format!("{at} ran{}", if out.is_empty() { String::new() } else { format!(": {out}") }));
    }
    Ok(())
}

/// The project's `.trg` files made World Editor's `war3map.wtg` and
/// `war3map.wct` (`wtg_rs::text::from_files`, Extract's way back), for the
/// map built: its triggers as the files have them, in their order; the
/// custom script's header the map's; a trigger of custom text's code its
/// `X.j` beside it (as Extract wrote it: its `// @vjass.enable=1` line and, for
/// one that's off, the comment around it taken off), else the map's by its
/// name. None without `.trg` files. What World Editor's files can't hold
/// (a private or local variable, a trigger outside a category ...) leaves
/// the map's own two files as they are, and a note says why.
fn triggers_back(project: &Project, game: &Game, names: &crate::names::Names, notes: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let trg = code_files(project, &["trg"]);
    if trg.is_empty() {
        return Vec::new();
    }
    // Their folder: above the categories' folders (`_variables.trg` in it).
    fn parent_of(p: &Path) -> Option<&Path> {
        if p.file_name().is_some_and(|n| n == wtg_rs::text::VARIABLES_FILE) { p.parent() } else { p.parent().and_then(Path::parent) }
    }
    let mut root: Option<PathBuf> = None;
    for p in &trg {
        let Some(up) = parent_of(p) else { continue };
        root = Some(match root {
            None => up.to_path_buf(),
            Some(r) => r.ancestors().find(|a| up.starts_with(a)).unwrap_or(Path::new("")).to_path_buf(),
        });
    }
    let root = root.unwrap_or_default();
    let mut files: Vec<(String, String, PathBuf)> = Vec::new();
    for p in &trg {
        let Ok(text) = std::fs::read(p).map(crate::document::decode) else { continue };
        let rel = p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        files.push((rel, text, p.clone()));
    }
    let pairs: Vec<(String, String)> = files.iter().map(|(r, t, _)| (r.clone(), t.clone())).collect();
    // The categories' folders, an empty one too.
    let folders: Vec<String> = std::fs::read_dir(&root).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let left = |why: String, notes: &mut Vec<String>| notes.push(format!("war3map.wtg and war3map.wct left as the map has them: {why}"));
    let wtg = match wtg_rs::text::from_files(&folders, &pairs, Some(&names.triggers)) {
        Ok(f) => f,
        Err(e) => {
            let more = if e.len() > 5 { format!(" (and {} more)", e.len() - 5) } else { String::new() };
            left(format!("World Editor's can't hold the triggers as the .trg files have them: {}{more}", e[..e.len().min(5)].join("; ")), notes);
            return Vec::new();
        }
    };
    // The trigger files in the order `from_files` read them.
    files.retain(|(r, _, _)| r != wtg_rs::text::VARIABLES_FILE);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    // The map's custom script: its header, its triggers' code by name.
    let map_wct = game.read("war3map.wct").and_then(|(b, _)| wct_rs::parse(&b).ok());
    let map_wtg = game.read("war3map.wtg").and_then(|(b, _)| match wtg_rs::parse_any(&b, &names.triggers) {
        Ok(wtg_rs::File::Classic(f)) => Some(f),
        // 1.31's: its tree as a classic file's triggers.
        Ok(wtg_rs::File::Tree(t)) => wtg_rs::tree::split(&t).ok().map(|(f, _)| f),
        Err(_) => None,
    });
    // The map's pieces by their triggers' names, each taken once, in order
    // (names may repeat).
    let mut map_pieces: Vec<(String, wct_rs::Code)> = Vec::new();
    if let (Some(w), Some(c)) = (&map_wtg, &map_wct) {
        // 1.31's: a piece for each trigger that isn't a comment.
        let with_code: Vec<&wtg_rs::Trigger> = w.triggers.iter().filter(|t| !c.magic || t.is_comment == 0).collect();
        if with_code.len() == c.triggers.len() {
            map_pieces = with_code.iter().zip(&c.triggers).map(|(t, code)| (t.name.clone(), code.clone())).collect();
        }
    }
    let mut take = |name: &str| -> Option<wct_rs::Code> {
        let at = map_pieces.iter().position(|(n, _)| n == name)?;
        Some(map_pieces.remove(at).1)
    };
    // Line breaks as the map's custom script has them (World Editor's
    // `\r\n` without one): the code beside its trigger has `\n`.
    let crlf = map_wct.as_ref().is_none_or(|c| std::iter::once(&c.header).chain(&c.triggers).any(|p| p.text().windows(2).any(|w| w == b"\r\n")));
    let mut pieces = Vec::new();
    for (t, (_, _, path)) in wtg.triggers.iter().zip(&files) {
        // A comment: its text as the map has it (Extract leaves it in).
        if t.is_comment != 0 {
            pieces.push(take(&t.name).unwrap_or(wct_rs::Code(None)));
            continue;
        }
        // Not custom text: no code at all, as World Editor stores it.
        if t.is_custom == 0 {
            take(&t.name);
            pieces.push(wct_rs::Code(None));
            continue;
        }
        let from_map = take(&t.name);
        let code = if let Ok(text) = std::fs::read(path.with_extension("j")).map(crate::document::decode) {
            let code = parser_rs::lines::normalize(&extracted_code(&text, t.enabled == 0)).into_owned();
            let code = if crlf { code.replace('\n', "\r\n") } else { code };
            wct_rs::Code::new(code.as_bytes())
        } else if let Some(code) = from_map {
            code
        } else {
            left(format!("trigger '{}' is custom text, and its code is neither beside it nor in the map's war3map.wct", t.name), notes);
            return Vec::new();
        };
        pieces.push(code);
    }
    // The map's custom script: Extract's `_custom.j` beside the variables
    // (its comment's marker line read as the text form's), else the map's.
    let (comment, header) = match custom_script_beside(&root) {
        Some(text) => {
            let (comment, code) = custom_script_parts(&text);
            let code = parser_rs::lines::normalize(&code).into_owned();
            let code = if crlf { code.replace('\n', "\r\n") } else { code };
            (comment, wct_rs::Code::new(code.as_bytes()))
        }
        None => (map_wct.as_ref().map(|c| c.comment.clone()).unwrap_or_default(), map_wct.as_ref().map(|c| c.header.clone()).unwrap_or_else(|| wct_rs::Code::new(b""))),
    };
    let wct = wct_rs::CustomText { magic: false, version: 1, comment, header, triggers: pieces };
    match (wtg.to_bytes(), wct.to_bytes()) {
        (Ok(a), Ok(b)) => vec![("war3map.wtg".into(), a), ("war3map.wct".into(), b)],
        (Err(e), _) | (_, Err(e)) => {
            left(format!("{e}"), notes);
            Vec::new()
        }
    }
}

/// The map's custom script as Extract wrote it in the triggers' folder
/// `root` (`_custom.j`, `_custom.lua`).
fn custom_script_beside(root: &Path) -> Option<String> {
    [crate::triggers::CUSTOM_JASS, crate::triggers::CUSTOM_LUA].iter().find_map(|n| std::fs::read(root.join(n)).ok().map(crate::document::decode))
}

/// `_custom.j`'s comment (its marker line, as `war3map.wct`'s text form
/// has it) and code (its `// @vjass.enable=1` line left out).
fn custom_script_parts(text: &str) -> (Vec<u8>, String) {
    let mut lines: Vec<&str> = parser_rs::lines::split_inclusive(text).collect();
    if lines.first().is_some_and(|l| l.trim() == "// @vjass.enable=1") {
        lines.remove(0);
    }
    let mut comment = Vec::new();
    if let Some(first) = lines.first().filter(|l| wct_rs::text::is_marker(l) && l.split_whitespace().nth(2) == Some("comment")) {
        let mark = if first.trim_start().starts_with("--") { "--" } else { "//" };
        if let Ok(f) = wct_rs::text::from_text(&format!("{mark} @wct version=1\n{}{mark} @wct header\n", first.trim_end().to_string() + "\n")) {
            comment = f.comment;
        }
        lines.remove(0);
    }
    (comment, lines.concat())
}

/// A trigger's code as Extract wrote it beside its `.trg` (`X.j`), as
/// `war3map.wct` holds it: its `// @vjass.enable=1` line left out, (`off`, a
/// trigger that's off) the `// ` before each line of the comment it's in,
/// and the line break after it that isn't the code's (Extract cuts it out
/// of `war3map.wct`'s text form, which ends each piece with one).
fn extracted_code(text: &str, off: bool) -> String {
    let text = text.strip_suffix("\r\n").or_else(|| text.strip_suffix(parser_rs::lines::is_break)).unwrap_or(text);
    let mut lines: Vec<&str> = parser_rs::lines::split_inclusive(text).collect();
    if lines.first().is_some_and(|l| l.trim() == "// @vjass.enable=1") {
        lines.remove(0);
    }
    if off && lines.first().is_some_and(|l| l.starts_with("// The trigger is off")) {
        lines.remove(0);
        return lines.iter().map(|l| l.strip_prefix("// ").unwrap_or(l)).collect();
    }
    lines.concat()
}

/// The build `name` of the project of `path` (a file or folder in it:
/// the nearest `wc3.bni` in it or above), made; its settings' errors stop
/// it.
pub fn build_at(path: &Path, name: Option<&str>) -> Result<Built, Vec<String>> {
    let path = crate::project::normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    let probe = if path.is_dir() { path.join(crate::project::MANIFEST) } else { path.clone() };
    let manifest = crate::project::find_manifest(&probe).ok_or_else(|| vec![format!("{}: no {} here or above", path.display(), crate::project::MANIFEST)])?;
    let root = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
    let text = std::fs::read(&manifest).map(crate::document::decode).map_err(|e| vec![format!("{}: {e}", manifest.display())])?;
    let (project, issues) = crate::project::load(&root, &text);
    let errors: Vec<String> = issues.iter().filter(|i| i.level == parser_rs::Level::Error).map(|i| root.join(i.to_string()).display().to_string()).collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    build(&project, name)
}

fn names(project: &Project) -> String {
    if project.builds.is_empty() { "it has no [build]".into() } else { format!("it has {}", project.builds.iter().map(|b| if b.name.is_empty() { "the default".to_string() } else { format!("'{}'", b.name) }).collect::<Vec<_>>().join(", ")) }
}

/// Is `path` the project's code (`[code] sources`, not `exclude`)?
pub fn is_code(project: &Project, path: &Path) -> bool {
    project.sources.iter().any(|m| m.matches(path)) && !project.exclude.iter().any(|m| m.matches(path))
}

/// Is a file named `name` in the map the project's, not the map's? Code
/// in a root (`.j`, `.vj`, `.zn`, `.lua`, `.as`) is a source, kept beside
/// what it goes with (a hero's model, its textures and its code): the
/// script is made of it, the map doesn't hold it. But for what the game
/// reads from a map as it is: an AI script (`.ai`), a preload file
/// (`.pld`), the map's own `Scripts\common.j` and `Scripts\Blizzard.j`.
fn left_out(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace('/', "\\");
    let file = lower.rsplit('\\').next().unwrap_or(&lower);
    let ext = file.rsplit_once('.').map_or("", |(_, e)| e);
    let code = matches!(ext, "j" | "vj" | "zn" | "lua" | "as") && !matches!(lower.as_str(), "scripts\\common.j" | "scripts\\blizzard.j");
    matches!(lower.as_str(), "(listfile)" | "(attributes)" | "(signature)")
        || code
        || file == crate::project::MANIFEST
        || file == crate::project::LOCAL
        || file.ends_with(".trg")
        || file.contains(".patch.")
        || crate::text_form::is_points(name)
}

/// The file `path`, `name` in its root: under its binary's name when
/// it's a text form.
fn as_form(name: String, path: PathBuf) -> (String, From) {
    match crate::text_form::binary_of(&name).map(String::from) {
        Some(binary) => (binary, From::Text(path)),
        None => (name, From::Disk(path)),
    }
}

/// The map's files, by their names in lowercase: the name to write, where
/// it comes from. And the map whose files without names are carried: the first
/// root, when it's a map.
fn map_files(project: &Project, build: &crate::project::Build, game: &Game, out: &Path) -> Result<(Files, Option<PathBuf>), Vec<String>> {
    let mut files: BTreeMap<String, (String, From)> = BTreeMap::new();
    let mut errors = Vec::new();
    // Made by the build, but for those it keeps the roots' of.
    let is_generated_name = |n: &str| is_generated_name(n) && !build.keep.iter().any(|k| k.eq_ignore_ascii_case(n));
    // Every name the roots know, as their layers merge them (a map's own
    // listfile, and every `(listfile)` root's): a map's files its own
    // listfile lacks are found by them.
    let known = Lookup::of(project).map().names();
    // What's made of the project's files (`.generated`): its one place
    // (the roots' copies of `GENERATED_NAMES` are skipped below).
    let generated = project.root.join(crate::project::GENERATED);
    if generated.is_dir() {
        match folder_files(&generated) {
            Ok(list) => {
                for (path, name) in list {
                    // Another build's, or the editor's.
                    if !name.eq_ignore_ascii_case(SHADOWS) || has_shadows(project, build) {
                        files.insert(name.to_ascii_lowercase(), (name, From::Disk(path)));
                    }
                }
            }
            Err(e) => errors.push(format!("{}: {e}", generated.display())),
        }
    }
    for (i, root) in project.roots.iter().enumerate() {
        if crate::map::is_map_name(root) && root.is_file() {
            match MpqArchive::open(root) {
                Ok(a) => {
                    let mut names = a.list_files();
                    names.extend(known.iter().filter(|n| a.has_file(n)).cloned());
                    let mut seen = std::collections::HashSet::new();
                    names.retain(|n| seen.insert(n.to_ascii_lowercase().replace('/', "\\")));
                    for name in names {
                        if !left_out(&name) && !is_generated_name(&name) {
                            files.insert(name.to_ascii_lowercase().replace('/', "\\"), (name.replace('/', "\\"), From::Archive(i, name)));
                        }
                    }
                }
                Err(e) => errors.push(format!("{}: {e}", root.display())),
            }
        } else if root.is_dir() {
            match folder_files(root) {
                Ok(list) => {
                    let mut here: std::collections::HashMap<String, PathBuf> = Default::default();
                    for (path, name) in list {
                        // (Half of a terrain's text form.)
                        if crate::text_form::is_points(&name) && !path.with_extension("bni").is_file() {
                            errors.push(format!("{}: a terrain's points without their text (war3map.w3e.bni) beside them: put it back, or delete them", path.display()));
                        }
                        let hidden = path.strip_prefix(root).is_ok_and(|r| r.components().any(|c| crate::project::is_hidden(c.as_os_str())));
                        // Among the sources too (a package: a hero's code, model
                        // and textures together), a file is the map's unless it's
                        // code (`left_out`).
                        // The icons' sources make the map's icons; they're
                        // never in it.
                        if hidden || path == out || crate::map::is_map_name(&path) || left_out(&name) || is_generated_name(&name) || path.starts_with(&project.icons.source) {
                            continue;
                        }
                        let (name, from) = as_form(name, path.clone());
                        // One file in two forms: which is the map's?
                        if crate::text_form::has_form(&name)
                            && let Some(other) = here.insert(name.to_ascii_lowercase(), path.clone())
                        {
                            errors.push(crate::text_form::both(&other, &path));
                        }
                        files.insert(name.to_ascii_lowercase(), (name, from));
                    }
                }
                Err(e) => errors.push(format!("{}: {e}", root.display())),
            }
        } else if root.is_file() {
            // A file is a layer of itself, under its name.
            let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if !left_out(&name) && !is_generated_name(&name) {
                let (name, from) = as_form(name, root.clone());
                files.insert(name.to_ascii_lowercase(), (name, from));
            }
        } else {
            errors.push(format!("{}: the root doesn't exist", root.display()));
        }
    }
    // Read first: what the build makes is made of these.
    errors.extend(files.values().filter(|(_, f)| matches!(f, From::Text(_))).filter_map(|(n, _)| game.form_error(n)));
    if !errors.is_empty() {
        return Err(errors);
    }
    let base = project.roots.first().filter(|r| crate::map::is_map_name(r)).cloned();
    Ok((files, base))
}

/// The project's code files of these extensions, in the order of
/// `[code] sources=`: each mask's by their paths, a file a mask before
/// gave left where it was (`sources=src/first.j,src`: first.j first, as
/// JassHelper runs structs' `onInit` outside libraries in its text's order).
pub fn code_files(project: &Project, extensions: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for mask in &project.sources {
        let from = out.len();
        let mut stack = vec![mask.base.clone()];
        if mask.base.is_file() {
            stack.clear();
            if seen.insert(mask.base.clone()) {
                out.push(mask.base.clone());
            }
        }
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.file_name().is_some_and(crate::project::is_hidden) {
                    continue;
                }
                if p.is_dir() {
                    stack.push(p);
                } else if seen.insert(p.clone()) {
                    out.push(p);
                }
            }
        }
        out[from..].sort();
    }
    // A map's script in a root (`war3map.j`) is an earlier build's, not code.
    out.retain(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x))) && is_code(project, p) && !Project::is_generated(Some(project), p));
    out
}

type Made = (Vec<Code>, Vec<wtg_rs::jass::MapVariable>, Vec<String>, String);

/// The code: the triggers' JASS, the map's custom script and the
/// project's code; the triggers' variables, the triggers run at map
/// initialization, and where the triggers came from.
/// `own`: the project's code read too (a map's part alone needs none).
fn code(project: &Project, game: &Game, names: &crate::names::Names, alone: bool, own: bool) -> Result<Made, Vec<String>> {
    // Each piece's dialect as its settings give it (its project's, its
    // header's over them), as the editor reads it. A language off isn't
    // analyzed, but a build still builds its code.
    let dialect_of = |text: &str| Dialect::of(&Project::file_settings(Some(project), text, crate::document::Language::Jass).0).unwrap_or(Dialect::VJass);
    // A file with cJass on: what its preprocessor makes is built, as the
    // editor reads it (its errors the build's).
    // The files it puts into others (cJass's `include`): not built alone.
    let mut included: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut cjass_of = |name: &str, text: String, errors: &mut Vec<String>| -> String {
        let settings = Project::file_settings(Some(project), &text, crate::document::Language::Jass).0;
        if !settings.cjass_on() {
            return text;
        }
        let made = crate::analysis::cjass(name, &text, &settings, Some(project), &|_| None);
        errors.extend(made.errors.iter().map(|(at, m)| format!("{}:{}: {m}", at.file, at.line)));
        included.extend(made.map.expansions.iter().filter(|e| e.name.starts_with("include ")).map(|e| e.defined.file.clone()));
        made.map.text
    };
    let mut code = Vec::new();
    let mut errors = Vec::new();
    let read_text = |p: &Path| std::fs::read(p).map(crate::document::decode).map_err(|e| format!("{}: {e}", p.display()));

    // The custom script of the roots' map: its header, each trigger's by
    // its name in their `war3map.wtg`.
    let wtg = game.read("war3map.wtg").and_then(|(b, _)| match wtg_rs::parse_any(&b, &names.triggers) {
        Ok(wtg_rs::File::Classic(f)) => Some(f),
        // 1.31's: its tree as a classic file's triggers.
        Ok(wtg_rs::File::Tree(t)) => wtg_rs::tree::split(&t).ok().map(|(f, _)| f),
        Err(_) => None,
    });
    let wct = game.read("war3map.wct").and_then(|(b, _)| wct_rs::parse(&b).ok());
    let mut custom: BTreeMap<String, String> = BTreeMap::new();
    if let (Some(wtg), Some(wct)) = (&wtg, &wct) {
        let all = wct.triggers.len() == wtg.triggers.len();
        let with_code = wtg.triggers.iter().filter(|t| all || t.is_comment == 0);
        for (t, c) in with_code.zip(&wct.triggers) {
            custom.insert(wtg_rs::jass::ident(&t.name), crate::document::decode(c.text().to_vec()));
        }
    }

    let trg = code_files(project, &["trg"]);
    let (variables, initialization, from) = if !trg.is_empty() {
        let texts: Vec<(PathBuf, String)> = trg.iter().filter_map(|p| read_text(p).map_err(|e| errors.push(e)).ok().map(|t| (p.clone(), t))).collect();
        let parsed: Vec<_> = texts.iter().map(|(_, t)| wtg_rs::text::trigger_from_text(t, Some(&names.triggers))).collect();
        let globals: Vec<(usize, Declared)> = parsed.iter().enumerate().flat_map(|(i, p)| p.variables.iter().filter(|d| d.scope == Scope::Global).map(move |d| (i, d.clone()))).collect();
        for (i, ((path, _), p)) in texts.iter().zip(&parsed).enumerate() {
            for e in &p.errors {
                errors.push(format!("{}:{}: {}", path.display(), e.line, e.message));
            }
            let mut visible: Vec<Declared> = globals.iter().filter(|(j, _)| *j != i).map(|(_, d)| d.clone()).collect();
            visible.extend(p.variables.iter().cloned());
            let me = path.to_string_lossy().into_owned();
            // The map's globals are declared (and set) by the map's part
            // (`InitGlobals`); a file declares only its own private ones.
            // Code alone has no map's part: each file declares its own.
            let own: Vec<Declared> = p.variables.iter().filter(|d| alone || d.scope != Scope::Global).cloned().collect();
            let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
            code.push(Code { name: me.clone(), text: wtg_rs::jass::compile(p.trigger.as_ref(), &stem, &own, &visible, &names.trigger_ui), dialect: Dialect::JassVm });
            // Custom text: its code beside it (`X.j`, among the project's
            // code: the project's file over the map's), else the map's
            // `war3map.wct`'s by the trigger's name.
            if let Some(t) = p.trigger.as_ref().filter(|t| t.is_custom != 0 && t.enabled != 0 && t.is_comment == 0)
                && !path.with_extension("j").is_file()
            {
                match custom.get(&wtg_rs::jass::ident(&t.name)) {
                    Some(c) => code.push(Code { name: format!("{me} (custom text)"), dialect: dialect_of(c), text: c.clone() }),
                    None => errors.push(format!(
                        "{}: trigger '{}' is custom text, and its code is neither beside it ({}) nor in the map's war3map.wct",
                        path.display(),
                        t.name,
                        path.with_extension("j").display()
                    )),
                }
            }
        }
        let variables = globals.iter().map(|(_, d)| wtg_rs::jass::map_variable(d, &names.trigger_ui)).collect();
        let triggers: Vec<wtg_rs::Trigger> = parsed.into_iter().filter_map(|p| p.trigger).collect();
        (variables, wtg_rs::jass::initialization_triggers(&triggers), format!("{} .trg files", trg.len()))
    } else if let Some(wtg) = &wtg {
        let text = wtg_rs::text::to_text(wtg).map_err(|e| vec![format!("war3map.wtg: {e}")])?;
        let file = wtg_rs::text::from_text(&text, None).file.ok_or_else(|| vec!["war3map.wtg: its text doesn't read".to_string()])?;
        // The map's variables, which every trigger sees: read once.
        let visible: Vec<Declared> = file.variables.iter().map(|v| Declared { variable: v.clone(), scope: Scope::Global }).collect();
        for t in &file.triggers {
            let name = format!("war3map.wtg: {}", t.name);
            code.push(Code { name: name.clone(), text: wtg_rs::jass::compile(Some(t), &t.name, &[], &visible, &names.trigger_ui), dialect: Dialect::JassVm });
            if t.is_custom != 0
                && t.enabled != 0
                && t.is_comment == 0
                && let Some(c) = custom.get(&wtg_rs::jass::ident(&t.name))
            {
                code.push(Code { name: format!("{name} (custom text)"), dialect: dialect_of(c), text: c.clone() });
            }
        }
        let variables = file.variables.iter().map(|v| wtg_rs::jass::map_variable(&Declared { variable: v.clone(), scope: Scope::Global }, &names.trigger_ui)).collect();
        (variables, wtg_rs::jass::initialization_triggers(&file.triggers), "war3map.wtg".into())
    } else {
        (Vec::new(), Vec::new(), "none".into())
    };
    // The map's custom script, before the triggers' code of custom text,
    // wherever the triggers are: a map's binary files work beside the
    // project's files (`war3map.wct` in the map, the triggers as `.trg`).
    let extracted = code_files(project, &["j", "lua"]).iter().any(|p| p.file_name().is_some_and(|n| n == crate::triggers::CUSTOM_JASS || n == crate::triggers::CUSTOM_LUA));
    if let Some(wct) = wct.as_ref().filter(|_| !extracted) {
        let header = crate::document::decode(wct.header.text().to_vec());
        if !header.trim().is_empty() {
            let at = code.iter().position(|c| c.name.ends_with("(custom text)")).unwrap_or(code.len());
            let dialect = dialect_of(&header);
            code.insert(at, Code { name: "war3map.wct".into(), text: header, dialect });
        }
    }
    // cJass on for the map's code: its custom script (the header, then
    // each trigger's custom text, in the trigger editor's order) read
    // through it as one text, as AdicHelper reads the map's script whole
    // (a macro or an enum of the header is the triggers'); what's wrong
    // said in the piece it's in.
    let pieces: Vec<usize> = (0..code.len()).filter(|&k| code[k].name == "war3map.wct" || code[k].name.ends_with("(custom text)")).collect();
    if let Some(&first) = pieces.first() {
        let mut joined = String::new();
        let mut starts: Vec<(String, usize)> = Vec::new();
        let mut line = 1;
        for &k in &pieces {
            starts.push((code[k].name.clone(), line));
            let mut text = code[k].text.clone();
            if !text.ends_with('\n') {
                text.push('\n');
            }
            line += parser_rs::lines::lines(&text).count();
            joined.push_str(&text);
        }
        let settings = Project::file_settings(Some(project), &joined, crate::document::Language::Jass).0;
        if settings.cjass_on() {
            let made = crate::analysis::cjass("war3map.wct", &joined, &settings, Some(project), &|_| None);
            for (at, message) in &made.errors {
                let (name, start) = starts.iter().rev().find(|(_, l)| *l <= at.line).cloned().unwrap_or_else(|| ("war3map.wct".into(), 1));
                errors.push(format!("{name}:{}: {message}", at.line + 1 - start));
            }
            let dialect = dialect_of(&joined);
            for &k in pieces.iter().rev() {
                code.remove(k);
            }
            code.insert(first, Code { name: "war3map.wct".into(), text: made.map.text, dialect });
        }
    }
    // The project's code.
    for p in code_files(project, &["j", "zn"]).into_iter().filter(|_| own) {
        match read_text(&p) {
            Ok(text) => {
                let name = p.to_string_lossy().into_owned();
                let dialect = dialect_of(&text);
                let text = cjass_of(&name, text, &mut errors);
                code.push(Code { name, dialect, text })
            }
            Err(e) => errors.push(e),
        }
    }
    code.retain(|c| !included.contains(&c.name));
    if errors.is_empty() { Ok((code, variables, initialization, from)) } else { Err(errors) }
}

/// Writes the map to `out` (through a file beside it, so a failed build
/// leaves the last map as it was): the number of files written.
fn write(project: &Project, files: &Files, base: Option<&Path>, made: &[(String, Vec<u8>)], game: &Game, out: &Path, notes: &mut Vec<String>) -> Result<usize, String> {
    // What the build made stands for the layers' files of its names.
    let made_names: std::collections::HashSet<String> = made.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
    let files: Files = files.iter().filter(|(k, _)| !made_names.contains(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let files = &files;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = out.with_extension("w3x.part");
    let _ = std::fs::remove_file(&tmp);
    let archives: BTreeMap<usize, MpqArchive> = files
        .values()
        .filter_map(|(_, f)| match f {
            From::Archive(i, _) => Some(*i),
            From::Disk(_) | From::Text(_) => None,
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|i| MpqArchive::open(&project.roots[i]).map(|a| (i, a)).map_err(|e| format!("{}: {e}", project.roots[i].display())))
        .collect::<Result<_, _>>()?;
    let bytes = |f: &From| -> Result<Vec<u8>, String> {
        match f {
            From::Disk(p) => std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())),
            From::Text(p) => {
                let name = p.to_string_lossy();
                let text = std::fs::read(p).map_err(|e| format!("{name}: {e}"))?;
                crate::text_form::to_bytes(&name, &text, game)
            }
            From::Archive(i, name) => archives[i].read_file(name).map_err(|e| format!("{}\\{name}: {e}", project.roots[*i].display())),
        }
    };
    let result = (|| -> Result<usize, String> {
        // Always a new archive: the base's tables, sizes and protection
        // aren't the build's. Its header made of war3map.w3i.
        let mut b = MpqArchiveBuilder::new(&tmp)
            .options(MpqCreateOptions::v1().create_attributes(true).max_files(((files.len() + made.len()) * 2).max(64) as u32))
            .prefix(header(game));
        for (name, from) in files.values() {
            b = b.add_file(name.clone(), bytes(from)?);
        }
        for (name, bytes) in made {
            b = b.add_file(name.clone(), bytes.clone());
        }
        // The base's files no name is known for (a protected map's):
        // carried as they're stored (storm_rs::archive::carry).
        let mut carried = 0;
        if let Some(base) = base {
            let had = MpqArchive::open(base).map_err(|e| format!("{}: {e}", base.display()))?;
            let mut names = had.list_files();
            names.extend(files.values().map(|(n, _)| n.clone()));
            names.extend(made.iter().map(|(n, _)| n.clone()));
            for raw in carry::unnamed_files(&had, &names).map_err(|e| format!("{}: {e}", base.display()))? {
                b = b.add_raw(raw);
                carried += 1;
            }
        }
        b.build().map_err(|e| format!("{}: {e}", out.display()))?;
        if carried > 0
            && let Some(base) = base
        {
            notes.push(format!("{carried} files of {} without names carried as they're stored (WC3: Restore (listfile) names them)", base.display()));
        }
        Ok(files.len() + made.len() + carried)
    })();
    match result {
        Ok(n) => {
            std::fs::rename(&tmp, out).map_err(|e| format!("{}: {e}", out.display()))?;
            Ok(n)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// A map's header (`HM3W`, 512 bytes): its name, flags and players from
/// its `war3map.w3i` (a name `TRIGSTR_` from `war3map.wts`).
fn header(game: &Game) -> Vec<u8> {
    let read = |n: &str| game.read(n).map(|(b, _)| b);
    map_header(&read)
}

/// [`header`] of the map whose files `read` gives.
pub fn map_header(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Vec<u8> {
    let info = read("war3map.w3i").and_then(|b| w3i_rs::parse(&b).ok()).unwrap_or_default();
    let mut name = info.name.clone();
    if name.starts_with("TRIGSTR_")
        && let Some(b) = read("war3map.wts")
    {
        let doc = wts_rs::parse(&crate::document::decode(b));
        if let Some(t) = doc.lookup(&name) {
            name = t.to_string();
        }
    }
    let mut out = b"HM3W".to_vec();
    out.extend(0u32.to_le_bytes());
    out.extend(name.as_bytes());
    out.push(0);
    out.extend(info.flags.to_le_bytes());
    // The players a person can be, as World Editor counts (every one of
    // Blizzard's maps): not the computers.
    out.extend((info.players.iter().filter(|p| p.kind == 1).count() as u32).to_le_bytes());
    out.resize(512, 0);
    out
}

#[cfg(test)]
#[path = "build.test.rs"]
mod tests;
