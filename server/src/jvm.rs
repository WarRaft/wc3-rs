//! jvm's declarations for a project that builds for it (`[build]
//! script=jvm`): what wc3-run gives a map besides the game's `common.j`
//! (`jass_rs::platform`: the warraft.org posts marked `jvm`), so a map's
//! code uses them declaring none. A build puts them first among its code;
//! the editor reads them as one of the game's files, `.wc3/jvm.j` in the
//! project's folder (written there to be opened: a definition, a hover).

use std::path::{Path, PathBuf};

/// The file's name in the project's `.wc3/`.
pub const FILE: &str = "jvm.j";

/// Does `project` build for jvm (any of its builds)?
pub fn wanted(project: &crate::project::Project) -> bool {
    project.builds.iter().any(|b| b.script == wc3_build::jass::Script::Jvm)
}

/// jvm's declarations, those `common_j` (the game's, when read) declares
/// left out: a Reforged or UjAPI game's has some of them.
pub fn script(common_j: Option<&str>) -> String {
    let declared = common_j.and_then(|t| jass_rs::parse(t).ok()).map(|p| jass_rs::names::Declarations::of(&p));
    jass_rs::platform::script("jvm", &|name| {
        declared.as_ref().is_some_and(|d| d.functions.contains_key(name) || d.globals.contains_key(name) || d.types.contains_key(name))
    })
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
