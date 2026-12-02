//! Replays (`.w3g`) for the editor, which shows them as text: their BNI
//! text form (`w3g-rs`: the game, its settings, players and slots, then a
//! line a record: turns with each player's actions, checksums, chat), and
//! back to a replay when that's saved. While the text is edited, it's a
//! BNI document like any other, and `analysis` reports what would stop it
//! from saving ([`diagnostics`]).

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` a replay, by its extension?
pub fn is_replay_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("w3g"))
}

/// Converts for the editor: the bytes of the replay `name` to its text
/// form (`TO_TEXT`), or a text form to a replay's bytes (`TO_BYTES`). The
/// error is a message to show.
pub fn convert(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let path = Path::new(name);
    let file = path.file_name().map_or(name.into(), |n| n.to_string_lossy());
    match op {
        TO_TEXT => {
            let replay = w3g_rs::parse(data).map_err(|e| format!("Can't read {file}: {e}"))?;
            Ok(w3g_rs::text::to_text(&replay).into_bytes())
        }
        TO_BYTES => {
            let text = std::str::from_utf8(data).map_err(|_| "the text isn't UTF-8".to_string())?;
            let parsed = w3g_rs::text::from_text(text);
            let Some(replay) = parsed.replay else {
                let e = &parsed.errors[0];
                return Err(format!("Can't save {file}: line {}: {}", e.line, e.message));
            };
            replay.to_bytes().map_err(|e| format!("Can't save {file}: {e}"))
        }
        _ => Err(format!("unknown op {op}")),
    }
}

/// What would stop the text form of the replay at `path` from saving,
/// past its BNI errors (which the caller has). Nothing for other BNI.
pub fn diagnostics(path: Option<&Path>, doc: &bni_rs::Document) -> Vec<parser_rs::ParseError> {
    if !path.is_some_and(is_replay_file) || !w3g_rs::text::is_replay_text(doc) {
        return Vec::new();
    }
    let mut errors = w3g_rs::text::from_bni(doc).errors;
    errors.retain(|e| !doc.errors.contains(e));
    errors
}

#[cfg(test)]
#[path = "replays.test.rs"]
mod tests;
