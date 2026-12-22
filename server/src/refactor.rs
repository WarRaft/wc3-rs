//! Refactorings of a project's code, one way in for the editor (its
//! Refactor menu) and the MCP server (`code_move` ...): each gives the
//! files' new texts, and the caller writes them (the editor as one undo,
//! with its preview; MCP to disk).
//!
//! Extract Function: lines of a function made a function of their own
//! (`jass_rs::extract`: what they read its parameters, a value set and
//! read after returned), above it, called where they were; its name one
//! nothing of the project or the game declares.
//!
//! Extract Local: an expression selected made a local of its function
//! (`jass_rs::extract::extract_local`: its type the expression's, the
//! project's declarations seen), named for what it is (`x` of `GetUnitX`
//! ..., else `value`) with a number when that's taken.
//!
//! Inline (`jass_rs::inline_at`): a local's reads made its value; a call
//! made the function's value or lines (the function in any file of the
//! project); at a function's name every call of it in the project's code,
//! and the function taken away when no use of it is left (a `function F`,
//! a string of its name: kept).
//!
//! Move to File: a declaration of a file's top (a function, a global, a
//! struct, a library or scope, a native, a type ...: `jass_rs::fix::tops`)
//! into another file of the project's code, its name and every use as
//! they were. A block goes to the file's end, its comment lines right
//! above it with it; a global into the file's first globals block (one
//! made at its top when it has none). Only from a file's top: what's in a
//! library or scope stays (moved out, what sees it would change). The
//! target's line endings kept; nothing moved if either file wouldn't parse
//! after, or a comment would be lost.

use std::path::{Path, PathBuf};

use crate::document::{Document, Language, Position};
use crate::workspace::Workspace;
use jass_rs::lexer::Dialect;

/// A move worked out: both files' texts after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub name: String,
    pub from: PathBuf,
    pub from_text: String,
    pub to: PathBuf,
    /// The target's text before (None: the file is made).
    pub to_was: Option<String>,
    pub to_text: String,
    /// The lines that moved.
    pub lines: usize,
}

/// The project's JASS code `id` is (its text as the editor has it), or
/// why it isn't code that moves.
fn code_file<'a>(ws: &'a Workspace, id: &str) -> Result<&'a Document, String> {
    let (doc, _) = ws.file(id).ok_or("not a file of a project")?;
    if doc.language != Language::Jass {
        return Err("only JASS (vJASS) moves".into());
    }
    if ws.is_strict(id) || ws.is_generated(id) {
        return Err("a map's script (strict JASS) is the game's: its code doesn't move".into());
    }
    Ok(doc)
}

/// What moves from line `line` (from 1) of `id`, or why nothing does.
pub fn movable(ws: &Workspace, id: &str, line: usize) -> Result<jass_rs::fix::Extent, String> {
    let doc = code_file(ws, id)?;
    jass_rs::fix::top_at(&doc.text, Dialect::VJass, line)
}

