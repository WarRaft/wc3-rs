//! A map's AngelScript (`war3map.as`, else `Scripts\war3map.as`) built by
//! AngelScript's own compiler (as-cpp, in a worker: `as_worker`), as UjAPI
//! builds it: its `#include "AS\\x.as"`s the map's files (its roots, then
//! the game), JASS's natives and globals in `Jass::` (`[as] natives=`, the
//! game's `common.j` and `common.ai` when none). What the compiler says,
//! each file's.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use parser_rs::Level;

use crate::analysis::Diagnostic;
use crate::document::LineIndex;
use crate::glob::Glob;

/// The rule the compiler's problems go by.
pub const RULE: &str = "as-compiler";

/// The map's scripts, the first there is the one run: the root's, as
/// the game has `war3map.j` and wc3-run's fix of UjAPI's AngelScript.dll
/// (which has `Scripts\`'s first itself).
pub const SCRIPTS: [&str; 2] = ["war3map.as", "Scripts\\war3map.as"];

/// The natives' JASS files when `[as] natives=` names none: the game's
/// (and wc3-run's own when it runs the script: `crate::jvm::beside`).
pub const NATIVES: [&str; 2] = ["Scripts\\common.j", "Scripts\\common.ai"];

/// `#include "AS\\x.as"`'s name in the map (`AS\x.as`).
pub fn include_name(include: &str) -> String {
    include.replace("\\\\", "\\").replace('/', "\\")
}

/// The map's files an `#include` written in the map's file `from` may
/// mean, the first there is: beside `from`, `.` and `..` gone, as UjAPI's
/// AngelScript.dll (2.1.0.90) has it, then from the map's root, as
/// wc3-run's fix of it adds (its `ujapi_fixes.rs`).
pub fn include_places(include: &str, from: &str) -> Vec<String> {
    let mut places: Vec<String> = [from, ""].into_iter().filter_map(|f| include_place(include, f)).collect();
    places.dedup();
    places
}

/// Its place beside `from`; none above the map's root.
fn include_place(include: &str, from: &str) -> Option<String> {
    let folder = from.rfind('\\').map_or("", |i| &from[..i]);
    let mut parts: Vec<&str> = folder.split('\\').filter(|p| !p.is_empty()).collect();
    let include = include_name(include);
    for p in include.split('\\') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("\\"))
}

/// The AngelScript of a project's `[code] sources=`, as files of its map:
/// each named by its path from the folder of the mask that has it
/// (`sources=src`: `src/war3map.as` is `war3map.as`, `src/Scripts/a.as`
/// `Scripts\\a.as`). A layer over the roots (`game::Lookup`), so a map's
/// script is found beside its JASS as well as in a root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Sources {
    masks: Vec<Glob>,
    exclude: Vec<Glob>,
    /// Folder roots: a file in one has its name there.
    roots: Vec<PathBuf>,
}

impl Sources {
    pub fn of(project: &crate::project::Project) -> Sources {
        Sources { masks: project.sources.clone(), exclude: project.exclude.clone(), roots: project.roots.iter().filter(|r| !crate::map::is_map_name(r)).cloned().collect() }
    }

    fn has(&self, mask: &Glob, path: &Path) -> bool {
        mask.matches(path) && !self.exclude.iter().any(|m| m.matches(path)) && !self.roots.iter().any(|r| path.starts_with(r))
    }

    /// The folder a mask's files are named from.
    fn folder(mask: &Glob) -> Option<PathBuf> {
        if mask.base.is_file() { mask.base.parent().map(Path::to_path_buf) } else { Some(mask.base.clone()) }
    }

    /// The file the map has as `name`; of two masks' the later one's, as
    /// of two roots.
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        if !name.to_ascii_lowercase().ends_with(".as") {
            return None;
        }
        self.masks.iter().rev().find_map(|mask| {
            let mut at = Sources::folder(mask)?;
            // Name by name, each as it's on the disk (case aside).
            for part in name.split(['\\', '/']) {
                let found = std::fs::read_dir(&at).ok()?.flatten().map(|e| e.file_name()).find(|f| !crate::project::is_hidden(f) && f.to_string_lossy().eq_ignore_ascii_case(part))?;
                at.push(found);
            }
            (at.is_file() && self.has(mask, &at)).then_some(at)
        })
    }

    /// The name the file `path` has in the map; `None`: it isn't one.
    pub fn name_of(&self, path: &Path) -> Option<String> {
        let mask = self.masks.iter().rev().find(|m| self.has(m, path))?;
        Some(path.strip_prefix(Sources::folder(mask)?).ok()?.to_string_lossy().replace('/', "\\"))
    }

    /// Every one's name in the map.
    pub fn all(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for mask in &self.masks {
            let Some(folder) = Sources::folder(mask) else { continue };
            let mut stack = vec![folder.clone()];
            while let Some(dir) = stack.pop() {
                for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let p = e.path();
                    if crate::project::is_hidden(&e.file_name()) {
                        continue;
                    }
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("as")) && self.has(mask, &p) {
                        let name = p.strip_prefix(&folder).unwrap_or(&p).to_string_lossy().replace('/', "\\");
                        if !out.iter().any(|o| o.eq_ignore_ascii_case(&name)) {
                            out.push(name);
                        }
                    }
                }
            }
        }
        out.sort();
        out
    }
}

