//! What the server knows about a document: its diagnostics (parse errors,
//! lint, project-manifest checks), its semantic tokens and its symbols. Every language
//! crate reports through the same `parser-rs` types, so everything past
//! the language dispatch is language-agnostic.

use std::path::Path;

use std::sync::Arc;

use jass_rs::names::Declarations;
use parser_rs::{Level, Occurrence, ParseError};

use crate::document::{Document, Language, LineIndex, Range};
use crate::project::{self, Project};
use crate::objects::Meta as Metadata;

/// A diagnostic as the editor shows it: an exact range, a severity, a
/// message, for lint the id of its rule (empty for parse errors and
/// manifest checks), which is what `[lint]` in `wc3.bni` refers to, and
/// the quick fix the rule offers, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub range: Range,
    pub level: Level,
    pub message: String,
    pub rule: &'static str,
    pub fix: Option<Fix>,
    /// Places that go with it (VS Code's related information): a file's
    /// id, a range in it, what's there. A problem a macro's body causes,
    /// said at the macro: each place it's used.
    pub related: Vec<Related>,
}

/// A place related to a diagnostic.
#[derive(Debug, Clone, PartialEq)]
pub struct Related {
    pub id: String,
    pub range: Range,
    pub message: String,
}

/// A quick fix in editor coordinates: a title and edits (replace the range
/// with the text).
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub title: String,
    pub edits: Vec<(Range, String)>,
}

/// A vJASS file read through its textmacros (`//! runtextmacro`): the
/// text they make (`parser_rs::expand`, the build's engine), and where
/// each piece of it is said in the file as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Expanded {
    pub map: parser_rs::expand::Mapped,
    /// The file's own id, as the map names it.
    pub me: String,
    /// What cJass's preprocessor found wrong, each where.
    pub errors: Vec<(parser_rs::expand::Spelling, String)>,
    /// The lines of the text made, found once: a problem without a span
    /// looks its line up there.
    pub lines: LinesOnce,
}

pub use crate::document::LinesOnce;

/// An expansion as a message says it: a textmacro's by its name
/// (`textmacro Getter`), cJass's as named (`macro msg`, `include "b.j"`).
pub fn what(name: &str) -> String {
    if name.contains(' ') { name.to_string() } else { format!("textmacro {name}") }
}

impl Expanded {
    /// Where position `line`, `col` (1-based) of the text made is said in
    /// the file: where it's written when it's the file's own (an argument
    /// given included); else where the outermost macro that made it is
    /// used, with a note naming the macro and where it's defined.
    pub fn back(&self, line: usize, col: usize) -> (usize, usize, Option<String>) {
        let origin = self.map.origin(line, col).or_else(|| {
            // Past a line's last piece (its end): the line's first.
            let first = self.map.pieces.get(self.map.pieces.partition_point(|p| p.line < line)).filter(|p| p.line == line)?;
            Some((first.from.clone(), first.expansion))
        });
        let Some((spelled, expansion)) = origin else { return (line, col, None) };
        let chain = self.map.chain(expansion);
        match chain.last() {
            None if spelled.file == self.me => (spelled.line, spelled.col, None),
            None => (line, col, None),
            Some(outer) => {
                let inner = chain[0];
                let file = Path::new(&inner.defined.file).file_name().map_or(inner.defined.file.clone(), |n| n.to_string_lossy().into_owned());
                (outer.used.line, outer.used.col, Some(format!("in the expansion of {} ({file}:{})", what(&inner.name), inner.defined.line)))
            }
        }
    }

    /// A problem of the text made said where it's caused: at the macro when
    /// every character of it is the body of one expansion; else back in
    /// the file ([`Expanded::back_diagnostic`]).
    pub fn route(&self, d: parser_rs::Diagnostic) -> Back {
        match self.body_only(&d) {
            Some(m) => Back::Macro(m),
            None => Back::Here(self.back_diagnostic(d)),
        }
    }

    /// `d`, when its span is one line of the text made whose every
    /// character comes from the body of one expansion (written in the
    /// macro's file, none of it an argument).
    fn body_only(&self, d: &parser_rs::Diagnostic) -> Option<MacroFound> {
        // A problem of a whole line: the line, its every piece the body's.
        let s = match d.span {
            Some(s) => s,
            None => {
                let text = self.lines.of(&self.map.text).line(&self.map.text, d.line.checked_sub(1)?);
                let lead = text.chars().take_while(|c| c.is_whitespace()).count();
                let len = text.trim_end().chars().count();
                if len <= lead {
                    return None;
                }
                parser_rs::Span::new(d.line, lead + 1, d.line, len + 1)
            }
        };
        if s.start_line != s.end_line {
            return None;
        }
        let (first, k) = match self.map.origin(s.start_line, s.start_col)? {
            (spelled, Some(k)) => (spelled, k),
            _ => return None,
        };
        let e = &self.map.expansions[k];
        let body = |col: usize| matches!(self.map.origin(s.start_line, col), Some((sp, Some(j))) if j == k && sp.file == e.defined.file);
        if !(s.start_col..s.end_col.max(s.start_col + 1)).all(body) || first.file != e.defined.file {
            return None;
        }
        let outer = self.map.chain(Some(k)).last().map(|o| o.used.clone())?;
        Some(MacroFound {
            file: first.file.clone(),
            line: first.line,
            col: first.col,
            end_col: first.col + s.end_col.saturating_sub(s.start_col).max(1),
            level: d.level,
            message: d.message.clone(),
            rule: d.rule,
            macro_name: e.name.clone(),
            used: outer,
        })
    }

    /// A lint diagnostic of the text made, said back in the file (its fix
    /// kept only when it's the file's own text).
    pub fn back_diagnostic(&self, mut d: parser_rs::Diagnostic) -> parser_rs::Diagnostic {
        let start = d.span.map_or((d.line, 1), |s| (s.start_line, s.start_col));
        let (line, col, note) = self.back(start.0, start.1);
        d.line = line;
        match note {
            None => {
                if let Some(s) = d.span.as_mut() {
                    let (end_line, end_col) = if s.end_line == s.start_line { (line, col + s.end_col.saturating_sub(s.start_col)) } else { let (l, c, _) = self.back(s.end_line, s.end_col); (l, c) };
                    *s = parser_rs::Span::new(line, col, end_line, end_col);
                }
                if let Some(fix) = d.fix.as_mut() {
                    for e in &mut fix.edits {
                        let (l, c, n) = self.back(e.span.start_line, e.span.start_col);
                        let (el, ec, en) = self.back(e.span.end_line, e.span.end_col);
                        if n.is_some() || en.is_some() {
                            d.fix = None;
                            break;
                        }
                        e.span = parser_rs::Span::new(l, c, el, ec);
                    }
                }
            }
            Some(note) => {
                d.message = format!("{} ({note})", d.message);
                d.span = Some(parser_rs::Span::new(line, col, line, col + 1));
                d.fix = None;
            }
        }
        d
    }
}

