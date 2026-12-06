//! A map's AngelScript (`war3map.as`, else `Scripts\war3map.as`) built by
//! AngelScript's own compiler (as-cpp), as UjAPI builds it: its
//! `#include "AS\\x.as"`s the map's files (its roots, then the game),
//! JASS's natives and globals in `Jass::` (`[as] natives=`, `Scripts\common.j`
//! when none). What the compiler says, each file's.

use std::collections::HashMap;
use std::path::Path;

use parser_rs::Level;

use crate::analysis::Diagnostic;
use crate::document::LineIndex;

/// The rule the compiler's problems go by.
pub const RULE: &str = "as-compiler";

/// The map's scripts: where AngelScript (UjAPI) looks for them, in order.
pub const SCRIPTS: [&str; 2] = ["war3map.as", "Scripts\\war3map.as"];

/// Engines with natives registered, by the natives' texts (registering
/// common.j's and UjAPI's 3900 is most of a check).
#[derive(Default)]
pub struct Engines(std::sync::Mutex<HashMap<u64, as_cpp::Engine>>);

/// A file of the map read: its section's name (its path when it's a file
/// on disk, else its name in the map) and its bytes.
pub type Read<'a> = dyn Fn(&str) -> Option<(String, Vec<u8>)> + 'a;

/// `#include "AS\\x.as"`'s name in the map (`AS\x.as`).
pub fn include_name(include: &str) -> String {
    include.replace("\\\\", "\\").replace('/', "\\")
}

/// The map's script built (none: the map has no `war3map.as`): what the
/// compiler said; `natives` the JASS files of `[as] natives=`.
pub fn compile(engines: &Engines, natives: &[String], read: &Read) -> Option<Vec<as_cpp::Message>> {
    let (name, text) = SCRIPTS.iter().find_map(|n| read(n))?;
    let default = ["Scripts\\common.j".to_string()];
    let names = if natives.is_empty() { &default[..] } else { natives };
    let jass: Vec<(String, String)> = names.iter().filter_map(|n| read(n).map(|(s, b)| (s, crate::document::decode(b)))).collect();
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        jass.hash(&mut h);
        h.finish()
    };
    let mut said = Vec::new();
    let mut engines = engines.0.lock().unwrap_or_else(|e| e.into_inner());
    if !engines.contains_key(&key) {
        // One set of natives kept (another's engine let go).
        engines.clear();
        let mut e = as_cpp::Engine::new();
        let files: Vec<(&str, &str)> = jass.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        let (_, problems) = as_cpp::wc3::register(&mut e, &files);
        said.extend(problems.into_iter().map(|p| as_cpp::Message { section: name.clone(), row: 0, col: 0, kind: as_cpp::Kind::Warning, text: format!("registering the natives: {p}") }));
        engines.insert(key, e);
    }
    let engine = engines.get_mut(&key).expect("made");
    let mut include = |inc: &str, _from: &str| read(&include_name(inc));
    let (_, messages) = engine.build("war3map", &[(&name, &text)], &[], &mut include);
    said.extend(messages);
    Some(said)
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
