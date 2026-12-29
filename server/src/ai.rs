//! The AI editor's files (`.wai`, a map's `war3map.wai`) for the editor,
//! which shows them as text: their BNI text form (`wai-rs`: a `[wai]`
//! section, then a section per condition, priority, target, group and test
//! player, a condition's test written as a trigger's line), and back to
//! the file's bytes when that's saved. Reading the bytes needs the
//! functions' parameter counts (`names::Names::ai_functions`: the trigger
//! editor's and the AI editor's data, through the project's layers).

use std::path::Path;

use crate::objects::{TO_BYTES, TO_TEXT};

/// Is `path` an AI editor's file, by its extension (its text
/// form on disk too)?
pub fn is_ai_file(path: &Path) -> bool {
    crate::text_form::extension(path) == "wai"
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

/// What the AI editor asks of a condition's test (`ObjectNames`' sibling
/// query `AiCondition`, its op): its view as the trigger editor's phrase,
/// a parameter's choices, an edit, the condition functions to pick from.
pub mod op {
    pub const VIEW: u32 = 0;
    pub const CHOICES: u32 = 1;
    pub const EDIT: u32 = 2;
    pub const CATALOG: u32 = 3;
    /// The AI's script (`.ai`), of the whole text form (the query's lines
    /// after the first, which is the date World Editor writes in it):
    /// `{"script": "..."}` or `{"error": "..."}`.
    pub const SCRIPT: u32 = 4;
    /// The whole text written anew, with what the old one had of its
    /// author's (comments, order) kept.
    pub const KEEP: u32 = 5;
}

/// A test as a trigger of one condition, for the trigger editor's
/// machinery; its condition's line (from 1).
fn as_trigger(test: &str) -> (String, usize) {
    (format!("[trigger]\nname=\"AI\"\ncondition={test}\n"), 3)
}

/// A condition's test (`query`'s first line, as a trigger's line writes
/// it) through the trigger editor's machinery, with the AI editor's
/// functions (`Names::ai_ui`): `op::VIEW` its node and problems
/// (`triggers::condition_view`); `op::CHOICES` a parameter's (the second
/// line its path; `triggers::choices`); `op::EDIT` an edit (the second line
/// the trigger editor's op, the rest its argument: `triggers::edit`),
/// answered `{"test": "..."}` the test it makes, or `{"error": "..."}`;
/// `op::CATALOG` the condition functions (`triggers::catalog`); `op::KEEP`
/// the text before the `\0` with what the one after it changes
/// (`{"text": "..."}`; `text_form::updated_ai`).
pub fn condition(op: u32, query: &str, names: &crate::names::Names) -> String {
    let js = crate::objects::json_string;
    if op == op::KEEP {
        let (old, new) = query.split_once('\0').unwrap_or(("", query));
        return format!("{{\"text\":{}}}", js(&crate::text_form::updated_ai(old, new)));
    }
    if op == op::SCRIPT {
        let (date, text) = query.split_once('\n').unwrap_or(("", query));
        let parsed = wai_rs::text::from_text(text);
        return match parsed.ai {
            Some(ai) => format!("{{\"script\":{}}}", js(&wai_rs::script::script(&ai, &names.ai_words, date.trim()))),
            None => {
                let e = &parsed.errors[0];
                format!("{{\"error\":{}}}", js(&format!("line {}: {}", e.line, e.message)))
            }
        };
    }
    let (test, rest) = query.split_once('\n').unwrap_or((query, ""));
    let (text, line) = as_trigger(test.trim());
    let ui = &names.ai_ui;
    match op {
        op::VIEW => crate::triggers::condition_view(&text, ui, &names.ai_functions),
        op::CHOICES => crate::triggers::choices(&text, line, rest.trim(), ui, &[]),
        op::CATALOG => crate::triggers::catalog(1, ui),
        _ => {
            let (code, arg) = rest.split_once('\n').unwrap_or((rest, ""));
            let answer = crate::triggers::edit(&text, code.trim().parse().unwrap_or(u32::MAX), line, arg, ui);
            // The edit is of whole lines: applied, the condition's line again.
            match edited(&text, &answer) {
                Some(new) => match parser_rs::lines::lines(&new).find_map(|l| l.strip_prefix("condition=")) {
                    Some(t) => format!("{{\"test\":{}}}", js(t.trim())),
                    None => format!("{{\"error\":{}}}", js("the edit left no condition")),
                },
                None => answer,
            }
        }
    }
}

/// `text` with the edits of `answer` (`{"edits": [[startLine, startChar,
/// endLine, endChar, "text"]]}`, whole lines) applied; `None` for an
/// answer without them (an error).
fn edited(text: &str, answer: &str) -> Option<String> {
    let at = answer.find("\"edits\":[")? + "\"edits\":[".len();
    let rest = &answer[at..];
    if rest.starts_with(']') {
        return Some(text.to_string());
    }
    // `[a,b,c,d,"..."]`: the numbers, then the JSON string.
    let inner = rest.strip_prefix('[')?;
    let mut parts = inner.splitn(5, ',');
    let nums: Vec<usize> = (0..4).map(|_| parts.next().and_then(|n| n.trim().parse().ok())).collect::<Option<_>>()?;
    let replacement = json_string_at(parts.next()?)?;
    let lines: Vec<&str> = parser_rs::lines::split_inclusive(text).collect();
    let mut out: String = lines[..nums[0].min(lines.len())].concat();
    out += &replacement;
    out += &lines[nums[2].min(lines.len())..].concat();
    Some(out)
}

/// The JSON string at the start of `s`, its escapes undone.
fn json_string_at(s: &str) -> Option<String> {
    let mut chars = s.strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
#[path = "ai.test.rs"]
pub(crate) mod tests;