/// The files a JASS text imports (JassHelper's `//! import [vjass|zinc]
/// "path"`; `comment` imports nothing): each its line (1-based) and path
/// as written.
pub fn imports(text: &str) -> Vec<(usize, String)> {
    wc3_build::preprocess::imports(text, false).into_iter().filter(|(_, kind, _)| *kind != "comment").filter_map(|(i, _, p)| p.ok().map(|p| (i, p))).collect()
}

/// Where `//! import "path"` in the file `from` leads, as a build finds it:
/// beside `from`, else at the project's `root`.
pub fn import_target(from: &Path, path: &str, root: Option<&Path>) -> Option<std::path::PathBuf> {
    let rel = path.replace('\\', "/");
    // `..` folded away, so a file has one id however it's reached.
    let tidy = |p: std::path::PathBuf| {
        let mut out = std::path::PathBuf::new();
        for c in p.components() {
            match c {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                c => out.push(c),
            }
        }
        out
    };
    [from.parent().map(|d| d.join(&rel)), root.map(|r| r.join(&rel))].into_iter().flatten().map(tidy).find(|p| p.is_file())
}

/// The names of the text an expansion made, each where it's written in
/// the file (`e.me`); those written elsewhere (a macro's body, an
/// included file) left out.
fn written_symbols(e: &Expanded, made: Vec<Occurrence>) -> Vec<Occurrence> {
    made.into_iter()
        .filter_map(|mut o| {
            let (first, _) = e.map.origin(o.line, o.col)?;
            let (last, _) = e.map.origin(o.line, o.end_col.saturating_sub(1).max(o.col))?;
            if first.file != e.me || last.file != e.me || last.line != first.line {
                return None;
            }
            let len = o.end_col - o.col;
            o.line = first.line;
            o.col = first.col;
            o.end_col = first.col + len;
            Some(o)
        })
        .collect()
}

/// A problem a macro's body alone causes (none of it an argument): said
/// once at the macro, where its body is written, with each place the
/// macro is used.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroFound {
    /// Where in the macro's body: its file's id, a line, columns.
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    pub level: Level,
    pub message: String,
    pub rule: &'static str,
    pub macro_name: String,
    /// Where the macro is used in the file being read (the outermost use).
    pub used: parser_rs::expand::Spelling,
}

/// Where a problem of the text made is said: in the file read, or at the
/// macro whose body alone causes it.
pub enum Back {
    Here(parser_rs::Diagnostic),
    Macro(MacroFound),
}

/// The text of a file as the editor has it (open, edited: its text, not
/// what's saved), `None` for what's only on disk.
pub type Opened<'a> = dyn Fn(&Path) -> Option<String> + 'a;

/// `text` (the file `me`) through cJass's preprocessor with `settings`
/// (its features): its includes found beside it, else at the project's
/// root (an absolute path as it is). The editor and the build both.
pub fn cjass(me: &str, text: &str, settings: &parser_rs::settings::Settings, project: Option<&Project>, opened: &Opened) -> wc3_build::cjass::Made {
    let root = project.map(|p| p.root.as_path());
    let include = |from: &str, path: &str| -> Option<(String, String)> {
        let target = import_target(Path::new(from), path, root).or_else(|| Some(std::path::PathBuf::from(path)).filter(|p| p.is_absolute() && p.is_file()))?;
        let text = opened(&target).or_else(|| std::fs::read(&target).ok().map(crate::document::decode))?;
        Some((target.to_string_lossy().into_owned(), text))
    };
    let (date, time) = wc3_build::cjass::now();
    let feature = |f: &str| settings.cjass_feature(f);
    let o = wc3_build::cjass::Options { feature: &feature, include: &include, debug: false, date, time };
    wc3_build::cjass::preprocess(me, text, &o)
}

/// `doc` (a JASS file, `me` its id) read through its preprocessors, as a
/// build reads it: cJass's when its settings turn cJass on (its includes
/// found beside it, else at `root`), then JassHelper's textmacros (with
/// those of `macro_files`: its project's files that declare some, their
/// ids and texts) when it runs any; the two maps seen as one. `None` when
/// neither has anything to do.
pub fn read_through(doc: &Document, me: &str, macro_files: &[(String, String)], project: Option<&Project>, opened: &Opened) -> Option<Expanded> {
    let (settings, _) = Project::file_settings(project, &doc.text, doc.language);
    let mut base: Option<(parser_rs::expand::Mapped, Vec<(parser_rs::expand::Spelling, String)>)> = None;
    if settings.cjass_on() {
        let made = cjass(me, &doc.text, &settings, project, opened);
        base = Some((made.map, made.errors));
    }
    let text = base.as_ref().map_or(doc.text.as_str(), |(m, _)| m.text.as_str());
    let imports = !wc3_build::preprocess::imports(text, false).is_empty();
    if !text.contains("runtextmacro") && !imports {
        let (map, errors) = base?;
        return Some(Expanded { map, me: me.to_string(), errors, lines: Default::default() });
    }
    // The text cJass made, named apart from the file as written.
    let inner_name = format!("{me}\u{0}cjass");
    let name = if base.is_some() { inner_name.as_str() } else { me };
    let mut files: Vec<(&str, &str)> = vec![(name, text)];
    files.extend(macro_files.iter().filter(|(id, _)| id != me).map(|(id, t)| (id.as_str(), t.as_str())));
    // JassHelper's `//! import`: the file's text in place, found as a
    // build finds it (beside the file importing it, else at the
    // project's root), named by its id.
    let root = project.map(|p| p.root.as_path());
    let import = |from: &str, path: &str| -> Option<(String, String)> {
        let from = if from == inner_name { me } else { from };
        let target = import_target(Path::new(from), path, root)?;
        let text = opened(&target).or_else(|| std::fs::read(&target).ok().map(crate::document::decode))?;
        Some((crate::workspace::path_id(&target), text))
    };
    let (made, _) = wc3_build::preprocess::expand_lenient(&files, &import);
    let mine = made.into_iter().find(|e| e.name == name)?;
    Some(match base {
        Some((inner, errors)) => Expanded { map: parser_rs::expand::Mapped::compose(&mine.map, &inner, &inner_name), me: me.to_string(), errors, lines: Default::default() },
        None => Expanded { map: mine.map, me: me.to_string(), errors: Vec::new(), lines: Default::default() },
    })
}

