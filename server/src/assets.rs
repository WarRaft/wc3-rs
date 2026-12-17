//! A map's `assets.bni` (`wc3_build::assets`: its form, how a model is
//! dressed) in a project: the last root's that has one.
//!
//! - **A layer of the game's files** (`game::Lookup::open`), over the
//!   game, under the roots: `bundle:…`, read by any view or tool, is what
//!   wc3-run has there. A file not downloaded isn't there.
//! - **The build** leaves them out: wc3-run makes them (`game/assets.rs`).
//!   `compatible=1` puts them in the map (`build.rs` `assets`).
//! - **An asset changed** (its section's text, by hand or by [`add`]):
//!   the map's data moved to its new reference ([`moved`],
//!   [`move_references`]; `Workspace::disk_changed` for any writer).
//! - **Written** by [`add`]. Downloaded by wc3-mcp (`warraft.rs`: what
//!   talks to the site), into one folder for every project
//!   (`wc3_build::assets::Kept`); nothing here asks the network.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use wc3_build::assets::{Asset, Catalog, FILE, Kept, REFERENCE, is_key, parse, put};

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
}

impl Store {
    /// The `assets.bni` of `map` (the roots alone) over `game`; none: no
    /// such file, or nothing in it.
    pub fn of(map: &Game, game: &Game) -> Option<Store> {
        let (text, _) = map.read(FILE)?;
        let catalog = Catalog::new(&parse(&crate::document::decode(text)).0, kept());
        if catalog.is_empty() {
            return None;
        }
        let of_game = catalog.of_game().into_iter().filter_map(|n| game.read_resource(&n).map(|(_, b, _)| (n, b))).collect();
        Some(Store { catalog, game: of_game })
    }
}

impl storm_rs::archive::Store for Store {
    fn find(&self, name: &str) -> Option<storm_rs::archive::Source> {
        self.read(name).map(|_| storm_rs::archive::Source::File(PathBuf::from(FILE)))
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.catalog.make(name, |n| self.game.get(n).cloned())?.ok()
    }

    fn names(&self) -> Vec<String> {
        self.catalog.names()
    }
}

