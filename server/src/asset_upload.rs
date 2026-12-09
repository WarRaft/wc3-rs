//! What publishing an asset (the extension's "Publish to WarRaft" on a
//! model or a texture; website-rs README "Asset store") sends: the file,
//! and of a model every file it names that isn't the game's (a texture,
//! a particle emitter's model, theirs in turn), each found as the game
//! finds it through the project's layers (`Lookup::for_file`), else
//! beside the model. The game's files are left as the model writes them
//! (the store knows them as the game's); the rest are written to a
//! folder and uploaded first, and the model names them by what the site
//! gives back (`X-Asset-Files`).

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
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

/// The project's lookup for `path` (none outside a project: beside it only).
fn lookup(path: &Path) -> Option<crate::game::Lookup> {
    let manifest = path.ancestors().skip(1).map(|d| d.join(crate::project::MANIFEST)).find(|m| m.is_file())?;
    let src = std::fs::read_to_string(&manifest).ok()?;
    let (project, _) = crate::project::load(manifest.parent()?, &src);
    Some(crate::game::Lookup::for_file(&project, path))
}

/// `file` (a model or a texture) and what it needs, in the order to
/// upload them (what's named before what names it): `{items: [{file,
/// name, named: {path: index}}], game: [paths left the game's], missing:
/// [paths found nowhere]}`; files out of an archive written to `out`.
pub fn plan(file: &Path, out: &Path) -> Result<Value, String> {
    let lookup = lookup(file);
    let game_folders: Vec<PathBuf> = lookup.as_ref().map(|l| l.game.clone()).unwrap_or_default();
    let game = lookup.map(|l| l.open().0);
    let mut items: Vec<Item> = Vec::new();
    let (mut left, mut missing) = (Vec::<String>::new(), Vec::<String>::new());
    // Each file once (by where it is): its index.
    let mut seen: Vec<(PathBuf, usize)> = Vec::new();
    let mut written = 0usize;
    fn visit(
        file: &Path, name: &str, beside: &Path, game: Option<&crate::game::Game>, game_folders: &[PathBuf], out: &Path, items: &mut Vec<Item>, seen: &mut Vec<(PathBuf, usize)>, left: &mut Vec<String>, missing: &mut Vec<String>, written: &mut usize, depth: usize,
    ) -> Result<usize, String> {
        if let Some((_, i)) = seen.iter().find(|(p, _)| p == file) {
            return Ok(*i);
        }
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut named = Vec::new();
        if matches!(ext.as_str(), "mdx" | "mdl") {
            if depth > 8 {
                return Err(format!("{}: models naming models too deep", file.display()));
            }
            let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
            let model = if ext == "mdl" { mdx_rs::mdl::parse(&bytes).map_err(|e| format!("{}: {e}", file.display()))? } else { mdx_rs::parse(&bytes).map_err(|e| format!("{}: {e}", file.display()))? };
            for (what, path) in mdx_rs::parts::files(&model) {
                let kind = match what {
                    mdx_rs::parts::Named::Texture(_) => Kind::Texture,
                    mdx_rs::parts::Named::EmitterModel(_) => Kind::Model,
                };
                let path = path.replace('/', "\\");
                // Through the layers: the game's left, a root's taken.
                let found = game.and_then(|g| g.find_resource(&path, kind));
                let base = |n: &str| n.rsplit(['\\', '/']).next().unwrap_or(n).to_string();
                let at: Option<(PathBuf, String)> = match &found {
                    Some((_, _, src)) if from_game(src, game_folders) => {
                        if !left.contains(&path) {
                            left.push(path.clone());
                        }
                        continue;
                    }
                    Some((name, data, storm_rs::archive::layers::Source::Archive(_) | storm_rs::archive::layers::Source::Storage(..))) => {
                        // Out of an archive (a map root): written out.
                        *written += 1;
                        let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("blp");
                        let to = out.join(format!("{written}.{}", ext.to_ascii_lowercase()));
                        std::fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
                        Some((to, base(name)))
                    }
                    Some((name, _, storm_rs::archive::layers::Source::File(p))) => Some((p.clone(), base(name))),
                    // Not in the layers: beside the model, as written or by its name.
                    None => {
                        let rel = path.replace('\\', "/");
                        let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
                        [beside.join(&rel), beside.join(&name)].into_iter().find(|p| p.is_file()).map(|p| (p, name))
                    }
                };
                match at {
                    Some((p, n)) => {
                        let at = p.parent().map(Path::to_path_buf).unwrap_or_default();
                        let i = visit(&p, &n, &at, game, game_folders, out, items, seen, left, missing, written, depth + 1)?;
                        named.push((path, i));
                    }
                    None => {
                        if !missing.contains(&path) {
                            missing.push(path);
                        }
                    }
                }
            }
        }
        items.push(Item { file: file.to_path_buf(), name: name.to_string(), named });
        seen.push((file.to_path_buf(), items.len() - 1));
        Ok(items.len() - 1)
    }
    let beside = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    visit(file, &name, &beside, game.as_ref(), &game_folders, out, &mut items, &mut seen, &mut left, &mut missing, &mut written, 0)?;
    Ok(json!({
        "items": items.iter().map(|i| json!({"file": i.file, "name": i.name, "named": i.named.iter().map(|(p, n)| (p.clone(), json!(n))).collect::<serde_json::Map<_, _>>()})).collect::<Vec<_>>(),
        "game": left,
        "missing": missing,
    }))
}

/// Whether `src` is in one of the game's folders (its archives, its files).
fn from_game(src: &storm_rs::archive::layers::Source, folders: &[PathBuf]) -> bool {
    use storm_rs::archive::layers::Source;
    let p = match src {
        Source::Archive(p) | Source::File(p) | Source::Storage(p, _) => p,
    };
    folders.iter().any(|f| p.starts_with(f))
}