/// The dialect a JASS document is read in: strict JASS for code the game
/// runs as it is (`Project::is_compiled`: a map's `war3map.j`, an earlier
/// build's, its `.ai` and `.pld` files), whatever any setting says, the
/// game knowing none; else what its settings give (`jass_rs::Dialect::of`:
/// its project's language sections, its header over them), vJASS by
/// default. A file whose JASS is off is still given one (its tokens);
/// [`enabled`] says it isn't read.
pub fn jass_dialect(doc: &Document, project: Option<&Project>) -> jass_rs::Dialect {
    if doc.path.as_deref().is_some_and(|p| Project::is_compiled(project, p)) {
        return jass_rs::Dialect::Strict;
    }
    let (settings, _) = Project::file_settings(project, &doc.text, doc.language);
    jass_rs::Dialect::of(&settings).unwrap_or(jass_rs::Dialect::VJass)
}

/// Is `doc`'s language on for it (`[jass] enable`, `[zinc] enable`,
/// `[lua] enable`, `[as] enable`, its header's over them)? Off, it isn't
/// read: its header's problems alone are said.
pub fn enabled(doc: &Document, settings: &parser_rs::settings::Settings) -> bool {
    match doc.language {
        Language::Jass => settings.jass,
        Language::Zinc => settings.zinc_on(),
        Language::Lua => settings.lua,
        Language::AngelScript => settings.angelscript,
        _ => true,
    }
}

/// Is `language` one whose files have settings in their header?
pub fn has_settings(language: Language) -> bool {
    matches!(language, Language::Jass | Language::Zinc | Language::Lua | Language::AngelScript)
}

/// The line comment of a language whose files have settings.
fn line_comment(language: Language) -> &'static str {
    if language == Language::Lua { "--" } else { "//" }
}

/// The inlay hints of lines `first..=last` (0-based) of a code file: after
/// each setting below its header, that it sets nothing (it's a comment
/// there), as JSON `[[line, character, "label"], ...]`.
pub fn stray_settings(doc: &Document, first: u32, last: u32) -> String {
    let comment = line_comment(doc.language);
    let header = parser_rs::settings::header(&doc.text, comment);
    let lines = doc.lines();
    let out: Vec<String> = parser_rs::settings::stray(&doc.text, comment, &header)
        .iter()
        .filter(|s| (first as usize + 1..=last as usize + 1).contains(&s.line))
        .map(|s| {
            let at = lines.range(&doc.text, s.line, s.end, s.end).start;
            format!("[{},{},\"sets nothing: settings are read in the header alone\"]", at.line, at.character)
        })
        .collect();
    format!("[{}]", out.join(","))
}

/// `tokens` with the header's settings of `text` and its `@lint-ignore`s
/// shown as what they are (`parser_rs::settings::highlight`), encoded.
/// The game's natives (`natives`: every one its project sees, the game's
/// `common.j`, UjAPI's ...) called or named in a file: `defaultLibrary`, as
/// a native the file declares is (a theme's `function.defaultLibrary`
/// colors them). The rest of the game's scripts' (Blizzard.j's
/// functions) are code like the map's.
fn game_library(mut tokens: Vec<parser_rs::SemanticToken>, text: &str, natives: Option<&std::collections::HashSet<String>>) -> Vec<parser_rs::SemanticToken> {
    use parser_rs::semantic::{SemanticModifier, SemanticType};
    let Some(natives) = natives.filter(|n| !n.is_empty()) else { return tokens };
    let lines: Vec<&str> = text.lines().collect();
    for t in tokens.iter_mut().filter(|t| t.ty == SemanticType::Function && t.line == t.end_line) {
        let Some(line) = t.line.checked_sub(1).and_then(|l| lines.get(l)) else { continue };
        let name: String = line.chars().skip(t.start_col.saturating_sub(1)).take(t.end_col.saturating_sub(t.start_col)).collect();
        if natives.contains(&name) {
            t.mods = t.mods.with(SemanticModifier::DefaultLibrary);
        }
    }
    tokens
}

fn with_settings(mut tokens: Vec<parser_rs::SemanticToken>, text: &str, language: Language) -> Vec<u32> {
    let comment = line_comment(language);
    parser_rs::settings::highlight(&parser_rs::settings::header(text, comment), &mut tokens);
    parser_rs::settings::highlight_suppressions(&parser_rs::settings::suppressions(text, comment), &mut tokens);
    parser_rs::semantic::encode(tokens, text)
}

/// A code file's diagnostics (its own and what its neighbours tell) less
/// what its `@lint-ignore` comments suppress: a problem of a rule (or of a
/// rule of a group) one names, on the line it acts on. A parse error isn't
/// suppressed. A rule named that suppresses nothing there is
/// `unused-lint-ignore`'s (a warning, under the file's lint settings); a
/// name that's no rule or group, a warning.
pub fn suppress(doc: &Document, project: Option<&Project>, diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    if !has_settings(doc.language) {
        return diagnostics;
    }
    let found = parser_rs::settings::suppressions(&doc.text, line_comment(doc.language));
    if found.is_empty() {
        return diagnostics;
    }
    let mut used = vec![Vec::new(); found.len()];
    let named = |name: &str, rule: &str| name == rule || parser_rs::find_rule(rule).is_some_and(|r| r.groups.contains(&name));
    let mut out: Vec<Diagnostic> = diagnostics
        .into_iter()
        .filter(|d| {
            if d.rule.is_empty() {
                return true;
            }
            let line = d.range.start.line as usize + 1;
            let mut kept = true;
            for (k, s) in found.iter().enumerate().filter(|(_, s)| s.target == line) {
                for (name, _) in s.rules.iter().filter(|(n, _)| named(n, d.rule)) {
                    used[k].push(name.clone());
                    kept = false;
                }
            }
            kept
        })
        .collect();
    let text = doc.text.as_str();
    let lines = LineIndex::new(text);
    let o = Out { text, lines: &lines };
    let (settings, _) = Project::file_settings(project, text, doc.language);
    let mut unused = Vec::new();
    for (k, s) in found.iter().enumerate() {
        for (name, (from, to)) in &s.rules {
            let span = parser_rs::Span::new(s.line, *from, s.line, *to);
            if parser_rs::find_rule(name).is_none() && parser_rs::find_group(name).is_none() {
                out.push(o.make(lines.span(text, span), Level::Warning, format!("unknown lint rule or group '{name}' (they are listed in wc3-rs's docs/lint.md)"), ""));
            } else if !used[k].contains(name) {
                let at = if s.target == s.line { "on its line" } else { "on the next line" };
                unused.push(parser_rs::Diagnostic::warning(parser_rs::rule::UNUSED_LINT_IGNORE, format!("'{name}' suppresses nothing: no such problem {at}"), s.line).at(span));
            }
        }
    }
    out.extend(project::apply_lint(unused, project, &settings.lint).into_iter().map(|d| o.lint(d)));
    out
}

