//! jvm's declarations for a project that builds for it (`[build]
//! script=jvm`): what wc3-run gives a map besides the game's `common.j`,
//! said in wc3-run's `jvm.j` (the one list of it: wc3-run's test holds its
//! natives to it), so a map's code uses them declaring none. A build puts
//! them first among its code; the editor reads them as one of the game's
//! files, `.wc3/jvm.j` in the project's folder (written there to be
//! opened: a definition, a hover).

use std::path::{Path, PathBuf};

/// wc3-run's `jvm.j`.
const JVM_J: &str = include_str!("../../../wc3-run/jvm.j");

/// The file's name in the project's `.wc3/`.
pub const FILE: &str = wc3_build::dead_code::JVM_J;

/// Does `project` build for jvm (any of its builds)?
pub fn wanted(project: &crate::project::Project) -> bool {
    project.builds.iter().any(|b| b.script == wc3_build::jass::Script::Jvm)
}

/// The name a line of `jvm.j` declares, if it declares one.
fn declared(line: &str) -> Option<&str> {
    let w: Vec<&str> = line.split_whitespace().collect();
    match w.as_slice() {
        ["type", name, ..] => Some(name),
        ["native", name, ..] | ["constant", "native", name, ..] => Some(name),
        ["constant", _, name, ..] => Some(name),
        _ => None,
    }
}

/// jvm's declarations, those `common_j` (the game's, when read) declares
/// left out: a Reforged or UjAPI game's has some of them.
pub fn script(common_j: Option<&str>) -> String {
    let has = common_j.and_then(|t| jass_rs::parse(t).ok()).map(|p| jass_rs::names::Declarations::of(&p));
    let had = |name: &str| has.as_ref().is_some_and(|d| d.functions.contains_key(name) || d.globals.contains_key(name) || d.types.contains_key(name));
    JVM_J.lines().filter(|l| declared(l.trim()).is_none_or(|n| !had(n))).map(|l| format!("{l}\n")).collect()
}
/// Where the editor's copy of them is for `project`'s folder.
pub fn path(root: &Path) -> PathBuf {
    root.join(".wc3").join(FILE)
}

/// The editor's copy written (when it differs): its path, or `None` when
/// there's nothing to write or it can't be.
pub fn write(root: &Path, text: &str) -> Option<PathBuf> {
    if text.is_empty() {
        return None;
    }
    let p = path(root);
    if std::fs::read_to_string(&p).ok().as_deref() != Some(text) {
        std::fs::create_dir_all(p.parent()?).ok()?;
        std::fs::write(&p, text).ok()?;
    }
    Some(p)
}