/// The files of `id`'s project a move can go to: its JASS code but `id`,
/// by path.
pub fn targets(ws: &Workspace, id: &str) -> Vec<PathBuf> {
    let root = ws.settings(id).map(|p| p.root.clone());
    let mut out: Vec<PathBuf> = ws
        .all_files()
        .filter(|(i, d, _)| *i != id && d.language == Language::Jass && !ws.is_game(i) && !ws.is_strict(i) && !ws.is_generated(i))
        .filter_map(|(_, d, _)| d.path.clone())
        .filter(|p| root.as_ref().is_none_or(|r| p.starts_with(r)) && ws.settings(id).is_some_and(|s| s.contains(p)))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `name` (a declaration of `id`'s top) moved into `to` (a file of the
/// project; made when it isn't there): both texts, or why not.
pub fn move_to_file(ws: &Workspace, id: &str, name: &str, to: &Path) -> Result<Moved, String> {
    let doc = code_file(ws, id)?;
    let from = doc.path.clone().ok_or("a file without a path")?;
    let root = ws.settings(id).map(|p| p.root.clone()).ok_or("a file of no project")?;
    let to = if to.is_absolute() { to.to_path_buf() } else { root.join(to) };
    let to = std::path::absolute(&to).unwrap_or(to);
    if to == from {
        return Err("it's in that file already".into());
    }
    if !to.starts_with(&root) {
        return Err(format!("{} isn't in the project ({})", to.display(), root.display()));
    }
    // Code the build and every check see: else what moved would drop out of the map.
    if !ws.settings(id).is_some_and(|p| p.contains(&to)) {
        return Err(format!("{} isn't the project's code ([code] sources=): moved there, nothing would see it", to.display()));
    }
    let to_id = to.to_string_lossy().into_owned();
    if ws.file(&to_id).is_some() {
        code_file(ws, &to_id).map_err(|e| format!("{}: {e}", to.display()))?;
    } else if to.extension().is_none_or(|e| !e.eq_ignore_ascii_case("j")) {
        return Err(format!("{}: a new file of JASS code ends in .j", to.display()));
    }
    let dialect = Dialect::VJass;
    let src = &doc.text;
    let extent = jass_rs::fix::top_extent(src, dialect, name)?;
    let lines: Vec<&str> = parser_rs::lines::split_inclusive(src).collect();
    let moved: String = lines[extent.first - 1..extent.last].concat();
    let left: String = lines[..extent.first - 1].iter().chain(&lines[extent.last..]).copied().collect();

    // The target as the editor has it (unsaved too), else as on disk.
    let to_was = match ws.file(&to_id) {
        Some((d, _)) => Some(d.text.clone()),
        None => match std::fs::read(&to) {
            Ok(b) => Some(String::from_utf8(b).map_err(|_| format!("{} isn't UTF-8 text", to.display()))?),
            Err(_) => None,
        },
    };
    let target = to_was.clone().unwrap_or_default();
    let crlf = if target.is_empty() { src.contains("\r\n") } else { target.contains("\r\n") };
    let nl = if crlf { "\r\n" } else { "\n" };
    let norm = |t: &str| -> String {
        let t = t.replace("\r\n", "\n");
        if crlf { t.replace('\n', "\r\n") } else { t }
    };
    let moved = norm(&moved);
    let sep = if target.is_empty() || target.ends_with('\n') { "" } else { nl };
    let into = if extent.block {
        let moved = if moved.ends_with('\n') { moved } else { format!("{moved}{nl}") };
        format!("{target}{sep}{}{moved}", if target.trim().is_empty() { "" } else { nl })
    } else {
        let line = format!("    {}{nl}", moved.trim());
        // Into the first globals block at the top, else one made there.
        let tl: Vec<&str> = parser_rs::lines::split_inclusive(&target).collect();
        let block = jass_rs::parse_with(&target, dialect).ok().and_then(|p| {
            p.items.iter().find_map(|i| match i {
                jass_rs::ast::TopLevel::Globals(gs) if !gs.is_empty() => Some(gs[gs.len() - 1].line),
                _ => None,
            })
        });
        let end = block.and_then(|last| (last..=tl.len()).find(|n| tl.get(n - 1).is_some_and(|l| l.trim().eq_ignore_ascii_case("endglobals"))));
        match end {
            Some(n) => format!("{}{line}{}", tl[..n - 1].concat(), tl[n - 1..].concat()),
            None => format!("globals{nl}{line}endglobals{nl}{target}"),
        }
    };
    let lost = lost_comments(&format!("{src}\n{target}"), &format!("{left}\n{into}"));
    if !lost.is_empty() {
        return Err(format!("nothing moved: comments would be lost: {}", lost.join(" | ")));
    }
    for (what, text) in [(&from, &left), (&to, &into)] {
        if let Err(e) = jass_rs::parse_with(text, dialect) {
            return Err(format!("nothing moved: {} wouldn't parse ({}:{}: {})", what.display(), e.line, e.col, e.message));
        }
    }
    Ok(Moved { name: extent.name, from, from_text: left, to, to_was, to_text: into, lines: extent.last - extent.first + 1 })
}

/// Lines `first` to `last` (from 1) of `id` made the function `name`
/// (`jass_rs::extract`), a name nothing of the project or the game
/// declares: the file's text after, or why not.
pub fn extract_function(ws: &Workspace, id: &str, first: usize, last: usize, name: &str) -> Result<jass_rs::extract::Extracted, String> {
    let doc = code_file(ws, id)?;
    if let Some(at) = declared(ws, name) {
        return Err(format!("'{name}' is taken: {at} declares it"));
    }
    let e = jass_rs::extract::extract_function(&doc.text, Dialect::VJass, first, last, name)?;
    let lost = lost_comments(&doc.text, &e.text);
    if !lost.is_empty() {
        return Err(format!("not extracted: comments would be lost: {}", lost.join(" | ")));
    }
    Ok(e)
}

/// The expression `from` to `to` (lines and columns from 1) of `id` made
/// a local, named `name` (None: one made of what it is, free): the
/// result, and the name.
pub fn extract_local(ws: &Workspace, id: &str, from: (usize, usize), to: (usize, usize), name: Option<&str>) -> Result<(jass_rs::extract::Local, String), String> {
    let doc = code_file(ws, id)?;
    let seen = ws.types_seen(id);
    let try_name = |n: &str| jass_rs::extract::extract_local(&doc.text, Dialect::VJass, from, to, n, &seen);
    let (l, n) = match name {
        Some(n) => (try_name(n)?, n.to_string()),
        None => {
            let base = local_name(&doc.text, from, to);
            let mut found = None;
            for k in 1..100 {
                let n = if k == 1 { base.clone() } else { format!("{base}{k}") };
                match try_name(&n) {
                    Ok(l) => {
                        found = Some((l, n));
                        break;
                    }
                    Err(e) if e.contains("is taken") => continue,
                    Err(e) => return Err(e),
                }
            }
            found.ok_or("no free name")?
        }
    };
    let lost = lost_comments(&doc.text, &l.text);
    if !lost.is_empty() {
        return Err(format!("not extracted: comments would be lost: {}", lost.join(" | ")));
    }
    Ok((l, n))
}

/// A local's name for the expression `from`..`to`: a call's name without
/// its `Get` (`GetUnitX(u)`: `unitX`), a name's own (lower first), else
/// `value`.
fn local_name(src: &str, from: (usize, usize), to: (usize, usize)) -> String {
    let text = jass_rs::walk::text(src, parser_rs::Span::new(from.0, from.1, to.0, to.1));
    let t = text.trim().trim_start_matches('(');
    let word: String = t.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    let rest = t[word.len()..].trim_start();
    // A name alone, or a call (an element) that's the whole expression.
    let closes_at_end = |open: char, close: char| {
        let mut depth = 0;
        for (i, c) in rest.char_indices() {
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == rest.len();
                }
            }
        }
        false
    };
    let simple = rest.is_empty() || (rest.starts_with('(') && closes_at_end('(', ')')) || (rest.starts_with('[') && closes_at_end('[', ']'));
    if word.is_empty() || !simple || word.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return "value".into();
    }
    let word = word.strip_prefix("Get").filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_uppercase())).unwrap_or(&word);
    let mut c = word.chars();
    let first: String = c.next().map(|f| f.to_lowercase().collect()).unwrap_or_default();
    let n = format!("{first}{}", c.as_str());
    if n == word && rest.is_empty() { format!("{n}Value") } else { n }
}