/// Parse errors and lint warnings of `doc`, read with the settings of its
/// `project` (its dialect, its lint rules; the default rules without one),
/// sorted by line. Pure, so documents can be analyzed in parallel.
#[cfg(test)]
pub fn diagnostics(doc: &Document, project: Option<&Project>) -> Vec<Diagnostic> {
    diagnostics_with(doc, project, None, None)
}

/// `diagnostics`, with `objects`, the game's metadata when `doc` is the
/// text form of object data, to check its fields against.
pub fn diagnostics_with(doc: &Document, project: Option<&Project>, objects: Option<&Metadata>, expansion: Option<&Expanded>) -> Vec<Diagnostic> {
    diagnostics_found(doc, project, objects, expansion, None).0
}

/// [`diagnostics_with`], and the problems its textmacros' bodies alone
/// cause, said at the macros.
fn diagnostics_found(doc: &Document, project: Option<&Project>, objects: Option<&Metadata>, expansion: Option<&Expanded>, as_types: Option<&std::collections::HashSet<String>>) -> (Vec<Diagnostic>, Vec<MacroFound>) {
    let text = doc.text.as_str();
    let lines = doc.lines();
    let out = Out { text, lines };
    // The file's settings, its header's problems first; its language off,
    // nothing else is said.
    let (settings, header_errors) = Project::file_settings(project, text, doc.language);
    let header: Vec<Diagnostic> = if has_settings(doc.language) { header_errors.iter().map(|e| out.error(e)).collect() } else { Vec::new() };
    if !enabled(doc, &settings) {
        return (header, Vec::new());
    }
    let mut zinc_off = Vec::new();
    let mut found = Vec::new();
    // `//! import`s that lead nowhere (a build looks in the game's files
    // too: a warning); cJass's preprocessor's errors in this file.
    let mut lost = Vec::new();
    if let Some(e) = expansion {
        for (at, message) in &e.errors {
            // In a file it includes: said at the include that leads there.
            let (place, message) = if at.file == e.me {
                (at.clone(), message.clone())
            } else {
                let by = e.map.expansions.iter().position(|x| x.defined.file == at.file && x.name.starts_with("include "));
                let Some(outer) = e.map.chain(by).last().map(|o| o.used.clone()) else { continue };
                let file = Path::new(&at.file).file_name().map_or(at.file.clone(), |n| n.to_string_lossy().into_owned());
                (outer, format!("{message} ({file}:{})", at.line))
            };
            let len = lines.line(text, place.line.saturating_sub(1)).trim_end().chars().count().max(1);
            lost.push(out.make(lines.range(text, place.line, place.col, len + 1), Level::Error, message, ""));
        }
    }
    if doc.language == Language::Jass
        && let Some(path) = doc.path.as_deref()
    {
        for (line, import) in imports(text) {
            if import_target(path, &import, project.map(|p| p.root.as_path())).is_none() {
                let at = lines.line(text, line.saturating_sub(1));
                let col = at.find('"').map_or(1, |b| at[..b].chars().count() + 1);
                let range = lines.range(text, line, col, col + import.chars().count() + 2);
                lost.push(out.make(range, Level::Warning, format!("`//! import`: no file \"{import}\" beside this one or at the project's root (a build looks in the game's files too)"), ""));
            }
        }
    }
    let result = match doc.language {
        // In a vJASS file, `//! zinc` blocks are handed to zinc-rs (lines
        // stay file-absolute; Zinc lint is included).
        Language::Jass => {
            let dialect = jass_dialect(doc, project);
            // Read through its textmacros (`textmacro_expansion`): what it
            // makes is said back where it's caused.
            let source = expansion.map_or(text, |e| e.map.text.as_str());
            let options = jass_rs::lint::Options { strict: dialect == jass_rs::Dialect::Strict, ..Project::jass_lint_options(&settings, Some(source)) };
            let back = |p: (usize, usize)| expansion.map_or((p.0, p.1, None), |e| e.back(p.0, p.1));
            jass_rs::parse_with(source, dialect).map_err(|mut err| {
                let (line, col, note) = back((err.line, err.col));
                let width = err.end_col.saturating_sub(err.col).max(1);
                err.line = line;
                err.col = col;
                err.end_col = col + width;
                if let Some(note) = note {
                    err.message = format!("{} ({note})", err.message);
                }
                err
            }).map(|p| {
                // Zinc off: its blocks aren't read.
                if !settings.zinc_on() {
                    for item in &p.items {
                        if let jass_rs::ast::TopLevel::Zinc(block) = item {
                            let o = block.open;
                            zinc_off.push(parser_rs::ParseError { message: "Zinc is off (zinc.enable=0): this block isn't read".into(), line: o.start_line, col: o.start_col, end_col: o.end_col });
                        }
                    }
                }
                let lint = jass_rs::lint_with(&p, &options);
                let lint = match expansion {
                    Some(e) => lint
                        .into_iter()
                        .filter_map(|d| match e.route(d) {
                            Back::Here(d) => Some(d),
                            Back::Macro(m) => {
                                found.push(m);
                                None
                            }
                        })
                        .collect(),
                    None => lint,
                };
                rawcodes_from_disk(doc, lint)
            })
        }
        Language::Zinc => zinc_rs::parse(text).map(|p| zinc_rs::lint(&p)),
        Language::Lua => lua_rs::parse(text).map(|c| lua_rs::lint(&c)),
        Language::AngelScript => match as_types {
            Some(types) => as_rs::parse_with_types(text, types),
            None => as_rs::parse(text),
        }
        .map(|s| [as_rs::lint(&s), as_rs::include_places(text)].concat()),
        Language::Bni => return (bni(doc, project, objects, &out), Vec::new()),
        Language::Slk => return (slk(doc, project, &out), Vec::new()),
        Language::Wts => return (wts(project, &out), Vec::new()),
        Language::Fdf => return (fdf_rs::parse(text).errors.iter().map(|e| out.error(e)).collect(), Vec::new()),
        Language::Toc => {
            let lint = project::apply_lint(fdf_rs::toc::lint(&fdf_rs::toc::parse(text)), project, &[]);
            return (lint.into_iter().map(|d| out.lint(d)).collect(), Vec::new());
        }
        Language::Mdl => {
            // What stops it being written as a model: its line.
            let diags = match mdx_rs::mdl::parse(text.as_bytes()) {
                Ok(_) => Vec::new(),
                Err(e) => {
                    // The whole line (the reader knows only it).
                    let line = (e.line as usize).max(1);
                    let width = parser_rs::lines::lines(text).nth(line - 1).map_or(0, |l| l.chars().count());
                    vec![out.error(&ParseError { message: e.message, line, col: 1, end_col: width + 1 })]
                }
            };
            return (diags, Vec::new());
        }
        Language::Txt2 => {
            let mut diags: Vec<Diagnostic> = txt2_rs::parse(text).errors.iter().map(|e| out.error(e)).collect();
            diags.sort_by_key(|d| d.range.start.line);
            return (diags, Vec::new());
        }
    };
    // Strict JASS (compiled code): the group `strict`'s rules are errors
    // whatever the project says, as the game would reject what they find.
    let strict = doc.language == Language::Jass && jass_dialect(doc, project) == jass_rs::Dialect::Strict;
    let mut diags: Vec<Diagnostic> = match result {
        // Not read: cJass's features it uses that are off, when it uses
        // some, each said where it's first used with a fix that turns it
        // on (as rustc's feature gates); else what the parser says.
        Err(err) => {
            let gates = if doc.language == Language::Jass && !strict { features_off(doc, &settings, project, &out) } else { Vec::new() };
            if gates.is_empty() { vec![out.error(&err)] } else { gates }
        }
        Ok(lint) => {
            let (forced, rest): (Vec<_>, Vec<_>) = lint.into_iter().partition(|d| strict && in_strict_group(d.rule));
            let forced = forced.into_iter().map(|mut d| {
                d.level = parser_rs::Level::Error;
                d
            });
            forced.chain(project::apply_lint(rest, project, &settings.lint)).map(|d| out.lint(d)).collect()
        }
    };
    // A map's custom script (`.wct`) in its text form: markers that
    // wouldn't save.
    let markers = crate::customtext::diagnostics(doc.path.as_deref(), text);
    diags.extend(markers.iter().map(|e| out.error(e)));
    diags.extend(zinc_off.iter().map(|e| out.error(e)));
    diags.extend(lost);
    let mut all = header;
    all.extend(diags);
    (all, found)
}

