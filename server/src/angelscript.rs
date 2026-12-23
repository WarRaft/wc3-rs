//! A map's AngelScript (`war3map.as`, else `Scripts\war3map.as`) built by
//! AngelScript's own compiler (as-cpp, in a worker: `as_worker`), as UjAPI
//! builds it: its `#include "AS\\x.as"`s the map's files (its roots, then
//! the game), JASS's natives and globals in `Jass::` (`[as] natives=`, the
//! game's `common.j` and `common.ai` when none). What the compiler says,
//! each file's.

use std::path::Path;

use parser_rs::Level;

use crate::analysis::Diagnostic;
use crate::document::LineIndex;

/// The rule the compiler's problems go by.
pub const RULE: &str = "as-compiler";

/// The map's scripts: where AngelScript (UjAPI) looks for them, in order.
pub const SCRIPTS: [&str; 2] = ["war3map.as", "Scripts\\war3map.as"];

/// The natives' JASS files when `[as] natives=` names none: the game's
/// (UjAPI has both in `Jass::`).
pub const NATIVES: [&str; 2] = ["Scripts\\common.j", "Scripts\\common.ai"];

/// `#include "AS\\x.as"`'s name in the map (`AS\x.as`).
pub fn include_name(include: &str) -> String {
    include.replace("\\\\", "\\").replace('/', "\\")
}

/// Where an `#include` written in the map's file `from` is looked for, in
/// order: beside `from` (as AngelScript's script builder has it: UjAPI's
/// examples include `Character.as` beside them and `..\API\General.as`),
/// then from the map's root. Names in the map, `.` and `..` gone.
pub fn include_places(include: &str, from: &str) -> Vec<String> {
    let inc = include_name(include);
    let folder = from.rfind('\\').map_or("", |i| &from[..i]);
    let mut out: Vec<String> = Vec::new();
    for joined in [if folder.is_empty() { inc.clone() } else { format!("{folder}\\{inc}") }, inc.clone()] {
        let mut parts: Vec<&str> = Vec::new();
        for p in joined.split('\\') {
            match p {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                p => parts.push(p),
            }
        }
        let name = parts.join("\\");
        if !name.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    }
    out
}

/// The compiler's messages in the file whose section is `section`, as
/// diagnostics: each error or warning at the name (or character) it's at;
/// what it adds ("Rejected due to ...") on its message's next lines; its
/// "Compiling ..." left out.
pub fn diagnostics(messages: &[as_cpp::Message], section: &str, text: &str) -> Vec<Diagnostic> {
    let lines = LineIndex::new(text);
    let mut out: Vec<Diagnostic> = Vec::new();
    let mut last_here = false;
    for m in messages {
        if m.kind == as_cpp::Kind::Information {
            if m.text.starts_with("Compiling ") {
                continue;
            }
            if last_here && let Some(d) = out.last_mut() {
                d.message.push('\n');
                d.message.push_str(&m.text);
            }
            continue;
        }
        last_here = same_section(&m.section, section);
        if !last_here {
            continue;
        }
        let row = (m.row as usize).max(1);
        let col = (m.col as usize).max(1);
        let line: Vec<char> = lines.line(text, row - 1).chars().collect();
        let word = |c: &char| c.is_alphanumeric() || *c == '_';
        let len = line.iter().skip(col - 1).take_while(|c| word(c)).count().max(1);
        let range = lines.range(text, row, col, col + len);
        let level = if m.kind == as_cpp::Kind::Error { Level::Error } else { Level::Warning };
        out.push(Diagnostic { range, level, message: m.text.clone(), rule: RULE, fix: None, related: Vec::new() });
    }
    out
}

/// Whether a message's section is the file `section` (a path: the same
/// file however it's written).
fn same_section(a: &str, b: &str) -> bool {
    a == b || crate::workspace::path_id(Path::new(a)) == crate::workspace::path_id(Path::new(b))
}

#[cfg(test)]
mod include_tests {
    use super::include_places;

    #[test]
    fn beside_the_file_then_the_root() {
        assert_eq!(include_places("Character.as", "Scripts\\Characters\\Saber.as"), ["Scripts\\Characters\\Character.as", "Character.as"]);
        assert_eq!(include_places("..\\\\API\\\\General.as", "Scripts\\Characters\\Character.as"), ["Scripts\\API\\General.as", "API\\General.as"]);
        assert_eq!(include_places("Scripts/a.as", "war3map.as"), ["Scripts\\a.as"]);
    }
}
