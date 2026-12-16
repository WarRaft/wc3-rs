//! What publishing an asset (the extension's "Publish to WarRaft" on a
//! model or a texture; website-rs README "Asset store") sends: the file,
//! and of a model every file it names (a texture, a particle emitter's
//! model, theirs in turn), each found as the game finds it through the
//! project's layers (`Lookup::for_file`; in no project, the game given),
//! else beside the model. The game's own too: what's whose, and what the
//! site has already, the site says by what's in them (its hashes, made
//! there; nothing of that is worked out here). Each is uploaded before
//! what names it, and the model names them by what the site gives back
//! (`X-Asset-Files`).
//!
//! Left as written: what a Reforged install's storage gives (DDS: a
//! classic model can't name one, and its path is 1.26a's too).

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use storm_rs::archive::layers::Source;
use wc3_build::resource::Kind;

/// One file to upload: where it is, and of a model the paths it names
/// that are files of this list (by index, uploaded before it).
struct Item {
    file: PathBuf,
    /// Its name as the model names it (a file out of an archive: its
    /// written copy's name is a number).
    name: String,
    named: Vec<(String, usize)>,
}

/// The project's lookup for `path`; in no project `game`'s files (none:
/// beside it only).
fn lookup(path: &Path, game: Option<&Path>) -> Option<crate::game::Lookup> {
    let Some(manifest) = crate::project::find_manifest(path) else {
        return game.map(|g| crate::game::Lookup::for_file(&crate::project::Project::of_game(Some(g)), path));
    };
    let src = std::fs::read_to_string(&manifest).ok()?;
    let (project, _) = crate::project::load(manifest.parent()?, &src);
    Some(crate::game::Lookup::for_file(&project, path))
}

/// The files gathered, what's named before what names it.
struct Gathered<'a> {
    game: Option<crate::game::Game>,
    /// Where files out of archives are written.
    out: &'a Path,
    items: Vec<Item>,
    /// Each file once: by where it is (one out of an archive: the
    /// archive and its name there).
    seen: HashMap<PathBuf, usize>,
    left: Vec<String>,
    missing: Vec<String>,
    written: usize,
}

impl Gathered<'_> {
    /// `file` and what it names: its index.
    fn visit(&mut self, at: PathBuf, file: &Path, name: &str, beside: &Path, depth: usize) -> Result<usize, String> {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut named = Vec::new();
        if matches!(ext.as_str(), "mdx" | "mdl") {
            let said = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
            if depth > 8 {
                return Err(said(&"models naming models too deep"));
            }
            let bytes = std::fs::read(file).map_err(|e| said(&e))?;
            let model = if ext == "mdl" { mdx_rs::mdl::parse(&bytes).map_err(|e| said(&e))? } else { mdx_rs::parse(&bytes).map_err(|e| said(&e))? };
            for (what, path) in mdx_rs::parts::files(&model) {
                let kind = match what {
                    mdx_rs::parts::Named::Texture(_) => Kind::Texture,
                    mdx_rs::parts::Named::EmitterModel(_) => Kind::Model,
                };
                let path = path.replace('/', "\\");
                if let Some(i) = self.named(&path, kind, beside, depth)? {
                    named.push((path, i));
                }
            }
        }
        self.items.push(Item { file: file.to_path_buf(), name: name.to_string(), named });
        self.seen.insert(at, self.items.len() - 1);
        Ok(self.items.len() - 1)
    }

    /// The file a model beside `beside` names as `path`: its index, or
    /// none (left as written, or found nowhere: said).
    fn named(&mut self, path: &str, kind: Kind, beside: &Path, depth: usize) -> Result<Option<usize>, String> {
        let base = |n: &str| n.rsplit(['\\', '/']).next().unwrap_or(n).to_string();
        let found = self.game.as_ref().and_then(|g| g.find_resource(path, kind));
        let (at, file, name) = match found {
            Some((_, _, Source::Storage(..))) => {
                if !self.left.iter().any(|p| p == path) {
                    self.left.push(path.to_string());
                }
                return Ok(None);
            }
            Some((name, _, Source::File(p))) => (p.clone(), p, base(&name)),
            // Out of an archive (a map, the game's): written out.
            Some((name, data, Source::Archive(a))) => {
                let at = a.join(name.to_ascii_lowercase());
                if let Some(i) = self.seen.get(&at) {
                    return Ok(Some(*i));
                }
                self.written += 1;
                let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("blp");
                let to = self.out.join(format!("{}.{}", self.written, ext.to_ascii_lowercase()));
                std::fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
                (at, to, base(&name))
            }
            // Not in the layers: beside the model, as written or by its name.
            None => {
                let rel = path.replace('\\', "/");
                let name = base(&rel);
                match [beside.join(&rel), beside.join(&name)].into_iter().find(|p| p.is_file()) {
                    Some(p) => (p.clone(), p, name),
                    None => {
                        if !self.missing.iter().any(|p| p == path) {
                            self.missing.push(path.to_string());
                        }
                        return Ok(None);
                    }
                }
            }
        };
        if let Some(i) = self.seen.get(&at) {
            return Ok(Some(*i));
        }
        let beside = file.parent().map(Path::to_path_buf).unwrap_or_default();
        self.visit(at, &file, &name, &beside, depth + 1).map(Some)
    }
}

/// `file` (a model or a texture) and what it needs, in the order to
/// upload them (what's named before what names it): `{items: [{file,
/// name, named: {path: index}}], left: [paths left as written],
/// missing: [paths found nowhere]}`; files out of an archive written to
/// `out`. `game`: the game's folder for a file in no project.
pub fn plan(file: &Path, out: &Path, game: Option<&Path>) -> Result<Value, String> {
    let game = lookup(file, game).map(|l| l.open().0);
    let mut g = Gathered { game, out, items: Vec::new(), seen: HashMap::new(), left: Vec::new(), missing: Vec::new(), written: 0 };
    let beside = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    g.visit(file.to_path_buf(), file, &name, &beside, 0)?;
    Ok(json!({
        "items": g.items.iter().map(|i| json!({"file": i.file, "name": i.name, "named": i.named.iter().map(|(p, n)| (p.clone(), json!(n))).collect::<serde_json::Map<_, _>>()})).collect::<Vec<_>>(),
        "left": g.left,
        "missing": g.missing,
    }))
}

#[cfg(test)]
#[path = "asset_upload.test.rs"]
mod tests;
