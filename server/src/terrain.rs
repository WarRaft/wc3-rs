//! Terrain files (`war3map.w3e`) for the editor, which shows their header
//! as text (`w3e-rs`'s text form: tilesets, size, position), the points
//! left out. Saving puts the header back onto the file as it is now, on
//! disk or inside the map, its points kept, and fails with the reason when
//! the points don't allow the change. While the text is edited, it's a BNI
//! document like any other, and `analysis` reports what would stop it
//! from saving ([`diagnostics`]).

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` a terrain file, by its extension (its text
/// form on disk too)?
pub fn is_terrain_file(path: &Path) -> bool {
    crate::text_form::extension(path) == "w3e"
}

/// Converts for the editor: the bytes of the terrain file `name` to its
/// text form (`TO_TEXT`), or a text form to the bytes of that file with
/// the new header (`TO_BYTES`). The error is a message to show.
pub fn convert(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let path = Path::new(name);
    let file = path.file_name().map_or(name.into(), |n| n.to_string_lossy());
    match op {
        TO_TEXT => {
            let terrain = w3e_rs::parse(data).map_err(|e| format!("Can't read {file}: {e}"))?;
            Ok(w3e_rs::text::to_text(&terrain).into_bytes())
        }
        TO_BYTES => {
            let text = std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8".to_string())?;
            let parsed = w3e_rs::text::from_text(text);
            let Some(header) = parsed.header else {
                let e = &parsed.errors[0];
                return Err(format!("Can't save {file}: line {}: {}", e.line, e.message));
            };
            // The points: the file's as it is now.
            let bytes = if path.is_file() { std::fs::read(path).ok() } else { crate::map::bytes(path) };
            let bytes = bytes.ok_or_else(|| format!("Can't save {file}: can't read its points from the file"))?;
            let mut terrain =
                w3e_rs::parse(&bytes).map_err(|e| format!("Can't save {file}: can't read its points: {e}"))?;
            header.apply(&mut terrain).map_err(|e| format!("Can't save {file}: {e}"))?;
            terrain.to_bytes().map_err(|e| format!("Can't save {file}: {e}"))
        }
        _ => Err(format!("unknown op {op}")),
    }
}

/// The terrain file of the text `data` (the file `name`, kept on disk as
/// its text) and the `points` beside it (`w3e_rs::points`).
pub fn join(name: &str, data: &[u8], points: &[u8]) -> Result<Vec<u8>, String> {
    let file = Path::new(name).file_name().map_or(name.into(), |n| n.to_string_lossy());
    let text = std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8".to_string())?;
    let doc = bni_rs::parse_text(text);
    let points = w3e_rs::points::parse(points).map_err(|e| format!("{}: {e}", crate::text_form::points_of(name).unwrap_or_default()))?;
    let terrain = joined(&doc, points).map_err(|e| format!("Can't save {file}: line {}: {}", e.line, e.message))?;
    terrain.to_bytes().map_err(|e| format!("Can't save {file}: {e}"))
}

/// The text `doc` with its `points`; else its first error, at its line.
fn joined(doc: &bni_rs::Document, points: w3e_rs::Terrain) -> Result<w3e_rs::Terrain, parser_rs::ParseError> {
    let mut parsed = w3e_rs::text::from_bni(doc);
    let Some(header) = parsed.header else { return Err(parsed.errors.swap_remove(0)) };
    w3e_rs::points::join(&header, points).map_err(|e| {
        let section = &doc.sections[0];
        let item = section.items.iter().find(|i| i.key.as_ref().is_some_and(|k| k.text.trim() == e.key));
        let span = item.and_then(|i| i.key.as_ref()).map_or(section.name.span, |k| k.span);
        parser_rs::ParseError { message: e.message, line: span.start_line, col: span.start_col, end_col: span.end_col.max(span.start_col + 1) }
    })
}

/// What would stop the text form of the terrain file at `path` from
/// saving, past its BNI errors (which the caller has); what only the
/// points can say, saving says. Nothing for other BNI.
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document) -> Vec<parser_rs::ParseError> {
    if !path.is_some_and(is_terrain_file) || !w3e_rs::text::is_terrain_text(doc) {
        return Vec::new();
    }
    let mut errors = w3e_rs::text::from_bni(doc).errors;
    errors.drain(..doc.errors.len());
    // Kept on disk as its text: what its points beside it don't allow.
    let half = path.and_then(|p| crate::text_form::binary_of(&p.to_string_lossy()).and_then(crate::text_form::points_of));
    if let Some(half) = half.filter(|_| errors.is_empty() && doc.errors.is_empty()) {
        let read = std::fs::read(&half).map_err(|e| e.to_string()).and_then(|b| w3e_rs::points::parse(&b).map_err(|e| e.to_string()));
        errors.extend(match read {
            Ok(points) => joined(doc, points).err(),
            Err(e) => {
                let at = doc.sections[0].name.span;
                Some(parser_rs::ParseError { message: format!("its points can't be read, {half}: {e}"), line: at.start_line, col: at.start_col, end_col: at.end_col.max(at.start_col + 1) })
            }
        });
    }
    errors
}

#[cfg(test)]
#[path = "terrain.test.rs"]
pub(crate) mod tests;
