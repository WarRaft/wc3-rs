//! The AI editor's files (`.wai`, a map's `war3map.wai`) for the editor,
//! which shows them as text: their BNI text form (`wai-rs`: a `[wai]`
//! section, then a section per condition, priority, target, group and test
//! player, a condition's test written as a trigger's line), and back to
//! the file's bytes when that's saved. Reading the bytes needs the
//! functions' parameter counts (`names::Names::ai_functions`: the trigger
//! editor's and the AI editor's data, through the project's layers).

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` an AI editor's file, by its extension?
pub fn is_ai_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wai"))
}

/// Converts for the editor: the bytes of `name` to its text form
/// (`TO_TEXT`, `functions` saying how many parameters each function
/// takes), or a text form to its bytes (`TO_BYTES`). The error is a
/// message to show.
pub fn convert(op: u8, name: &str, data: &[u8], functions: &wtg_rs::TriggerData) -> Result<Vec<u8>, String> {
    let path = Path::new(name);
    let file = path.file_name().map_or(name.into(), |n| n.to_string_lossy());
    match op {
        TO_TEXT => {
            let ai = wai_rs::parse(data, functions).map_err(|e| format!("Can't read {file}: {e} (the game's UI\\TriggerData.txt and UI\\AIEditorData.txt say how many parameters each function takes)"))?;
            wai_rs::text::to_text(&ai).map(String::into_bytes).map_err(|e| format!("Can't show {file}: {e}"))
        }
        TO_BYTES => {
            let text = std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8".to_string())?;
            let parsed = wai_rs::text::from_text(text);
            let Some(ai) = parsed.ai else {
                let e = &parsed.errors[0];
                return Err(format!("Can't save {file}: line {}: {}", e.line, e.message));
            };
            ai.to_bytes().map_err(|e| format!("Can't save {file}: {e}"))
        }
        _ => Err(format!("unknown op {op}")),
    }
}

/// What would stop the text form of the AI file at `path` from saving,
/// past its BNI errors (`doc`'s, which the caller has). Nothing for other
/// BNI.
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document, text: &str) -> Vec<parser_rs::ParseError> {
    if !path.is_some_and(is_ai_file) || !wai_rs::text::is_ai_text(doc) {
        return Vec::new();
    }
    let bni = &doc.errors;
    wai_rs::text::from_text(text).errors.into_iter().filter(|e| !bni.contains(e)).collect()
}

#[cfg(test)]
#[path = "ai.test.rs"]
mod tests;
