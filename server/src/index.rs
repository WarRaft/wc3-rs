//! The symbol index: answers about names, from the symbols every file of
//! the model already carries (`Workspace`). Nothing is precomputed or
//! cached beyond them: a query scans the occurrences it needs, which is
//! fast enough for any real map (a whole-project scan is a few
//! milliseconds), and can never go stale.
//!
//! Names resolve by scope (see `parser_rs::symbols`): a local name within
//! its own file and scope; a struct member (in its own namespace) across
//! every file of the model; a project-wide name across every file too, in
//! the namespace it resolves to (AngelScript's `A::B::name`, looked up
//! from where it's used outwards); always by exact (case-sensitive) name.

use std::collections::{HashMap, HashSet};

use parser_rs::{Occurrence, Scope, SymbolKind};

use crate::document::{Document, Language, LineIndex, Position, Range};
use crate::workspace::Workspace;

/// What the editor asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryKind {
    /// Where the name under the cursor is declared.
    Definition,
    /// Every occurrence of that symbol, its declarations included.
    References,
    /// A description of that symbol: its declaration lines.
    Hover,
    /// The declarations of one file, for the outline: everything but
    /// parameters and locals.
    DocumentSymbols,
    /// The declarations (but parameters and locals) whose name contains
    /// the query text, in every file.
    WorkspaceSymbols,
    /// Can the name under the cursor be renamed? Its location, or why not.
    PrepareRename,
    /// Every occurrence to replace to rename the symbol to the query
    /// text, or why it can't be.
    Rename,
    /// The text of a file, as the model has it: for the editor to show a
    /// file it can't read itself, one inside a map.
    Content,
    /// In a `wc3.bni`: the entries completing the path at the cursor
    /// (see `paths`). Each location's `name` is an entry, its `id` the
    /// entry's path, its `range` what the entry replaces, its `container`
    /// `folder` or `file`.
    PathCompletion,
    /// In a `wc3.bni`: every folder along every path, a location whose
    /// `range` is the path part and `id` the folder.
    PathLinks,
    /// In a `.slk`: its sheet, as JSON in the text (`sheet::table`).
    SlkTable,
    /// In a `.slk`: the edits that write the query text into the cell at
    /// row `line`, column `character` (both from 1), as JSON in the text
    /// (`sheet::set_cell`).
    SlkSetCell,
    /// In the text form of object data: the inlay hints (fields' names and
    /// types) of lines `line` to `character` (0-based), as JSON in the
    /// text (`objects::hints`); in those of regions, terrain and map info,
    /// the names of weathers and tilesets (`hints::hints`).
    InlayHints,
    /// In the text form of regions: their colors, for the color picker, as
    /// JSON in the text (`regions::colors`).
    Colors,
    /// In a txt2 text: its preview, the stylesheet and the HTML (each
    /// block with the `data-line` it starts at) in the text.
    Txt2Html,
    /// In a trigger of its own (`.trg`): the view, as World Editor shows
    /// it, as JSON in the text (`triggers::view`). In the text of a map's
    /// triggers (`.wtg`): its tree and its trigger number `line` picked
    /// (from 1; `triggers::wtg_view`); the other trigger queries take that
    /// number before their text there (`triggers::wtg_edit`,
    /// `triggers::wtg_choices`).
    TriggerView,
    /// In a trigger of its own: the edits that do operation `character`
    /// on the ECA at line `line` (from 1) with the query text, as JSON in
    /// the text (`triggers::edit`).
    TriggerEdit,
    /// In the text form of triggers (`.wtg`): every trigger as a file of
    /// its own, as JSON in the text (`triggers::extract`).
    TriggerExtract,
    /// In a trigger of its own: what the parameter at the query text's
    /// path of the ECA at line `line` can be, as JSON in the text
    /// (`triggers::choices`).
    TriggerChoices,
    /// In a trigger of its own: the functions a new ECA of kind
    /// `character` can be, as JSON in the text (`triggers::catalog`).
    TriggerCatalog,
    /// In a trigger of its own: the trigger editor's icons, as JSON in
    /// the text (`triggers::icons`).
    TriggerIcons,
    /// In a trigger of its own: the JASS it's built into, as the text
    /// (`triggers::jass`); in a map's triggers (`.wtg`), the trigger whose
    /// number (from 1) is the query text's (`triggers::wtg_jass`).
    TriggerJass,
    /// [`QueryKind::TriggerJass`]'s JASS in the game's Lua
    /// (`triggers::converted`).
    TriggerLua,
    /// [`QueryKind::TriggerJass`]'s JASS in UjAPI's AngelScript
    /// (`triggers::converted`).
    TriggerAngelScript,
    /// In a frame file (FDF), in a string, or in code in any string
    /// literal (strings link softly, by their text): the names it can be, each a
    /// location with its `name`, `kind` (a frame, a key), `container`
    /// (where it's declared: the file's name), and the `range` it
    /// replaces (the string's text); `id` the declaring file.
    Completion,
    /// In code (JASS, Zinc, AngelScript): the edits that indent lines
    /// `line` to `character` (0-based, inclusive), each level the query
    /// text (the editor's: four spaces, a tab); a location each, its
    /// `range` a line's indentation and its `name` the new one
    /// (`format::format`). Lines are never added or removed: moved, and spaces added within.
    Format,
    /// The names of the objects whose ids `query` lists (comma-separated):
    /// JSON, each id to its name and kind (`{"hfoo": ["Footman", "unit"]}`),
    /// the game's and the map's objects (`names::Names::objects`); the
    /// server answers it ([`object_names`]), needing the project's names.
    ObjectNames,
    /// An AI editor's condition's test (the query's first line) through
    /// the trigger editor's machinery: `ai::condition`, the op the
    /// position's character; the server answers it, with the project's
    /// names.
    AiCondition,
    /// Fix: every fix the project leaves on, in the file and the code it
    /// goes with (`fix::fix`): a location per file, its `range` the lines
    /// changed and its `name` their text; the text, JSON of what changed.
    Fix,
    /// Folding: the file's blocks that fold (`blocks::folds`), as text:
    /// `start end` (0-based lines, the end the line before the closer's) a
    /// line each.
    Folding,
    /// Signature help: the call the position is in, its function's
    /// declaration and doc, as JSON (`signature_help`); empty when none.
    SignatureHelp,
    /// Code actions: Fix's fixes that change the lines from the
    /// position's to the query's (a 0-based line), each place alone
    /// (`fix::actions`), as JSON.
    Actions,
}

/// The variables the trigger file `id` sees: every global its project's
/// trigger files declare (`[variable]`; one project is one map, so every
/// trigger sees them all), and its own private ones and locals, as it's
/// being edited.
fn project_variables(ws: &Workspace, id: &str) -> Vec<wtg_rs::text::Declared> {
    variables_with(ws, id, &ws.project_triggers(id))
}

/// [`project_variables`] of the others' `project` already found.
fn variables_with(ws: &Workspace, id: &str, project: &crate::triggers::ProjectTriggers) -> Vec<wtg_rs::text::Declared> {
    let mut out: Vec<wtg_rs::text::Declared> = project.globals.iter().map(|(_, d)| d.clone()).collect();
    if let Some((doc, _)) = ws.file(id) {
        out.extend(doc.trigger().variables.iter().cloned());
    }
    out
}

/// Each path to a file the file sees, a location whose `range` is the
/// path and `id` the file ([`Workspace::file_at`]): in a frame file (FDF)
/// its strings that read as paths (`IncludeFile "UI\\FrameDef\\UI\\EscMenuTemplates.fdf"`),
/// in a list of them (`.toc`) its lines, in code its strings that read as
/// paths (`BlzLoadTOCFile("war3mapImported\\Menu.toc")`).
fn file_links(ws: &Workspace, id: &str) -> Answer {
    use crate::document::Language;
    let Some((doc, _)) = ws.file(id) else { return Answer::default() };
    let text = doc.text.as_str();
    let lines = doc.lines();
    let paths: Vec<fdf_rs::Named> = match doc.language {
        Language::Fdf => fdf_rs::paths(&fdf_rs::parse(text)),
        Language::Toc => fdf_rs::toc::parse(text).files,
        _ => ws
            .literals(id)
            .iter()
            .filter(|l| fdf_rs::names::is_path(&l.text))
            .map(|l| fdf_rs::Named { text: l.text.clone(), span: l.span })
            .collect(),
    };
    let mut locations: Vec<Location> = paths
        .into_iter()
        .filter_map(|p| {
            let target = ws.file_at(id, &p.text)?;
            Some(Location { block: None,
                id: target.to_string(),
                range: lines.range(text, p.span.start_line, p.span.start_col, p.span.end_col),
                name: p.text,
                kind: SymbolKind::Namespace,
                container: "file".into(),
            })
        })
        .collect();
    // The files an AngelScript file includes.
    if doc.language == Language::AngelScript {
        locations.extend(as_rs::includes(text).into_iter().filter_map(|(name, at)| {
            Some(Location { block: None,
                id: ws.as_included(id, &name)?,
                range: lines.range(text, at.start_line, at.start_col, at.end_col),
                name,
                kind: SymbolKind::Namespace,
                container: "file".into(),
            })
        }));
    }
    // An object's id where a declaration says one goes: to the object
    // (the World Editor's object editor): its id the name, its kinds
    // (`unit,item`; none: any) after `object:`.
    for (line, col, arg) in rawcode_arguments(ws, id) {
        locations.push(Location { block: None,
            id: String::new(),
            range: lines.range(text, line, col + 1, col + 5),
            name: arg.code,
            kind: SymbolKind::Constant,
            container: format!("object:{}", arg.kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(",")),
        });
    }
    // A link in a text (`http://...`): to it.
    for (n, line, m) in markup(text) {
        if m.kind == parser_rs::markup::MarkupKind::Link {
            let url: String = line.chars().skip(m.start).take(m.end - m.start).collect();
            locations.push(Location { block: None, id: url.clone(), range: lines.range(text, n, m.start + 1, m.end + 1), name: url, kind: SymbolKind::Constant, container: "url".into() });
        }
    }
    Answer { locations, text: String::new() }
}

