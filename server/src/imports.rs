//! Import lists (`war3map.imp`) for the editor: the paths of the files
//! World Editor's import manager put in the map, one a line, only to look
//! at. Neither the game nor anything of ours reads the list: the map's
//! files are what's in it.

use std::path::Path;

use crate::objects::TO_TEXT;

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

#[cfg(test)]
#[path = "imports.test.rs"]
mod tests;
