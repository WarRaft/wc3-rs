//! Fix (the editor's Fix button, `QueryKind::Fix`): every fix of
//! [`jass_rs::fix`] that the project's `[fix]` leaves on, made in a file
//! and in the code it goes with. A strict file (a map's `war3map.j`) is
//! one whole program, so only it is fixed; any other JASS file, with every
//! JASS file it sees that's the project's own (not the game's, not
//! strict, not inside an archive). A fix whose lint rule is on for a file
//! (`implicit-keyword` for `redundant-call` ...) isn't made there: it would
//! write what's reported. What the project finds unused (`unused-global`,
//! `unused-function`) is removed too.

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
    let (same, redirect) = if jass_rs::fix::kind("duplicate-function").is_some_and(|k| fixing(me, ws.settings(id)).is_some_and(|(_, on)| on(k))) { duplicates(ws, &ids) } else { Default::default() };
    // The ones kept: named more now, never inlined, dropped or removed as unused.
    let kept: std::collections::HashSet<String> = same.values().cloned().collect();
    let moves = if jass_rs::fix::kind("shared-function").is_some_and(|k| fixing(me, ws.settings(id)).is_some_and(|(_, on)| on(k))) { shared(ws, &ids, &same) } else { Default::default() };
    let mut drop = empties(ws, &ids);
    drop.retain(|n| !kept.contains(n));
    // What this Fix takes away: the wrappers of other files naming it
    // aren't put where they're called (their text is what it was).
    let mut gone: std::collections::HashSet<String> = same.keys().cloned().chain(drop.iter().cloned()).collect();
    for fid in &ids {
        gone.extend(ws.unused_names(fid).2);
    }
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let mut locations = Vec::new();
    // Each file's wrappers, found once for every file.
    let mut wrapped: std::collections::HashMap<String, Vec<jass_rs::fix::Wrapper>> = std::collections::HashMap::new();
    for fid in &ids {
        let Some((doc, _)) = ws.file(fid) else { continue };
        // Functions that needn't be first (`inline-function`,
        // `empty-function`): the fixes then tidy what's put in.
        let mut first = doc.clone();
        let mut made: Vec<(&'static str, usize)> = Vec::new();
        // A function the same as another (`duplicate-function`): its uses
        // the other's, it gone.
        if let Some((dialect, _)) = fixing(doc, ws.settings(fid))
            && let Some(uses) = redirect.get(fid.as_str())
        {
            let edits: Vec<parser_rs::Edit> = uses.iter().map(|(span, name)| parser_rs::Edit { span: *span, text: name.clone() }).collect();
            let text = parser_rs::apply_edits(&first.text, &edits);
            let gone: std::collections::HashSet<String> = same.keys().cloned().collect();
            let (text, _, n) = jass_rs::fix::remove(&text, dialect, &Default::default(), &gone);
            first.text = text;
            if n > 0 {
                made.push(("duplicate-function", n));
            }
        }
        if let Some((dialect, on)) = fixing(doc, ws.settings(fid)) {
            // Guards made one `return` first (`condition-chain`): such a
            // function called once is then inlined too.
            if jass_rs::fix::kind("condition-chain").is_some_and(&on) {
                let chained = jass_rs::fix::fix(&first.text, dialect, |k| k.name == "condition-chain");
                if let Some(&(_, n)) = chained.counts.first() {
                    first.text = chained.text;
                    made.push(("condition-chain", n));
                }
            }
            let (_, _, mut inline) = ws.unused_names(fid);
            if !jass_rs::fix::kind("inline-function").is_some_and(&on) {
                inline.clear();
            }
            inline.retain(|n| !kept.contains(n) && !same.contains_key(n));
            let drop = if jass_rs::fix::kind("empty-function").is_some_and(&on) { drop.clone() } else { Default::default() };
            if !inline.is_empty() || !drop.is_empty() {
                let (text, i, d) = jass_rs::inline::apply(&first.text, dialect, &inline, &drop);
                first.text = text;
                made.extend([("inline-function", i), ("empty-function", d)].into_iter().filter(|(_, n)| *n > 0));
            }
        }
        // A life against 0.405 written with UnitAlive (`life-405`).
        if let Some((dialect, on)) = fixing(doc, ws.settings(fid))
            && dialect != jass_rs::lexer::Dialect::Strict
            && jass_rs::fix::kind("life-405").is_some_and(&on)
        {
            let (text, n) = jass_rs::alive::apply(&first.text, dialect);
            if n > 0 {
                first.text = text;
                made.push(("life-405", n));
            }
        }
        // A boolean against true, false or null written as itself
        // (`boolean-compare`).
        if let Some((dialect, on)) = fixing(doc, ws.settings(fid))
            && jass_rs::fix::kind("boolean-compare").is_some_and(&on)
        {
            let (text, n) = jass_rs::boolean::apply(&first.text, dialect);
            if n > 0 {
                first.text = text;
                made.push(("boolean-compare", n));
            }
        }
        let mut wrappers = outside_cached(ws, fid, &mut wrapped);
        wrappers.retain(|w| !w.mentions(&gone));
        let mut fixed = fixed(&first, ws.settings(fid), &wrappers);
        fixed.counts.splice(0..0, made);
        // What the project finds unused, removed (`unused-global`, `unused-function`).
        if let Some((dialect, on)) = fixing(doc, ws.settings(fid)) {
            let (mut globals, mut functions, _) = ws.unused_names(fid);
            if !jass_rs::fix::kind("unused-global").is_some_and(&on) {
                globals.clear();
            }
            if !jass_rs::fix::kind("unused-function").is_some_and(&on) {
                functions.clear();
            }
            functions.retain(|n| !kept.contains(n));
            if !globals.is_empty() || !functions.is_empty() {
                let (text, g, f) = jass_rs::fix::remove(&fixed.text, dialect, &globals, &functions);
                fixed.text = text;
                fixed.counts.extend([("unused-global", g), ("unused-function", f)].into_iter().filter(|(_, n)| *n > 0));
            }
        }
        // A trigger's function others use (`shared-function`): to
        // functions/<name>.j, as it's fixed (not one there already).
        if let (Some(names), Some(root), Some((dialect, _))) = (moves.get(fid.as_str()), shared_root(fid), fixing(doc, ws.settings(fid))) {
            let lines: Vec<&str> = parser_rs::lines::lines(&fixed.text).collect();
            let mut gone = std::collections::HashSet::new();
            if let Ok(p) = jass_rs::parse_with(&fixed.text, dialect) {
                for item in &p.items {
                    let jass_rs::ast::TopLevel::Function(f) = item else { continue };
                    let to = root.join("functions").join(format!("{}.j", f.sig.name));
                    if !names.contains(&f.sig.name) || to.exists() || !lines.get(f.sig.line.wrapping_sub(1)).is_some_and(|l| l.contains(f.sig.name.as_str())) {
                        continue;
                    }
                    let Some(end) = (f.sig.line + 1..=lines.len()).find(|&l| lines[l - 1].trim_start().starts_with("endfunction")) else { continue };
                    let text = format!("{}\n", lines[f.sig.line - 1..end].join("\n"));
                    let zero = Position { line: 0, character: 0 };
                    locations.push(Location { block: None, id: to.to_string_lossy().into_owned(), range: Range { start: zero, end: zero }, name: text, kind: SymbolKind::Local, container: String::new() });
                    gone.insert(f.sig.name.clone());
                }
            }
            if !gone.is_empty() {
                let n = gone.len();
                fixed.text = jass_rs::fix::remove(&fixed.text, dialect, &Default::default(), &gone).0;
                fixed.counts.push(("shared-function", n));
            }
        }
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

/// The empty functions of the files `ids` that can go (`empty-function`):
/// every mention of each in them (and in all they see) its declaration or
/// a call that goes with it, none in what a build makes of the map.
/// The project's functions the same as another (`duplicate-function`):
/// of the same parameters' types and value's, their bodies the same
/// tokens (spaces and comments aside), parameters by their place; not
/// empty (`empty-function`'s), not `main` or `config`, none naming
/// itself, none a build's script names. Of each such group the first (by
/// file, then line) is kept. Its name for each other one, and each file's
/// uses of them (every one the index finds: a call, `function F`, an
/// `ExecuteFunc` string), as spans and the name they become. A group with
/// a use outside the files Fix changes (strict code, a map's) is left.
#[allow(clippy::type_complexity)]
pub fn duplicates(ws: &Workspace, ids: &[String]) -> (std::collections::HashMap<String, String>, std::collections::HashMap<String, Vec<(parser_rs::Span, String)>>) {
    use std::collections::{BTreeMap, HashMap, HashSet};
    let Some(first) = ids.first() else { return Default::default() };
    let made = ws.made_words(first);
    // Each function's key: its signature's types and its body's tokens.
    let mut groups: BTreeMap<String, Vec<(String, usize, String)>> = BTreeMap::new();
    let mut sorted: Vec<&String> = ids.iter().collect();
    sorted.sort();
    for fid in sorted {
        let (Some(p), Some((doc, _))) = (ws.program(fid), ws.file(fid)) else { continue };
        let dialect = analysis::jass_dialect(doc, ws.settings(fid));
        let lines: Vec<&str> = parser_rs::lines::lines(&doc.text).collect();
        for item in &p.items {
            let jass_rs::ast::TopLevel::Function(f) = item else { continue };
            let name = &f.sig.name;
            if name == "main" || name == "config" || made.contains(name) {
                continue;
            }
            // Its lines after the header, up to `endfunction` (the
            // program's lines the text's: not an expansion's, cJass's).
            if !lines.get(f.sig.line.wrapping_sub(1)).is_some_and(|l| l.contains("function") && l.contains(name.as_str())) {
                continue;
            }
            let Some(end) = (f.sig.line + 1..=lines.len()).find(|&l| lines[l - 1].trim_start().starts_with("endfunction")) else { continue };
            let body = lines[f.sig.line..end - 1].join("\n");
            let toks = parser_rs::tokenize_lossy(&body, dialect.spec()).tokens;
            let params: Vec<&str> = f.sig.params.iter().map(|p| p.name.as_str()).collect();
            let mut key = format!("{:?} {:?}\n", f.sig.params.iter().map(|p| &p.type_name).collect::<Vec<_>>(), f.sig.returns);
            let mut any = false;
            let mut own = false;
            for t in &toks {
                let k = match &t.kind {
                    parser_rs::TokenKind::Eof => continue,
                    parser_rs::TokenKind::Ident(n) if n == name => {
                        own = true;
                        break;
                    }
                    parser_rs::TokenKind::Ident(n) => match params.iter().position(|p| p == n) {
                        Some(i) => format!("${i}"),
                        None => format!("{:?}", t.kind),
                    },
                    other => format!("{other:?}"),
                };
                any = true;
                key.push_str(&k);
                key.push(' ');
            }
            if any && !own {
                groups.entry(key).or_default().push((fid.clone(), f.sig.line, name.clone()));
            }
        }
    }
    let mut same: HashMap<String, String> = HashMap::new();
    for g in groups.into_values().filter(|g| g.len() > 1) {
        let kept = &g[0].2;
        for (_, _, n) in &g[1..] {
            if n != kept {
                same.insert(n.clone(), kept.clone());
            }
        }
    }
    if same.is_empty() {
        return Default::default();
    }
    // Their uses, file by file.
    let mut found: Vec<(String, parser_rs::Span, String)> = Vec::new();
    let mut outside: HashSet<String> = HashSet::new();
    for (fid, _, occ) in ws.scope(first) {
        for o in occ.iter().filter(|o| !o.declaration && o.kind == SymbolKind::Function && same.contains_key(&o.name)) {
            if ids.iter().any(|i| i == fid) {
                found.push((fid.to_string(), parser_rs::Span::new(o.line, o.col, o.line, o.end_col), o.name.clone()));
            } else {
                outside.insert(o.name.clone());
            }
        }
    }
    same.retain(|n, _| !outside.contains(n));
    let mut uses: HashMap<String, Vec<(parser_rs::Span, String)>> = HashMap::new();
    for (fid, span, name) in found {
        if let Some(to) = same.get(&name) {
            uses.entry(fid).or_default().push((span, to.clone()));
        }
    }
    // Every file declaring one goes through the fix too.
    for fid in ids {
        if let Some(p) = ws.program(fid)
            && p.items.iter().any(|i| matches!(i, jass_rs::ast::TopLevel::Function(f) if same.contains_key(&f.sig.name)))
        {
            uses.entry(fid.clone()).or_default();
        }
    }
    (same, uses)
}

fn empties(ws: &Workspace, ids: &[String]) -> std::collections::HashSet<String> {
    use std::collections::{HashMap, HashSet};
    let mut names: HashSet<String> = HashSet::new();
    for fid in ids {
        if let Some(p) = ws.program(fid) {
            names.extend(jass_rs::inline::empty(&p).into_iter().map(|f| f.sig.name.clone()));
        }
    }
    if names.is_empty() {
        return names;
    }
    let (mut named, mut calls): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    let Some(first) = ids.first() else { return HashSet::new() };
    for (fid, doc, _) in ws.scope(first) {
        if doc.language != Language::Jass {
            continue;
        }
        let dialect = analysis::jass_dialect(doc, ws.settings(fid));
        for (n, c) in jass_rs::inline::mentions(&doc.text, dialect, &names) {
            *named.entry(n).or_default() += c;
        }
        if ids.iter().any(|i| i == fid)
            && let Some(p) = ws.program(fid)
        {
            for (n, c) in jass_rs::inline::removable_calls(&p, &doc.text, dialect, &names) {
                *calls.entry(n).or_default() += c;
            }
        }
    }
    let made = ws.made_words(first);
    names.retain(|n| named.get(n).copied().unwrap_or(0) == 1 + calls.get(n).copied().unwrap_or(0) && !made.contains(n));
    names
}

/// `doc` with the fixes on for it made. Text that isn't JASS as it's
/// written (cJass's, textmacros' and `//! novjass` blocks' lines) is left
/// as it is.
pub fn fixed(doc: &Document, project: Option<&Project>, outside: &[jass_rs::fix::Wrapper]) -> jass_rs::fix::Fixed {
    match fixing(doc, project) {
        Some((dialect, on)) => jass_rs::fix::fix_with(&doc.text, dialect, on, outside),
        None => jass_rs::fix::Fixed { text: doc.text.clone(), counts: Vec::new() },
    }
}

/// The functions that only pass their parameters on (`wrapper-call`) of
/// the files file `id` sees but itself: the project's other code and the
/// game's scripts (Blizzard.j's `SetDestructableInvulnerableBJ` ...),
/// found by their bodies.
pub fn outside(ws: &Workspace, id: &str) -> Vec<jass_rs::fix::Wrapper> {
    wrappers_seen(ws, id, false)
}

/// [`outside`], each file's wrappers found once (`cache`).
fn outside_cached(ws: &Workspace, id: &str, cache: &mut std::collections::HashMap<String, Vec<jass_rs::fix::Wrapper>>) -> Vec<jass_rs::fix::Wrapper> {
    let mut out = Vec::new();
    for (fid, doc, _) in ws.scope(id) {
        if fid == id || doc.language != Language::Jass {
            continue;
        }
        if !cache.contains_key(fid) {
            let found = ws.program(fid).map(|p| jass_rs::fix::wrappers_of(&p.items, &doc.text)).unwrap_or_default();
            cache.insert(fid.to_string(), found);
        }
        out.extend(cache[fid].iter().cloned());
    }
    out
}

/// The wrappers of the files file `id` sees, itself too when `all`.
pub fn wrappers_seen(ws: &Workspace, id: &str, all: bool) -> Vec<jass_rs::fix::Wrapper> {
    let mut out = Vec::new();
    for (fid, doc, _) in ws.scope(id) {
        if (fid == id && !all) || doc.language != Language::Jass {
            continue;
        }
        if let Some(p) = ws.program(fid) {
            out.extend(jass_rs::fix::wrappers_of(&p.items, &doc.text));
        }
    }
    out
}

/// The functions of trigger's files (`shared_root`) others use, file by
/// file (`shared-function`): a use in another file but the layout's
/// `map.j`, a function made the same as it (`same`: theirs too) counted.
fn shared(ws: &Workspace, ids: &[String], same: &std::collections::HashMap<String, String>) -> std::collections::HashMap<String, std::collections::HashSet<String>> {
    use std::collections::{HashMap, HashSet};
    let Some(first) = ids.first() else { return HashMap::new() };
    // Each name's files of uses, a duplicate's given to the one kept.
    let mut files: HashMap<String, HashSet<String>> = HashMap::new();
    for (fid, _, occ) in ws.scope(first) {
        for o in occ.iter().filter(|o| !o.declaration && o.kind == SymbolKind::Function) {
            let name = same.get(&o.name).unwrap_or(&o.name);
            files.entry(name.clone()).or_default().insert(fid.to_string());
        }
    }
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    for fid in ids {
        let (Some(root), Some(p)) = (shared_root(fid), ws.program(fid)) else { continue };
        for item in &p.items {
            let jass_rs::ast::TopLevel::Function(f) = item else { continue };
            let name = &f.sig.name;
            if same.contains_key(name) || name == "main" || name == "config" {
                continue;
            }
            if files.get(name).is_some_and(|fs| fs.iter().any(|f| f != fid && !is_map_of(f, &root))) {
                out.entry(fid.clone()).or_default().insert(name.clone());
            }
        }
    }
    out
}

/// The folder a trigger's file (`<root>/triggers/X.j`, as Split makes
/// them) is in the layout of: `<root>`; `None` for another file
/// (`shared-function`'s).
pub fn shared_root(id: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(id);
    let dir = p.parent()?;
    (dir.file_name()? == "triggers").then(|| dir.parent().map(|r| r.to_path_buf())).flatten()
}

/// Whether file `fid` is the layout's `map.j` (what a build makes again:
/// `main` calling every `InitTrig_`, not a use).
pub fn is_map_of(fid: &str, root: &std::path::Path) -> bool {
    std::path::Path::new(fid) == root.join("map.j")
}

/// The quick fixes of file `id` (the editor's light bulb) that change its
/// 0-based lines `from..=to`: JASS's Fix's fixes on for it ([`fixing`]),
/// one action a fix; Zinc's, Lua's, AngelScript's `parser_rs::quickfix`
/// ones (an empty `else`, an unused local, a modifier that does nothing),
/// each place alone. As JSON: `[{name, title, edits: [[start line, start
/// character, end line, end character, text]]}]` (UTF-16 positions).
pub fn actions(ws: &Workspace, id: &str, from: u32, to: u32) -> String {
    let Some((doc, _)) = ws.file(id) else { return "[]".into() };
    let (from, to) = (from as usize + 1, to as usize + 1);
    // Each language's: (name, title, edits).
    let found: Vec<(&str, &str, Vec<parser_rs::Edit>)> = match doc.language {
        Language::Jass => {
            let Some((dialect, on)) = fixing(doc, ws.settings(id)) else { return "[]".into() };
            jass_rs::fix::actions_with(&doc.text, dialect, on, from, to, &outside(ws, id)).into_iter().map(|a| (a.kind.name, a.kind.title(), a.edits)).collect()
        }
        Language::Zinc => other(zinc_rs::fix::actions(&doc.text, from, to)),
        Language::Lua => other(lua_rs::fix::actions(&doc.text, from, to)),
        Language::AngelScript => other(as_rs::fix::actions_with_types(&doc.text, Some(&ws.as_types_seen()), from, to)),
        _ => return "[]".into(),
    };
    let lines = doc.lines();
    let list: Vec<serde_json::Value> = found
        .iter()
        .map(|(name, title, edits)| {
            let edits: Vec<serde_json::Value> = edits
                .iter()
                .map(|e| {
                    let r = lines.span(&doc.text, e.span);
                    json!([r.start.line, r.start.character, r.end.line, r.end.character, e.text])
                })
                .collect();
            json!({ "name": name, "title": title, "edits": edits })
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// Zinc's, Lua's, AngelScript's quick fixes (`parser_rs::quickfix`), as
/// JASS's are listed.
fn other(found: Vec<parser_rs::quickfix::Action>) -> Vec<(&'static str, &'static str, Vec<parser_rs::Edit>)> {
    found.into_iter().map(|a| (a.name, a.title, a.edits)).collect()
}

/// How `doc` is fixed: its dialect and which fixes are on (the project's
/// `[fix]`, and none whose lint rule is on for it); `None` when it isn't
/// (text that isn't JASS as it's written: cJass's, textmacros' and
/// `//! novjass` blocks').
fn fixing<'a>(doc: &'a Document, project: Option<&'a Project>) -> Option<(jass_rs::lexer::Dialect, impl Fn(&jass_rs::fix::FixKind) -> bool + 'a)> {
    let (settings, _) = Project::file_settings(project, &doc.text, doc.language);
    if !settings.jass || settings.cjass_on() || ["//! textmacro", "//! novjass", "//! inject"].iter().any(|d| doc.text.contains(d)) {
        return None;
    }
    let dialect = analysis::jass_dialect(doc, project);
    let lint = settings.lint;
    let on = move |kind: &jass_rs::fix::FixKind| {
        let rule_on = |rule: &'static str| !project::apply_lint(vec![parser_rs::Diagnostic::warning(rule, "", 1)], project, &lint).is_empty();
        !project.is_some_and(|p| p.fixes_off.contains(kind.name)) && kind.rule.is_none_or(|r| !rule_on(r))
    };
    Some((dialect, on))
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