/// What an Inline changed: each file's text after (before, too).
#[derive(Debug, Clone, PartialEq)]
pub struct Inlined {
    pub name: String,
    /// `local`, `call` or `function` (all its calls).
    pub kind: &'static str,
    pub files: Vec<(PathBuf, String, String)>,
    pub count: usize,
    /// Calls left, each with its file and why.
    pub kept: Vec<String>,
    /// The function taken away (all its calls inlined, no use left).
    pub removed: bool,
}

/// What Inline does at line `line`, column `col` (from 1) of `id`: its
/// kind and name, or why nothing inlines there.
pub fn inlinable(ws: &Workspace, id: &str, line: usize, col: usize) -> Result<(&'static str, String), String> {
    let doc = code_file(ws, id)?;
    let (kind, name) = match jass_rs::inline_at::target(&doc.text, Dialect::VJass, line, col)? {
        jass_rs::inline_at::Target::Local(n) => ("local", n),
        jass_rs::inline_at::Target::Call(n) => ("call", n),
        jass_rs::inline_at::Target::Function(n) => ("function", n),
    };
    if kind != "local" {
        let (_, home) = declaring(ws, &name)?;
        jass_rs::inline_at::callee(&home.text, Dialect::VJass, &name)?;
    }
    Ok((kind, name))
}