/// cJass's features the JASS document `doc` uses while `settings` have
/// them off: each an error where it's first used, naming it and how many
/// times it's used, with a fix putting it on in the file's header
/// (`// @cjass.enable=1`, or `// @cjass.<feature>=1` when cJass is on).
fn features_off(doc: &Document, settings: &parser_rs::settings::Settings, project: Option<&Project>, out: &Out) -> Vec<Diagnostic> {
    let on = settings.cjass_on();
    if on && parser_rs::settings::CJASS_FEATURES.iter().all(|(f, _)| settings.cjass_feature(f)) {
        return Vec::new();
    }
    let root = project.map(|p| p.root.as_path());
    let include = |from: &str, path: &str| -> Option<(String, String)> {
        let target = import_target(Path::new(from), path, root)?;
        Some((target.to_string_lossy().into_owned(), std::fs::read(&target).ok().map(crate::document::decode)?))
    };
    let me = doc.path.as_deref().map_or_else(|| "file".to_string(), |p| p.to_string_lossy().into_owned());
    let used = wc3_build::cjass::features_used(&me, &doc.text, &include);
    let mut out_diags = Vec::new();
    for (feature, at, n) in used {
        if on && settings.cjass_feature(feature) {
            continue;
        }
        let what = parser_rs::settings::CJASS_FEATURES.iter().find(|(f, _)| *f == feature).map_or("", |(_, d)| d);
        let times = if n == 1 { "used here".to_string() } else { format!("used {n} times, first here") };
        let (message, key) = if on {
            (format!("cJass's {feature} ({what}) is off (cjass.{feature}=0): {times}"), format!("cjass.{feature}"))
        } else {
            (format!("cJass is off (cjass.enable=0), and this is its {feature} ({what}): {times}"), "cjass.enable".to_string())
        };
        let len = out.lines.line(&doc.text, at.line.saturating_sub(1)).trim_end().chars().count().max(at.col);
        let mut d = out.make(out.lines.range(&doc.text, at.line, at.col, len + 1), Level::Error, message, "");
        let start = out.lines.range(&doc.text, 1, 1, 1);
        d.fix = Some(Fix { title: format!("Turn it on for this file (// @{key}=1)"), edits: vec![(start, format!("// @{key}=1\n"))] });
        out_diags.push(d);
        // cJass off: one error says it (its first feature's place).
        if !on {
            break;
        }
    }
    out_diags
}

/// `unsafe-rawcode`s whose bytes the text lost (a file that isn't UTF-8,
/// read with them replaced): their fix, `0x...`, from the file's own
/// bytes, when the rawcode there reads as the text does (the text not
/// changed since).
fn rawcodes_from_disk(doc: &Document, mut lint: Vec<parser_rs::Diagnostic>) -> Vec<parser_rs::Diagnostic> {
    let lost = |d: &parser_rs::Diagnostic| d.rule == parser_rs::rule::UNSAFE_RAWCODE && d.fix.is_none() && d.span.is_some();
    if !lint.iter().any(lost) {
        return lint;
    }
    let Some(path) = doc.path.as_deref() else { return lint };
    let bytes = if crate::map::split(path).is_some() { crate::map::bytes(path) } else { std::fs::read(path).ok() };
    let Some(bytes) = bytes else { return lint };
    let lines = doc.lines();
    for d in lint.iter_mut().filter(|d| lost(d)) {
        let span = d.span.expect("filtered");
        let Some(raw) = jass_rs::lint::rawcode_bytes_at(&bytes, span.start_line, span.start_col) else { continue };
        // The text's rawcode, its quotes off: as the file's bytes read.
        let first = lines.line(&doc.text, span.start_line - 1);
        let written: String = first.chars().skip(span.start_col).collect();
        let shown = String::from_utf8_lossy(&raw);
        if !written.starts_with(parser_rs::lines::lines(&shown).next().unwrap_or_default()) || !matches!(raw.len(), 1 | 4) {
            continue;
        }
        let hex = jass_rs::lint::hex_rawcode(&raw);
        d.fix = Some(parser_rs::Fix { title: format!("Write it as {hex}, from the file's bytes"), edits: vec![parser_rs::Edit { span, text: hex }] });
    }
    lint
}

/// Is `rule` one of the group `strict`'s (what the game's JASS rejects)?
fn in_strict_group(rule: &str) -> bool {
    parser_rs::find_rule(rule).is_some_and(|r| r.groups.contains(&parser_rs::group::STRICT))
}

