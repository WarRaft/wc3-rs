//! jvm's declarations for a project that builds for it (`[build]
//! script=jvm`, or `as` when wc3-run's AngelScript runs it, not UjAPI's): what wc3-run gives a map besides the game's `common.j`,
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

/// Does `project` build for wc3-run alone (any of its builds)?
pub fn wanted(project: &crate::project::Project) -> bool {
    use wc3_build::jass::Script;
    project.builds.iter().any(|b| b.script == Script::Jvm || b.script == Script::AngelScript && !project.has_ujapi())
}

/// AngelScript's natives' files (`natives`: names, texts) with jvm's, when
/// wc3-run runs `project`'s, not UjAPI (one that names its own, `[as]
/// natives=`, has those).
pub fn beside(natives: &mut Vec<(String, String)>, project: Option<&crate::project::Project>) {
    if project.is_some_and(|p| p.as_natives.is_empty() && !p.has_ujapi()) && !natives.is_empty() {
        let common = natives.iter().find(|(n, _)| n.to_ascii_lowercase().ends_with("common.j")).map(|(_, t)| t.as_str());
        let text = script(common);
        natives.push((FILE.into(), text));
    }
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

fn d_has(has: &Option<jass_rs::names::Declarations>, name: &str) -> bool {
    has.as_ref().is_some_and(|d| d.types.contains_key(name))
}

/// jvm's declarations, those `common_j` (the game's, when read) declares
/// left out: a Reforged or UjAPI game's has some of them. What checks code
/// (the editor, AngelScript's compiler) is told of a type put between two of
/// the game's too (`type widget extends war3image`: a widget goes where a
/// `war3image` is wanted).
pub fn script(common_j: Option<&str>) -> String {
    said(common_j, true)
}

/// [`script`] for a build's code: what goes in the map, whose types the
/// game's compiler takes once.
pub fn code(common_j: Option<&str>) -> String {
    said(common_j, false)
}

fn said(common_j: Option<&str>, all: bool) -> String {
    let has = common_j.and_then(|t| jass_rs::parse(t).ok()).map(|p| jass_rs::names::Declarations::of(&p));
    let had = |name: &str| has.as_ref().is_some_and(|d| d.functions.contains_key(name) || d.globals.contains_key(name) || d.types.contains_key(name));
    // (A type the game has, another's child here, `widget` a `war3image`: said.)
    let between = |l: &str| match l.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["type", name, "extends", up, ..] => has.as_ref().and_then(|d| d.types.get(*name)).is_some_and(|p| p != up && !d_has(&has, up)),
        _ => false,
    };
    JVM_J.lines().filter(|l| declared(l.trim()).is_none_or(|n| !had(n)) || all && between(l)).map(|l| format!("{l}\n")).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// AngelScript has wc3-run's natives, unless UjAPI runs it or the project
    /// names its own.
    #[test]
    fn angelscripts_natives() {
        let has = |bni: &str| {
            let project = crate::project::load(Path::new("/p"), bni).0;
            let mut natives = vec![("Scripts\\common.j".to_string(), "type agent extends handle\n".to_string())];
            beside(&mut natives, Some(&project));
            natives.iter().any(|(n, t)| n == FILE && t.contains("native BlzGetUnitArmor "))
        };
        assert!(has("[build]\nscript=as\n"));
        assert!(has("[build]\nscript=j\n"));
        assert!(!has("[build]\nscript=as\n[test]\nujapi=1\n"));
        assert!(!has("[build]\nscript=as\n[as]\nnatives=common.j\n"));
    }
}