/// The game's markup in `text` (`parser_rs::markup`), each with its line
/// (from 1) and that line's text; lines without `|`, `%` or `:` skipped.
fn markup(text: &str) -> impl Iterator<Item = (usize, &str, parser_rs::markup::Markup)> {
    parser_rs::lines::lines(text)
        .enumerate()
        .filter(|(_, l)| l.contains(['|', '%', ':']))
        .flat_map(|(i, l)| parser_rs::markup::scan(l).into_iter().map(move |m| (i + 1, l, m)))
}

/// The colors of `text`'s color codes (`|cAARRGGBB`), for the color
/// picker: `[line, character, endLine, endCharacter, r, g, b, a]`, lines
/// from 0, characters UTF-16.
pub fn markup_colors(text: &str) -> Vec<String> {
    markup(text)
        .filter_map(|(n, line, m)| {
            let parser_rs::markup::MarkupKind::Color(c) = m.kind else { return None };
            let utf16 = |k: usize| line.chars().take(k).map(char::len_utf16).sum::<usize>();
            let [a, r, g, b] = c.to_be_bytes();
            Some(format!("[{},{},{},{},{r},{g},{b},{a}]", n - 1, utf16(m.start), n - 1, utf16(m.end)))
        })
        .collect()
}

/// In a frame file, in a string (typed or not: an open `"` before the
/// cursor on its line; strings have no escapes): every frame and key the
/// file sees, once each, the project's over the game's. Nothing elsewhere.
fn frame_completion(ws: &Workspace, id: &str, pos: Position) -> Answer {
    let Some((doc, _)) = ws.file(id) else {
        return Answer::default();
    };
    let text = doc.text.as_str();
    let lines = doc.lines();
    let range = if doc.language == crate::document::Language::Fdf {
        match fdf_string_at(text, &lines, pos) {
            Some(range) => range,
            None => return Answer::default(),
        }
    } else {
        // Code: the string literal the cursor is in.
        let line = pos.line as usize + 1;
        let col = lines.column(text, pos);
        match ws.literals(id).iter().find(|l| l.span.start_line == line && l.span.start_col <= col && col <= l.span.end_col) {
            Some(l) => lines.range(text, line, l.span.start_col, l.span.end_col),
            None => return name_completion(ws, id, pos),
        }
    };
    let mut found: Vec<(&str, &Occurrence)> = ws
        .scope(id)
        .flat_map(|(fid, _, symbols)| symbols.iter().map(move |o| (fid, o)))
        .filter(|(_, o)| o.declaration && o.scope == Scope::Data)
        .collect();
    found.sort_by_key(|(fid, o)| (o.name.as_str(), ws.is_game(fid), *fid, o.line));
    found.dedup_by(|a, b| a.1.name == b.1.name);
    let locations = found
        .into_iter()
        .map(|(fid, o)| Location { block: None,
            id: fid.to_string(),
            range,
            name: o.name.clone(),
            kind: o.kind,
            container: std::path::Path::new(fid).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        })
        .collect();
    Answer { locations, text: String::new() }
}

/// The words of a language that start a statement or join an expression,
/// for completion.
fn keywords(language: crate::document::Language) -> &'static [&'static str] {
    use crate::document::Language as L;
    match language {
        L::Jass => &[
            "function", "takes", "returns", "nothing", "endfunction", "local", "set", "call", "if", "then", "elseif", "else", "endif", "loop",
            "exitwhen", "endloop", "return", "and", "or", "not", "true", "false", "null", "constant", "native", "type", "extends", "array",
            "globals", "endglobals", "library", "endlibrary", "requires", "initializer", "scope", "endscope", "struct", "endstruct", "method",
            "endmethod", "static", "private", "public", "this", "thistype", "module", "endmodule", "implement", "interface", "endinterface",
            "integer", "real", "boolean", "string", "handle", "code",
        ],
        L::Zinc => &[
            "library", "requires", "function", "method", "struct", "module", "interface", "static", "private", "public", "if", "else", "while",
            "for", "do", "break", "return", "true", "false", "null", "this", "thistype", "integer", "real", "boolean", "string", "handle", "code", "nothing",
        ],
        L::Lua => &["function", "local", "end", "if", "then", "elseif", "else", "for", "in", "do", "while", "repeat", "until", "return", "break", "and", "or", "not", "true", "false", "nil"],
        L::AngelScript => &[
            "void", "int", "uint", "float", "double", "bool", "string", "auto", "const", "class", "interface", "enum", "namespace", "funcdef",
            "if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue", "return", "true", "false", "null", "cast",
            "private", "protected", "override", "final", "and", "or", "not",
        ],
        _ => &[],
    }
}

/// Completion of a name in code (not in a string or a comment): what the
/// file sees (its project's declarations and the game's scripts it's run
/// with, `Workspace::scope`; a `public` one outside its namespace by its
/// outer name), the locals and parameters of the function the cursor is
/// in, declared by its line, and the language's keywords. Each a location
/// of its declaration (a keyword: no file), its declaration's line as the
/// container; the text `names` says what they are.
fn name_completion(ws: &Workspace, id: &str, pos: Position) -> Answer {
    use crate::document::Language as L;
    let Some((doc, own)) = ws.file(id) else { return Answer::default() };
    if !matches!(doc.language, L::Jass | L::Zinc | L::Lua | L::AngelScript) {
        return Answer::default();
    }
    let lines = doc.lines();
    let line = pos.line as usize + 1;
    // In a comment: nothing.
    let before: String = lines.line(&doc.text, pos.line as usize).chars().take(lines.column(&doc.text, pos) - 1).collect();
    let comment = if doc.language == L::Lua { "--" } else { "//" };
    let mut quoted = false;
    let mut prev = ' ';
    for c in before.chars() {
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && format!("{prev}{c}") == comment {
            return Answer::default();
        }
        prev = c;
    }
    let here = own.iter().filter(|o| o.declaration && o.line <= line).map(|o| o.namespace.as_str()).next_back().unwrap_or("");
    // The function the cursor's in: the innermost block of one around it.
    let blocks = ws.blocks(id);
    let function = blocks.and_then(|b| b.function_at(own, line));
    // The file's libraries and scopes, each its lines: a `private` name is
    // its innermost one's alone.
    let libraries: Vec<(usize, usize)> = own
        .iter()
        .filter(|o| o.declaration && matches!(o.kind, SymbolKind::Library | SymbolKind::Namespace))
        .filter_map(|o| blocks?.end(o).map(|end| (o.line, end)))
        .collect();
    let private_here = |at: usize| {
        libraries.iter().filter(|(a, b)| *a <= at && at <= *b).max_by_key(|(a, _)| *a).is_some_and(|(a, b)| *a <= line && line <= *b)
    };
    let mut found: Vec<(&str, &Document, &Occurrence, String)> = Vec::new();
    for (fid, d, symbols) in ws.scope(id) {
        for o in symbols.iter().filter(|o| o.declaration && o.scope != Scope::Data) {
            let name = if o.kind.is_local() {
                // Its function's own, declared by the cursor's line.
                let inside = fid == id && function.is_some_and(|(a, b)| a <= o.line && o.line <= b) && o.line <= line;
                if !inside {
                    continue;
                }
                o.name.clone()
            } else if matches!(o.scope, Scope::Local(_)) {
                // `private`: only inside its library or scope.
                if fid != id || !private_here(o.line) {
                    continue;
                }
                o.name.clone()
            } else {
                match &o.public {
                    Some(outer) if !here.starts_with(o.namespace.as_str()) || o.namespace.is_empty() => outer.clone(),
                    _ => o.name.clone(),
                }
            };
            found.push((fid, d, o, name));
        }
    }
    // One per name: the project's over the game's.
    found.sort_by(|a, b| (&a.3, ws.is_game(a.0), a.0, a.2.line).cmp(&(&b.3, ws.is_game(b.0), b.0, b.2.line)));
    found.dedup_by(|a, b| a.3 == b.3);
    let mut out = Out::default();
    for (fid, d, o, name) in found {
        out.push(fid, d, o);
        let l = out.locations.last_mut().expect("just pushed");
        l.container = d.lines().line(&d.text, o.line - 1).trim().to_string();
        l.name = name;
    }
    for k in keywords(doc.language) {
        if !out.locations.iter().any(|l| l.name == *k) {
            out.locations.push(Location { block: None, id: String::new(), range: Range::default(), name: k.to_string(), kind: SymbolKind::Constant, container: String::new() });
        }
    }
    Answer { locations: out.locations, text: "names".into() }
}

/// In a frame file, the text of the string at `pos` (typed or not: an
/// open `"` before it on its line; strings have no escapes), outside
/// comments.
fn fdf_string_at(text: &str, lines: &LineIndex, pos: Position) -> Option<Range> {
    let line_text = lines.line(text, pos.line as usize);
    let col = lines.column(text, pos);
    let chars: Vec<char> = line_text.chars().collect();
    let before = &chars[..(col - 1).min(chars.len())];
    // In a comment, or not in a string: nothing.
    let code_end = line_text.find("//").map_or(chars.len(), |b| line_text[..b].chars().count());
    if before.len() > code_end || before.iter().filter(|c| **c == '"').count() % 2 == 0 {
        return None;
    }
    let start = before.iter().rposition(|c| *c == '"').expect("an odd count") + 2;
    let end = chars[before.len()..].iter().position(|c| *c == '"').map_or(chars.len(), |i| before.len() + i) + 1;
    Some(lines.range(text, pos.line as usize + 1, start, end))
}