/// What `list` makes.
pub fn catalog(list: &[Asset]) -> Catalog {
    Catalog::new(list, kept())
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

/// `sections` written in the project's `assets.bni` (one there already
/// left as it is, named as it was; a name another has: with a number):
/// the file, they as it has them.
pub fn add(project: &Project, sections: &str) -> Result<(PathBuf, Vec<Asset>), String> {
    let (mut new, issues) = parse(sections);
    if let Some((line, why)) = issues.first() {
        return Err(format!("line {line}: {why}"));
    }
    if new.is_empty() {
        return Err("nothing to add".into());
    }
    let file = file(project)?;
    let text = match std::fs::read(&file) {
        Ok(b) => crate::document::decode(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "// The map's assets of WarRaft's store (warraft.org).\n".into(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let mut there = parse(&text).0;
    for a in &mut new {
        let taken = |n: &str, l: &[Asset]| l.iter().any(|o| o.model == a.model && o.name.as_deref() == Some(n));
        if let Some(name) = a.name.clone()
            && taken(&name, &there)
            && !there.iter().any(|o| o.reference() == a.reference())
        {
            a.name = (2..).map(|i| format!("{name} {i}")).find(|n| !taken(n, &there));
        }
        there.push(a.clone());
    }
    let (put_text, new) = put(&text, &new);
    std::fs::write(&file, &put_text).map_err(|e| format!("{}: {e}", file.display()))?;
    // One read in place of the game's file over one there was: the map's
    // data moved to it.
    let (_, moves) = moved(&text, &put_text);
    move_references(project, &moves)?;
    Ok((file, new))
}

/// The sections of `old` (an `assets.bni`'s text) changed in `new`: (the
/// old reference, the new). One is paired by its name, else (none named)
/// by the game's file it's read in place of; one there in both, or new,
/// isn't moved. Another's `emitters=` naming a moved one moves along
/// (its own reference changes so); `new` given back with them moved.
pub fn moved(old: &str, new: &str) -> (String, Vec<(String, String)>) {
    let old_list = parse(old).0;
    let was: std::collections::HashSet<String> = old_list.iter().map(Asset::reference).collect();
    let same = |o: &Asset, n: &Asset| {
        o.model == n.model
            && match (&o.name, &n.name) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                (None, None) => o.in_place().zip(n.in_place()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)),
                _ => false,
            }
    };
    let mut text = new.to_string();
    let mut moves: Vec<(String, String)> = Vec::new();
    loop {
        let now = parse(&text).0;
        let is: std::collections::HashSet<String> = now.iter().map(Asset::reference).collect();
        let found: Vec<(String, String)> = old_list
            .iter()
            .filter(|o| !is.contains(&o.reference()) && !moves.iter().any(|(a, _)| *a == o.reference()))
            .filter_map(|o| {
                let n = now.iter().find(|n| same(o, n) && !was.contains(&n.reference()))?;
                Some((o.reference(), n.reference()))
            })
            .collect();
        if found.is_empty() {
            break;
        }
        let map: HashMap<String, String> = found.iter().cloned().collect();
        moves.extend(found);
        match replace_references(text.as_bytes(), &map) {
            Some(b) => text = String::from_utf8(b).unwrap_or(text),
            None => break,
        }
    }
    (text, moves)
}

/// `bytes` with the references `moves` names (`bundle:<old>` → `<new>`,
/// either a reference) put to their new ones; none there: `None`. A
/// reference is as long as another: a binary file stays as it is but
/// them.
pub fn replace_references(bytes: &[u8], moves: &HashMap<String, String>) -> Option<Vec<u8>> {
    let start = REFERENCE.as_bytes();
    let key = |r: &str| r.strip_prefix(REFERENCE).map(str::to_string);
    let moves: HashMap<String, String> = moves.iter().filter_map(|(a, b)| Some((key(a)?, key(b)?))).collect();
    let mut out = None::<Vec<u8>>;
    let mut i = 0;
    while i + start.len() + 64 <= bytes.len() {
        if bytes[i..].starts_with(start)
            && let Ok(k) = std::str::from_utf8(&bytes[i + start.len()..i + start.len() + 64])
            && is_key(k)
            && let Some(to) = moves.get(&k.to_ascii_lowercase())
        {
            let at = i + start.len();
            out.get_or_insert_with(|| bytes.to_vec())[at..at + 64].copy_from_slice(to.as_bytes());
            i = at + 64;
        } else {
            i += 1;
        }
    }
    out
}

/// `moves` made in the project's files on disk: its folder's and its
/// folder roots' (an archive's left, said), `assets.bni` among them.
/// The files changed, or an error.
pub fn move_references(project: &Project, moves: &[(String, String)]) -> Result<Vec<PathBuf>, String> {
    if moves.is_empty() {
        return Ok(Vec::new());
    }
    let map: HashMap<String, String> = moves.iter().cloned().collect();
    let mut folders: Vec<&PathBuf> = vec![&project.root];
    folders.extend(project.roots.iter().filter(|r| r.is_dir() && !r.starts_with(&project.root)));
    let (mut changed, mut errors) = (Vec::new(), Vec::new());
    fn each(dir: &Path, f: &mut impl FnMut(&Path)) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let (p, name) = (e.path(), e.file_name());
            match e.file_type() {
                Ok(t) if t.is_dir() => {
                    if !crate::project::is_hidden(&name) && !matches!(name.to_str(), Some("node_modules" | "target")) {
                        each(&p, f)
                    }
                }
                Ok(t) if t.is_file() => f(&p),
                _ => {}
            }
        }
    }
    for folder in folders {
        each(folder, &mut |p| {
            if crate::map::is_map_name(p) || std::fs::metadata(p).is_ok_and(|m| m.len() > 256 << 20) {
                return;
            }
            let Ok(bytes) = std::fs::read(p) else { return };
            if let Some(b) = replace_references(&bytes, &map) {
                match std::fs::write(p, b) {
                    Ok(()) => changed.push(p.to_path_buf()),
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                }
            }
        });
    }
    for r in project.roots.iter().filter(|r| r.is_file()) {
        eprintln!("{}: an archive: references to the assets changed in {FILE} aren't moved in it", r.display());
    }
    if errors.is_empty() { Ok(changed) } else { Err(errors.join("; ")) }
}

#[cfg(test)]
#[path = "assets.test.rs"]
mod tests;
