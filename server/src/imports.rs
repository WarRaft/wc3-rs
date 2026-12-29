//! Import lists (`war3map.imp`) for the editor: the paths of the files
//! World Editor's import manager put in the map, one a line, only to look
//! at. Neither the game nor anything of ours reads the list: the map's
//! files are what's in it.

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` an import list, by its extension?
pub fn is_import_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("imp"))
}

/// The bytes of the import list `name` as its files' paths in the map
/// (`TO_TEXT`), a line each; it isn't written back. The error is a
/// message to show.
pub fn convert(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let file = Path::new(name).file_name().map_or(name.into(), |n| n.to_string_lossy());
    if op != TO_TEXT {
        return Err(format!("{file} isn't edited: nothing reads it."));
    }
    let list = imp_rs::parse(data).map_err(|e| format!("Can't read {file}: {e}"))?;
    Ok(list.files.iter().map(|f| f.path_in_map() + "\n").collect::<String>().into_bytes())
}

/// The list's text form (`imp-rs`), which keeps all of it, and back:
/// `war3map.imp.bni`, the list kept on disk for version control.
pub fn text_form(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let file = Path::new(name).file_name().map_or(name.into(), |n| n.to_string_lossy());
    match op {
        TO_TEXT => imp_rs::parse(data).map(|l| imp_rs::text::to_text(&l).into_bytes()).map_err(|e| format!("Can't read {file}: {e}")),
        TO_BYTES => {
            let parsed = imp_rs::text::from_text(std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8")?);
            let Some(list) = parsed.list else {
                let e = &parsed.errors[0];
                return Err(format!("Can't save {file}: line {}: {}", e.line, e.message));
            };
            list.to_bytes().map_err(|e| format!("Can't save {file}: {e}"))
        }
        _ => Err(format!("unknown op {op}")),
    }
}

/// What would stop the text form at `path` from being read, past its BNI
/// errors (which the caller has).
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document) -> Vec<parser_rs::ParseError> {
    if !path.is_some_and(|p| !is_import_file(p) && crate::text_form::extension(p) == "imp") {
        return Vec::new();
    }
    imp_rs::text::from_bni(doc).errors.into_iter().filter(|e| !doc.errors.contains(e)).collect()
}

#[cfg(test)]
#[path = "imports.test.rs"]
mod tests;