/// Path completion and links in a manifest; nothing for any other file.
fn manifest_paths(ws: &Workspace, kind: QueryKind, id: &str, pos: Position) -> Answer {
    let Some((doc, _)) = ws.file(id) else {
        return Answer::default();
    };
    let Some(root) = doc.path.as_deref().filter(|p| crate::project::is_manifest(p)).and_then(|p| p.parent()) else {
        return Answer::default();
    };
    let text = doc.text.as_str();
    let lines = doc.lines();
    let location = |id: &std::path::Path, range: Range, name: String, container: &str| Location { block: None,
        id: id.to_string_lossy().into_owned(),
        range,
        name,
        kind: SymbolKind::Namespace,
        container: container.to_string(),
    };
    let locations = if kind == QueryKind::PathLinks {
        crate::paths::links(root, text)
            .into_iter()
            .map(|l| location(&l.target, lines.range(text, l.line, l.col, l.end_col), String::new(), "folder"))
            .collect()
    } else {
        let line = pos.line as usize + 1;
        let col = lines.column(text, pos);
        match crate::paths::complete(root, text, line, col) {
            Some(c) => {
                let range = lines.range(text, c.line, c.col, c.end_col);
                c.entries
                    .into_iter()
                    .map(|e| location(&e.path, range, e.name, if e.is_dir { "folder" } else { "file" }))
                    .collect()
            }
            None => Vec::new(),
        }
    };
    Answer { locations, text: String::new() }
}

/// One place in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub id: String,
    pub range: Range,
    pub name: String,
    pub kind: SymbolKind,
    /// The namespace a declaration lives in (`A::B`); empty for the
    /// global one and for anything that isn't a declaration.
    pub container: String,
    /// A declaration's whole block (a function from `function` to
    /// `endfunction`), for the outline and sticky scroll: `None` for a
    /// name alone.
    pub block: Option<Range>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answer {
    pub locations: Vec<Location>,
    /// Markdown for a hover; for a rename, why it was refused (empty when
    /// it's fine).
    pub text: String,
}

/// The most symbols a workspace search returns.
const MAX_SEARCH: usize = 1000;

/// The most declarations a hover shows.
const MAX_HOVER: usize = 5;

/// The hover of a `//! runtextmacro` line of a file read through its
/// textmacros: the macro, where it's defined, and the lines it makes.
fn macro_hover(ws: &Workspace, id: &str, pos: Position) -> Option<String> {
    let e = ws.expansion(id)?;
    let (doc, _) = ws.file(id)?;
    let line = pos.line as usize + 1;
    let text = parser_rs::lines::line(&doc.text, line)?;
    if !text.trim_start().strip_prefix("//!")?.trim_start().starts_with("runtextmacro") {
        return None;
    }
    // The expansions used on this line (the outermost: its own).
    let used: Vec<usize> = e.map.expansions.iter().enumerate().filter(|(_, x)| x.parent.is_none() && x.used.file == e.me && x.used.line == line).map(|(k, _)| k).collect();
    let k = *used.first()?;
    let x = &e.map.expansions[k];
    // The lines it makes: those whose pieces it (or one inside it) put there.
    let made: Vec<&str> = parser_rs::lines::lines(&e.map.text)
        .enumerate()
        .filter(|(i, _)| e.map.pieces.iter().filter(|p| p.line == i + 1).any(|p| e.map.chain(p.expansion).last().is_some_and(|o| std::ptr::eq(*o, x))))
        .map(|(_, l)| l)
        .collect();
    let file = std::path::Path::new(&x.defined.file).file_name().map_or(x.defined.file.clone(), |n| n.to_string_lossy().into_owned());
    Some(format!("textmacro **{}** ({file}:{}) makes:\n\n```jass\n{}\n```", x.name, x.defined.line, made.join("\n")))
}