/// The project file declaring function `name` (refused: the game's, none).
fn declaring<'a>(ws: &'a Workspace, name: &str) -> Result<(&'a str, &'a Document), String> {
    let (id, doc, _) = ws.all_files().find(|(_, d, occ)| d.language == Language::Jass && occ.iter().any(|o| o.declaration && o.name == name)).ok_or(format!("'{name}' is declared nowhere in the project"))?;
    if ws.is_game(id) {
        return Err(format!("'{name}' is the game's: not inlined"));
    }
    code_file(ws, id).map_err(|e| format!("'{name}': {e}"))?;
    Ok((id, doc))
}

/// Inline at line `line`, column `col` (from 1) of `id`: the files' texts
/// after, or why not.
pub fn inline(ws: &Workspace, id: &str, line: usize, col: usize) -> Result<Inlined, String> {
    use jass_rs::inline_at as ia;
    let dialect = Dialect::VJass;
    let doc = code_file(ws, id)?;
    let path = doc.path.clone().ok_or("a file without a path")?;
    let (kind, name) = inlinable(ws, id, line, col)?;
    let check = |before: &str, after: &str, allowed: &[String]| -> Result<(), String> {
        let mut lost = lost_comments(before, after);
        for a in allowed {
            if let Some(i) = lost.iter().position(|l| l == a) {
                lost.remove(i);
            }
        }
        if lost.is_empty() { Ok(()) } else { Err(format!("not inlined: comments would be lost: {}", lost.join(" | "))) }
    };
    match kind {
        "local" => {
            let i = ia::inline_local(&doc.text, dialect, line, col)?;
            check(&doc.text, &i.text, &[])?;
            Ok(Inlined { name, kind, files: vec![(path, doc.text.clone(), i.text)], count: i.count, kept: Vec::new(), removed: false })
        }
        "call" => {
            let (_, home) = declaring(ws, &name)?;
            let c = ia::callee(&home.text, dialect, &name)?;
            let i = ia::inline_call(&doc.text, dialect, Some((line, col)), &c)?;
            check(&doc.text, &i.text, &[])?;
            Ok(Inlined { name, kind, files: vec![(path, doc.text.clone(), i.text)], count: 1, kept: Vec::new(), removed: false })
        }
        _ => {
            let (home_id, home) = declaring(ws, &name)?;
            let c = ia::callee(&home.text, dialect, &name)?;
            let mut files = Vec::new();
            let (mut count, mut kept) = (0, Vec::new());
            // Each file of the project's code that names it.
            let mut ids: Vec<&str> = ws.all_files().filter(|(i, d, occ)| d.language == Language::Jass && occ.iter().any(|o| o.name == name) && code_file(ws, i).is_ok()).map(|(i, _, _)| i).collect();
            ids.sort();
            for i in ids {
                let (d, _) = ws.file(i).ok_or("a file went away")?;
                let r = ia::inline_call(&d.text, dialect, None, &c)?;
                let shown = d.path.as_deref().and_then(|p| p.file_name()).map_or(i.to_string(), |n| n.to_string_lossy().into_owned());
                kept.extend(r.kept.iter().map(|k| format!("{shown} {k}")));
                count += r.count;
                if r.count > 0 || i == home_id {
                    files.push((i.to_string(), d.path.clone().unwrap_or_else(|| PathBuf::from(i)), d.text.clone(), r.text));
                }
            }
            // Taken away when nothing names it but its declaration.
            let mentions = |t: &str| {
                let lexed = parser_rs::tokenize_lossy(t, dialect.spec());
                lexed.tokens.iter().filter(|k| match &k.kind {
                    jass_rs::token::TokenKind::Ident(n) => *n == name,
                    jass_rs::token::TokenKind::Str(s) => *s == name,
                    _ => false,
                }).count()
            };
            let left: usize = files.iter().map(|(_, _, _, t)| mentions(t)).sum::<usize>()
                + ws.all_files().filter(|(i, d, occ)| d.language == Language::Jass && !files.iter().any(|f| f.0 == *i) && occ.iter().any(|o| o.name == name && !o.declaration)).count();
            let mut removed = false;
            let mut allowed = Vec::new();
            if kept.is_empty() && left == 1 {
                let f = files.iter_mut().find(|f| f.0 == home_id).ok_or("its file went away")?;
                let (out, gone) = ia::remove_function(&f.3, dialect, &name)?;
                allowed = jass_rs::lexer::Lexer::comments(&gone, dialect);
                f.3 = out;
                removed = true;
            }
            if count == 0 && !removed {
                return Err(if kept.is_empty() { format!("'{name}' isn't called (given as code, function {name}, it isn't inlined)") } else { format!("no call of '{name}' inlines: {}", kept.join("; ")) });
            }
            let mut out = Vec::new();
            for (i, p, before, after) in files {
                if before == after {
                    continue;
                }
                check(&before, &after, if i == home_id { &allowed } else { &[] })?;
                out.push((p, before, after));
            }
            Ok(Inlined { name, kind, files: out, count, kept, removed })
        }
    }
}

