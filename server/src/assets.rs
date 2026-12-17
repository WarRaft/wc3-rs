//! A map's `assets.bni` (`wc3_build::assets`: its form, how a model is
//! dressed) in a project: the last root's that has one.
//!
//! - **A layer of the game's files** (`game::Lookup::open`), over the
//!   game, under the roots: what's read by a path, by any view or tool,
//!   is what the game has there. A file not downloaded isn't there.
//! - **The build** puts what it makes in the map (`build.rs` `assets`).
//! - **Written** by [`add`]. Downloaded by wc3-mcp (`warraft.rs`: what
//!   talks to the site), into one folder for every project
//!   (`wc3_build::assets::Kept`); nothing here asks the network.

use std::collections::HashMap;
use std::path::PathBuf;

use wc3_build::assets::{Asset, Catalog, FILE, Kept, parse, put};

use crate::game::Game;
use crate::project::Project;

/// The folder of the store's files (a test's: its own).
fn kept() -> Kept {
    #[cfg(test)]
    return Kept(std::env::temp_dir().join(format!("wc3-server-assets-{}", std::process::id())));
    #[cfg(not(test))]
    Kept::user()
}

/// The layer: each file made as it's read.
#[derive(Debug)]
pub struct Store {
    catalog: Catalog,
    /// The game's files its are made of, as the layers below have them.
    game: HashMap<String, Vec<u8>>,
    kept: Kept,
}

impl Store {
    /// The `assets.bni` of `map` (the roots alone) over `game`; none: no
    /// such file, or nothing in it.
    pub fn of(map: &Game, game: &Game) -> Option<Store> {
        let (text, _) = map.read(FILE)?;
        let catalog = Catalog::new(&parse(&crate::document::decode(text)).0);
        if catalog.is_empty() {
            return None;
        }
        let of_game = catalog.of_game().into_iter().filter_map(|n| game.read_resource(&n).map(|(_, b, _)| (n, b))).collect();
        Some(Store { catalog, game: of_game, kept: kept() })
    }
}

impl storm_rs::archive::Store for Store {
    fn find(&self, name: &str) -> Option<storm_rs::archive::Source> {
        self.read(name).map(|_| storm_rs::archive::Source::File(PathBuf::from(FILE)))
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.catalog.make(name, &self.kept, |n| self.game.get(n).cloned())?.ok()
    }

    fn names(&self) -> Vec<String> {
        self.catalog.names()
    }
}

/// The store's files `list` is made of that aren't on this computer.
pub fn lacks(list: &[Asset]) -> Vec<String> {
    let kept = kept();
    Catalog::new(list).kept().into_iter().filter(|n| !kept.has(n)).collect()
}

/// Why `name` isn't made.
pub fn why(catalog: &Catalog, name: &str, game: &Game) -> String {
    match catalog.make(name, &kept(), |n| game.read_resource(n).map(|(_, b, _)| b)) {
        Some(Err(e)) => e,
        _ => "not one of its files".into(),
    }
}

/// The project's `assets.bni`: the last root's that has one, else where
/// one is made: in the last folder of its roots. An error: no folder
/// among them (a map as an archive alone).
pub fn file(project: &Project) -> Result<PathBuf, String> {
    let folders: Vec<&PathBuf> = project.roots.iter().filter(|r| r.is_dir()).collect();
    if let Some(f) = folders.iter().rev().map(|r| r.join(FILE)).find(|f| f.is_file()) {
        return Ok(f);
    }
    let last = folders.last().ok_or_else(|| format!("{}: no folder among the project's [map] root=s to write {FILE} in (a map as an archive: give it a folder root over it)", project.root.display()))?;
    Ok(last.join(FILE))
}

/// The project's assets (none: no `assets.bni`), and what's wrong in it.
pub fn read(project: &Project) -> Result<(Vec<Asset>, Vec<(usize, String)>), String> {
    match file(project) {
        Ok(f) if f.is_file() => std::fs::read(&f).map(|b| parse(&crate::document::decode(b))).map_err(|e| format!("{}: {e}", f.display())),
        _ => Ok(Default::default()),
    }
}

/// `sections` written in the project's `assets.bni`, each over its
/// path's: the file written, their paths.
pub fn add(project: &Project, sections: &str) -> Result<(PathBuf, Vec<String>), String> {
    let (new, issues) = parse(sections);
    if let Some((line, why)) = issues.first() {
        return Err(format!("line {line}: {why}"));
    }
    if new.is_empty() {
        return Err("nothing to add".into());
    }
    let file = file(project)?;
    let text = match std::fs::read(&file) {
        Ok(b) => crate::document::decode(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "// The map's assets of WarRaft's store (warraft.org), each at its path.\n".into(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    std::fs::write(&file, put(&text, sections)).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((file, new.into_iter().map(|a| a.path).collect()))
}

#[cfg(test)]
#[path = "assets.test.rs"]
mod tests;
