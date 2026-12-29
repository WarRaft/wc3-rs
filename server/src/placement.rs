//! What a map places, for the editor: `war3map.doo` (doodads and
//! destructables) and `war3mapUnits.doo` (units, buildings, items, start
//! locations), shown as their BNI text forms (`doo-rs`, a section per
//! thing placed) and saved back to the file's bytes.
//!
//! Since 1.32 every thing placed has a skin: which game the map is for is
//! in the `war3map.w3i` beside the file ([`layout`]). Without one, a file
//! opens in whichever layout it reads in, and text saves in the layout its
//! `skin=` lines say.

use std::path::Path;

use doo_rs::Layout;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` a placement file (`.doo`), by its extension (its text
/// form on disk too)?
pub fn is_placement_file(path: &Path) -> bool {
    crate::text_form::extension(path) == "doo"
}

/// The layout the map's `war3map.w3i` beside `path` says (on disk, or in
/// the same map); `None` without one.
pub fn layout(path: &Path) -> Option<Layout> {
    crate::mapinfo::beside(path).as_deref().and_then(Layout::from_w3i)
}

/// The layout for text without a `war3map.w3i`: the one its `skin=`
/// lines say.
fn text_layout(text: &str) -> Layout {
    if parser_rs::lines::lines(text).any(|l| l.trim_start().starts_with("skin=")) { Layout::Skins } else { Layout::Classic }
}

/// Converts for the editor: the bytes of the file `name` to its text form
/// (`TO_TEXT`), or a text form to its bytes (`TO_BYTES`). The error is a
/// message to show.
pub fn convert(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    convert_as(op, name, data, layout(Path::new(name)))
}

/// [`convert`] in `layout`; without one, the one the file reads in or the
/// text's `skin=` lines say.
pub fn convert_as(op: u8, name: &str, data: &[u8], layout: Option<Layout>) -> Result<Vec<u8>, String> {
    let file = Path::new(name).file_name().map_or(name.into(), |n| n.to_string_lossy());
    // (Doodads or units, by the binary's name.)
    let name = crate::text_form::binary_of(name).unwrap_or(name);
    match op {
        TO_TEXT => {
            let layout = match layout {
                Some(l) => l,
                None => match doo_rs::FileKind::of(name) {
                    doo_rs::FileKind::Doodads => doo_rs::parse_doodads_any(data).map(|f| f.layout).unwrap_or_default(),
                    doo_rs::FileKind::Units => doo_rs::parse_units_any(data).map(|f| f.layout).unwrap_or_default(),
                },
            };
            doo_rs::text::to_text(name, data, layout)
                .map(String::into_bytes)
                .map_err(|e| format!("Can't read {file}: {e} (the layout for {})", layout.describe()))
        }
        TO_BYTES => {
            let text = std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8".to_string())?;
            let layout = layout.unwrap_or_else(|| text_layout(text));
            doo_rs::text::from_text(name, text, layout).map_err(|errors| {
                let e = &errors[0];
                format!("Can't save {file}: line {}: {}", e.line, e.message)
            })
        }
        _ => Err(format!("unknown op {op}")),
    }
}

/// What would stop the text form at `path` from saving, past its BNI
/// errors. Nothing for other BNI.
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document, text: &str) -> Vec<parser_rs::ParseError> {
    let Some(path) = path.filter(|p| is_placement_file(p)) else { return Vec::new() };
    if !doo_rs::text::is_placement_text(doc) {
        return Vec::new();
    }
    let layout = layout(path).unwrap_or_else(|| text_layout(text));
    let bni = &doc.errors;
    let name = path.to_string_lossy();
    doo_rs::text::errors(crate::text_form::binary_of(&name).unwrap_or(&name), text, layout).into_iter().filter(|e| !bni.contains(e)).collect()
}

#[cfg(test)]
#[path = "placement.test.rs"]
mod tests;