/// BNI never fails as a whole: every malformed line is its own error, and
/// lint still runs. The text form of object data, cameras, regions, sounds, terrain or map info also gets the
/// errors that would stop it from saving. A project manifest (`wc3.bni`) also gets its settings
/// checked, against the text being edited rather than the saved file.
fn bni(doc: &Document, project: Option<&Project>, objects: Option<&Metadata>, out: &Out) -> Vec<Diagnostic> {
    // As the document reads it (`Document::bni`: triggers' and AI files'
    // calls with their own syntax), once a version.
    let parsed = doc.bni();
    let mut diags: Vec<Diagnostic> = parsed.errors.iter().map(|e| out.error(e)).collect();
    // The text form of object data (`.w3a` ...): what it can't save, and
    // what the game's metadata says is wrong with its fields.
    let (errors, mut lint) = crate::objects::diagnostics(parsed, out.text, objects);
    diags.extend(errors.iter().map(|e| out.error(e)));
    // The text form of cameras (`.w3c`): what it can't save.
    let cameras = crate::cameras::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(cameras.iter().map(|e| out.error(e)));
    // The terrain's header (`.w3e`): what it can't save.
    let terrain = crate::terrain::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(terrain.iter().map(|e| out.error(e)));
    // What's painted of the pathing (`.wpm.bni`).
    let painted = crate::pathing::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(painted.iter().map(|e| out.error(e)));
    // Map info (`.w3i`): what it can't save.
    let info = crate::mapinfo::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(info.iter().map(|e| out.error(e)));
    // Regions (`.w3r`): what they can't save.
    let regions = crate::regions::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(regions.iter().map(|e| out.error(e)));
    // Sounds (`.w3s`): what they can't save.
    let sounds = crate::sounds::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(sounds.iter().map(|e| out.error(e)));
    // AI files (`.wai`): what they can't save.
    let ai = crate::ai::diagnostics(doc.path.as_deref(), parsed, out.text);
    diags.extend(ai.iter().map(|e| out.error(e)));
    // The import list kept as its text (`.imp.bni`).
    let imports = crate::imports::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(imports.iter().map(|e| out.error(e)));
    // Minimap icons (`.mmp`): what they can't save.
    let icons = crate::minimap::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(icons.iter().map(|e| out.error(e)));
    // Replays (`.w3g`): what they can't save.
    let replays = crate::replays::diagnostics(doc.path.as_deref(), parsed);
    diags.extend(replays.iter().map(|e| out.error(e)));
    // Placed doodads and units (`.doo`): what they can't save.
    let triggers = crate::triggers::diagnostics(doc);
    diags.extend(triggers.iter().map(|e| out.error(e)));
    let placed = crate::placement::diagnostics(doc.path.as_deref(), parsed, out.text);
    diags.extend(placed.iter().map(|e| out.error(e)));
    // Text forms of binary files repeat their sections by design (a
    // `[unit]` per unit, a `[trigger]` per trigger): only a file of the
    // game's own is told about a repeated one.
    let text_form = doc.path.as_deref().is_some_and(|p| {
        // (Kept on disk so, `war3map.w3i.bni`; objects' are each once.)
        let kept = crate::text_form::binary_of(&p.to_string_lossy()).is_some_and(|b| crate::text_form::kind_of(b).is_none());
        kept || p.extension().is_some_and(|e| !["ini", "txt", "bni", "fdf"].iter().any(|x| e.eq_ignore_ascii_case(x)))
    });
    // A project's `wc3.bni` has a `[build]` per build, a `[test]` per test
    // (its own checks tell them apart by name).
    let manifest = doc.path.as_deref().is_some_and(project::is_manifest);
    lint.extend(bni_rs::lint(&parsed).into_iter().filter(|d| {
        !(d.rule == parser_rs::rule::DUPLICATE_SECTION && (text_form || (manifest && ["[build]", "[test]"].iter().any(|s| d.message.starts_with(&format!("duplicate section {s}"))))))
    }));
    let lint = project::apply_lint(lint, project, &[]);
    diags.extend(lint.into_iter().map(|d| out.lint(d)));
    if let Some(path) = doc.path.as_deref().filter(|p| project::is_manifest(p)) {
        let root = path.parent().unwrap_or(Path::new(""));
        // Each of the two files with the other as saved, its own problems.
        let local = project::is_local(path);
        let (_, issues) = if local {
            let main = std::fs::read(root.join(project::MANIFEST)).map(crate::document::decode).unwrap_or_default();
            project::load_with(root, &main, out.text)
        } else {
            project::load(root, out.text)
        };
        diags.extend(issues.into_iter().filter(|i| i.local == local).map(|i| {
            out.make(out.lines.range(out.text, i.line, i.col, i.end_col), i.level, i.message, "")
        }));
    }
    diags.sort_by_key(|d| d.range.start.line);
    diags
}

/// SYLK never fails as a whole either: its parse errors, then its lint.
fn slk(doc: &Document, project: Option<&Project>, out: &Out) -> Vec<Diagnostic> {
    let parsed = doc.slk();
    let mut diags: Vec<Diagnostic> = parsed.errors.iter().map(|e| out.error(e)).collect();
    let lint = project::apply_lint(slk_rs::lint(&parsed), project, &[]);
    diags.extend(lint.into_iter().map(|d| out.lint(d)));
    diags.sort_by_key(|d| d.range.start.line);
    diags
}

/// A string table never fails as a whole either: its parse errors, then
/// its lint.
fn wts(project: Option<&Project>, out: &Out) -> Vec<Diagnostic> {
    let parsed = wts_rs::parse(out.text);
    let mut diags: Vec<Diagnostic> = parsed.errors.iter().map(|e| out.error(e)).collect();
    let lint = project::apply_lint(wts_rs::lint(&parsed), project, &[]);
    diags.extend(lint.into_iter().map(|d| out.lint(d)));
    diags.sort_by_key(|d| d.range.start.line);
    diags
}

/// Builds editor diagnostics for one text.
struct Out<'a> {
    text: &'a str,
    lines: &'a LineIndex,
}

impl Out<'_> {
    fn error(&self, err: &ParseError) -> Diagnostic {
        let range = self.lines.range(self.text, err.line, err.col, err.end_col);
        self.make(range, Level::Error, err.message.clone(), "")
    }

    /// A lint diagnostic covers its span, or its whole line when the rule
    /// only knows the line.
    fn lint(&self, d: parser_rs::Diagnostic) -> Diagnostic {
        let range = match d.span {
            Some(span) => self.lines.span(self.text, span),
            None => self.lines.whole_line(self.text, d.line),
        };
        let fix = d.fix.map(|f| Fix {
            title: f.title,
            edits: f.edits.into_iter().map(|e| (self.lines.span(self.text, e.span), e.text)).collect(),
        });
        Diagnostic { fix, ..self.make(range, d.level, d.message, d.rule) }
    }

    fn make(&self, range: Range, level: Level, message: String, rule: &'static str) -> Diagnostic {
        Diagnostic { range, level, message, rule, fix: None, related: Vec::new() }
    }
}