impl storm_rs::archive::Store for Sources {
    fn find(&self, name: &str) -> Option<storm_rs::archive::Source> {
        self.path(name).map(storm_rs::archive::Source::File)
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(name)?).ok()
    }

    fn names(&self) -> Vec<String> {
        self.all()
    }
}

/// The author's script (`war3map.as`) in a map whose own `war3map.as` is
/// made: beside where it was, so what it includes is found as it was.
pub fn own_name(name: &str) -> String {
    format!("{}war3map.own.as", &name[..name.rfind('\\').map_or(0, |i| i + 1)])
}

/// The functions the game calls, which what's made has too.
const ENTRIES: [&str; 2] = ["main", "config"];

/// What the author's `files` use and declare: what's made is one script
/// with them (`wc3_build::jass::Beside`).
pub fn beside(files: &[(String, Vec<u8>)]) -> wc3_build::jass::Beside {
    let mut out = wc3_build::jass::Beside::default();
    for (_, b) in files {
        for o in as_rs::symbols(&crate::document::decode(b.clone())) {
            if o.scope != parser_rs::Scope::Project || ENTRIES.contains(&o.name.as_str()) {
                continue;
            }
            if !o.declaration {
                // (`Jass::X`: the game's own.)
                if o.qualifier.is_some() {
                    continue;
                }
                out.uses.insert(o.name);
            } else if o.namespace.is_empty() {
                out.declares.insert(o.name);
            }
        }
    }
    out
}

/// The author's file `text` with its `main` and `config` named
/// `wcb__own_main` and `wcb__own_config` (the made ones call them), and
/// which of them it declares.
pub fn own_entries(text: &str) -> (String, Vec<&'static str>) {
    let mut has = Vec::new();
    let mut at: Vec<(usize, usize, &str)> = Vec::new();
    for o in as_rs::symbols(text) {
        let Some(entry) = ENTRIES.iter().find(|e| **e == o.name) else { continue };
        if o.scope != parser_rs::Scope::Project || !o.namespace.is_empty() || o.qualifier.is_some() || o.kind != parser_rs::SymbolKind::Function {
            continue;
        }
        if o.declaration {
            has.push(*entry);
        }
        at.push((o.line, o.col, entry));
    }
    at.sort();
    at.dedup();
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    for (line, col, entry) in at.into_iter().rev() {
        let Some(l) = lines.get_mut(line - 1) else { continue };
        let from = l.char_indices().nth(col - 1).map_or(l.len(), |(i, _)| i);
        l.replace_range(from..from + entry.len(), &format!("wcb__own_{entry}"));
    }
    (lines.join("\n"), has)
}

/// The script made (`made`, wc3-build's) and the author's in one: it
/// includes the author's `own`, and each entry is what's made, then the
/// author's of `has`.
pub fn joined(made: &str, own: &str, has: &[&str]) -> String {
    let (first, rest) = made.split_once('\n').unwrap_or((made, ""));
    let mut out = format!("{first}\n#include \"{}\"\n", own.replace('\\', "\\\\"));
    out += rest;
    for entry in ENTRIES {
        out = out.replacen(&format!("\nvoid {entry}() {{"), &format!("\nvoid wcb__made_{entry}() {{"), 1);
        out += &format!("\nvoid {entry}() {{\n    wcb__made_{entry}();\n");
        if has.contains(&entry) {
            out += &format!("    wcb__own_{entry}();\n");
        }
        out += "}\n";
    }
    out
}

