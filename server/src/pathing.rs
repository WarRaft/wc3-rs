//! The pathing kept on disk as its text (`war3map.wpm.bni`,
//! `wpm_rs::text`): what's painted over what's made of the terrain and the
//! doodads. Read and written by `text_form`; here its errors, for a build
//! and, while it's edited, for `analysis` ([`diagnostics`]).

use std::path::Path;

use wpm_rs::text::Paint;

/// Is `path` a pathing's text form?
fn is_paint_file(path: &Path) -> bool {
    crate::text_form::binary_of(&path.to_string_lossy()).is_some() && crate::text_form::extension(path) == "wpm"
}

/// What the text of the file `name` says is painted; its first error, at
/// its line.
pub fn read(name: &str, text: &str) -> Result<Paint, String> {
    let parsed = wpm_rs::text::from_text(text);
    parsed.paint.ok_or_else(|| format!("{name}:{}: {}", parsed.errors[0].line, parsed.errors[0].message))
}

/// Is `paint` of a pathing of `made`'s size? Painted by the cells' places,
/// it would lie elsewhere on another.
pub fn fits(paint: &Paint, made: &wpm_rs::Pathing) -> Result<(), String> {
    match (paint.width, paint.height) == (made.width, made.height) {
        true => Ok(()),
        false => Err(format!("painted on {} by {} cells, and the terrain has {} by {} (the World Editor resizes a map with what's painted)", paint.width, paint.height, made.width, made.height)),
    }
}

/// What would stop the text at `path` from being the map's pathing, past
/// its BNI errors: its own, a size that isn't the terrain's beside it.
/// Nothing for other BNI.
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document) -> Vec<parser_rs::ParseError> {
    let Some(path) = path.filter(|p| is_paint_file(p)) else { return Vec::new() };
    let parsed = wpm_rs::text::from_bni(doc);
    let mut errors = parsed.errors;
    errors.drain(..doc.errors.len());
    if let Some(paint) = parsed.paint
        && let Some(t) = crate::text_form::beside(path, "war3map.w3e").and_then(|b| w3e_rs::parse(&b).ok())
    {
        let cells = |points: u32| points.saturating_sub(1) * wpm_rs::PER_TERRAIN_CELL;
        let made = wpm_rs::Pathing { version: wpm_rs::VERSION, width: cells(t.width), height: cells(t.height), cells: Vec::new() };
        if let Err(message) = fits(&paint, &made) {
            let at = doc.sections[0].name.span;
            errors.push(parser_rs::ParseError { message, line: at.start_line, col: at.start_col, end_col: at.end_col.max(at.start_col + 1) });
        }
    }
    errors
}

#[cfg(test)]
#[path = "pathing.test.rs"]
mod tests;