/// The file of the project or the game that declares `name`, if any.
fn declared(ws: &Workspace, name: &str) -> Option<String> {
    ws.all_files().find(|(_, _, occ)| occ.iter().any(|o| o.declaration && o.name.eq_ignore_ascii_case(name))).map(|(id, _, _)| Path::new(id).file_name().map_or(id.to_string(), |n| n.to_string_lossy().into_owned()))
}

/// A name for the function lines of `from` become: `<from>Part`, else
/// with a number, one nothing declares.
pub fn free_name(ws: &Workspace, from: &str) -> String {
    (1..).map(|n| if n == 1 { format!("{from}Part") } else { format!("{from}Part{n}") }).find(|n| declared(ws, n).is_none()).unwrap_or_default()
}

/// The comments `before` has that `after` hasn't (each as often as it's
/// missing), by their words: what an operation moving lines dropped.
pub fn lost_comments(before: &str, after: &str) -> Vec<String> {
    let dialect = Dialect::VJass;
    let mut left: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for c in jass_rs::lexer::Lexer::comments(after, dialect) {
        *left.entry(c).or_default() += 1;
    }
    jass_rs::lexer::Lexer::comments(before, dialect)
        .into_iter()
        .filter(|c| match left.get_mut(c) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .collect()
}

/// The editor's queries (`Content`): `movable` (what moves from the
/// position's line: `{name, first, last}` from 0, or `{error}`), `move
/// targets` (`{root, files}`), `move\n<name>\n<file>` (`{from, from_text,
/// to, to_text, made, lines}` or `{error}`); `extractable\n<last line>`
/// (lines from the position's to it, 0-based: `{name, params, returns}`,
/// the name one that's free, or `{error}`), `extract\n<last line>\n<name>`
/// (`{text, line, params, returns}` or `{error}`); `extractable
/// local\n<line> <character>` (the expression from the position to that
/// one: `{name, type}`, a free name, or `{error}`), `extract
/// local\n<line> <character>\n<name>` (`{text, line, type, name}`);
/// `inlinable` (at the position: `{kind, name}`, kind `local`, `call`,
/// `function`, or `{error}`), `inline` (`{kind, name, count, kept,
/// removed, files: [{path, text}]}` or `{error}`), as JSON.
pub fn answer(ws: &Workspace, id: &str, pos: Position, query: &str) -> Option<String> {
    use serde_json::json;
    let line = pos.line;
    let column = |p: Position| ws.file(id).map_or(p.character as usize + 1, |(d, _)| d.lines().column(&d.text, p));
    let v = if query == "movable" {
        match movable(ws, id, line as usize + 1) {
            Ok(e) => json!({"name": e.name, "first": e.first - 1, "last": e.last - 1}),
            Err(e) => json!({"error": e}),
        }
    } else if query == "move targets" {
        json!({"root": ws.settings(id).map(|p| p.root.clone()), "files": targets(ws, id)})
    } else if let Some(rest) = query.strip_prefix("move\n") {
        let (name, to) = rest.split_once('\n').unwrap_or((rest, ""));
        match move_to_file(ws, id, name, Path::new(to)) {
            Ok(m) => json!({"name": m.name, "from": m.from, "from_text": m.from_text, "to": m.to, "to_text": m.to_text, "made": m.to_was.is_none(), "lines": m.lines}),
            Err(e) => json!({"error": e}),
        }
    } else if let Some(rest) = query.strip_prefix("extractable\n") {
        // Lines `line` to the query's (0-based): whether they extract, and a name for it.
        let last = rest.trim().parse::<usize>().unwrap_or(line as usize).max(line as usize);
        match extract_function(ws, id, line as usize + 1, last + 1, "WC3_EXTRACT_PROBE") {
            Ok(e) => json!({"name": free_name(ws, &e.from), "params": e.params, "returns": e.returns}),
            Err(e) => json!({"error": e}),
        }
    } else if let Some(rest) = query.strip_prefix("extract\n") {
        let mut parts = rest.splitn(2, '\n');
        let last = parts.next().and_then(|l| l.trim().parse::<usize>().ok()).unwrap_or(line as usize);
        let name = parts.next().unwrap_or("").trim();
        match extract_function(ws, id, line as usize + 1, last + 1, name) {
            Ok(e) => json!({"text": e.text, "line": e.line - 1, "params": e.params, "returns": e.returns}),
            Err(e) => json!({"error": e}),
        }
    } else if let Some(rest) = query.strip_prefix("extract local\n").or_else(|| query.strip_prefix("extractable local\n")) {
        // From the position to the query's end (0-based line, character).
        let mut parts = rest.splitn(2, '\n');
        let end: Vec<u32> = parts.next().unwrap_or("").split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let name = parts.next().map(str::trim).filter(|n| !n.is_empty());
        let to = Position::new(end.first().copied().unwrap_or(line), end.get(1).copied().unwrap_or(pos.character));
        let probe = query.starts_with("extractable");
        match extract_local(ws, id, (line as usize + 1, column(pos)), (to.line as usize + 1, column(to)), if probe { None } else { name }) {
            Ok((l, n)) if probe => json!({"name": n, "type": l.type_name}),
            Ok((l, n)) => json!({"text": l.text, "line": l.line - 1, "type": l.type_name, "name": n}),
            Err(e) => json!({"error": e}),
        }
    } else if query == "inlinable" {
        match inlinable(ws, id, line as usize + 1, column(pos)) {
            Ok((kind, name)) => json!({"kind": kind, "name": name}),
            Err(e) => json!({"error": e}),
        }
    } else if query == "inline" {
        match inline(ws, id, line as usize + 1, column(pos)) {
            Ok(i) => json!({"kind": i.kind, "name": i.name, "count": i.count, "kept": i.kept, "removed": i.removed,
                "files": i.files.iter().map(|(p, _, t)| json!({"path": p, "text": t})).collect::<Vec<_>>()}),
            Err(e) => json!({"error": e}),
        }
    } else {
        return None;
    };
    Some(v.to_string())
}

#[cfg(test)]
#[path = "refactor.test.rs"]
mod tests;