/// What a build makes beside the author's AngelScript, for the compiler to
/// know its names: the functions and globals of `all` (what the map
/// places, `Blizzard.j`, the project's JASS), those of `own` (the
/// author's) aside; of the types of `types` and JASS's alone.
pub fn made_declared(all: &[&jass_rs::names::Declarations], types: &HashSet<String>, own: &HashSet<String>) -> String {
    let known = |t: &str| matches!(t, "integer" | "real" | "boolean" | "string") || types.contains(t);
    let empty = |t: &str| match t {
        "integer" | "real" => "0",
        "boolean" => "false",
        "string" => "\"\"",
        _ => "nil",
    };
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = String::new();
    for d in all {
        for (name, g) in &d.globals {
            if !known(&g.type_name) || own.contains(name) || !seen.insert(name) {
                continue;
            }
            let ty = as_cpp::wc3::type_of(&g.type_name);
            out += &if g.is_array { format!("array<{ty}> {name};\n") } else { format!("{ty} {name} = {};\n", empty(&g.type_name)) };
        }
        for (name, f) in &d.functions {
            let returns = f.returns.as_deref().filter(|r| *r != "nothing");
            if f.native || ENTRIES.contains(&name.as_str()) || !f.params.iter().all(|p| p == "code" || known(p)) || returns.is_some_and(|r| !known(r)) || own.contains(name) || !seen.insert(name) {
                continue;
            }
            // `code` is what its function does with it: either funcdef.
            let codes: &[&str] = if f.params.iter().any(|p| p == "code") { &["CallbackFunc@", "BoolexprFunc@"] } else { &[""] };
            for code in codes {
                let params: Vec<&str> = f.params.iter().map(|p| if p == "code" { *code } else { as_cpp::wc3::type_of(p) }).collect();
                out += &format!("{} {name}({}) {{ {} }}\n", returns.map_or("void", as_cpp::wc3::type_of), params.join(", "), returns.map_or(String::new(), |r| format!("return {};", empty(r))));
            }
        }
    }
    out
}

/// The compiler's messages in the file whose section is `section`, as
/// diagnostics: each error or warning at the name (or character) it's at;
/// what it adds ("Rejected due to ...") on its message's next lines; its
/// "Compiling ..." left out.
pub fn diagnostics(messages: &[as_cpp::Message], section: &str, text: &str) -> Vec<Diagnostic> {
    let lines = LineIndex::new(text);
    let mut out: Vec<Diagnostic> = Vec::new();
    let mut last_here = false;
    for m in messages {
        if m.kind == as_cpp::Kind::Information {
            if m.text.starts_with("Compiling ") {
                continue;
            }
            if last_here && let Some(d) = out.last_mut() {
                d.message.push('\n');
                d.message.push_str(&m.text);
            }
            continue;
        }
        last_here = same_section(&m.section, section);
        if !last_here {
            continue;
        }
        let row = (m.row as usize).max(1);
        let col = (m.col as usize).max(1);
        let line: Vec<char> = lines.line(text, row - 1).chars().collect();
        let word = |c: &char| c.is_alphanumeric() || *c == '_';
        let len = line.iter().skip(col - 1).take_while(|c| word(c)).count().max(1);
        let range = lines.range(text, row, col, col + len);
        let level = if m.kind == as_cpp::Kind::Error { Level::Error } else { Level::Warning };
        out.push(Diagnostic { range, level, message: m.text.clone(), rule: RULE, fix: None, related: Vec::new() });
    }
    out
}

/// Whether a message's section is the file `section` (a path: the same
/// file however it's written).
fn same_section(a: &str, b: &str) -> bool {
    a == b || crate::workspace::path_id(Path::new(a)) == crate::workspace::path_id(Path::new(b))
}

#[cfg(test)]
mod include_tests {
    use super::{include_place, include_places};

    #[test]
    fn beside_the_file() {
        let at = |include, from| include_place(include, from);
        assert_eq!(at("Character.as", "Scripts\\Characters\\Saber.as").as_deref(), Some("Scripts\\Characters\\Character.as"));
        assert_eq!(at("..\\\\API\\\\General.as", "Scripts\\Characters\\Character.as").as_deref(), Some("Scripts\\API\\General.as"));
        assert_eq!(at("Scripts/a.as", "war3map.as").as_deref(), Some("Scripts\\a.as"));
        assert_eq!(at("Scripts\\\\a.as", "Scripts\\war3map.as").as_deref(), Some("Scripts\\Scripts\\a.as"));
        assert_eq!(at("..\\a.as", "war3map.as"), None);
    }

    #[test]
    fn then_from_the_root() {
        assert_eq!(include_places("Scripts\\\\a.as", "Scripts\\war3map.as"), ["Scripts\\Scripts\\a.as", "Scripts\\a.as"]);
        assert_eq!(include_places("a.as", "war3map.as"), ["a.as"]);
        assert_eq!(include_places("..\\a.as", "Scripts\\b.as"), ["a.as"]);
    }
}
