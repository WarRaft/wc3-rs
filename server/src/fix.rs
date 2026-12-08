//! Fix (the editor's Fix button, `QueryKind::Fix`): every fix of
//! [`jass_rs::fix`] that the project's `[fix]` leaves on, made in a file
//! and in the code it goes with. A strict file (a map's `war3map.j`) is
//! one whole program, so only it is fixed; any other JASS file, with every
//! JASS file it sees that's the project's own (not the game's, not
//! strict, not inside an archive). A fix whose lint rule is on for a file
//! (`implicit-keyword` for `redundant-call` ...) isn't made there: it would
//! write what's reported.

use parser_rs::SymbolKind;
use serde_json::json;

use crate::analysis;
use crate::document::{Document, Language, Position, Range};
use crate::index::{Answer, Location};
use crate::project::{self, Project};
use crate::workspace::Workspace;

/// The edits of Fix on file `id`: a location per file changed, its `range`
/// the lines changed and its `name` their new text; the answer's text,
/// JSON: `{files, counts: {fix: places}}`.
pub fn fix(ws: &Workspace, id: &str) -> Answer {
    let Some((me, _)) = ws.file(id) else { return Answer::default() };
    if me.language != Language::Jass {
        return Answer::default();
    }
    let mut ids = vec![id.to_string()];
    if !ws.is_strict(id) {
        for (fid, doc, _) in ws.scope(id) {
            let own = doc.language == Language::Jass && !ws.is_game(fid) && !ws.is_strict(fid);
            let in_archive = doc.path.as_deref().is_some_and(|p| crate::map::split(p).is_some());
            if own && !in_archive && !ids.iter().any(|i| i == fid) {
                ids.push(fid.to_string());
            }
        }
    }
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let mut locations = Vec::new();
    for fid in &ids {
        let Some((doc, _)) = ws.file(fid) else { continue };
        let fixed = fixed(doc, ws.settings(fid));
        if fixed.text == doc.text {
            continue;
        }
        for (name, n) in fixed.counts {
            match counts.iter_mut().find(|(c, _)| *c == name) {
                Some(c) => c.1 += n,
                None => counts.push((name, n)),
            }
        }
        let (range, text) = changed(&doc.text, &fixed.text);
        locations.push(Location { block: None, id: fid.clone(), range, name: text, kind: SymbolKind::Local, container: String::new() });
    }
    let counts: serde_json::Map<String, serde_json::Value> = counts.into_iter().map(|(n, c)| (n.to_string(), json!(c))).collect();
    let text = json!({ "files": locations.len(), "counts": counts }).to_string();
    Answer { locations, text }
}

/// `doc` with the fixes on for it made. Text that isn't JASS as it's
/// written (cJass's, textmacros' and `//! novjass` blocks' lines) is left
/// as it is.
pub fn fixed(doc: &Document, project: Option<&Project>) -> jass_rs::fix::Fixed {
    let unchanged = jass_rs::fix::Fixed { text: doc.text.clone(), counts: Vec::new() };
    let (settings, _) = Project::file_settings(project, &doc.text, doc.language);
    if !settings.jass || settings.cjass_on() || ["//! textmacro", "//! novjass", "//! inject"].iter().any(|d| doc.text.contains(d)) {
        return unchanged;
    }
    let dialect = analysis::jass_dialect(doc, project);
    let rule_on = |rule: &'static str| !project::apply_lint(vec![parser_rs::Diagnostic::warning(rule, "", 1)], project, &settings.lint).is_empty();
    jass_rs::fix::fix(&doc.text, dialect, |kind| {
        !project.is_some_and(|p| p.fixes_off.contains(kind.name)) && kind.rule.is_none_or(|r| !rule_on(r))
    })
}

/// The lines `new` changes of `old`: their range (from a line's start to
/// another's) and their new text.
fn changed(old: &str, new: &str) -> (Range, String) {
    let a: Vec<&str> = parser_rs::lines::split_inclusive(old).collect();
    let b: Vec<&str> = parser_rs::lines::split_inclusive(new).collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let range = Range::new(Position::new(head as u32, 0), Position::new((a.len() - tail) as u32, 0));
    (range, b[head..b.len() - tail].concat())
}

#[cfg(test)]
#[path = "fix.test.rs"]
mod tests;