pub fn answer(ws: &Workspace, kind: QueryKind, id: &str, pos: Position, query: &str) -> Answer {
    // A `TRIGSTR_<n>`, in any file: its text from the map's string table.
    if kind == QueryKind::Hover
        && let Some(text) = crate::trigstr::hover(ws, id, pos)
    {
        return Answer { locations: Vec::new(), text };
    }
    let mut out = Out::default();
    match kind {
        QueryKind::PrepareRename => return crate::rename::prepare(ws, id, pos),
        QueryKind::Rename => return crate::rename::rename(ws, id, pos, query),
        // Expand Macro: the file as its textmacros make it.
        QueryKind::Content if query == "expanded" => {
            let text = match (ws.expansion(id), ws.file(id)) {
                (Some(e), _) => e.map.text.clone(),
                (None, Some((doc, _))) => doc.text.clone(),
                (None, None) => String::new(),
            };
            return Answer { locations: Vec::new(), text };
        }
        // A file of code's main and config beside the build's (`merge`),
        // and the file with the merged text put back (`merge apply`, the
        // text after the line): JSON, `{left, right}`, `{text}` or `{error}`.
        // A line broken after the line at `pos` (`close`): what's left open
        // there closed (the language's `blocks::close_after`: JASS's,
        // Zinc's, AngelScript's, Lua's): JSON, the closer (`endloop`, `}`,
        // `end` ...) and what the opener's line lacks (`then`, `do`) with
        // its 0-based column (codepoints); or nothing.
        QueryKind::Content if query == "close" => {
            // The file's blocks as of its analysis (queries are answered
            // after it): worked out once a version, not a keystroke.
            let text = ws.file(id).and_then(|(doc, _)| {
                let line = pos.line as usize + 1;
                let dialect = crate::analysis::jass_dialect(doc, ws.settings(id));
                let fresh;
                let blocks = match ws.blocks(id).filter(|b| b.version == doc.version) {
                    Some(b) => &b.closing,
                    None => {
                        fresh = crate::blocks::closing(&doc.text, doc.language, dialect);
                        &fresh
                    }
                };
                let here = parser_rs::lines::lines(&doc.text).nth(line - 1).unwrap_or("");
                let c = match doc.language {
                    Language::Jass => jass_rs::blocks::close_after(blocks, here, dialect, line),
                    Language::Zinc => zinc_rs::blocks::close_after(blocks, line),
                    Language::AngelScript => as_rs::blocks::close_after(blocks, line),
                    Language::Lua => lua_rs::blocks::close_after(blocks, here, line),
                    _ => None,
                }?;
                let (at, insert) = c.insert.map_or((None, None), |(col, text)| (Some(col - 1), Some(text)));
                Some(serde_json::json!({"closer": c.closer, "at": at, "insert": insert}).to_string())
            });
            return Answer { locations: Vec::new(), text: text.unwrap_or_default() };
        }
        QueryKind::Content if query == "merge" => {
            let v = match ws.merge_views(id) {
                Ok((left, right)) => serde_json::json!({"left": left, "right": right}),
                // A root's war3map.j: with the manifest, to move it into
                // the project's code (`move`).
                Err(e) => match ws.map_script_manifest(id) {
                    Some(m) => serde_json::json!({"error": e, "move": m.to_string_lossy()}),
                    None => serde_json::json!({"error": e}),
                },
            };
            return Answer { locations: Vec::new(), text: v.to_string() };
        }
        QueryKind::Content if query.starts_with("merge apply\n") => {
            let v = match ws.merge_apply(id, &query["merge apply\n".len()..]) {
                Ok(text) => serde_json::json!({"text": text}),
                Err(e) => serde_json::json!({"error": e}),
            };
            return Answer { locations: Vec::new(), text: v.to_string() };
        }
        // Move to File, Extract Function, Extract Local, Inline (`refactor`).
        QueryKind::Content if query == "movable" || query.starts_with("move") || query.starts_with("extract") || query.starts_with("inline") || query == "inlinable" => {
            return Answer { locations: Vec::new(), text: crate::refactor::answer(ws, id, pos, query).unwrap_or_default() };
        }
        QueryKind::Content => {
            let text = match ws.file(id) {
                Some((doc, _)) => doc.text.clone(),
                None => crate::map::text(std::path::Path::new(id)).unwrap_or_default(),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::Completion => return frame_completion(ws, id, pos),
        QueryKind::Format => return crate::format::format(ws, id, pos, query),
        QueryKind::Fix => return crate::fix::fix(ws, id),
        QueryKind::Actions => {
            let to = query.trim().parse::<u32>().unwrap_or(pos.line).max(pos.line);
            return Answer { locations: Vec::new(), text: crate::fix::actions(ws, id, pos.line, to) };
        }
        QueryKind::SignatureHelp => return Answer { locations: Vec::new(), text: signature_help(ws, id, pos) },
        QueryKind::Folding => {
            // As of the last analysis; the text changed since (being typed:
            // its lines moved), worked out of it now.
            let text = ws.file(id).map_or(String::new(), |(doc, _)| {
                let fresh;
                let folds = match ws.blocks(id).filter(|b| b.version == doc.version) {
                    Some(b) => &b.folds,
                    None => {
                        fresh = crate::blocks::folds(&doc.text, doc.language, crate::analysis::jass_dialect(doc, ws.settings(id)));
                        &fresh
                    }
                };
                folds.iter().map(|(a, b)| format!("{} {}\n", a - 1, b - 2)).collect()
            });
            return Answer { locations: Vec::new(), text };
        }
        // The server answers it, with the project's names (`object_names`).
        QueryKind::ObjectNames | QueryKind::AiCondition => return Answer::default(),
        // Anywhere but a manifest: paths to the files the file sees.
        QueryKind::PathLinks if !ws.file(id).and_then(|(d, _)| d.path.as_deref()).is_some_and(crate::project::is_manifest) => return file_links(ws, id),
        QueryKind::PathCompletion | QueryKind::PathLinks => return manifest_paths(ws, kind, id, pos),
        QueryKind::SlkTable | QueryKind::SlkSetCell => {
            let Some((doc, _)) = ws.file(id).filter(|(d, _)| d.language == crate::document::Language::Slk) else {
                return Answer::default();
            };
            let text = match kind {
                QueryKind::SlkTable => crate::sheet::table(doc),
                _ => crate::sheet::set_cell(doc, pos.line, pos.character, query),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::InlayHints if ws.file(id).and_then(|(d, _)| d.path.as_deref()).is_some_and(crate::customtext::is_custom_text_file) => {
            let (doc, _) = ws.file(id).expect("just checked");
            return Answer { locations: Vec::new(), text: crate::customtext::hints(&doc.text, pos.line, pos.character) };
        }
        QueryKind::InlayHints if ws.file(id).is_some_and(|(d, _)| crate::analysis::has_settings(d.language)) => {
            let (doc, _) = ws.file(id).expect("just checked");
            return Answer { locations: Vec::new(), text: crate::analysis::stray_settings(doc, pos.line, pos.character) };
        }
        QueryKind::InlayHints => {
            let text = match (ws.object_text(id), ws.names_text(id)) {
                (Some((doc, meta)), _) => crate::objects::hints(doc, pos.line, pos.character, meta),
                (None, Some((doc, names, usage))) => match doc.path.as_deref() {
                    Some(path) => crate::hints::hints(doc, path, names, usage, pos.line, pos.character),
                    None => "[]".into(),
                },
                (None, None) => "[]".into(),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::Txt2Html => {
            let text = match ws.file(id).filter(|(d, _)| d.language == crate::document::Language::Txt2) {
                Some((doc, _)) => {
                    format!("<style>{}</style>\n{}", txt2_rs::html::STYLE, txt2_rs::html::render(doc.txt2()))
                }
                None => String::new(),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::TriggerExtract => {
            // `jass`: the triggers made JASS, else `.trg` files.
            let wct = ws.custom_script_beside(id).map(|(_, t)| t);
            let text = match ws.names_text(id).filter(|(d, _, _)| d.path.as_deref().is_some_and(crate::triggers::is_trigger_file)) {
                Some((doc, names, _)) if query.trim() == "jass" => crate::triggers::extract_jass(doc, wct.as_deref(), &names.trigger_ui),
                Some((doc, _, _)) => crate::triggers::extract(doc, wct.as_deref()),
                None => "{\"error\":\"not the text of triggers (.wtg)\"}".into(),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::TriggerJass | QueryKind::TriggerLua | QueryKind::TriggerAngelScript => {
            let Some((doc, names, _)) = ws.names_text(id).filter(|(d, _, _)| d.path.as_deref().is_some_and(crate::triggers::has_call_values)) else {
                return Answer::default();
            };
            let jass = if doc.path.as_deref().is_some_and(crate::triggers::is_trigger_file) {
                crate::triggers::wtg_jass(&doc.text, query.trim().parse().unwrap_or(0), names)
            } else {
                crate::triggers::jass(doc, id, names, &project_variables(ws, id))
            };
            let script = match kind {
                QueryKind::TriggerLua => wc3_build::jass::Script::Lua,
                QueryKind::TriggerAngelScript => wc3_build::jass::Script::AngelScript,
                _ => return Answer { locations: Vec::new(), text: jass },
            };
            // The game's scripts the trigger runs with, as its project sees them.
            let game = |which: crate::game::Script| ws.scope(id).find(|(fid, _, _)| crate::game::Script::of(std::path::Path::new(fid)) == Some(which)).map(|(_, d, _)| d.text.as_str()).unwrap_or_default();
            let text = crate::triggers::converted(&jass, script, game(crate::game::Script::Common), game(crate::game::Script::Blizzard));
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::TriggerIcons => {
            let text = match ws.names_text(id).filter(|(d, _, _)| d.path.as_deref().is_some_and(crate::triggers::has_call_values)) {
                Some((_, names, _)) => crate::triggers::icons(names),
                None => "{}".into(),
            };
            return Answer { locations: Vec::new(), text };
        }
        // The text of a map's triggers (`.wtg`): its tree, and the trigger
        // picked in it as a trigger of its own (`triggers::wtg_view`).
        QueryKind::TriggerView | QueryKind::TriggerEdit | QueryKind::TriggerChoices | QueryKind::TriggerCatalog
            if ws.file(id).is_some_and(|(d, _)| d.path.as_deref().is_some_and(crate::triggers::is_trigger_file)) =>
        {
            let Some((doc, names, _)) = ws.names_text(id) else {
                return Answer::default();
            };
            let ui = &names.trigger_ui;
            // The map's custom script beside it: the code of its triggers of custom text.
            let wct = ws.custom_script_beside(id);
            let text = match kind {
                QueryKind::TriggerView => crate::triggers::wtg_view(&doc.text, pos.line as usize, names, wct.as_ref().map(|(_, t)| t.as_str())),
                QueryKind::TriggerEdit if pos.character == crate::triggers::map_op::CONVERT => {
                    let nth = query.split('\n').next().unwrap_or("").trim().parse().unwrap_or(0);
                    crate::triggers::convert_wtg(&doc.text, nth, ui, wct.as_ref().map(|(_, t)| t.as_str()))
                }
                QueryKind::TriggerEdit => crate::triggers::wtg_edit(&doc.text, pos.character, pos.line as usize, query, ui, wct.as_ref().map(|(_, t)| t.as_str())),
                QueryKind::TriggerChoices => crate::triggers::wtg_choices(&doc.text, pos.line as usize, query, ui),
                _ => crate::triggers::catalog(pos.character, ui),
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::TriggerChoices | QueryKind::TriggerCatalog => {
            let Some((doc, names, _)) = ws.names_text(id).filter(|(d, _, _)| d.path.as_deref().is_some_and(crate::triggers::is_trg_file)) else {
                return Answer::default();
            };
            let text = if kind == QueryKind::TriggerCatalog {
                crate::triggers::catalog(pos.character, &names.trigger_ui)
            } else {
                crate::triggers::choices(&doc.text, pos.line as usize, query, &names.trigger_ui, &project_variables(ws, id))
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::TriggerView | QueryKind::TriggerEdit => {
            let Some((doc, names, _)) = ws.names_text(id).filter(|(d, _, _)| d.path.as_deref().is_some_and(crate::triggers::is_trg_file)) else {
                return Answer::default();
            };
            let text = match kind {
                QueryKind::TriggerView => {
                    let project = ws.project_triggers(id);
                    let triggers = project.triggers.with_mine(id, doc.trigger());
                    crate::triggers::view(doc, names, &variables_with(ws, id, &project), &triggers)
                }
                _ if pos.character == crate::triggers::map_op::CONVERT => {
                    let path = doc.path.as_deref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    crate::triggers::convert_trg(doc, &path, &project_variables(ws, id), &names.trigger_ui)
                }
                _ => {
                    // The project's other files: a variable's uses, renamed or checked.
                    let others = ws.scope(id).filter(|(fid, _, _)| *fid != id && !ws.is_game(fid)).map(|(fid, d, names)| (fid, d, names)).collect();
                    let project = crate::triggers::Project { me: id, others };
                    crate::triggers::edit_in(&doc.text, pos.character, pos.line as usize, query, &names.trigger_ui, &project)
                }
            };
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::Colors if ws.file(id).is_some_and(|(d, _)| d.language == Language::Jass) => {
            let mut colors: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&code_colors(ws, id)).unwrap_or_default().iter().map(|v| v.to_string()).collect();
            colors.extend(ws.file(id).map(|(d, _)| markup_colors(&d.text)).unwrap_or_default());
            return Answer { locations: Vec::new(), text: format!("[{}]", colors.join(",")) };
        }
        // A text's color codes (`|cAARRGGBB`).
        QueryKind::Colors if ws.file(id).is_some_and(|(d, _)| d.language == Language::Bni && !d.path.as_deref().is_some_and(crate::hints::has_colors)) => {
            let (doc, _) = ws.file(id).expect("just checked");
            return Answer { locations: Vec::new(), text: format!("[{}]", markup_colors(&doc.text).join(",")) };
        }
        QueryKind::Colors => {
            let text = match ws.file(id) {
                Some((doc, _)) => match doc.path.as_deref().filter(|p| crate::hints::has_colors(p)) {
                    Some(path) => crate::hints::colors_of(&doc.text, doc.lines(), doc.bni(), path),
                    None => "[]".into(),
                },
                None => "[]".into(),
            };
            return Answer { locations: Vec::new(), text };
        }
        // A manifest's section or setting: what it is.
        QueryKind::Hover if ws.file(id).and_then(|(d, _)| d.path.as_deref()).is_some_and(crate::project::is_manifest) => {
            let (doc, _) = ws.file(id).expect("just checked");
            return Answer { locations: Vec::new(), text: crate::manifest_keys::hover(&doc.text, pos.line, pos.character).unwrap_or_default() };
        }
        // A `//! runtextmacro`: what it makes.
        QueryKind::Hover if macro_hover(ws, id, pos).is_some() => {
            return Answer { locations: Vec::new(), text: macro_hover(ws, id, pos).unwrap_or_default() };
        }
        QueryKind::Hover if ws.object_text(id).is_some() => {
            let (doc, meta) = ws.object_text(id).expect("just checked");
            let text = crate::objects::hover(doc, pos, meta).unwrap_or_default();
            return Answer { locations: Vec::new(), text };
        }
        QueryKind::Definition | QueryKind::References | QueryKind::Hover => {
            ws.note_context(id);
            let Some(target) = at(ws, id, pos) else {
                return Answer::default();
            };
            let mut found = matches(ws, id, target);
            if kind != QueryKind::References {
                found.retain(|(_, _, o)| o.declaration);
            }
            // A call of an overloaded function (jass-vm): the overload
            // its arguments fit, as a build chooses it.
            if kind != QueryKind::References
                && found.len() > 1
                && !target.declaration
                && let Some(params) = ws.called_overload(id, &target.name, target.line, target.col)
            {
                let chosen: Vec<_> = found.iter().filter(|(fid, _, o)| ws.declared_params(fid, &o.name, o.line).as_ref() == Some(&params)).cloned().collect();
                if !chosen.is_empty() {
                    found = chosen;
                }
            }
            if kind == QueryKind::Hover {
                return Answer { locations: Vec::new(), text: hover(ws, target, &found) };
            }
            for (id, doc, o) in found {
                out.push(id, doc, o);
            }
        }
        QueryKind::DocumentSymbols => {
            if let Some((doc, symbols)) = ws.file(id) {
                let lines = doc.lines();
                for o in symbols.iter().filter(|o| o.declaration && !o.kind.is_local()) {
                    out.push(id, doc, o);
                    // Its block, from its line's start to its end line's end.
                    if let Some(end) = ws.blocks(id).and_then(|b| b.end(o)) {
                        let last = lines.line(&doc.text, end - 1).chars().count();
                        let start = Position::new(o.line as u32 - 1, 0);
                        let stop = lines.range(&doc.text, end, last + 1, last + 1).end;
                        out.locations.last_mut().expect("just pushed").block = Some(Range::new(start, stop));
                    }
                }
            }
        }
        QueryKind::WorkspaceSymbols => {
            let query = query.to_lowercase();
            let mut found: Vec<(&str, &Document, &Occurrence)> = ws
                .all_files()
                .flat_map(|(id, doc, symbols)| symbols.iter().map(move |o| (id, doc, o)))
                .filter(|(_, _, o)| {
                    o.declaration && !o.kind.is_local() && o.name.to_lowercase().contains(&query)
                })
                .collect();
            found.sort_by(|a, b| (&a.2.name, a.0, a.2.line).cmp(&(&b.2.name, b.0, b.2.line)));
            for (id, doc, o) in found.into_iter().take(MAX_SEARCH) {
                out.push(id, doc, o);
            }
        }
    }
    out.finish()
}

/// The occurrence under the cursor.
pub fn at<'a>(ws: &'a Workspace, id: &str, pos: Position) -> Option<&'a Occurrence> {
    let (doc, symbols) = ws.file(id)?;
    let col = doc.lines().column(&doc.text, pos);
    let line = pos.line as usize + 1;
    // A cursor between two names (`a+b` at `+`) is on both: prefer the one
    // it's inside.
    symbols
        .iter()
        .filter(|o| o.covers(line, col))
        .min_by_key(|o| (o.end_col == col) as u8)
}

/// Every occurrence of `target`'s symbol that `id` sees (see
/// `Workspace::scope`), sorted by file and position. Declared in another
/// AngelScript file: what that one sees too (it may be in modules `id`
/// isn't in: a file two scripts include).
pub fn matches<'a>(ws: &'a Workspace, id: &'a str, target: &Occurrence) -> Vec<(&'a str, &'a Document, &'a Occurrence)> {
    let mut found = matches_seen(ws, id, target);
    if ws.file(id).is_some_and(|(d, _)| d.language == crate::document::Language::AngelScript) && !matches!(target.scope, Scope::Local(_)) {
        let mut asked: HashSet<&str> = HashSet::from([id]);
        let declared: Vec<(&str, &Occurrence)> = found.iter().filter(|(fid, d, o)| o.declaration && d.language == crate::document::Language::AngelScript && !ws.is_game(fid)).map(|(fid, _, o)| (*fid, *o)).collect();
        for (fid, o) in declared {
            if asked.insert(fid) {
                found.extend(matches_seen(ws, fid, o));
            }
        }
        found.sort_by_key(|(id, _, o)| (*id, o.line, o.col));
        found.dedup_by_key(|(id, _, o)| (*id, o.line, o.col));
    }
    found
}

/// The namespace AngelScript has JASS's natives and their constants in.
const JASS: &str = "Jass";

/// Is the file the natives' (`common.j`, `common.ai`)?
fn is_natives(id: &str) -> bool {
    use crate::game::Script;
    matches!(Script::of(std::path::Path::new(id)), Some(Script::Common | Script::Ai))
}

fn matches_seen<'a>(ws: &'a Workspace, id: &'a str, target: &Occurrence) -> Vec<(&'a str, &'a Document, &'a Occurrence)> {
    let mut found: Vec<(&str, &Document, &Occurrence)> = match target.scope {
        Scope::Local(_) => ws
            .file(id)
            .into_iter()
            .flat_map(|(doc, symbols)| symbols.iter().map(move |o| (id, doc, o)))
            .filter(|(_, _, o)| o.same_symbol(target))
            .collect(),
        // A struct's member (vJASS): by name across the files `id` sees,
        // of the same struct, as far as what each is of is told (the type
        // it's on, the struct that declares it: `Workspace::member_owner`;
        // an interface's and a struct's implementing it are one); one
        // whose type isn't told is any of the name.
        Scope::Member => {
            let types = ws.types_seen(id);
            let owner = |o: &Occurrence| (!o.namespace.is_empty()).then(|| jass_rs::names::member_owner(&types, &o.namespace, &o.name)).flatten();
            let mine = owner(target);
            ws.scope(id)
                .flat_map(|(id, doc, symbols)| symbols.iter().map(move |o| (id, doc, o)))
                .filter(|(_, _, o)| o.same_symbol(target))
                .filter(|(_, _, o)| match (&mine, owner(o)) {
                    (Some(a), Some(b)) => jass_rs::names::related_owners(&types, a, &b),
                    _ => true,
                })
                .collect()
        }
        // A data format's names (FDF's frames): by name across the files
        // `id` sees.
        Scope::Data => ws
            .scope(id)
            .flat_map(|(id, doc, symbols)| symbols.iter().map(move |o| (id, doc, o)))
            .filter(|(_, _, o)| o.same_symbol(target))
            .collect(),
        Scope::Project => {
            // The namespaces that declare the name, to resolve every
            // occurrence of it against.
            let declared: HashSet<&str> = ws
                .scope(id)
                .flat_map(|(_, _, symbols)| symbols)
                .filter(|o| o.declaration && o.same_symbol(target))
                .map(|o| o.namespace.as_str())
                .collect();
            // A native in AngelScript: `Jass::X` (its types global), where
            // JASS has the name global.
            let native = !declared.contains(JASS) && ws.scope(id).any(|(fid, _, symbols)| is_natives(fid) && symbols.iter().any(|o| o.declaration && o.kind != SymbolKind::Type && o.same_symbol(target)));
            // (Global too: an AngelScript file's own of the name.)
            let own = native && ws.scope(id).any(|(_, doc, symbols)| doc.language == crate::document::Language::AngelScript && symbols.iter().any(|o| o.declaration && o.namespace.is_empty() && o.same_symbol(target)));
            let resolve = |doc: &Document, o: &Occurrence, shown: &dyn Fn(&str, usize) -> Vec<String>| {
                let is_as = doc.language == crate::document::Language::AngelScript;
                if native && !is_as {
                    return JASS.to_string();
                }
                let found = o.resolve_with(|ns| if native && ns.is_empty() { own } else { declared.contains(ns) || (native && ns == JASS) }, |ns| shown(ns, o.line));
                // (Written without `Jass::`: an error, the native meant.)
                if native && !own && found.is_empty() { JASS.to_string() } else { found }
            };
            let Some((doc, _)) = ws.file(id) else { return Vec::new() };
            let namespace = resolve(doc, target, &ws.shown_namespaces(id));
            let mut found = Vec::new();
            for (id, doc, symbols) in ws.scope(id) {
                let mut same = symbols.iter().filter(|o| o.same_symbol(target)).peekable();
                if same.peek().is_none() {
                    continue;
                }
                let shown = ws.shown_namespaces(id);
                found.extend(same.filter(|o| resolve(doc, o, &shown) == namespace).map(|o| (id, doc, o)));
            }
            found
        }
    };
    found.sort_by_key(|(id, _, o)| (*id, o.line, o.col));
    found
}

/// The declaration lines, as code in the file's language, each with the
/// file and line it's from. A name with no declaration in the project
/// (a native from a `common.j` that isn't part of it, say) says so.
fn hover(ws: &Workspace, target: &Occurrence, decls: &[(&str, &Document, &Occurrence)]) -> String {
    // A data format's string that names nothing is just a string.
    if decls.is_empty() && target.scope == Scope::Data {
        return String::new();
    }
    if decls.is_empty() {
        let mut text = format!("{} `{}`\n\n*not declared in the project*", target.kind.as_str(), target.name);
        text += &site_link(&target.name);
        return text;
    }
    let mut parts = Vec::new();
    for (id, doc, o) in decls.iter().take(MAX_HOVER) {
        let lines = doc.lines();
        let line = squeezed(lines.line(&doc.text, o.line - 1));
        let file = std::path::Path::new(id).file_name().map_or(*id, |n| n.to_str().unwrap_or(id));
        let place = if o.namespace.is_empty() {
            format!("{file}:{}", o.line)
        } else {
            format!("{file}:{}, in `{}`", o.line, o.namespace)
        };
        let mut part = format!("```{}\n{line}\n```\n*{place}*", doc.language.id());
        // Its doc comment (jassdoc's format, `jass_rs::doc`), a JASS one's.
        let described = (doc.language == Language::Jass).then(|| jass_rs::doc::comment_above(&doc.text, o.line).map(|c| jass_rs::doc::parse(&c))).flatten().filter(|d| !d.is_empty());
        if let Some(d) = described {
            part += &format!("\n\n{}", d.markdown());
        }
        if ws.is_game(id) {
            part += &site_link(&o.name);
        }
        // The same declaration by another way (a script's copy): once.
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if decls.len() > MAX_HOVER {
        parts.push(format!("*and {} more declarations*", decls.len() - MAX_HOVER));
    }
    parts.join("\n\n---\n\n")
}

/// A line with its runs of spaces and tabs made one space, outside strings:
/// a declaration written in columns (UjAPI's `native Name\t\t\ttakes ...`).
fn squeezed(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let (mut quoted, mut escaped) = (false, false);
    for c in line.trim().chars() {
        if quoted {
            quoted = escaped || c != '"';
            escaped = c == '\\' && !escaped;
            out.push(c);
        } else if !c.is_whitespace() {
            quoted = c == '"';
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// The game's declaration `name`'s post on warraft.org (its comments,
/// what others found), as a hover's last line; empty when it has none.
fn site_link(name: &str) -> String {
    jass_rs::declarations::post_url(name).map_or(String::new(), |url| format!("\n\n[warraft.org: {name}, comments]({url})"))
}

/// A rawcode literal (`'hfoo'`) passed where a function's doc comment
/// says an object's id goes.
#[derive(Debug, Clone, PartialEq)]
pub struct RawcodeArgument {
    pub code: String,
    pub kinds: Vec<jass_rs::doc::ObjectKind>,
    pub param: String,
    pub function: String,
}

/// The starts (char indexes, at the opening quote) of `line`'s rawcode
/// literals of four characters, outside strings and a `//` comment.
fn rawcode_literals(line: &[char]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            '"' => {
                i += 1;
                while i < line.len() && line[i] != '"' {
                    i += if line[i] == '\\' { 2 } else { 1 };
                }
            }
            '/' if line.get(i + 1) == Some(&'/') => break,
            '\'' => {
                if line.get(i + 5) == Some(&'\'') && line[i + 1..i + 5].iter().all(|c| *c != '\'') {
                    out.push(i);
                    i += 5;
                } else {
                    // Not one: past its closing quote.
                    i += line[i + 1..].iter().position(|c| *c == '\'').map_or(line.len(), |p| p + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The call the literal at `start` is an argument of: the function's name
/// and the argument's index.
fn call_of(line: &[char], start: usize) -> Option<(String, usize)> {
    let (mut depth, mut commas, mut open) = (0i32, 0usize, None);
    let mut in_string = false;
    for i in (0..start).rev() {
        match line[i] {
            '"' => in_string = !in_string,
            _ if in_string => {}
            ')' | ']' => depth += 1,
            '(' | '[' if depth > 0 => depth -= 1,
            '(' => {
                open = Some(i);
                break;
            }
            '[' => return None,
            ',' if depth == 0 => commas += 1,
            _ => {}
        }
    }
    let open = open?;
    let end = (0..open).rev().find(|&i| !line[i].is_whitespace())? + 1;
    let begin = (0..end).rev().find(|&i| !(line[i].is_alphanumeric() || line[i] == '_')).map_or(0, |i| i + 1);
    (begin < end).then(|| (line[begin..end].iter().collect(), commas))
}

/// Signature help at `pos` of code file `id` (JASS, Zinc, Lua,
/// AngelScript): the call it's in (`call_of`, outside a comment), its
/// function's, method's or native's declaration line (its spaces made
/// one, a `{` after it dropped) as the label, each parameter's place in it
/// (UTF-16 offsets: [`parameters`]), the argument the cursor's on, the doc comment (its own, else
/// the game's: the site's base) and each parameter's text. JSON, or empty.
pub fn signature_help(ws: &Workspace, id: &str, pos: Position) -> String {
    let Some((doc, _)) = ws.file(id).filter(|(d, _)| matches!(d.language, Language::Jass | Language::Zinc | Language::Lua | Language::AngelScript)) else {
        return String::new();
    };
    let lua = doc.language == Language::Lua;
    let lines = doc.lines();
    let line: Vec<char> = lines.line(&doc.text, pos.line as usize).chars().collect();
    let at = (lines.column(&doc.text, pos) - 1).min(line.len());
    // In a comment: none.
    let mut quoted = false;
    for i in 0..at {
        match line[i] {
            '"' => quoted = !quoted,
            '\\' if quoted => {}
            '/' if !quoted && !lua && line.get(i + 1) == Some(&'/') => return String::new(),
            '-' if !quoted && lua && line.get(i + 1) == Some(&'-') => return String::new(),
            _ => {}
        }
    }
    let Some((function, index)) = call_of(&line, at) else { return String::new() };
    let Some((decl_id, decl_doc, decl)) = ws
        .scope(id)
        .flat_map(|(fid, d, symbols)| symbols.iter().map(move |o| (fid, d, o)))
        .filter(|(_, _, o)| o.declaration && o.name == function && matches!(o.kind, SymbolKind::Function | SymbolKind::Native | SymbolKind::Method))
        .min_by_key(|(fid, _, _)| ws.is_game(fid))
    else {
        return String::new();
    };
    let written = declaration_text(decl_doc, decl.line, decl_doc.language == Language::Lua);
    let Some((label, params)) = parameters(&written, &function) else { return String::new() };
    // Doc comments: `//` ones (JASS's format) where the language has them.
    let described = (decl_doc.language != Language::Lua)
        .then(|| jass_rs::doc::comment_above(&decl_doc.text, decl.line))
        .flatten()
        .map(|c| jass_rs::doc::parse(&c))
        .filter(|d| !d.is_empty());
    let param_doc = |name: &str| {
        described.as_ref().and_then(|d| d.params.iter().find(|p| p.name == name)).map_or(String::new(), |p| match &p.meaning {
            Some(m) if p.text.is_empty() => format!("*({})*", m.words()),
            Some(m) => format!("*({})* {}", m.words(), p.text),
            None => p.text.clone(),
        })
    };
    let docs = described.as_ref().map_or(String::new(), |d| d.text.clone()) + &jass_rs::declarations::post_url(&function).filter(|_| ws.is_game(decl_id)).map_or(String::new(), |url| format!("\n\n[warraft.org: {function}, comments]({url})"));
    serde_json::json!({
        "label": label,
        "params": params.iter().map(|(a, b, _)| [a, b]).collect::<Vec<_>>(),
        "paramDocs": params.iter().map(|(_, _, n)| param_doc(n)).collect::<Vec<_>>(),
        "active": index.min(params.len().saturating_sub(1)),
        "doc": docs.trim(),
    })
    .to_string()
}

/// The declaration at 1-based `line` of `text`, its lines joined while its
/// parentheses are open (`function f(integer a,` then `real b)`): from
/// its line up to the one closing them, each without its comment (`--`
/// in Lua, `//` else), at most 32. JASS's (`takes`, tabs or spaces around
/// it) is one line.
pub fn declaration_text(doc: &Document, line: usize, lua: bool) -> String {
    let text = doc.text.as_str();
    let lines = doc.lines();
    let first = lines.line(text, line - 1);
    if !lua && first.split_whitespace().any(|w| w == "takes") {
        return first.split("//").next().unwrap_or(first).trim_end().to_string();
    }
    let comment = if lua { "--" } else { "//" };
    let mut out = String::new();
    let (mut depth, mut opened) = (0i32, false);
    let count = parser_rs::lines::lines(text).count();
    for n in line - 1..(line - 1 + 32).min(count) {
        let l = lines.line(text, n);
        // Up to its comment, outside strings.
        let mut quoted = None;
        let mut end = l.len();
        let mut chars = l.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match (quoted, c) {
                (Some(q), _) if c == q => quoted = None,
                (Some(_), '\\') => {
                    chars.next();
                }
                (Some(_), _) => {}
                (None, '"' | '\'') => quoted = Some(c),
                (None, '(') => {
                    depth += 1;
                    opened = true;
                }
                (None, ')') => depth -= 1,
                (None, _) if l[i..].starts_with(comment) => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        out.push_str(&l[..end]);
        out.push(' ');
        if opened && depth <= 0 {
            break;
        }
    }
    out
}

/// A declaration line's label (its spaces made one, a `{` and what
/// follows dropped) and its parameters: each its place in the label
/// (UTF-16 offsets, end-exclusive) and its name. JASS's `takes a x, b y
/// returns` (`nothing`: none); else the parentheses after the name: Zinc's
/// `function f(integer a) -> real`, Lua's `function f(a, b)`,
/// AngelScript's `void f(int a, float b = 1)` (the name the last word
/// before a `=`). No parameters found: `None`.
pub fn parameters(written: &str, name: &str) -> Option<(String, Vec<(usize, usize, String)>)> {
    // Lines joined leave `( a` and `b )`.
    let mut label = written.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(" )", ")");
    let (from, to, jass) = if let Some(takes) = label.find(" takes ").map(|i| i + " takes ".len()) {
        let end = label[takes..].find(" returns ").map_or(label.len(), |i| takes + i);
        (takes, end, true)
    } else {
        // The `(` after the name, to its `)`.
        let at = label.match_indices(name).map(|(i, _)| i + name.len()).find(|&i| label[i..].trim_start().starts_with('('))?;
        let open = at + label[at..].find('(')? + 1;
        let mut depth = 0i32;
        let close = label[open..].char_indices().find_map(|(i, c)| match c {
            '(' | '<' | '[' => {
                depth += 1;
                None
            }
            ')' | '>' | ']' if depth > 0 => {
                depth -= 1;
                None
            }
            ')' => Some(open + i),
            _ => None,
        })?;
        if let Some(brace) = label[close..].find('{') {
            label.truncate(close + brace);
            label = label.trim_end().to_string();
        }
        (open, close, false)
    };
    let utf16 = |byte: usize| label[..byte].encode_utf16().count();
    let inner = &label[from..to];
    let mut params = Vec::new();
    if !(inner.trim().is_empty() || jass && inner.trim() == "nothing") {
        // Commas at its top (not in `array<a, b>`).
        let mut parts = Vec::new();
        let (mut depth, mut start) = (0i32, 0);
        for (i, c) in inner.char_indices() {
            match c {
                '(' | '<' | '[' => depth += 1,
                ')' | '>' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push((start, i));
                    start = i + 1;
                }
                _ => {}
            }
        }
        parts.push((start, inner.len()));
        for (a, b) in parts {
            let part = &inner[a..b];
            let lead = part.len() - part.trim_start().len();
            let at = from + a + lead;
            let name = part.split('=').next().unwrap_or("").split_whitespace().last().unwrap_or("").trim_start_matches(['&', '@']).to_string();
            params.push((utf16(at), utf16(at + part.trim().len()), name));
        }
    }
    Some((label, params))
}

/// What file `id` sees of `function`: its arguments' names and its doc
/// comment.
type Callee = Option<(Vec<String>, jass_rs::doc::Doc)>;

/// The functions file `id` sees, found once for many lookups: where each
/// is declared, its file's lines, what its doc comment says.
struct Callees<'a> {
    declared: HashMap<&'a str, (&'a crate::document::Document, usize)>,
    lines: HashMap<*const crate::document::Document, Vec<&'a str>>,
    known: HashMap<String, Callee>,
}

impl<'a> Callees<'a> {
    fn of(ws: &'a Workspace, id: &str) -> Callees<'a> {
        let mut declared = HashMap::new();
        for (_, d, symbols) in ws.scope(id) {
            for o in symbols.iter().filter(|o| o.declaration && matches!(o.kind, parser_rs::SymbolKind::Function | parser_rs::SymbolKind::Native)) {
                declared.entry(o.name.as_str()).or_insert((d, o.line));
            }
        }
        Callees { declared, lines: HashMap::new(), known: HashMap::new() }
    }

    fn get(&mut self, function: &str) -> Option<&(Vec<String>, jass_rs::doc::Doc)> {
        if !self.known.contains_key(function) {
            let found = self.declared.get(function).and_then(|&(d, line)| {
                let lines = self.lines.entry(d as *const _).or_insert_with(|| parser_rs::lines::lines(&d.text).collect());
                declared_callee(lines, line)
            });
            self.known.insert(function.to_string(), found);
        }
        self.known.get(function)?.as_ref()
    }
}

/// The function declared on `line` (from 1) of a file's lines.
fn declared_callee(lines: &[&str], line: usize) -> Callee {
    let decl_line = lines.get(line.checked_sub(1)?)?;
    let decl_line = squeezed(decl_line);
    let takes = decl_line.split(" takes ").nth(1)?.split(" returns ").next()?;
    let params: Vec<String> = takes.split(',').filter_map(|p| p.split_whitespace().nth(1)).map(String::from).collect();
    let doc = jass_rs::doc::comment_above_in(lines, line).map(|c| jass_rs::doc::parse(&c)).filter(|d| !d.is_empty())?;
    Some((params, doc))
}

/// The literal at `start` of `line`, when it's an argument the callee's
/// doc says is an object's id.
fn argument_at(line: &[char], start: usize, callees: &mut Callees) -> Option<RawcodeArgument> {
    let (function, index) = call_of(line, start)?;
    let (params, doc) = callees.get(&function)?;
    let param = params.get(index)?;
    let Some(jass_rs::doc::Meaning::Rawcode(kinds)) = doc.meaning(param) else { return None };
    Some(RawcodeArgument { code: line[start + 1..start + 5].iter().collect(), kinds: kinds.clone(), param: param.clone(), function })
}

/// The rawcode literal at `pos` of JASS file `id`, when it's an argument
/// a function's doc comment says is an object's id (`@param unitid
/// @rawcode unit`, `jass_rs::doc`).
pub fn rawcode_argument(ws: &Workspace, id: &str, pos: Position) -> Option<RawcodeArgument> {
    let (doc, _) = ws.file(id)?;
    if doc.language != Language::Jass {
        return None;
    }
    let lines = doc.lines();
    let line: Vec<char> = lines.line(&doc.text, pos.line as usize).chars().collect();
    let at = pos.character as usize;
    let start = rawcode_literals(&line).into_iter().find(|&s| s <= at && at <= s + 5)?;
    argument_at(&line, start, &mut Callees::of(ws, id))
}

/// The rawcode being typed at `pos` of JASS file `id` (`'h`, `'hf|oo'`:
/// a quote, at most four characters to the cursor), when it's an argument
/// a function's doc comment says is an object's id: what it is (`code`
/// what's typed) and the range its characters take (the closing quote's
/// not in it).
pub fn rawcode_typed(ws: &Workspace, id: &str, pos: Position) -> Option<(RawcodeArgument, Range)> {
    let (doc, _) = ws.file(id)?;
    if doc.language != Language::Jass {
        return None;
    }
    let lines = doc.lines();
    let line: Vec<char> = lines.line(&doc.text, pos.line as usize).chars().collect();
    let at = (pos.character as usize).min(line.len());
    // The quote opening it: no other quote, no string's, between.
    let quote = (at.saturating_sub(5)..at).rev().find(|&i| line[i] == '\'')?;
    if line[quote + 1..at].iter().any(|c| *c == '\'' || *c == '"') || line[..quote].iter().filter(|c| **c == '\'').count() % 2 == 1 || line[..quote].iter().filter(|c| **c == '"').count() % 2 == 1 {
        return None;
    }
    let end = (at..(quote + 6).min(line.len())).find(|&i| line[i] == '\'').unwrap_or(at);
    let (function, index) = call_of(&line, quote)?;
    let mut callees = Callees::of(ws, id);
    let (params, d) = callees.get(&function)?;
    let param = params.get(index)?;
    let Some(jass_rs::doc::Meaning::Rawcode(kinds)) = d.meaning(param) else { return None };
    let typed: String = line[quote + 1..at].iter().collect();
    let range = Range::new(Position::new(pos.line, (quote + 1) as u32), Position::new(pos.line, end as u32));
    Some((RawcodeArgument { code: typed, kinds: kinds.clone(), param: param.clone(), function }, range))
}

/// [`rawcode_typed`]'s completion: every object of its kinds (`names`':
/// the game's, the map's object data over them), each its id, its name and
/// kind as the container.
pub fn rawcode_completion(arg: &RawcodeArgument, range: Range, names: &crate::names::Names) -> Answer {
    let wanted: Vec<jass_rs::doc::ObjectKind> = if arg.kinds.is_empty() { jass_rs::doc::ObjectKind::ALL.to_vec() } else { arg.kinds.clone() };
    let mut locations = Vec::new();
    for k in wanted {
        let Some(objects) = names.objects.of.get(&object_kind(k)) else { continue };
        for (code, n) in objects {
            locations.push(Location { block: None,
                id: String::new(),
                range,
                name: code.clone(),
                kind: parser_rs::SymbolKind::Constant,
                container: format!("{} · {}{}", n.shown(), k.name(), if n.custom { " of the map's" } else { "" }),
            });
        }
    }
    Answer { locations, text: String::new() }
}

/// The arguments of every call on `line` (char indexes): the function's
/// name, and each argument's span (start, end), trimmed.
fn calls(line: &[char]) -> Vec<(String, Vec<(usize, usize)>)> {
    let mut out = Vec::new();
    let mut in_string = false;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            '"' => in_string = !in_string,
            '/' if !in_string && line.get(i + 1) == Some(&'/') => break,
            '(' if !in_string => {
                let end = (0..i).rev().find(|&k| !line[k].is_whitespace()).map_or(0, |k| k + 1);
                let begin = (0..end).rev().find(|&k| !(line[k].is_alphanumeric() || line[k] == '_')).map_or(0, |k| k + 1);
                if begin < end {
                    // Its arguments, to its `)`.
                    let (mut depth, mut start, mut args, mut quoted) = (0i32, i + 1, Vec::new(), false);
                    let mut closed = false;
                    for (k, &c) in line.iter().enumerate().skip(i + 1) {
                        match c {
                            '"' => quoted = !quoted,
                            _ if quoted => {}
                            '(' | '[' => depth += 1,
                            ')' | ']' if depth > 0 => depth -= 1,
                            ',' if depth == 0 => {
                                args.push((start, k));
                                start = k + 1;
                            }
                            ')' => {
                                args.push((start, k));
                                closed = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    if closed {
                        let trimmed = args
                            .into_iter()
                            .map(|(a, b)| {
                                let a = (a..b).find(|&k| !line[k].is_whitespace()).unwrap_or(b);
                                let b = (a..b).rev().find(|&k| !line[k].is_whitespace()).map_or(a, |k| k + 1);
                                (a, b)
                            })
                            .collect();
                        out.push((line[begin..end].iter().collect(), trimmed));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// JASS file `id`'s colors: each call whose callee's doc comment says
/// some of its arguments make a color (`@color red green blue alpha`)
/// with each of them a number written (0-255, decimal or hex: `$ff`,
/// `0xff`), in their order and side by side: from the first to the last,
/// and the color. As `hints::colors` gives them (JSON: line, character,
/// end line, end character, red, green, blue, alpha), alpha 255 when the
/// group has none.
pub fn code_colors(ws: &Workspace, id: &str) -> String {
    let Some((doc, _)) = ws.file(id) else { return "[]".into() };
    let mut callees = Callees::of(ws, id);
    let mut out = Vec::new();
    let number = |t: &str| -> Option<u32> {
        let t = t.trim();
        let v = if let Some(h) = t.strip_prefix('$').or_else(|| t.strip_prefix("0x")).or_else(|| t.strip_prefix("0X")) { u32::from_str_radix(h, 16).ok() } else { t.parse().ok() };
        v.filter(|v| *v <= 255)
    };
    for (n, text) in parser_rs::lines::lines(&doc.text).enumerate() {
        if !text.contains('(') {
            continue;
        }
        let line: Vec<char> = text.chars().collect();
        for (function, args) in calls(&line) {
            let Some((params, d)) = callees.get(&function) else { continue };
            for group in &d.colors {
                let at: Option<Vec<usize>> = group.iter().map(|g| params.iter().position(|p| p == g)).collect();
                let Some(at) = at.filter(|a| a.len() >= 3 && a.windows(2).all(|w| w[1] == w[0] + 1)) else { continue };
                let values: Option<Vec<u32>> = at.iter().map(|&i| args.get(i).and_then(|&(a, b)| number(&line[a..b].iter().collect::<String>()))).collect();
                let Some(v) = values else { continue };
                let (first, last) = (args[at[0]].0, args[*at.last().expect("three at least")].1);
                let utf16 = |k: usize| line[..k].iter().map(|c| c.len_utf16()).sum::<usize>();
                out.push(format!("[{n},{},{n},{},{},{},{},{}]", utf16(first), utf16(last), v[0], v[1], v[2], v.get(3).copied().unwrap_or(255)));
            }
        }
    }
    format!("[{}]", out.join(","))
}

/// A string literal passed where a function's doc comment says a file's
/// path or a frame's name goes (`@param path @file`, `@frame`).
#[derive(Debug, Clone, PartialEq)]
pub struct StringArgument {
    /// Its text (its escapes undone, as the lexer gives it).
    pub text: String,
    /// Where its text is (inside the quotes).
    pub span: parser_rs::Span,
    pub meaning: jass_rs::doc::Meaning,
    pub param: String,
    pub function: String,
}

/// Every string literal of JASS file `id` passed where its callee's doc
/// comment says a file or a frame goes.
pub fn string_arguments(ws: &Workspace, id: &str) -> Vec<StringArgument> {
    let Some((doc, _)) = ws.file(id).filter(|(d, _)| d.language == Language::Jass) else { return Vec::new() };
    let lines: Vec<&str> = parser_rs::lines::lines(&doc.text).collect();
    let mut callees = Callees::of(ws, id);
    let mut out = Vec::new();
    let mut line_chars: Option<(usize, Vec<char>)> = None;
    for l in ws.literals(id) {
        let n = l.span.start_line;
        if line_chars.as_ref().is_none_or(|(m, _)| *m != n) {
            line_chars = Some((n, lines.get(n - 1).map_or(Vec::new(), |t| t.chars().collect())));
        }
        let chars = &line_chars.as_ref().expect("set").1;
        let Some(quote) = l.span.start_col.checked_sub(2) else { continue };
        if chars.get(quote) != Some(&'"') {
            continue;
        }
        let Some((function, index)) = call_of(chars, quote) else { continue };
        let Some((params, d)) = callees.get(&function) else { continue };
        let Some(param) = params.get(index) else { continue };
        let Some(meaning) = d.meaning(param).filter(|m| matches!(m, jass_rs::doc::Meaning::File | jass_rs::doc::Meaning::Frame)) else { continue };
        let text = l.text.clone();
        out.push(StringArgument { text, span: l.span, meaning: meaning.clone(), param: param.clone(), function });
    }
    out
}

/// Every such literal of JASS file `id`: its line (from 1), its column
/// (from 1, at the opening quote) and what it is.
pub fn rawcode_arguments(ws: &Workspace, id: &str) -> Vec<(usize, usize, RawcodeArgument)> {
    let Some((doc, _)) = ws.file(id).filter(|(d, _)| d.language == Language::Jass) else { return Vec::new() };
    let mut callees = Callees::of(ws, id);
    let mut out = Vec::new();
    for (n, line) in parser_rs::lines::lines(&doc.text).enumerate() {
        if !line.contains('\'') {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        for start in rawcode_literals(&chars) {
            if let Some(arg) = argument_at(&chars, start, &mut callees) {
                out.push((n + 1, start + 1, arg));
            }
        }
    }
    out
}

/// The object `arg` names, of its kinds, among `names`' objects: `None`
/// when the objects aren't known (no game files), `Some(None)` when none
/// has it.
pub fn object_of<'a>(arg: &RawcodeArgument, names: &'a crate::names::Names) -> Option<Option<(jass_rs::doc::ObjectKind, &'a w3abdhqtu_rs::names::Named)>> {
    if names.objects.of.is_empty() {
        return None;
    }
    let wanted: Vec<jass_rs::doc::ObjectKind> = if arg.kinds.is_empty() { jass_rs::doc::ObjectKind::ALL.to_vec() } else { arg.kinds.clone() };
    Some(wanted.into_iter().find_map(|k| names.objects.of.get(&object_kind(k)).and_then(|m| m.get(arg.code.as_str())).map(|n| (k, n))))
}

fn object_kind(k: jass_rs::doc::ObjectKind) -> w3abdhqtu_rs::Kind {
    match k {
        jass_rs::doc::ObjectKind::Unit => w3abdhqtu_rs::Kind::Unit,
        jass_rs::doc::ObjectKind::Item => w3abdhqtu_rs::Kind::Item,
        jass_rs::doc::ObjectKind::Ability => w3abdhqtu_rs::Kind::Ability,
        jass_rs::doc::ObjectKind::Buff => w3abdhqtu_rs::Kind::Buff,
        jass_rs::doc::ObjectKind::Upgrade => w3abdhqtu_rs::Kind::Upgrade,
        jass_rs::doc::ObjectKind::Destructable => w3abdhqtu_rs::Kind::Destructable,
        jass_rs::doc::ObjectKind::Doodad => w3abdhqtu_rs::Kind::Doodad,
    }
}

/// The kinds `arg` may be, in words: `unit or item`.
pub fn kinds_words(arg: &RawcodeArgument) -> String {
    let wanted: Vec<jass_rs::doc::ObjectKind> = if arg.kinds.is_empty() { jass_rs::doc::ObjectKind::ALL.to_vec() } else { arg.kinds.clone() };
    wanted.iter().map(|k| k.name()).collect::<Vec<_>>().join(" or ")
}

/// [`rawcode_argument`]'s hover: the object's name and kind (`names`'
/// objects: the game's, the map's object data over them), or that no
/// object of those kinds has it.
pub fn rawcode_hover(arg: &RawcodeArgument, names: &crate::names::Names) -> String {
    let RawcodeArgument { code, kinds, param, function } = arg;
    let what = jass_rs::doc::Meaning::Rawcode(kinds.clone()).words();
    match object_of(arg, names) {
        Some(Some((k, n))) => {
            // (`unit` and `upgrade` begin alike but sound otherwise.)
            let article = if matches!(k, jass_rs::doc::ObjectKind::Item | jass_rs::doc::ObjectKind::Ability | jass_rs::doc::ObjectKind::Upgrade) { "an" } else { "a" };
            format!("`'{code}'`: **{}**, {article} {}{}\n\n*`{param}` of `{function}`: {what}*", n.shown(), k.name(), if n.custom { " of the map's" } else { "" })
        }
        None => format!("`'{code}'`\n\n*`{param}` of `{function}`: {what}; the objects aren't known (no game files)*"),
        Some(None) => format!("`'{code}'`: **no such object**: neither the game's nor the map's {}\n\n*`{param}` of `{function}`: {what}*", kinds_words(arg)),
    }
}

/// [`QueryKind::ObjectNames`]'s answer: each of `ids` (comma-separated)
/// that's an object's, its name (as World Editor shows it) and kind, the
/// first kind that has it in `objdata`'s order.
pub fn object_names(ids: &str, names: &crate::names::Names) -> String {
    use w3abdhqtu_rs::Kind;
    const KINDS: [(Kind, &str); 7] = [(Kind::Unit, "unit"), (Kind::Item, "item"), (Kind::Destructable, "destructable"), (Kind::Doodad, "doodad"), (Kind::Ability, "ability"), (Kind::Buff, "buff"), (Kind::Upgrade, "upgrade")];
    let json = crate::objects::json_string;
    let mut out = Vec::new();
    for id in ids.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        if let Some((n, k)) = KINDS.iter().find_map(|(k, word)| names.objects.of.get(k).and_then(|m| m.get(id)).map(|n| (n, *word))) {
            out.push(format!("{}:[{},{}]", json(id), json(&n.shown()), json(k)));
        }
    }
    format!("{{{}}}", out.join(","))
}

/// Builds locations (each file's lines its document's, found once a
/// version).
#[derive(Default)]
pub(crate) struct Out<'a> {
    locations: Vec<Location>,
    of: std::marker::PhantomData<&'a str>,
}

impl<'a> Out<'a> {
    pub(crate) fn push(&mut self, id: &'a str, doc: &Document, o: &Occurrence) {
        let lines = doc.lines();
        self.locations.push(Location { block: None,
            id: id.to_string(),
            range: lines.range(&doc.text, o.line, o.col, o.end_col),
            name: o.name.clone(),
            kind: o.kind,
            container: if o.declaration { o.namespace.clone() } else { String::new() },
        });
    }

    pub(crate) fn finish(self) -> Answer {
        Answer { locations: self.locations, text: String::new() }
    }
}

#[cfg(test)]
#[path = "index.test.rs"]
mod tests;