/// What `ExecuteFunc` calls in `program`, where the name is one literal
/// written as a function's name: a reference to the function there (so
/// it's renamed, found, used with it).
fn execute_references(program: &jass_rs::Program) -> Vec<Occurrence> {
    let ident = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    jass_rs::execute::calls(program)
        .into_iter()
        .filter_map(|c| {
            let (name, at) = (c.name?, c.literal?);
            ident(&name).then(|| Occurrence {
                name,
                line: at.start_line,
                col: at.start_col,
                end_col: at.end_col,
                kind: parser_rs::SymbolKind::Function,
                declaration: false,
                scope: parser_rs::Scope::Project,
                namespace: String::new(),
                qualifier: None,
                public: None,
            })
        })
        .collect()
}

/// Lint diagnostics found outside a file's own analysis (the project's
/// `unused-function`, `unused-global`): under its lint settings, as the
/// editor shows them.
pub fn project_lint(doc: &Document, project: Option<&Project>, found: Vec<parser_rs::Diagnostic>) -> Vec<Diagnostic> {
    let text = doc.text.as_str();
    let lines = LineIndex::new(text);
    let o = Out { text, lines: &lines };
    let (settings, _) = Project::file_settings(project, text, doc.language);
    project::apply_lint(found, project, &settings.lint).into_iter().map(|d| o.lint(d)).collect()
}

/// Everything known about one document.
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    pub diagnostics: Vec<Diagnostic>,
    /// The problems its textmacros' bodies alone cause: said at the macros.
    pub macro_found: Vec<MacroFound>,
    /// Empty unless asked for: highlighting is for open documents only.
    pub tokens: Vec<u32>,
    /// Every name declared or referenced, for the symbol index. Every
    /// language of code produces them, and FDF (its frames and string
    /// keys: `fdf_rs::names`).
    pub symbols: Vec<Occurrence>,
    /// A JASS file that parses: its program, to check its names against
    /// its project's (`names`).
    pub program: Option<Arc<jass_rs::Program>>,
    /// What a file of code declares for the others: a JASS file's
    /// functions, globals and types, and the names any language declares
    /// project-wide (a public Zinc function, say).
    pub declarations: Option<Arc<Declarations>>,
    /// A file of code's string literals (see [`literals`]).
    pub literals: Vec<parser_rs::Literal>,
}

/// The project-wide declarations of a file of code, for the JASS files
/// of its project: a JASS program's own, and every name its symbols
/// declare project-wide (another language's, a Zinc block's).
fn declarations(program: Option<&jass_rs::Program>, symbols: &[Occurrence]) -> Declarations {
    let mut d = program.map(Declarations::of).unwrap_or_default();
    for o in symbols.iter().filter(|o| o.declaration && o.scope == parser_rs::Scope::Project) {
        if !d.functions.contains_key(&o.name) && !d.globals.contains_key(&o.name) && !d.types.contains_key(&o.name) {
            d.name(o.name.clone());
        }
    }
    d
}

/// Each name `program` (of `doc`) uses that neither it nor `env` (what
/// the rest of its project and the game's scripts declare) has, and each
/// call of the wrong arity (`jass_rs::names`), with `project`'s `[lint]`
/// settings.
pub fn names(doc: &Document, project: Option<&Project>, program: &jass_rs::Program, env: &[&Declarations], expansion: Option<&Expanded>, ai: &[jass_rs::ai::Native]) -> (Vec<Diagnostic>, Vec<MacroFound>) {
    let text = doc.text.as_str();
    let lines = LineIndex::new(text);
    let out = Out { text, lines: &lines };
    let mut found = jass_rs::names::check(program, env);
    // Strict JASS: a local left holding a handle, the game's leak.
    let strict = doc.language == Language::Jass && jass_dialect(doc, project) == jass_rs::Dialect::Strict;
    if strict {
        found.extend(jass_rs::leak::check(program, env).into_iter().map(|mut d| {
            d.level = parser_rs::Level::Error;
            d
        }));
        // common.ai's natives it uses, declared before the first function.
        found.extend(jass_rs::ai::undeclared(&doc.text, program, ai));
    }
    let mut at_macros = Vec::new();
    if let Some(e) = expansion {
        found = found
            .into_iter()
            .filter_map(|d| match e.route(d) {
                Back::Here(d) => Some(d),
                Back::Macro(m) => {
                    at_macros.push(m);
                    None
                }
            })
            .collect();
    }
    let (settings, _) = Project::file_settings(project, text, doc.language);
    (project::apply_lint(found, project, &settings.lint).into_iter().map(|d| out.lint(d)).collect(), at_macros)
}

/// `found` (lint of `doc` its project's other files tell: an FDF file's
/// unknown frames), with `project`'s `[lint]` settings.
pub fn lint_found(doc: &Document, project: Option<&Project>, found: Vec<parser_rs::Diagnostic>) -> Vec<Diagnostic> {
    let text = doc.text.as_str();
    let lines = LineIndex::new(text);
    let out = Out { text, lines: &lines };
    project::apply_lint(found, project, &[]).into_iter().map(|d| out.lint(d)).collect()
}

/// The string literals of a file of code (`vJASS`'s Zinc blocks' too), for
/// the strings that name a frame or a key ([`crate::workspace`]'s soft
/// links: by their text alone, in any language).
pub fn literals(doc: &Document, project: Option<&Project>) -> Vec<parser_rs::Literal> {
    let text = doc.text.as_str();
    let spec = match doc.language {
        Language::Jass => jass_dialect(doc, project).spec(),
        Language::Zinc => &zinc_rs::lexer::SPEC,
        Language::Lua => &lua_rs::lexer::SPEC,
        Language::AngelScript => &as_rs::lexer::SPEC,
        _ => return Vec::new(),
    };
    let tokens = parser_rs::tokenize_lossy(text, spec).tokens;
    let mut out = parser_rs::literals(&tokens, text);
    for t in &tokens {
        if let parser_rs::TokenKind::Embedded(e) = &t.kind {
            let inner = parser_rs::tokenize_lossy_at(&e.source, &zinc_rs::lexer::SPEC, e.first_line).tokens;
            out.extend(parser_rs::literals(&inner, text));
        }
    }
    out
}

