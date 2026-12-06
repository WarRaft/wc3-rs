//! Models (`.mdx`) for the editor: a model's bytes shown as its text form
//! (MDL, `mdx_rs::mdl`, written so it reads back into the same bytes) and
//! that text saved as its bytes again; a `.mdl` is text by itself. Both
//! are the language `mdl` (`analysis`: what stops the text being a model,
//! at its line; the highlighting, `mdx_rs::mdl::semantic_tokens`).

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` a binary model (`.mdx`, any case)?
pub fn is_model_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdx"))
}

/// The bytes of a model to its MDL (`TO_TEXT`), or MDL to the model's
/// bytes (`TO_BYTES`). The error is a message to show.
pub fn convert(op: u8, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let file = Path::new(name).file_name().map_or(name.into(), |n| n.to_string_lossy());
    match op {
        TO_TEXT => {
            let model = mdx_rs::parse_file(data).map_err(|e| format!("Can't read {file}: {e}"))?;
            // Where its text stops being written, in the file's own bytes:
            // a viewer marks what was read before it.
            mdx_rs::mdl::to_mdl(&model).map(String::into_bytes).map_err(|e| match mdx_rs::mdl::stops_at(&model, data) {
                Some(at) => format!("Can't show {file}: {e} (at byte 0x{at:X})"),
                None => format!("Can't show {file}: {e}"),
            })
        }
        TO_BYTES => mdx_rs::mdl::to_mdx(data).map_err(|e| format!("Can't save {file}: {e}")),
        _ => Err(format!("unknown op {op}")),
    }
}

#[cfg(test)]
#[path = "models.test.rs"]
mod tests;