/// Analyzes `doc` with the settings of its `project`. Pure, so documents
/// can be analyzed in parallel. Tokens and symbols come from one
/// classification pass where the language supports it.
pub fn analyze(doc: &Document, project: Option<&Project>, highlight: bool, objects: Option<&Metadata>, expansion: Option<&Expanded>) -> Analysis {
    analyze_around(doc, project, highlight, objects, expansion, &jass_rs::Around::new())
}

/// [`analyze`], with what other files' structs give this file's modules
/// (`jass_rs::Around`: their members, which a module's methods name alone).
pub fn analyze_around(doc: &Document, project: Option<&Project>, highlight: bool, objects: Option<&Metadata>, expansion: Option<&Expanded>, around: &jass_rs::Around) -> Analysis {
    analyze_with(doc, project, highlight, objects, expansion, around, Seen::default())
}

/// [`analyze_around`], an AngelScript file read knowing `as_types`: the
/// types of its map (its natives', the add-ons', its files'), asked where
/// AngelScript's parser asks (`as_rs::parse_with_types`).
pub fn analyze_with(doc: &Document, project: Option<&Project>, highlight: bool, objects: Option<&Metadata>, expansion: Option<&Expanded>, around: &jass_rs::Around, seen: Seen) -> Analysis {
    let Seen { as_types, natives, view } = seen;
    // A view is highlighted only: its problems are its file's.
    let (diagnostics, macro_found) = if view { Default::default() } else { diagnostics_found(doc, project, objects, expansion, as_types) };
    let text = doc.text.as_str();
    let mut program = None;
    let (tokens, symbols) = match doc.language {
        Language::Jass => {
            let dialect = jass_dialect(doc, project);
            // The program is what the textmacros make (its neighbours see
            // what they declare); highlighting and navigation the text as
            // written.
            program = jass_rs::parse_with(expansion.map_or(text, |e| e.map.text.as_str()), dialect).ok().map(Arc::new);
            let (tokens, symbols) = if highlight {
                let (tokens, symbols) = jass_rs::semantic_tokens_and_symbols_around(text, dialect, around);
                (with_settings(game_library(tokens, text, natives), text, doc.language), symbols)
            } else {
                (Vec::new(), jass_rs::symbols_around(text, dialect, around))
            };
            // Read through its preprocessors: its names as they make them
            // (cJass's `nothing F() { }` declares `F`), each where it's
            // written in this file; a macro's body's are the macro's.
            let mut symbols = match expansion {
                Some(e) => written_symbols(e, jass_rs::symbols_around(&e.map.text, dialect, around)),
                None => symbols,
            };
            // `ExecuteFunc("F")` (or of a constant, a local set once, of
            // "F"): a call of F, written in that string.
            if expansion.is_none()
                && let Some(p) = program.as_deref()
            {
                symbols.extend(execute_references(p));
            }
            (tokens, symbols)
        }
        Language::Zinc => {
            let (tokens, symbols, _) = zinc_rs::semantic_tokens_and_symbols_at(text, 1, 1);
            let tokens = if highlight { with_settings(game_library(tokens, text, natives), text, doc.language) } else { Vec::new() };
            (tokens, symbols)
        }
        Language::Lua => {
            let (tokens, symbols) = lua_rs::semantic_tokens_and_symbols(text);
            let tokens = if highlight { with_settings(game_library(tokens, text, natives), text, doc.language) } else { Vec::new() };
            (tokens, symbols)
        }
        Language::AngelScript => {
            let (tokens, symbols) = as_rs::semantic_tokens_and_symbols_with(text, as_types);
            let tokens = if highlight { with_settings(game_library(tokens, text, natives), text, doc.language) } else { Vec::new() };
            (tokens, symbols)
        }
        Language::Fdf => {
            let parsed = fdf_rs::parse(text);
            let tokens = if highlight { parser_rs::semantic::encode(fdf_rs::semantic::document_tokens(&parsed, text), text) } else { Vec::new() };
            (tokens, fdf_rs::symbols(&parsed))
        }
        _ if highlight => (semantic_tokens(doc, project), Vec::new()),
        _ => (Vec::new(), Vec::new()),
    };
    let code = matches!(doc.language, Language::Jass | Language::Zinc | Language::Lua | Language::AngelScript);
    let declarations = code.then(|| Arc::new(declarations(program.as_deref(), &symbols)));
    let literals = literals(doc, project);
    Analysis { diagnostics, tokens, symbols, program, declarations, literals, macro_found }
}

/// What the rest of a file's project declares, for its reading: an
/// AngelScript file's types, the natives (highlighted as the game's).
#[derive(Default, Clone, Copy)]
pub struct Seen<'a> {
    pub as_types: Option<&'a std::collections::HashSet<String>>,
    pub natives: Option<&'a std::collections::HashSet<String>>,
    /// A view of code (what a build makes, a file without it, what its
    /// textmacros make): highlighting and names, no problems.
    pub view: bool,
}

/// `deltaLine, deltaStartChar, length, tokenType, tokenModifiers` per
/// token, indexed by `parser_rs::semantic::legend`.
pub fn semantic_tokens(doc: &Document, project: Option<&Project>) -> Vec<u32> {
    let text = doc.text.as_str();
    match doc.language {
        Language::Jass => with_settings(jass_rs::semantic_tokens_and_symbols(text, jass_dialect(doc, project)).0, text, doc.language),
        Language::Zinc => with_settings(zinc_rs::semantic_tokens_and_symbols_at(text, 1, 1).0, text, doc.language),
        Language::Lua => with_settings(lua_rs::semantic_tokens_and_symbols(text).0, text, doc.language),
        Language::AngelScript => with_settings(as_rs::semantic_tokens_and_symbols(text).0, text, doc.language),
        Language::Bni if doc.path.as_deref().is_some_and(crate::triggers::is_trigger_file) => {
            wtg_rs::text::encoded_semantic_tokens(text)
        }
        Language::Bni if doc.path.as_deref().is_some_and(crate::triggers::is_trg_file) => {
            wtg_rs::text::encoded_trigger_semantic_tokens(text)
        }
        Language::Bni => bni_rs::encoded_semantic_tokens_as(text, crate::document::bni_reading(doc.path.as_deref())),
        Language::Slk => slk_rs::encoded_semantic_tokens(text),
        Language::Wts => wts_rs::encoded_semantic_tokens(text),
        Language::Txt2 => txt2_rs::semantic::encoded_semantic_tokens(text),
        Language::Fdf => fdf_rs::encoded_semantic_tokens(text),
        Language::Toc => fdf_rs::toc::encoded_semantic_tokens(text),
        Language::Mdl => mdx_rs::mdl::encoded_semantic_tokens(text),
    }
}

#[cfg(test)]
#[path = "analysis.test.rs"]
mod tests;
